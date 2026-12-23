/* A small voxel engine for the hero island.
   Adapted from Islet's island.js. Water mist and beacon are drawn in model coordinates. */
const Island = (() => {
  const N = 84, ZN = 92, G = 40, C = N >> 1; // grid size, layers, ground layer, centre
  const W = 192, H = 176, OX = W / 2 - 2, OY = 84;
  const R2 = Math.SQRT2;

  const hash = (x, y, z) => {
    let h = Math.imul(x, 374761393) ^ Math.imul(y, 668265263) ^ Math.imul(z, 2147483647) ^ 0x5bf03635;
    h = Math.imul(h ^ (h >>> 13), 1274126177);
    return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
  };
  const smooth = (t) => t * t * (3 - 2 * t);
  const noise = (x, y, s) => {
    const xi = Math.floor(x), yi = Math.floor(y), a = smooth(x - xi), b = smooth(y - yi);
    const p = (i, j) => hash(xi + i, yi + j, s);
    return (p(0, 0) * (1 - a) + p(1, 0) * a) * (1 - b) + (p(0, 1) * (1 - a) + p(1, 1) * a) * b;
  };
  const rgb = (hex) => [parseInt(hex.slice(1, 3), 16), parseInt(hex.slice(3, 5), 16), parseInt(hex.slice(5, 7), 16)];
  const pack = (c, k) => {
    const f = (v) => Math.max(0, Math.min(255, v * k)) | 0;
    return (255 << 24) | (f(c[2]) << 16) | (f(c[1]) << 8) | f(c[0]);
  };

  /* Block materials: up to three tones, picked per block. */
  const SHARED = {
    stone: ["#6a6f66", "#5a5f57", "#767b70"], deep: ["#4d5350", "#424846", "#575d58"],
    coal: ["#2f302d"], iron: ["#d6ad8d"], gem: ["#62d8d0", "#8ff0e6"],
    sand: ["#e2c47d", "#d3b36b", "#edd294"], water: ["#276b7e", "#2f7a8e", "#59adc0"], foam: ["#a5dbe3", "#d8f1f1"],
    white: ["#eef2e6", "#e2e8d8"], red: ["#c9583c", "#b84c33"], dark: ["#33402f"], glow: ["#f7dc6a", "#fbeaa0"],
    plank: ["#a87a48", "#986c3e", "#b5874f"], roof: ["#7a4a33", "#6b3f2b"], path: ["#c2a26a", "#b39259"],
    wheat: ["#e0b94a", "#cfa63a", "#edcb63"], snow: ["#eef4f4", "#dde8ea", "#ffffff"], smoke: ["#aeb9b2"],
    fern: ["#4f8a44", "#437a3a"], pale: ["#f3ead8", "#e4d9c4"], tan: ["#b98a5a", "#a67a4c", "#c89a69"], spore: ["#b9a2e8", "#d6c6f7"],
  };
  const MATS = ["", "grass", "dirt", "wood", "leaf", "flower", "leaf2", ...Object.keys(SHARED)];
  const M = Object.fromEntries(MATS.map((n, i) => [n, i]));

  /* White spots on a cap: bearing, height on the dome, size. */
  const DOTS = [[0.75, 0.42, 0.2], [1.7, 0.75, 0.17], [-0.1, 0.8, 0.16], [2.3, 0.3, 0.17], [-0.65, 0.36, 0.17], [0.8, 1.15, 0.15], [1.35, 0.12, 0.12], [0.15, 0.2, 0.12], [3.1, 0.7, 0.14], [-1.6, 0.8, 0.15]];

  const BIOMES = {
    plains: { grass: ["#7fb238", "#74a632", "#8fc147"], dirt: ["#8b5a33", "#74482a", "#a06b40"], wood: ["#6b4423", "#5d3a1d"], leaf: ["#4b8f39", "#3f7d31", "#5ba044"], flower: ["#f2cf4a", "#f7e08a"] },
    cherry: { grass: ["#86b84c", "#7aab43", "#96c65b"], dirt: ["#8b5a33", "#74482a", "#a06b40"], wood: ["#5b3a2f", "#4d3027"], leaf: ["#eba4c3", "#e192b6", "#f6c0d6"], flower: ["#f6c9dc", "#eba4c3"] },
    taiga: { grass: ["#6c9a4a", "#608c41", "#7aa856"], dirt: ["#7a5232", "#634127", "#8f6440"], wood: ["#4e3423", "#432c1d"], leaf: ["#39704c", "#2e5a3e", "#458058"], flower: ["#c0473a", "#d8624f"] },
    mushroom: { grass: ["#9a86a6", "#8f7c99", "#ab97b6"], dirt: ["#7c5a3e", "#664830", "#8f6a4a"], wood: ["#e6dccb", "#d8ccb7"], leaf: ["#c4433a", "#b93c35", "#d2554a"], flower: ["#b93c35", "#f1e7d6"] },
  };

  function sculpt(id) {
    const grid = new Uint8Array(N * N * ZN), top = new Int16Array(N * N).fill(-1);
    const at = (x, y, z) => (x < 0 || y < 0 || z < 0 || x >= N || y >= N || z >= ZN ? 0 : grid[(z * N + y) * N + x]);
    const put = (x, y, z, m) => { x = Math.round(x); y = Math.round(y); z = Math.round(z); if (x >= 0 && y >= 0 && z >= 0 && x < N && y < N && z < ZN) grid[(z * N + y) * N + x] = M[m]; };
    /* Placement in screen terms: u runs left to right, v runs back to front. */
    const X = (u, v) => Math.round(C + (u + v) / R2), Y = (u, v) => Math.round(C + (v - u) / R2);
    const ground = (x, y) => top[y * N + x];
    const spot = (u, v) => { const x = X(u, v), y = Y(u, v); return [x, y, ground(x, y) + 1]; };

    /* A floating body of land. height(u, v, r) raises the surface, water(u, v) floods it. */
    function land({ u0 = 0, v0 = 0, a, b, depth, seed, height = () => 0, water = () => false, surface }) {
      for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) {
        const u = (x - C - (y - C)) / R2 - u0, v = (x - C + (y - C)) / R2 - v0;
        const r = Math.hypot(u / a, v / b) + (noise(x / 5, y / 5, seed) - 0.5) * 0.24;
        if (r >= 1) continue;
        const h = G + Math.round(height(u, v, r)), wet = water(u, v);
        const under = Math.pow(1 - r, 0.86) * depth * 1.3 + Math.pow(noise(x / 3.2, y / 3.2, seed + 7), 2) * 15 * (1.05 - r) + noise(x, y, seed + 9) * 2;
        const low = Math.round(G - 2 - under), soil = 3 + Math.round(noise(x / 4, y / 4, seed + 3) * 2);
        for (let z = low; z <= h; z++) {
          const d = h - z;
          let m = d === 0 ? "grass" : d < soil ? "dirt" : z < G - 13 ? "deep" : "stone";
          if (d >= soil) { const o = hash(x >> 1, y >> 1, (z >> 1) + seed); if (o < 0.035) m = "coal"; else if (o < 0.055) m = "iron"; else if (o < 0.07 && z < G - 10) m = "gem"; }
          if (surface) m = surface(m, d, u, v, z, r) || m;
          put(x, y, z, m);
        }
        if (wet) { put(x, y, h, "water"); put(x, y, h - 1, "sand"); }
        top[y * N + x] = h;
      }
    }
    const blob = (x, y, z, rx, rz, m, rough = 0.28) => {
      for (let k = -Math.ceil(rz); k <= rz; k++) for (let j = -Math.ceil(rx); j <= rx; j++) for (let i = -Math.ceil(rx); i <= rx; i++) {
        const d = (i * i + j * j) / (rx * rx) + (k * k) / (rz * rz);
        if (d < 1 - rough * hash(x + i, y + j, z + k)) put(x + i, y + j, z + k, m);
      }
    };
    const post = (x, y, z, h, m, w = 2) => { for (let k = 0; k < h; k++) for (let i = 0; i < w; i++) for (let j = 0; j < w; j++) put(x + i, y + j, z + k, m); };
    const oak = (u, v, s = 1) => { const [x, y, z] = spot(u, v), h = Math.round(6 * s); post(x, y, z, h + 2, "wood"); blob(x + 0.5, y + 0.5, z + h + 3 * s, 5.4 * s, 4.4 * s, "leaf"); };
    const spruce = (u, v, s = 1) => {
      const [x, y, z] = spot(u, v), h = Math.round(19 * s); post(x, y, z, h - 4, "wood");
      for (let k = 0; k < h - 3; k++) {
        const t = k / (h - 3), r = (1 - t) * 5.6 * s * (0.66 + 0.34 * (1 - (k % 4) / 3)) + 0.7;
        for (let i = -7; i <= 8; i++) for (let j = -7; j <= 8; j++) if (Math.hypot(i - 0.5, j - 0.5) < r) put(x + i, y + j, z + 3 + k, k % 4 === 0 && r > 2 && hash(x + i, y + j, k) < 0.4 && s > 0.8 ? "snow" : "leaf");
      }
    };
    const cap = (u, v, h, r, m, dots) => {
      const [x, y, z] = spot(u, v), w = r > 7 ? 4 : r > 4 ? 3 : 2;
      post(x - (w >> 1), y - (w >> 1), z, h, "pale", w);
      const rz = Math.max(3, r * 0.62);
      for (let k = -1; k <= rz; k++) for (let i = -r - 1; i <= r + 1; i++) for (let j = -r - 1; j <= r + 1; j++) {
        const rr = r * Math.sqrt(Math.max(0, 1 - Math.pow(Math.max(0, k) / rz, 2))), d = Math.hypot(i, j);
        if (d > rr + 0.2) continue;
        const spots = dots && k >= 0 && DOTS.some(([a, e, q]) => Math.hypot(i - Math.cos(a) * Math.cos(e) * r, j - Math.sin(a) * Math.cos(e) * r, (k - Math.sin(e) * rz) * 1.25) < q * r);
        put(x + i, y + j, z + h + k, k === -1 && d < r - 1 ? "pale" : spots ? "white" : m);
      }
    };
    const lighthouse = (u, v, h = 19) => {
      const [x, y, z] = spot(u, v);
      for (let k = -2; k < h; k++) {
        const r = k < 1 ? 3.9 : 3.3 - (k / h) * 0.8;
        for (let i = -4; i <= 4; i++) for (let j = -4; j <= 4; j++) if (Math.hypot(i, j) <= r) put(x + i, y + j, z + k, k < 1 ? "stone" : Math.floor((k + 2) / 5) % 2 ? "red" : "white");
      }
      for (let i = -3; i <= 3; i++) for (let j = -3; j <= 3; j++) if (Math.hypot(i, j) < 3.6) put(x + i, y + j, z + h, "dark");
      for (let k = 1; k <= 4; k++) for (let i = -2; i <= 2; i++) for (let j = -2; j <= 2; j++) if (Math.hypot(i, j) < 2.5) put(x + i, y + j, z + h + k, "glow");
      for (let k = 5; k <= 8; k++) for (let i = -3; i <= 3; i++) for (let j = -3; j <= 3; j++) if (Math.hypot(i, j) < 8.2 - k) put(x + i, y + j, z + h + k, "red");
      return [x, y, z + h + 3];
    };
    const hut = (u, v, w, d, roof = "roof") => {
      const [x, y] = spot(u, v), z = ground(x, y) + 1, h = 6;
      for (let i = 0; i < w; i++) for (let j = 0; j < d; j++) for (let k = -3; k < h; k++) {
        const edge = (i === 0 || i === w - 1) && (j === 0 || j === d - 1);
        put(x + i, y + j, z + k, k < 1 ? "stone" : edge ? "wood" : "plank");
      }
      for (const j of [2, 3, d - 4, d - 3]) for (const k of [3, 4]) put(x + w - 1, y + j, z + k, "glow");
      const mid = Math.floor(w / 2);
      for (const i of [mid - 1, mid]) for (let k = 1; k < 5; k++) put(x + i, y + d - 1, z + k, "wood");
      for (let k = 0; k <= w / 2 + 1; k++) for (let j = -1; j <= d; j++) for (let i = -1 + k; i <= w - k; i++) {
        const shell = i === -1 + k || i === w - k || k >= w / 2;
        if (shell || (j > 0 && j < d - 1) || j === 0 || j === d - 1) put(x + i, y + j, z + h + k, shell ? roof : "plank");
      }
      for (let k = 0; k < 5; k++) for (const i of [2, 3]) for (const j of [1, 2]) put(x + i, y + j, z + h + 2 + k, "stone");
      return [x + 2, y + 1, z + h + 8];
    };
    /* Sheets of water poured off the rim: from the last flooded block down. */
    const fall = (u, width, drop) => {
      for (let i = -width; i <= width; i++) {
        let v = 40, x, y;
        do { v -= 0.5; x = X(u + i * 0.7, v); y = Y(u + i * 0.7, v); } while (v > 0 && ground(x, y) < 0);
        const z = ground(x, y), len = drop - Math.round(hash(i, 5, 5) * 7);
        for (let k = 0; k < len; k++) { put(x + 1, y + 1, z - k, "foam"); if (k < len - 4) put(x + 1, y, z - k, "water"); }
      }
    };
    const scatter = (count, seed, fn, ok = () => true) => {
      for (let i = 0; i < count; i++) {
        const u = (hash(i, 1, seed) * 2 - 1) * 27, v = (hash(i, 2, seed) * 2 - 1) * 18, x = X(u, v), y = Y(u, v), z = ground(x, y);
        if (z > 0 && at(x, y, z) === M.grass && !at(x, y, z + 1) && ok(u, v)) fn(x, y, z + 1, hash(i, 3, seed));
      }
    };
    const tuft = (x, y, z, r) => { put(x, y, z, "leaf2"); if (r > 0.55) put(x, y, z + 1, r > 0.75 ? "flower" : "leaf2"); };

    const out = { lamp: null, smoke: null };
    if (id === "plains") {
      const river = (u, v) => Math.hypot((u + 8) / 6.5, (v - 2) / 4.2) < 1 || (v > 2 && Math.abs(u + 9 - Math.sin(v / 4) * 1.6) < 2.4);
      land({ a: 28, b: 20, depth: 17, seed: 11, water: river, height: (u, v, r) => (v < -7 && !river(u, v) ? 1 + (v < -11 ? 1 : 0) : 0) });
      fall(-9.6, 2, 24);
      oak(-17, -8, 1.15); oak(-22, 1, 0.82); oak(3, -14, 0.95);
      out.lamp = lighthouse(18, -6);
      out.smoke = hut(2, -5, 10, 9);
      for (let u = 7; u < 20; u++) for (let v = 5; v < 13; v++) { const [x, y, z] = spot(u, v); if (z > 0 && at(x, y, z - 1) === M.grass) { put(x, y, z - 1, "dirt"); if (Math.round(v) % 3) { put(x, y, z, "wheat"); put(x, y, z + 1, "wheat"); } } }
      scatter(70, 3, tuft);
    } else if (id === "cherry") {
      const pond = (u, v) => Math.hypot((u - 4) / 7, (v - 7) / 3.6) < 1 || (v > 7 && Math.abs(u - 3) < 2);
      land({ u0: -8, a: 20.5, b: 18, depth: 18, seed: 23, water: pond, height: (u, v, r) => { const d = Math.hypot(u + 9, (v + 7) * 1.25) + noise(u / 3 + 40, v / 3 + 40, 6) * 3; return r > 0.94 ? 0 : d < 11 ? 6 : d < 17 ? 3 : 0; } });
      land({ u0: 25.5, v0: 5, a: 6.6, b: 6.5, depth: 11, seed: 41, height: () => 2 });
      fall(-5, 2, 20);
      const [x, y, z] = spot(-17, -4);
      for (let k = 0; k < 12; k++) post(x + Math.round(k / 4), y - Math.round(k / 7), z + k, 1, "wood", k < 3 ? 4 : 3);
      for (const [i, j, k, r] of [[2, 0, 17, 8.5], [-6, 5, 13, 6.2], [8, -4, 13, 6], [4, 8, 12, 5.6], [-3, -7, 15, 5.6]]) blob(x + i, y + j, z + k, r, r * 0.55, "leaf");
      const small = (u, v, s) => { const [a, b, c] = spot(u, v); post(a, b, c, 5, "wood"); blob(a, b, c + 7, 4.6 * s, 3.2 * s, "leaf"); };
      small(25, 2, 0.95); small(-3, -13, 0.8);
      out.lamp = lighthouse(5, -9, 18);
      /* A footbridge: light deck, red posts, a red rail behind, and a low red edge in front so the deck shows. */
      const A = 9, B = 21;
      for (let u = A; u <= B; u += 0.5) {
        const lift = Math.round(Math.sin(((u - A) / (B - A)) * Math.PI) * 4), z = G + 1 + lift, step = Math.round(u - A), post = step % 4 === 0;
        for (let v = 1; v <= 8; v += 0.5) {
          const x = X(u, v), y = Y(u, v), back = v < 1.5, front = v > 7.5;
          put(x, y, z, front ? "red" : step % 3 === 1 ? "tan" : "pale"); if (v > 6.5) put(x, y, z - 1, "wood");
          if (back) { put(x, y, z + 4, "red"); if (post) for (let k = 1; k < 6; k++) put(x, y, z + k, "red"); }
          if (front && step % 6 === 0) for (let k = 1; k < 3; k++) put(x, y, z + k, "red");
        }
      }
      scatter(150, 8, (a, b, c, r) => (r < 0.7 ? put(a, b, c - 1, "leaf") : tuft(a, b, c, r)));
    } else if (id === "taiga") {
      const peak = (u, v) => Math.max(0, 25 - Math.hypot((u - 6) * 0.95, (v + 5) * 1.35) * 1.75 + (noise(u / 3 + 50, v / 3 + 50, 5) - 0.5) * 7);
      land({
        a: 27, b: 19, depth: 20, seed: 57, height: (u, v) => { const p = peak(u, v); return p > 2 ? p : p > 0.4 ? 1 : 0; },
        water: (u, v) => Math.hypot((u + 12) / 6, (v - 9) / 3.2) < 1,
        surface: (m, d, u, v, z) => { const h = z - G; if (h < 5 || d > 6) return m; if (h + noise(u, v, 77) * 5 > 17) return d < 3 ? "snow" : "stone"; return h > 8 ? "stone" : m; },
      });
      for (const [u, v, s] of [[-20, -4, 1], [-13, -9, 1.15], [-6, -12, 0.95], [22, -3, 0.95], [19, 5, 0.8], [-22, 5, 0.66], [12, 12, 0.7]]) spruce(u, v, s);
      out.smoke = hut(-5, 4, 9, 8, "snow");
      out.lamp = lighthouse(-14, 2, 12);
      scatter(60, 13, tuft);
    } else {
      const pool = (u, v) => Math.hypot((u + 13) / 6, (v - 7) / 3.6) < 1;
      land({ a: 27, b: 19, depth: 18, seed: 71, water: pool, height: (u, v, r) => (r < 0.8 && v < -2 ? 2 : 0) + (r < 0.5 && v < -6 ? 2 : 0) });
      cap(-6, -7, 17, 12, "leaf", true);
      cap(11, 6, 8, 6, "leaf", true);
      cap(-19, -1, 7, 5, "tan"); cap(5, 11, 3, 3, "leaf", true); cap(-3, 9, 3, 3, "tan"); cap(24, 2, 4, 3, "tan");
      out.lamp = lighthouse(16, -7, 17);
      scatter(70, 21, (x, y, z, r) => (r < 0.5 ? put(x, y, z - 1, "spore") : (put(x, y, z, "pale"), put(x, y, z + 1, r > 0.75 ? "leaf" : "tan"))));
      /* Hanging roots with glowing tips. */
      for (let i = 0; i < 26; i++) {
        const x = Math.round(C + (hash(i, 4, 9) - 0.5) * 34), y = Math.round(C + (hash(i, 5, 9) - 0.5) * 34);
        let z = 0; while (z < G && !at(x, y, z)) z++;
        if (z < G) for (let k = 1; k < 5 + hash(i, 6, 9) * 7; k++) put(x, y, z - k, k > 6 ? "spore" : "tan");
      }
    }
    return { grid, at, ...out };
  }

  /* Turns blocks into a back-to-front draw list with light, shade and shadow baked in. */
  function bake(id, night) {
    const { grid, at, lamp, smoke } = sculpt(id);
    const pal = { ...SHARED, ...BIOMES[id], leaf2: BIOMES[id].leaf };
    if (id === "cherry" || id === "mushroom") pal.leaf2 = id === "cherry" ? SHARED.fern : SHARED.tan;
    const tones = MATS.map((n) => (n ? pal[n].map(rgb) : null));
    const lit = new Set([M.glow, M.spore]), wet = new Set([M.water, M.foam]);
    const list = [];
    for (let s = 0; s <= 2 * N - 2; s++) for (let x = Math.max(0, s - N + 1); x <= Math.min(N - 1, s); x++) {
      const y = s - x;
      for (let z = 0; z < ZN; z++) {
        const m = grid[(z * N + y) * N + x];
        if (!m) continue;
        const up = !at(x, y, z + 1), left = !at(x, y + 1, z), right = !at(x + 1, y, z);
        if (!up && !left && !right) continue;
        const r = hash(x, y, z), set = tones[m], c = set[r < 0.62 ? 0 : r < 0.82 ? 1 % set.length : 2 % set.length];
        let k = 1;
        if (!lit.has(m)) {
          if (up) {
            for (let i = m === M.leaf ? 4 : 1; i < 30; i++) if (at(x - i, y - (i >> 1), z + i)) { k = 0.74; break; }
            k -= 0.05 * (!!at(x - 1, y, z + 1) + !!at(x, y - 1, z + 1) + !!at(x + 1, y, z + 1) + !!at(x, y + 1, z + 1));
          }
          if (z < G - 6) k *= 1 - (G - 6 - z) * 0.011;
          if (night) k *= 0.72;
        }
        const glow = lit.has(m), tint = night && !glow ? [c[0] * 0.92, c[1], c[2] * 1.12] : c;
        const near = lamp && night && !glow ? Math.max(0, 1 - Math.hypot(x - lamp[0], y - lamp[1], (z - lamp[2]) * 0.7) / 17) * 0.5 : 0;
        const warm = near ? [tint[0] + 90 * near, tint[1] + 64 * near, tint[2] + 10 * near] : tint;
        const dx = x - C, dy = y - C;
        list.push({
          sx: OX + (dx - dy) * 2, sy: OY + dx + dy - (z - G) * 2, x, y, z,
          t: up ? pack(warm, k) : 0, l: left ? pack(warm, glow ? 0.94 : k * (up ? 0.84 : 0.8)) : 0, r: right ? pack(warm, glow ? 0.86 : k * 0.62) : 0,
          wet: wet.has(m) ? (m === M.foam ? 2 : 1) : 0, k, night,
          /* Build order: from the root of the rock up, rippling out from the middle. */
          d: Math.min(1, Math.max(0, (z - 8) / 74) * 0.72 + (Math.hypot(dx, dy) / 46) * 0.2 + r * 0.08),
        });
      }
    }
    const w = SHARED.water.map(rgb), f = SHARED.foam.map(rgb);
    const stream = list.filter(q => q.wet && q.z < G - 10);
    const spray = stream.sort((a,b)=>b.sy-a.sy).slice(0,11);
    return { id, list, lamp, smoke, spray, water: w, foam: f, night };
  }

  const AIR = {
    plains: { n: 9, c: ["#f7e08a", "#ffffff"], vx: 5, vy: -1.4, sway: 3 },
    cherry: { n: 34, c: ["#f6c0d6", "#eba4c3", "#fce0ec"], vx: 7, vy: 8, sway: 4 },
    taiga: { n: 38, c: ["#eef4f4", "#c9d9dc"], vx: 2, vy: 9, sway: 2 },
    mushroom: { n: 26, c: ["#d6c6f7", "#b9a2e8", "#f1e7d6"], vx: 1.5, vy: -5, sway: 5 },
  };

  function mount(canvas) {
    canvas.width = W; canvas.height = H;
    const ctx = canvas.getContext("2d"), img = ctx.createImageData(W, H), buf = new Uint32Array(img.data.buffer);
    const px = (x, y, c) => { if (x >= 0 && y >= 0 && x < W && y < H) buf[y * W + x] = c; };
    const cache = new Map();
    let now = null, began = 0, raf = 0, timer = 0, still = false, seen = true, fresh = false;
    let going = []; // islands on their way out: { model, at, built }
    /* The new island starts under the old one and is up shortly after the old one has gone. */
    const IN = 850, OUT = 490, LAG = 55;
    let signalAt = -1e5;
    const built = (ms) => Math.min(1, Math.max(0, (ms - began) / IN));

    /* phase: how far the island is built. gone: how far it has fallen apart. */
    function paint(model, time, phase, gone) {
      for (const q of model.list) {
        let dy = 0;
        if (phase < 1) { const p = (phase - q.d * 0.72) / 0.28; if (p <= 0) continue; if (p < 1) dy = -Math.round((1 - p) * (1 - p) * 26); }
        if (gone > 0) { const p = gone * 1.5 - (1 - q.d) * 0.5; if (p > 0) { if (p > 0.25 + hash(q.x, q.y, q.z) * 0.75) continue; dy += Math.round(p * p * 42); } }
        const { sx } = q, sy = q.sy + dy;
        let { t, l, r } = q;
        if (q.wet) {
          const set = q.wet === 2 ? model.foam : model.water, w = q.wet === 2 ? hash(q.x, q.y, q.z + time) : hash(q.x + ((q.y + time) >> 2), q.y, 3);
          const c = set[q.wet === 2 ? (w < 0.6 ? 0 : 1) : w < 0.55 ? 0 : w < 0.86 ? 1 : 2], k = q.night ? 0.76 : q.k;
          if (t) t = pack(c, k); if (l) l = pack(c, k * 0.9); if (r) r = pack(c, k * 0.78);
        }
        if (t) { px(sx + 1, sy, t); px(sx + 2, sy, t); for (let i = 0; i < 4; i++) px(sx + i, sy + 1, t); }
        if (l) for (let i = 0; i < 2; i++) { px(sx + i, sy + 2, l); px(sx + i, sy + 3, l); }
        if (r) for (let i = 2; i < 4; i++) { px(sx + i, sy + 2, r); px(sx + i, sy + 3, r); }
      }
    }
    function air(model, sec, share) {
      const a = AIR[model.id];
      for (let i = 0; i < a.n * share; i++) {
        const w = W + 10, h = 120, s = 0.7 + hash(i, 3, 3) * 0.6;
        const x = (((hash(i, 1, 3) * w + a.vx * sec * s + Math.sin(sec * 0.9 + i) * a.sway) % w) + w) % w;
        const y = (((hash(i, 2, 3) * h + a.vy * sec * s) % h) + h) % h;
        const c = pack(rgb(a.c[i % a.c.length]), 1);
        px(x | 0, (y + 14) | 0, c); if (model.id === "cherry" && i % 2) px((x | 0) + 1, (y + 14) | 0, c);
      }
      if (model.spray.length && share === 1) {
        for (let i=0;i<24;i++) {
          const q = model.spray[i%model.spray.length];
          const p = (sec*.85 + hash(i,5,25))%1;
          const x = q.sx+1+Math.round((hash(i,6,25)-.5)*(6+21*p)+Math.sin(sec*1.7)*2);
          const y = q.sy + Math.round(4+p*9);
          const c = model.night ? 0x99edc884 : 0xaafff4d7;
          if(x>=0 && y<H && !buf[y*W+x])px(x,y,c);
        }
      }
      if (model.smoke && share === 1) {
        const [x, y, z] = model.smoke, c = pack(rgb("#aeb9b2"), model.night ? 0.62 : 0.95);
        for (let i = 0; i < 4; i++) {
          const p = (sec * 0.32 + i / 4) % 1, sx = OX + (x - y) * 2 + 2 + Math.round(Math.sin(p * 5 + i) * 2 + p * 5), sy = OY + (x - C) + (y - C) - (z - G) * 2 - Math.round(p * 20), s = p < 0.3 ? 2 : p < 0.75 ? 3 : 2;
          for (let a1 = 0; a1 < s; a1++) for (let b = 0; b < s; b++) px(sx + a1, sy + b, c);
        }
      }
    }
    function lampPosition() {
      const [x,y,z] = now.lamp;
      return [OX+2+(x-y)*2, OY+4+x+y-2*C-(z-G)*2];
    }
    // Three shells arc out from the beacon. The sparks share its coordinate system.
    function salute(age) {
      const [x0,y0] = lampPosition();
      for (let i=0;i<3;i++) {
        let ageHere = age - i*.48;
        if (ageHere < 0 || ageHere > 1.95) continue;
        const x=[W/2-32,W/2+31,W/2][i],y=[28,36,22][i];
        const c=['#ffda7c','#ffd7bd','#b7fcfd'][i];
        ctx.fillStyle=c;
        if (ageHere<.51) {
          for(let j=0;j<6;j++){
            const k=Math.max(0,ageHere/.51-j*.022);
            ctx.globalAlpha=1-j*.15;
            ctx.fillRect(Math.round(x0+(x-x0)*k),Math.round(y0+(y-y0)*k-12*Math.sin(k*Math.PI)),1,2);
          }
        } else {
          const t=(ageHere-.51)/1.44;
          for(let j=0;j<45;j++){
            const a=Math.PI*2*j/45, k=(1-(1-t)**3)*(.46+.54*hash(i,j,4));
            ctx.globalAlpha=(1-t*t)*(.55+.45*Math.sin(age*19+j*3)**2);
            ctx.fillStyle=j%4?c:'#fffbe7';
            ctx.fillRect(Math.round(x+Math.cos(a)*26*k), Math.round(y+Math.sin(a)*22*k+21*t*t),j%5?1:2,1);
          }
        }
        ctx.globalAlpha=1;
      }
    }
    function frame(ms) {
      /* The clock starts with the first frame, so slow work before it cannot eat the start. */
      if (fresh) { fresh = false; began = ms + (going.length ? LAG : 0); if (going.length) going[going.length - 1].at = ms; }
      const sec = still ? 4 : ms / 1000, tick = Math.floor(sec * 7), phase = still ? 1 : built(ms);
      buf.fill(0);
      going = still ? [] : going.filter((g) => ms - g.at < OUT);
      for (const g of going) paint(g.model, tick, g.built, (ms - g.at) / OUT);
      if (phase > 0) paint(now, tick, phase, 0);
      const share = still ? 1 : Math.min(1, Math.max(0, (ms - began - IN * 0.6) / 700));
      if (share) air(now, sec, share);
      ctx.putImageData(img, 0, 0);
      if (now.lamp && now.night && phase===1) {
        const [x,y,z]=now.lamp;
        const cx=OX+2+(x-y)*2,cy=OY+4+x+y-2*C-(z-G)*2;
        const r=19+Math.sin(sec*1.8)*2;
        const glow=ctx.createRadialGradient(cx,cy,1,cx,cy,r);
        glow.addColorStop(0,'#fffbcbb8');glow.addColorStop(.4,'#ffe16d6c');glow.addColorStop(1,'#ffbf4a00');
        ctx.fillStyle=glow;ctx.fillRect(cx-r,cy-r,r*2,r*2);
      }
      const age=(ms-signalAt)/1000;
      if(!still && now.night && age<3)salute(age);
      return going.length > 0 || share < 1 || (now.night && age<3);
    }
    function loop() {
      cancelAnimationFrame(raf); clearTimeout(timer);
      const busy = frame(performance.now());
      if (still || !seen) return;
      if (busy) raf = requestAnimationFrame(loop); else timer = setTimeout(loop, 90);
    }
    new IntersectionObserver(([e]) => { const was = seen; seen = e.isIntersecting; if (seen && !was) loop(); }).observe(canvas);
    return {
      light(){ const [x,y]=lampPosition(); return [100*x/W,100*y/H]; },
      signal(){ signalAt=performance.now();loop(); },
      show(id, night, calm) {
        if (now && now.id!==id || calm || !night) signalAt=-1e5;
        const key = id + night;
        if (!cache.has(key)) cache.set(key, bake(id, night));
        const next = cache.get(key), swap = now && now.id !== id;
        still = calm; if (next === now) return loop();
        const first = !now, ms = performance.now();
        /* A half-built island leaves as it stands, so quick presses never flash a whole one. */
        if (swap && !calm) going.push({ model: now, at: ms, built: built(ms) });
        now = next;
        if (calm || !seen) { fresh = false; began = -1e5; }
        else if (swap || first) { fresh = true; began = 1e12; cancelAnimationFrame(raf); clearTimeout(timer); raf = requestAnimationFrame(loop); return; }
        loop();
      },
      /* Prepares the other islands while the page is idle, so a press answers at once. */
      warm(ids, night) {
        const idle = self.requestIdleCallback || ((f) => setTimeout(f, 200)), rest = ids.filter((id) => !cache.has(id + night));
        const next = () => { const id = rest.shift(); if (!id) return; if (!cache.has(id + night)) cache.set(id + night, bake(id, night)); idle(next); };
        idle(next);
      },
    };
  }
  return { mount, palette: BIOMES };
})();
