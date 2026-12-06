import { useEffect } from "react";
import { create } from "zustand";

import { call } from "../api/backend";
import type { Instance, WorldList } from "../api/types";
import { useStore } from "../store";

interface WorldStore {
  lists: Record<string, WorldList | undefined>;
  load(id: string): Promise<void>;
}

const loadSeq: Record<string, number> = {};

const useWorldLists = create<WorldStore>((set) => ({
  lists: {},
  async load(id) {
    const seq = (loadSeq[id] = (loadSeq[id] ?? 0) + 1);
    let value: WorldList;
    try {
      value = await call<WorldList>("list_worlds", { id });
    } catch {
      value = { worlds: [], quickPlay: false };
    }
    if (loadSeq[id] !== seq) return;
    set((s) => ({ lists: { ...s.lists, [id]: value } }));
  },
}));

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
