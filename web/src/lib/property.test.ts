import { describe, expect, it } from "vitest";

import { EMBLEMS, identiconEmblem } from "./identicon";
import { findChineseMods, findModName, MOD_NAMES } from "./modNames";
import { cssBackgroundUrl, safeHttpsUrl, sanitizeElementAttributes, type SanitizedNode } from "./sanitize";
import { matchItem, matchWord } from "./search";
import { indexAtOffset, rowOffset, totalHeight, visibleRange } from "./virtual";

/** Deterministic PRNG (Mulberry32) so property tests are 100% reproducible. */
function makeRng(seed: number) {
  let state = seed >>> 0;
  return {
    u32(): number {
      state = (state + 0x6d2b79f5) | 0;
      let t = Math.imul(state ^ (state >>> 15), 1 | state);
      t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
      return (t ^ (t >>> 14)) >>> 0;
    },
    int(max: number): number {
      return max <= 0 ? 0 : this.u32() % max;
    },
    bool(): boolean {
      return (this.u32() & 1) === 1;
    },
    pick<T>(items: readonly T[]): T {
      return items[this.int(items.length)];
    },
  };
}

describe("property: search.ts invariants & non-exponential pinyin", () => {
  const CHAR_POOL = [
    "a", "b", "c", "I", "Z", "0", " ", "-", "_",
    "\u0130", // Turkish dotted I -> lowercases to 2 UTF-16 code units ("i\u0307")
    "\uD83D\uDE00", // Surrogate pair (emoji)
    "\uD800", // Lone high surrogate
    "\uDC00", // Lone low surrogate
    "\u673a", "\u68b0", "\u52a8", "\u529b", // Create (zh)
    "\u554a", "\u8349", "\u5c9b", // a, cao, dao
  ];

  it("always returns strictly valid, sorted, unique code-point marks across 400 random Unicode inputs", () => {
    const rng = makeRng(0x12345678);
    for (let t = 0; t < 400; t++) {
      const len = 1 + rng.int(24);
      let text = "";
      for (let i = 0; i < len; i++) text += rng.pick(CHAR_POOL);
      const cpLen = [...text].length;

      const qLen = 1 + rng.int(6);
      const query = rng.bool()
        ? Array.from({ length: qLen }, () => rng.pick(["a", "j", "x", "d", "l", "i", "I", "c", "0"])).join("")
        : [...text].slice(0, Math.min(cpLen, qLen)).join("");

      const hit = matchWord(text, query);
      if (hit) {
        for (let i = 0; i < hit.marks.length; i++) {
          expect(hit.marks[i]).toBeGreaterThanOrEqual(0);
          expect(hit.marks[i]).toBeLessThan(cpLen);
          if (i > 0) expect(hit.marks[i]).toBeGreaterThan(hit.marks[i - 1]);
        }
      }

      // Direct case-insensitivity invariant on matchWord.
      if (/^[a-z]+$/i.test(query)) {
        const lowerHit = matchWord(text, query.toLowerCase());
        const upperHit = matchWord(text, query.toUpperCase());
        expect(upperHit).toEqual(lowerHit);
      }

      const itemHit = matchItem(text, ["secondary", "create"], [query]);
      if (itemHit) {
        for (let i = 0; i < itemHit.marks.length; i++) {
          expect(itemHit.marks[i]).toBeGreaterThanOrEqual(0);
          expect(itemHit.marks[i]).toBeLessThan(cpLen);
          if (i > 0) expect(itemHit.marks[i]).toBeGreaterThan(itemHit.marks[i - 1]);
        }
      }
    }
  });

  it("handles adversarial repeated-syllable pinyin in polynomial time (< 50ms)", () => {
    const repeatedHan = "\u554a".repeat(40);
    const adversarialQuery = "a".repeat(40) + "z";
    const t0 = performance.now();
    const res = matchWord(repeatedHan, adversarialQuery);
    const elapsedMs = performance.now() - t0;
    expect(res).toBeNull();
    expect(elapsedMs).toBeLessThan(50);
  });
});

describe("property: modNames.ts O(1) index matches linear scan", () => {
  function naiveFindModName(name?: string | null) {
    if (!name) return undefined;
    const target = name.toLowerCase().replace(/\s+/g, "");
    if (!target) return undefined;
    return MOD_NAMES.find((mod) =>
      [mod.slug, mod.en, mod.zh, ...(mod.aliases ?? [])].some((v) => v.toLowerCase().replace(/\s+/g, "") === target),
    );
  }

  it("agrees identically with linear MOD_NAMES.find across every entry, alias, case/space variant, and random misses", () => {
    const rng = makeRng(0x23456789);
    for (const mod of MOD_NAMES) {
      for (const raw of [mod.slug, mod.en, mod.zh, ...(mod.aliases ?? [])]) {
        expect(findModName(raw)).toBe(naiveFindModName(raw));
        const variant = `  ${raw.toUpperCase()}  `;
        expect(findModName(variant)).toBe(naiveFindModName(variant));
      }
    }
    const alpha = "abcdefghijklmnopqrstuvwxyz0123456789-_ ";
    for (let i = 0; i < 300; i++) {
      let miss = "zzz";
      for (let j = 0; j < 10; j++) miss += alpha[rng.int(alpha.length)];
      expect(findModName(miss)).toBe(naiveFindModName(miss));
    }
    // Non-Chinese queries always return empty for findChineseMods.
    expect(findChineseMods("sodium")).toEqual([]);
    expect(findChineseMods("   ")).toEqual([]);
  });
});

describe("property: sanitize.ts URL & attribute safety invariants", () => {
  function mockNode(tagName: string, attrs: Record<string, string>): SanitizedNode & { attrs: Record<string, string> } {
    const map = { ...attrs };
    return {
      tagName,
      attrs: map,
      getAttribute: (k) => (k in map ? map[k] : null),
      setAttribute: (k, v) => {
        map[k] = v;
      },
      removeAttribute: (k) => {
        delete map[k];
      },
    };
  }

  it("blocks non-https schemes and CSS breakout characters across 300 randomized payloads", () => {
    const rng = makeRng(0x3456789a);
    const badSchemes = ["javascript:", "data:text/html,", "file:///", "vbscript:", "mcshot://", "blob:", "http://"];
    const breakoutChars = ['"', "'", "(", ")", "\\", " ", "\n", "\t"];

    for (let i = 0; i < 300; i++) {
      const scheme = rng.pick(badSchemes);
      const payload = `${scheme}evil${i}.example.com/a`;
      expect(safeHttpsUrl(payload, false)).toBeNull();
      expect(cssBackgroundUrl(payload, false)).toBeUndefined();

      const img = mockNode("IMG", { src: payload });
      sanitizeElementAttributes(img);
      expect(img.attrs.src).toBeUndefined();

      const anchor = mockNode("A", { href: payload });
      sanitizeElementAttributes(anchor);
      expect(anchor.attrs.href).toBeUndefined();

      // Valid https URL with CSS breakout character is rejected by cssBackgroundUrl.
      const brk = rng.pick(breakoutChars);
      const tricky = `https://cdn.example.com/img${brk}x.png`;
      expect(cssBackgroundUrl(tricky)).toBeUndefined();

      // Clean https URL passes and gets strict security attributes.
      const clean = `https://cdn.example.com/p/${i}/icon.png`;
      expect(safeHttpsUrl(clean)).toBe(clean);
      expect(cssBackgroundUrl(clean)).toBe(`url("${clean}")`);

      const goodImg = mockNode("IMG", { src: clean });
      sanitizeElementAttributes(goodImg);
      expect(goodImg.attrs.src).toBe(clean);
      expect(goodImg.attrs.referrerpolicy).toBe("no-referrer");

      const goodLink = mockNode("A", { href: clean });
      sanitizeElementAttributes(goodLink);
      expect(goodLink.attrs.href).toBe(clean);
      expect(goodLink.attrs.rel).toBe("noopener noreferrer");
    }
  });
});

describe("property: virtual.ts offset/index/range monotonicity & inverse", () => {
  it("preserves exact offset-to-index inverse and valid ranges across 300 random geometries", () => {
    const rng = makeRng(0x456789ab);
    for (let t = 0; t < 300; t++) {
      const count = 1 + rng.int(200);
      const rowHeight = 16 + rng.int(80);
      const expanded = rng.bool() ? rng.int(count) : null;
      const extra = expanded !== null ? 1 + rng.int(300) : 0;
      const total = totalHeight(count, rowHeight, expanded, extra);
      expect(total).toBe(count * rowHeight + (expanded !== null ? extra : 0));

      // Strict monotonicity of rowOffset + exact inverse via indexAtOffset.
      let prev = -1;
      for (let i = 0; i < count; i++) {
        const top = rowOffset(i, rowHeight, expanded, extra);
        expect(top).toBeGreaterThan(prev);
        expect(indexAtOffset(top, count, rowHeight, expanded, extra)).toBe(i);
        const h = rowHeight + (i === expanded ? extra : 0);
        expect(indexAtOffset(top + h - 1, count, rowHeight, expanded, extra)).toBe(i);
        prev = top;
      }

      // visibleRange always bounded within [0, count] with start <= end.
      const scrollTop = rng.int(total + 500) - 100;
      const viewport = rng.int(1200);
      const overscan = rng.int(12);
      const range = visibleRange(scrollTop, viewport, count, rowHeight, overscan, expanded, extra);
      expect(range.start).toBeGreaterThanOrEqual(0);
      expect(range.end).toBeLessThanOrEqual(count);
      expect(range.start).toBeLessThanOrEqual(range.end);
    }
  });
});

describe("property: identicon.ts precompiled emblems & determinism", () => {
  it("maps 500 random seeds deterministically onto the 16 unique valid emblems", () => {
    expect(EMBLEMS).toHaveLength(16);
    expect(new Set(EMBLEMS.map((e) => e.id)).size).toBe(16);
    for (const emblem of EMBLEMS) {
      expect(emblem.paths.length).toBeGreaterThanOrEqual(3);
      for (const layer of emblem.paths) {
        expect(layer.fill).toMatch(/^#[0-9a-f]{6}$/i);
        expect(layer.d.length).toBeGreaterThan(0);
      }
    }
    const rng = makeRng(0x56789abc);
    const seen = new Set<string>();
    for (let i = 0; i < 500; i++) {
      const seed = `world-${rng.u32().toString(36)}-${i}`;
      const a = identiconEmblem(seed);
      const b = identiconEmblem(seed);
      expect(a).toBe(b);
      seen.add(a.id);
    }
    expect(seen.size).toBe(16);
  });
});
