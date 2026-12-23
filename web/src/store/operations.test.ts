// @vitest-environment happy-dom
import { beforeEach, describe, expect, it, vi } from "vitest";

const callMock = vi.fn(async (_command: string, _args?: Record<string, unknown>): Promise<unknown> => null);
const page = vi.hoisted(() => ({ onEvent: (_event: unknown) => {} }));

vi.mock("../api/backend", () => ({
  inTauri: false,
  call: (command: string, args?: Record<string, unknown>) => callMock(command, args),
  toError: (e: unknown) => (e && typeof e === "object" && "code" in e ? e : { code: "error", message: String(e), detail: null }),
  loadBackend: vi.fn(),
  backend: () => ({
    subscribe: async (onEvent: (event: unknown) => void) => void (page.onEvent = onEvent),
    setWindowTitle: () => {},
  }),
}));

import type { LauncherEvent } from "../api/types";
import { preference } from "../lib/i18n";
import { makeInstance, resetStore } from "../test/dom";
import { useStore } from "./index";
import { anyBusy, anyWork, beginOperation, isBusy, newInstall, SHARED_FILES, storeRuntime } from "./types";

const begin = (key: string, start: () => Promise<{ task: string | null } | null>) =>
  beginOperation((patch) => useStore.setState(patch as never), useStore.getState, key, start);
const send = (event: LauncherEvent) => useStore.getState().handleEvent(event);
const complete = (key: string, result: unknown = { Ok: "done" }, task?: string | null) => send({ type: "operationComplete", data: { key, task, result } } as LauncherEvent);

describe("file work on worlds", () => {
  beforeEach(() => {
    callMock.mockReset();
    callMock.mockImplementation(async (command) => (command === "bootstrap" ? null : null));
    resetStore({ instances: [makeInstance({ id: "a", name: "A" }), makeInstance({ id: "b", name: "B" })] });
  });

  it("keeps one world busy and leaves the others alone", async () => {
    expect(await begin("a", async () => ({ task: "t1" }))).toBe("running");
    expect(isBusy(useStore.getState(), "a")).toBe(true);
    expect(isBusy(useStore.getState(), "b")).toBe(false);
    expect(await begin("a", async () => ({ task: "t2" }))).toBe("failed");
    expect(await begin("b", async () => ({ task: "t3" }))).toBe("running");
    complete("a");
    expect(isBusy(useStore.getState(), "a")).toBe(false);
    expect(isBusy(useStore.getState(), "b")).toBe(true);
    expect(useStore.getState().operationResults.a).toBe(true);
    complete("b", { Err: { code: "x", message: "failed", detail: null } });
    expect(useStore.getState().operationResults.b).toBe(false);
    expect(anyBusy(useStore.getState())).toBe(false);
  });

  it("makes every world wait while shared files change", async () => {
    await begin(SHARED_FILES, async () => ({ task: null }));
    expect(isBusy(useStore.getState(), "a")).toBe(true);
    complete(SHARED_FILES);
    expect(isBusy(useStore.getState(), "a")).toBe(false);
  });

  it("frees the world when starting fails, or ends before the call returns", async () => {
    expect(await begin("a", async () => null)).toBe("failed");
    expect(isBusy(useStore.getState(), "a")).toBe(false);
    const quick = begin("a", async () => {
      complete("a");
      return { task: "t" };
    });
    expect(await quick).toBe("done");
    expect(isBusy(useStore.getState(), "a")).toBe(false);
  });

  it("cancels by the task's id, once", async () => {
    await begin("a", async () => ({ task: "t9" }));
    useStore.getState().cancelOperation("a");
    useStore.getState().cancelOperation("a");
    const cancels = callMock.mock.calls.filter(([command]) => command === "cancel_task");
    expect(cancels).toEqual([["cancel_task", { taskId: "t9" }]]);
    expect(useStore.getState().operations.a.cancelling).toBe(true);
  });

  it("knows which games are still backing up", () => {
    send({ type: "wrappingUp", data: { instanceId: "a", active: true } });
    send({ type: "wrappingUp", data: { instanceId: "a", active: true } });
    expect(useStore.getState().finishing).toEqual(["a"]);
    expect(isBusy(useStore.getState(), "b")).toBe(false);
    send({ type: "wrappingUp", data: { instanceId: "a", active: false } });
    expect(useStore.getState().finishing).toEqual([]);
  });
});

const snapshot = (more: Record<string, unknown> = {}) => {
  const { settings, accounts, appInfo } = useStore.getState();
  return { settings: { ...settings, language: preference, checkUpdates: false }, accounts, appInfo, instances: [makeInstance({ id: "a", name: "A" }), makeInstance({ id: "b", name: "B" })], ...more };
};
const launches = () => callMock.mock.calls.filter(([command]) => command === "launch_instance").map(([, args]) => args);
const started = (instanceId: string) => send({ type: "launchStarted", data: { instanceId, pid: 1 } } as LauncherEvent);
const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

describe("work while the page loads again", () => {
  beforeEach(() => {
    callMock.mockReset();
    storeRuntime.revision = 0;
    resetStore();
  });

  it("is shown again and can be cancelled", async () => {
    const work = { installing: { b: "t2" }, starting: ["a"], running: [], finishing: ["b"], operations: { "java-download": "t3", "shared-files": null }, logins: [] };
    callMock.mockImplementation(async (command) => (command === "bootstrap" ? snapshot({ quitScheduled: false, loginConfigured: true, systemMemory: null, startupLaunch: null, work }) : null));
    await useStore.getState().init();
    const s = useStore.getState();
    expect(s.launchPending).toBe("a");
    expect(s.install).toMatchObject({ taskId: "t2", instanceId: "b" });
    expect(s.finishing).toEqual(["b"]);
    expect(anyWork(s)).toBe(true);
    s.cancelOperation("java-download");
    expect(callMock).toHaveBeenCalledWith("cancel_task", { taskId: "t3" });
    s.cancelLaunch("a");
    expect(callMock).toHaveBeenCalledWith("stop_instance", { id: "a", force: false });
  });

  it("takes in what happened before the snapshot arrived", async () => {
    const work = { installing: { b: "t2" }, starting: ["a"], running: [], finishing: [], operations: { b: "t4" }, logins: [] };
    callMock.mockImplementation(async (command, args) => {
      if (command !== "bootstrap") return null;
      if (!args?.startup) return snapshot();
      page.onEvent({ type: "launchStarted", data: { instanceId: "a", pid: 1 } });
      page.onEvent({ type: "installComplete", data: { taskId: "t2", instanceId: "b", versionId: "1.21.4" } });
      page.onEvent({ type: "operationComplete", data: { key: "b", result: { Ok: "done" } } });
      return snapshot({ quitScheduled: false, loginConfigured: true, systemMemory: null, startupLaunch: null, work });
    });
    await useStore.getState().init();
    expect(useStore.getState()).toMatchObject({ launchPending: null, runningIds: ["a"], install: null, operations: {} });
  });

  it("opens the window of a sign-in again", async () => {
    const login = { loginId: "l1", mode: "device", authorizeUrl: null, userCode: "ABCD", verificationUri: "https://microsoft.com/link", expiresIn: 900 };
    for (const started of [login, null]) {
      resetStore();
      const work = { installing: {}, starting: [], running: [], finishing: [], operations: {}, logins: [{ loginId: "l1", started }] };
      callMock.mockImplementation(async (command) => (command === "bootstrap" ? snapshot({ quitScheduled: false, loginConfigured: true, systemMemory: null, startupLaunch: null, work }) : null));
      await useStore.getState().init();
      const s = useStore.getState();
      expect(s.auth?.userCode).toBe(started ? "ABCD" : undefined);
      expect(s.auth !== null || s.authBusy).toBe(true);
      s.cancelLogin();
      expect(callMock).toHaveBeenLastCalledWith("cancel_login", { loginId: "l1" });
      expect(useStore.getState()).toMatchObject({ auth: null, loginPending: null, authBusy: false });
    }
  });

  it("learns that a launch was given up before it began", async () => {
    const work = { installing: {}, starting: ["a"], running: [], finishing: [], operations: {}, logins: [] };
    callMock.mockImplementation(async (command) => (command === "bootstrap" ? snapshot({ quitScheduled: false, loginConfigured: true, systemMemory: null, startupLaunch: null, work }) : null));
    await useStore.getState().init();
    await useStore.getState().launchInstance("b");
    expect(launches()).toEqual([]);
    send({ type: "launchDropped", data: { instanceId: "a" } });
    await settle();
    expect(launches()).toEqual([{ id: "b", world: null, server: null }]);
    // One this page asked for ends with the answer to its call.
    send({ type: "launchDropped", data: { instanceId: "b" } });
    expect(useStore.getState().launchPending).toBe("b");
  });

  it("reads the worlds again after a download it never had ends", async () => {
    resetStore({ instances: [makeInstance({ id: "a", installed: false })] });
    callMock.mockImplementation(async (command) => (command === "bootstrap" ? snapshot() : null));
    send({ type: "installComplete", data: { taskId: "old", instanceId: "a", versionId: "1.21.4" } } as LauncherEvent);
    await settle();
    expect(useStore.getState().instances[0].installed).toBe(true);
  });

  it("does not go back to an older snapshot", async () => {
    const answers: ((value: unknown) => void)[] = [];
    callMock.mockImplementation(() => new Promise((resolve) => answers.push(resolve)));
    const reads = [useStore.getState().refresh(), useStore.getState().refresh()];
    answers[1](snapshot({ revision: 2, instances: [makeInstance({ id: "new" })] }));
    answers[0](snapshot({ revision: 1, instances: [] }));
    await Promise.all(reads);
    expect(useStore.getState().instances.map((i) => i.id)).toEqual(["new"]);
  });
});

describe("starting worlds after other work", () => {
  beforeEach(() => {
    callMock.mockReset();
    storeRuntime.revision = 0;
    callMock.mockImplementation(async (command) => (command === "bootstrap" ? snapshot() : null));
    resetStore({ instances: [makeInstance({ id: "a", name: "A" }), makeInstance({ id: "b", name: "B" })] });
  });

  it("waits for a launch that is being prepared", async () => {
    await useStore.getState().launchInstance("a");
    useStore.setState({ install: { ...newInstall("t", "b") }, launchAfterInstall: "b" });
    send({ type: "installComplete", data: { taskId: "t", instanceId: "b", versionId: "1.21.4" } } as LauncherEvent);
    await settle();
    // `a` can still be cancelled, and `b` is next.
    expect(useStore.getState().launchPending).toBe("a");
    expect(launches()).toEqual([{ id: "a", world: null, server: null }]);
    started("a");
    await settle();
    expect(launches()).toHaveLength(2);
    expect(useStore.getState().launchPending).toBe("b");
  });

  it("goes on after a launch that was cancelled before it began, and can be taken back", async () => {
    let refuse: (error: unknown) => void = () => {};
    callMock.mockImplementation((command) => (command === "launch_instance" ? new Promise((_, reject) => (refuse = reject)) : Promise.resolve(command === "bootstrap" ? snapshot() : null)));
    void useStore.getState().launchInstance("a");
    await useStore.getState().launchInstance("b");
    expect(useStore.getState().launchQueue).toHaveLength(1);
    useStore.getState().primaryAction("b");
    expect(useStore.getState().launchQueue).toEqual([]);
    await useStore.getState().launchInstance("b");
    refuse({ code: "cancelled", message: "x", detail: null });
    await settle();
    expect(useStore.getState().launchPending).toBe("b");
    expect(useStore.getState().toasts.some((toast) => toast.kind === "error")).toBe(false);
  });

  it("joins a server only after the work that fetched its mods", async () => {
    callMock.mockImplementation(async (command) => {
      if (command === "file_operation") throw { code: "instance_busy", message: "busy", detail: null };
      return command === "bootstrap" ? snapshot() : null;
    });
    await useStore.getState().fixServerMods("a", "one.example");
    // Refused, so nothing that ends later joins.
    await begin("a", async () => ({ task: null }));
    complete("a");
    expect(launches()).toEqual([]);

    callMock.mockImplementation(async (command) => {
      if (command === "bootstrap") return snapshot();
      // Ends before the command returns.
      if (command === "file_operation") complete("a");
      return null;
    });
    await useStore.getState().fixServerMods("a", "one.example");
    expect(launches()).toEqual([{ id: "a", world: null, server: "one.example" }]);
    started("a");

    // Two worlds at once keep their own server; a failure joins nothing.
    callMock.mockImplementation(async (command) => (command === "bootstrap" ? snapshot() : command === "file_operation" ? "t" : null));
    await useStore.getState().fixServerMods("a", "two.example");
    await useStore.getState().fixServerMods("b", "three.example");
    complete("a", { Err: { code: "cancelled", message: "x", detail: null } });
    complete("b");
    expect(launches().slice(1)).toEqual([{ id: "b", world: null, server: "three.example" }]);
    expect(useStore.getState().joinAfterFix).toEqual({});
  });

  it("does not join when it was cancelled, or when other work ended", async () => {
    let task = "t1";
    callMock.mockImplementation(async (command) => {
      if (command === "bootstrap") return snapshot();
      // The end of the work before this comes late, also ahead of the answer.
      if (command === "file_operation") complete("a", { Ok: "old" }, "t0");
      return command === "file_operation" ? task : null;
    });
    await useStore.getState().fixServerMods("a", "one.example");
    complete("a", { Ok: "old" }, "t0");
    expect(isBusy(useStore.getState(), "a")).toBe(true);
    expect(launches()).toEqual([]);
    // Too late to stop the work, which then succeeds.
    useStore.getState().cancelOperation("a");
    complete("a", { Ok: "done" }, "t1");
    expect(isBusy(useStore.getState(), "a")).toBe(false);
    expect(launches()).toEqual([]);
    task = "t2";
    await useStore.getState().fixServerMods("a", "two.example");
    complete("a", { Ok: "done" }, "t2");
    expect(launches()).toEqual([{ id: "a", world: null, server: "two.example" }]);
  });

  it("keeps the window of a server project open when work ends", async () => {
    const project = makeInstance({ id: "p", server: { kind: "paper" } as never });
    callMock.mockImplementation(async (command) => (command === "bootstrap" ? snapshot({ instances: [project] }) : command === "list_mods" ? [] : null));
    resetStore({ instances: [], serverProjects: [project], modal: { kind: "manage", id: "p", tab: "mods" } });
    complete("a");
    await settle();
    expect(useStore.getState().modal).toMatchObject({ kind: "manage", id: "p" });
  });
});
