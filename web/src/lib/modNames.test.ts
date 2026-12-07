import { describe, expect, it } from "vitest";

import { findChineseMods, findModName, hasChinese, MOD_NAMES, slugOfFile, zhDescription } from "./modNames";

describe("modNames", () => {
  it("detects Chinese characters", () => {
    expect(hasChinese("钠")).toBe(true);
    expect(hasChinese("Sodium 钠")).toBe(true);
    expect(hasChinese("Sodium")).toBe(false);
    expect(hasChinese("")).toBe(false);
  });

  it("looks up Chinese mod descriptions by slug", () => {
    expect(zhDescription("sodium")).toBeTypeOf("string");
    expect(zhDescription("ae2")).toBeTypeOf("string");
    expect(zhDescription(null)).toBeUndefined();
    expect(zhDescription(undefined)).toBeUndefined();
    expect(zhDescription("")).toBeUndefined();
    expect(zhDescription("nonexistent-mod-slug-xyz")).toBeUndefined();
  });

  it("searches Chinese mod catalog with exact-before-containment ranking", () => {
    expect(findChineseMods("")).toEqual([]);
    expect(findChineseMods("sodium")).toEqual([]);
    expect(findChineseMods("   ")).toEqual([]);

    const jeiHits = findChineseMods("jei物品管理器");
    expect(jeiHits[0]?.slug).toBe("jei");

    const sodiumHits = findChineseMods("钠");
    const sodiumIdx = sodiumHits.findIndex((m) => m.slug === "sodium");
    const extraIdx = sodiumHits.findIndex((m) => m.slug === "sodium-extra");
    expect(sodiumIdx).toBe(0);
    expect(extraIdx).toBeGreaterThan(sodiumIdx);

    const mapHits = findChineseMods("小地图");
    const xaeroIdx = mapHits.findIndex((m) => m.slug === "xaeros-minimap");
    const journeyIdx = mapHits.findIndex((m) => m.slug === "journeymap");
    expect(xaeroIdx).toBe(0);
    expect(journeyIdx).toBeGreaterThan(xaeroIdx);
  });

  it("resolves mod entries by slug first, then title, case- and space-insensitively", () => {
    expect(findModName("SODIUM")?.slug).toBe("sodium");
    expect(findModName("unknown-slug", "Applied Energistics 2")?.slug).toBe("ae2");
    expect(findModName(null, "appliedenergistics2")?.slug).toBe("ae2");
    expect(findModName(undefined, "应用能源 2")?.slug).toBe("ae2");
    expect(findModName("sodium", "Lithium")?.slug).toBe("sodium");
    expect(findModName("", "")).toBeUndefined();
    expect(findModName(null, undefined)).toBeUndefined();
    expect(findModName("definitely-unknown", "Also Unknown")).toBeUndefined();
  });

  it("extracts project slugs from mod jar filenames", () => {
    expect(slugOfFile("sodium-fabric-0.6.5+mc1.21.4.jar.disabled")).toBe("sodium");
    expect(slugOfFile("SODIUM-FABRIC-0.6.5.JAR.DISABLED")).toBe("sodium");
    expect(slugOfFile("lithium_neoforge_mc1.21.4-0.14.3.jar")).toBe("lithium");
    expect(slugOfFile("create v1.2.3.jar")).toBe("create");
    expect(slugOfFile("fabric-api-0.100.0+1.21.jar")).toBe("fabric-api");
    expect(slugOfFile("forge-config-api-port-v1.0.jar")).toBe("forge-config-api-port");
    expect(slugOfFile("1.21-mod.jar")).toBe("1.21-mod");
  });

  it("merges MOD_NAMES without duplicate slugs", () => {
    const slugs = MOD_NAMES.map((m) => m.slug);
    expect(new Set(slugs).size).toBe(slugs.length);
    // Curated entry takes precedence over shipped list.
    expect(MOD_NAMES.find((m) => m.slug === "sodium")?.zh).toBe("钠");
  });
});
