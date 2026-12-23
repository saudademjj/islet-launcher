import TinyPinyin from "tiny-pinyin";

import { chineseNames, MOD_NAMES } from "./modNames";

// Search that works the way Chinese players type: the characters themselves,
// full pinyin ("jixie"), initials ("jxdl") or a mix ("jixiedl"), English
// names of mods ("create" finds 机械动力), and loose subsequences for Latin
// text ("sdm" finds "sodium"). Every match reports which characters of the
// text it used, so the palette can highlight them.

const pinyinReady = (() => {
  try {
    return TinyPinyin.isSupported();
  } catch {
    return false;
  }
})();

const HAN = /[㐀-鿿]/;

interface Unit {
  /** The original code point, lower-cased (1-to-1 with `[...text]` indices). */
  ch: string;
  /** Its pinyin without tones, for Han characters. */
  py: string | null;
}

interface CachedText {
  list: Unit[];
  /** Per-code-point lower-cased characters, aligned with `[...text]`. */
  chars: string[];
  /** Concatenation of `chars` + parallel map from UTF-16 offset to code-point index. */
  lower: string;
  cpAtUtf16: Int32Array;
  hasPinyin: boolean;
}

const hanPinyinCache = new Map<string, string | null>();
const unitCache = new Map<string, CachedText>();

function hanPinyin(ch: string): string | null {
  if (!pinyinReady || !HAN.test(ch)) return null;
  let py = hanPinyinCache.get(ch);
  if (py === undefined) {
    py = TinyPinyin.convertToPinyin(ch, "", true) || null;
    hanPinyinCache.set(ch, py);
  }
  return py;
}

function analyze(text: string): CachedText {
  let cached = unitCache.get(text);
  if (cached) return cached;
  const orig = [...text];
  const chars: string[] = new Array(orig.length);
  const list: Unit[] = new Array(orig.length);
  let hasPinyin = false;
  let lower = "";
  for (let i = 0; i < orig.length; i++) {
    const lc = orig[i].toLowerCase();
    chars[i] = lc;
    const py = hanPinyin(orig[i]);
    if (py) hasPinyin = true;
    list[i] = { ch: lc, py };
    lower += lc;
  }
  // Map every UTF-16 code-unit offset in `lower` back to its original `[...text]` index,
  // guaranteeing marks stay strictly within `[0, orig.length)` even for lone surrogates
  // or case-expanding characters like Turkish `\u0130` (`"i\u0307"`).
  const cpAtUtf16 = new Int32Array(lower.length + 1);
  let off = 0;
  for (let i = 0; i < chars.length; i++) {
    const end = off + chars[i].length;
    for (let u = off; u < end; u++) cpAtUtf16[u] = i;
    off = end;
  }
  cpAtUtf16[lower.length] = orig.length;

  cached = { list, chars, lower, cpAtUtf16, hasPinyin };
  if (unitCache.size >= 8000) {
    // Evict oldest 1,000 entries (FIFO) instead of wiping the whole cache.
    let drop = 1000;
    for (const k of unitCache.keys()) {
      unitCache.delete(k);
      if (--drop === 0) break;
    }
  }
  unitCache.set(text, cached);
  return cached;
}

export interface Match {
  /** Higher is better. */
  score: number;
  /** Indices (by code point) of the characters the match used. */
  marks: number[];
}

/** Pinyin and literal characters, consecutive from `start`: each unit takes
    its full pinyin, a prefix of it (only as the last unit), its initial, or
    the character itself. Memoized on `(i, q)` so worst-case complexity is
    strictly `O(L * Q)` instead of exponential `O(2^L)`. */
function pinyinRun(list: Unit[], start: number, query: string): number {
  const qLen = query.length;
  const rows = list.length - start + 1;
  const cols = qLen + 1;
  // Flat failed-state table avoids exponential backtracking on repeated syllables.
  const failed = new Uint8Array(rows * cols);
  const step = (i: number, q: number): number => {
    if (q === qLen) return i - start;
    if (i >= list.length) return 0;
    const cell = (i - start) * cols + q;
    if (failed[cell]) return 0;
    const unit = list[i];
    if (unit.py) {
      if (query.startsWith(unit.py, q)) {
        const done = step(i + 1, q + unit.py.length);
        if (done) return done;
      }
      // The last thing typed may be the start of this syllable ("jixied").
      if (unit.py.startsWith(query.slice(q))) return i + 1 - start;
      if (unit.py.length > 1 && unit.py[0] === query[q]) {
        const done = step(i + 1, q + 1);
        if (done) return done;
      }
    }
    if (unit.ch === query[q]) {
      const done = step(i + 1, q + 1);
      if (done) return done;
    }
    failed[cell] = 1;
    return 0;
  };
  return step(start, 0);
}

/** Match one query word against a text. Null when it does not match.
    `loose` allows the subsequence match; only labels use it, since across a
    long keyword list almost any two letters appear in order. */
export function matchWord(text: string, rawWord: string, loose = true): Match | null {
  if (!rawWord) return { score: 0, marks: [] };
  const word = rawWord.toLowerCase();
  const { list, chars, lower, cpAtUtf16, hasPinyin } = analyze(text);

  // 1. The characters themselves.
  const at = lower.indexOf(word);
  if (at >= 0) {
    const startCp = cpAtUtf16[at];
    const endCp = Math.min(chars.length, Math.max(startCp + 1, cpAtUtf16[Math.min(lower.length, at + word.length - 1)] + 1));
    const boundary = startCp === 0 || /[\s·「（(\-_.:/]/.test(chars[startCp - 1]);
    return {
      score: 100 + (startCp === 0 ? 40 : boundary ? 20 : 0) - Math.min(startCp, 20),
      marks: range(startCp, endCp - startCp),
    };
  }

  // 2. Pinyin, full or initials, starting at any character.
  if (hasPinyin && /^[a-z]+$/.test(word)) {
    for (let i = 0; i < list.length; i++) {
      if (!list[i].py && list[i].ch !== word[0]) continue;
      const used = pinyinRun(list, i, word);
      if (used) return { score: 80 + (i === 0 ? 30 : 0) - Math.min(i, 20), marks: range(i, used) };
    }
  }

  // 3. A loose subsequence of Latin text ("sdm" in "sodium").
  if (loose && word.length >= 2 && /^[a-z0-9.]+$/.test(word)) {
    const marks: number[] = [];
    let from = 0;
    for (const ch of word) {
      const found = chars.indexOf(ch, from);
      if (found < 0) return null;
      marks.push(found);
      from = found + 1;
    }
    const spread = marks[marks.length - 1] - marks[0] + 1 - marks.length;
    if (spread > 8) return null;
    return { score: 40 - Math.min(spread, 30) - Math.min(marks[0], 10), marks };
  }
  return null;
}

function range(start: number, length: number): number[] {
  return Array.from({ length }, (_, i) => start + i);
}

/** The words of a query: lower-cased, split on spaces. */
export function queryWords(query: string): string[] {
  return query.trim().toLowerCase().split(/\s+/).filter(Boolean);
}

/** Every word must match the label or one of the other fields. The label's
    matches count fully and are highlighted; other fields count for less. */
export function matchItem(label: string, others: string[], words: string[]): Match | null {
  if (words.length === 0) return { score: 0, marks: [] };
  let score = 0;
  const marks = new Set<number>();
  for (const word of words) {
    const inLabel = matchWord(label, word);
    let best = inLabel ? inLabel.score : -1;
    if (inLabel) inLabel.marks.forEach((m) => marks.add(m));
    // Other fields count by kind of match only: where in a keyword list a
    // word happens to sit says nothing about relevance.
    for (const other of others) {
      if (!other) continue;
      const hit = matchWord(other, word, false);
      if (!hit) continue;
      const flat = hit.score >= 100 ? 60 : 48;
      if (flat > best) best = flat;
    }
    if (best < 0) return null;
    score += best;
  }
  return { score: score / words.length, marks: [...marks].sort((a, b) => a - b) };
}

let indexedMods: { zhLower: string[]; enLower: string; slug: string; tokens: string[] }[] | null = null;
const aliasCache = new Map<string, string>();

/** Names a text is also known by: for 机械动力 that is Create and create. A
    world or file named after a mod can then be found by the mod's English
    name, and the other way round. */
export function aliasesOf(text: string): string {
  const cached = aliasCache.get(text);
  if (cached !== undefined) return cached;
  indexedMods ??= MOD_NAMES.map((mod) => ({
    zhLower: [mod.zh, mod.zhHans ?? mod.zh].map((name) => name.toLowerCase()),
    enLower: mod.en.toLowerCase(),
    slug: mod.slug,
    tokens: [mod.slug, mod.en, ...chineseNames(mod)],
  }));
  const lower = text.toLowerCase();
  const found: string[] = [];
  for (const mod of indexedMods) {
    if (mod.zhLower.some((name) => lower.includes(name)) || (mod.slug.length > 3 && lower.includes(mod.slug)) || (mod.enLower.length > 3 && lower.includes(mod.enLower))) {
      found.push(...mod.tokens);
    }
    if (found.length > 24) break;
  }
  const result = found.join(" ");
  if (aliasCache.size > 1000) aliasCache.clear();
  aliasCache.set(text, result);
  return result;
}
