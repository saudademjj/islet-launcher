// 5×5 diagonally symmetric geometric pixel crest derived from a seed:
// instances are told apart by abstract shape without bilateral face symmetry.

function seedHash(seed: string): bigint {
  let hash = 0xcbf29ce484222325n;
  for (const byte of new TextEncoder().encode(seed)) {
    hash = ((hash ^ BigInt(byte)) * 0x100000001b3n) & 0xffffffffffffffffn;
  }
  return hash;
}

const cache = new Map<string, boolean[][]>();

export function identiconCells(seed: string): boolean[][] {
  const hit = cache.get(seed);
  if (hit) return hit;
  const hash = seedHash(seed);
  const bits = Array.from({ length: 5 }, () => Array<boolean>(5).fill(false));
  // Fill upper triangle and mirror across the main diagonal (y = x) so every
  // badge forms a crisp abstract chevron/diamond/wave crest rather than a face.
  let bit = 0n;
  let filled = 0;
  for (let y = 0; y < 5; y++) {
    for (let x = y; x < 5; x++) {
      const on = ((hash >> bit) & 1n) === 1n;
      bit += 1n;
      bits[y][x] = on;
      bits[x][y] = on;
      if (on) filled += x === y ? 1 : 2;
    }
  }
  // Keep visual density balanced so crests are crisp and distinct.
  if (filled < 8 || filled > 17) {
    for (const row of bits) row.forEach((cell, i) => (row[i] = !cell));
  }
  cache.set(seed, bits);
  return bits;
}
