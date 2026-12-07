import { useEffect } from "react";
import { create } from "zustand";

import { call } from "../api/backend";
import type { Instance, LocalMod } from "../api/types";
import { useStore } from "../store";
import { loadWorlds } from "./worlds";

// How much is in a world, for its card: saves, and mods when it loads any.
// Both are local reads; they refresh after each session, and when the
// manage panel (where mods and saves are added and removed) closes.

export interface WorldStats {
  saves: number;
  mods: number | null;
  /** How many of the mods are enabled. */
  modsOn: number | null;
}

const loadSeq: Record<string, number> = {};

const useStats = create<{ stats: Record<string, WorldStats & { key: string }>; load(instance: Instance, key: string): Promise<void> }>((set) => ({
  stats: {},
  async load(instance, key) {
    const seq = (loadSeq[instance.id] = (loadSeq[instance.id] ?? 0) + 1);
    const [saves, mods] = await Promise.all([
      loadWorlds(instance.id).then((list) => list.worlds.length),
      instance.loader === "vanilla" ? Promise.resolve(null) : call<LocalMod[]>("list_mods", { id: instance.id }).catch(() => null),
    ]);
    if (loadSeq[instance.id] !== seq) return;
    const counts = { mods: mods?.length ?? null, modsOn: mods ? mods.filter((mod) => mod.enabled).length : null };
    set((s) => ({ stats: { ...s.stats, [instance.id]: { saves, ...counts, key } } }));
  },
}));

useStore.subscribe((state, previous) => {
  const was = previous.modal?.kind === "manage" ? previous.modal.id : null;
  if (!was || (state.modal?.kind === "manage" && state.modal.id === was)) return;
  const instance = state.instances.find((i) => i.id === was);
  const known = useStats.getState().stats[was];
  if (instance?.installed && known) void useStats.getState().load(instance, known.key);
});

/** Null until read, and for worlds that are not installed. Pass `enabled = false`
    to skip reading (e.g. vanilla worlds where only saves are shown from `useWorlds`). */
export function useWorldStats(instance: Instance, enabled = true): WorldStats | null {
  const key = `${instance.installed}:${instance.lastLaunchedAt ?? 0}:${instance.playSeconds}:${instance.loader}`;
  const stats = useStats((s) => s.stats[instance.id]);
  useEffect(() => {
    if (enabled && instance.installed && stats?.key !== key) void useStats.getState().load(instance, key);
    // The key captures every change that matters.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [enabled, instance.id, key]);
  return enabled && instance.installed && stats ? stats : null;
}
