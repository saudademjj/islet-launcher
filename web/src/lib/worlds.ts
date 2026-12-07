import { useEffect } from "react";
import { create } from "zustand";

import { call } from "../api/backend";
import type { Instance, WorldList } from "../api/types";
import { useStore } from "../store";

interface WorldStore {
  lists: Record<string, WorldList | undefined>;
  load(id: string): Promise<WorldList>;
}

const loadSeq: Record<string, number> = {};
const inflight: Record<string, Promise<WorldList> | undefined> = {};

const useWorldLists = create<WorldStore>((set) => ({
  lists: {},
  async load(id) {
    const existing = inflight[id];
    if (existing) return existing;
    const seq = (loadSeq[id] = (loadSeq[id] ?? 0) + 1);
    const pending = call<WorldList>("list_worlds", { id })
      .catch((): WorldList => ({ worlds: [], quickPlay: false }))
      .then((value) => {
        if (loadSeq[id] === seq) {
          set((s) => ({ lists: { ...s.lists, [id]: value } }));
        }
        return value;
      })
      .finally(() => {
        if (inflight[id] === pending) delete inflight[id];
      });
    inflight[id] = pending;
    return pending;
  },
}));

/** Loads and caches an instance's singleplayer saves, deduplicating concurrent
    requests across Home, WorldCard, and Manage panels. */
export function loadWorlds(id: string): Promise<WorldList> {
  return useWorldLists.getState().load(id);
}

/** An instance's singleplayer worlds, cached per instance so switching worlds
    never flashes empty, and reloaded after each session or file change. */
export function useWorlds(instance: Instance | null): WorldList | null {
  const id = instance?.id ?? null;
  const installed = instance?.installed ?? false;
  const played = instance?.lastLaunchedAt ?? null;
  const playSeconds = instance?.playSeconds ?? 0;
  const changed = useStore((s) => s.filesChanged);
  const list = useWorldLists((s) => (id ? s.lists[id] : undefined));
  useEffect(() => {
    if (id) void useWorldLists.getState().load(id);
  }, [id, installed, played, playSeconds, changed]);
  return list ?? null;
}
