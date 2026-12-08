// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const callMock = vi.fn();

vi.mock("../../api/backend", async () => {
  const actual = await vi.importActual<typeof import("../../api/backend")>("../../api/backend");
  return {
    ...actual,
    inTauri: false,
    call: (command: string, args?: Record<string, unknown>) => callMock(command, args),
  };
});

import { Toasts } from "../../components/overlay";
import { t } from "../../lib/i18n";
import { useStore } from "../../store";
import { installDomShims, resetStore } from "../../test/dom";
import { UpdateRows } from "./UpdateRows";

const SAMPLE_RELEASE = {
  version: "0.5.10",
  notes: "Bug fixes",
  url: "https://github.com/saudademjj/islet-launcher/releases/tag/v0.5.10",
  package: {
    url: "https://github.com/saudademjj/islet-launcher/releases/download/v0.5.10/Islet-0.5.10-arm64.dmg",
    sha256: "a".repeat(64),
  },
};

describe("UpdateRows & error toast details", () => {
  beforeEach(() => {
    installDomShims();
    callMock.mockReset();
    resetStore({
      update: SAMPLE_RELEASE,
      installWarning: null,
    });
  });

  afterEach(() => {
    cleanup();
  });

  it("shows the DMG / App Translocation install warning when present", async () => {
    callMock.mockImplementation(async (command: string) => {
      if (command === "update_source") return true;
      return null;
    });
    resetStore({
      update: SAMPLE_RELEASE,
      installWarning: "当前正从安装镜像（DMG）运行，请拖入「应用程序」文件夹。",
    });

    render(<UpdateRows />);
    expect(await screen.findByText("当前正从安装镜像（DMG）运行，请拖入「应用程序」文件夹。")).toBeTruthy();
  });

  it("keeps manual install instructions visible after install_update hands off the package", async () => {
    const handoff = "已为你打开新版安装包，请将 Islet 拖入「应用程序」文件夹后重新打开。";
    callMock.mockImplementation(async (command: string) => {
      if (command === "update_source") return true;
      if (command === "install_update") return handoff;
      return null;
    });

    render(
      <>
        <UpdateRows />
        <Toasts />
      </>,
    );

    const btn = await screen.findByRole("button", { name: t("下载并安装", "Download and install") });
    fireEvent.click(btn);

    await waitFor(() => {
      // Rendered both in the persistent Notice and in the toast.
      expect(screen.getAllByText(handoff).length).toBeGreaterThanOrEqual(2);
    });
  });

  it("surfaces backend error details in both the persistent Notice and expandable Toast", async () => {
    const errPayload = {
      code: "update",
      message: "无法挂载更新镜像（DMG）。",
      detail: "hdiutil: attach failed - image not recognized",
    };
    callMock.mockImplementation(async (command: string) => {
      if (command === "update_source") return true;
      if (command === "install_update") throw errPayload;
      return null;
    });

    const origCopy = useStore.getState().copy;
    const copyMock = vi.fn(async () => {});
    useStore.setState({ copy: copyMock });
    try {
      render(
        <>
          <UpdateRows />
          <Toasts />
        </>,
      );

      const btn = await screen.findByRole("button", { name: t("下载并安装", "Download and install") });
      fireEvent.click(btn);

      await waitFor(() => {
        expect(screen.getAllByText(errPayload.message).length).toBeGreaterThanOrEqual(2);
      });

      // Toast keeps detail accessible via its toggle button without losing it.
      const detailBtn = screen.getByRole("button", { name: t("详情", "Details") });
      expect(detailBtn.getAttribute("aria-expanded")).toBe("false");
      fireEvent.click(detailBtn);
      expect(detailBtn.getAttribute("aria-expanded")).toBe("true");
      expect(screen.getAllByText(errPayload.detail).length).toBeGreaterThanOrEqual(2);

      // Copying copies both message and detail.
      fireEvent.click(screen.getByRole("button", { name: t("复制", "Copy") }));
      expect(copyMock).toHaveBeenCalledWith(
        `${errPayload.message}\n${errPayload.detail}`,
        t("错误信息", "Error message"),
      );
    } finally {
      useStore.setState({ copy: origCopy });
    }
  });
});
