import { describe, expect, it } from "vitest";

import { EMBLEMS, identiconEmblem } from "./identicon";

describe("identiconEmblem", () => {
  it("compiles all 16 emblems with non-empty SVG paths", () => {
    expect(EMBLEMS).toHaveLength(16);
    const ids = new Set(EMBLEMS.map((e) => e.id));
    expect(ids.size).toBe(16);
    for (const emblem of EMBLEMS) {
      expect(emblem.paths.length).toBeGreaterThanOrEqual(3);
      for (const layer of emblem.paths) {
        expect(layer.fill).toMatch(/^#[0-9a-f]{6}$/i);
        expect(layer.d.length).toBeGreaterThan(0);
      }
    }
  });

  it("maps seeds deterministically and distinguishes default worlds", () => {
    expect(identiconEmblem("i-survival").id).toBe(identiconEmblem("i-survival").id);
    const ids = new Set(["i-create", "i-survival", "i-skyblock", "i-vanilla"].map((seed) => identiconEmblem(seed).id));
    expect(ids.size).toBe(4);
  });
});
