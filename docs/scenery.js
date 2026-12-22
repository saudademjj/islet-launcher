/* Scenery engine and icons taken from the Islet launcher (web/src/lib/pixel.ts,
   glyphs.ts, identicon.ts), so the app preview draws the land each world really gets. */
const Scenery = (() => {
// Seeded pixel art. Every instance gets its own little world, generated from
// its id the way a Minecraft seed generates terrain; the result is a handful
// of SVG paths, one per colour, so even a wide landscape is a few DOM nodes.
/** Painting order: later paints cover earlier ones. */
const PAINT_ORDER = ["x1", "x2", "s1", "s2", "m1", "m2", "c", "h1", "h2", "k", "k2", "o1", "o2", "o3", "v", "d", "d2", "d3", "g", "g2", "g3", "w", "l", "l2", "f"];
/** FNV-1a, 32 bit. */
function hashSeed(seed) {
    let hash = 0x811c9dc5;
    for (let i = 0; i < seed.length; i++) {
        hash ^= seed.charCodeAt(i);
        hash = Math.imul(hash, 0x01000193);
    }
    return hash >>> 0;
}
/** mulberry32: small, fast and good enough for scenery. */
function random(seed) {
    let a = seed;
    return () => {
        a = (a + 0x6d2b79f5) | 0;
        let t = Math.imul(a ^ (a >>> 15), 1 | a);
        t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
        return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
}
class Painter {
    parts = {};
    rect(paint, x, y, w, h) {
        if (w <= 0 || h <= 0)
            return;
        (this.parts[paint] ??= []).push(`M${x} ${y}h${w}v${h}h${-w}z`);
    }
    done(width, height) {
        const paths = {};
        for (const [paint, list] of Object.entries(this.parts))
            paths[paint] = list.join("");
        return { width, height, paths };
    }
}
/** Terracotta bands, counted from the bottom. */
const STRATA = ["d", "d3", "d", "d2", "d3", "d2"];
const B = 4;
function terrain(seed, o) {
    const r = random(hashSeed(seed));
    const height = (o.maxHeight + o.sky) * B;
    const p = new Painter();
    // Ground: a random walk, one block at a time, without one-column notches.
    const heights = [];
    let h = Math.round((o.minHeight + o.maxHeight) / 2);
    for (let x = 0; x < o.cols; x++) {
        if (r() < 0.3)
            h = Math.min(o.maxHeight, Math.max(o.minHeight, h + (r() < 0.5 ? -1 : 1)));
        heights.push(h);
    }
    for (let x = 1; x < o.cols - 1; x++) {
        if (heights[x - 1] === heights[x + 1] && heights[x] !== heights[x - 1])
            heights[x] = heights[x - 1];
    }
    let lastTree = -99;
    for (let x = 0; x < o.cols; x++) {
        const ground = heights[x];
        const top = height - ground * B;
        const left = x * B;
        const soil = o.soilDepth ? Math.min(ground, o.soilDepth) : ground;
        if (soil < ground)
            stone(p, left, top + soil * B, ground - soil, r);
        if (o.strata) {
            for (let b = 0; b < soil; b++)
                p.rect(STRATA[(ground - 1 - b) % STRATA.length], left, top + b * B, B, B);
        }
        else {
            p.rect("d", left, top, B, soil * B);
            // Dirt specks; the top block keeps its upper rows for the surface.
            for (let b = 0; b < soil; b++) {
                const rows = b === 0 ? [3] : [0, 1, 2, 3];
                p.rect("d2", left + Math.floor(r() * B), top + b * B + rows[Math.floor(r() * rows.length)], 1, 1);
                if (r() < 0.55)
                    p.rect("d3", left + Math.floor(r() * B), top + b * B + rows[Math.floor(r() * rows.length)], 1, 1);
            }
        }
        // Grass: a band with ragged drips, like the side of a grass block.
        p.rect("g", left, top, B, 1);
        for (let s = 0; s < B; s++) {
            const drip = r();
            if (drip < 0.55)
                p.rect("g2", left + s, top + 1, 1, drip < 0.2 ? 2 : 1);
        }
        if (r() < 0.45)
            p.rect("g3", left + Math.floor(r() * B), top, 1, 1);
        const flora = o.flora ?? "oak";
        const flat = x > 0 && x < o.cols - 1 && heights[x - 1] === ground && heights[x + 1] === ground;
        if (o.trees && flora !== "dead" && flat && x >= (o.treesFrom ?? 2) && x - lastTree >= 5 && r() < (o.treeChance ?? 0.16)) {
            lastTree = x;
            plant(p, flora, left, top, r);
        }
        else if (o.trees && r() < 0.2) {
            const s = Math.floor(r() * B);
            if (flora === "cactus" || flora === "dead") {
                // Dead bush.
                p.rect("w", left + s, top - 2, 1, 2);
                p.rect("w", Math.max(left, left + s - 1), top - 3, 1, 1);
            }
            else {
                // Tall grass, sometimes with a flower.
                const tall = r() < 0.4 ? 2 : 1;
                p.rect("g", left + s, top - tall, 1, tall);
                if (r() < 0.3)
                    p.rect("f", left + s, top - tall - 1, 1, 1);
            }
        }
    }
    if (o.soilDepth)
        cave(p, heights, o.soilDepth, height, r);
    return p.done(o.cols * B, height);
}
/** A column of stone `blocks` high from `y` down, with the odd ore. */
function stone(p, left, y, blocks, r) {
    p.rect("k", left, y, B, blocks * B);
    for (let b = 0; b < blocks; b++) {
        const by = y + b * B;
        if (r() < 0.5)
            p.rect("k2", left + Math.floor(r() * 3), by + Math.floor(r() * 3), 2, 1);
        const ore = r();
        // Deeper blocks hold rarer ores, as in the game.
        const paint = ore < 0.05 ? "o1" : ore < 0.075 ? "o2" : ore < 0.083 && b >= blocks - 2 ? "o3" : null;
        if (paint) {
            p.rect(paint, left + 1, by + 1, 2, 1);
            p.rect(paint, left + (r() < 0.5 ? 0 : 2), by + 2, 2, 1);
        }
    }
}
/** One small cave in the stone of the right half: a lens of dark air. */
function cave(p, heights, depth, height, r) {
    const cols = heights.length;
    const start = Math.floor(cols * (0.55 + r() * 0.3));
    const width = 5 + Math.floor(r() * 4);
    for (let i = 0; i < width && start + i < cols; i++) {
        const stoneBlocks = heights[start + i] - depth;
        if (stoneBlocks < 3)
            continue;
        // Taller in the middle, one block at the ends.
        const edge = Math.min(i, width - 1 - i);
        const tall = Math.min(stoneBlocks - 2, edge === 0 ? 1 : 2);
        const floor = height - B;
        p.rect("v", (start + i) * B, floor - tall * B - (edge === 0 ? 0 : 1), B, tall * B + (edge === 0 ? 0 : 1));
    }
}
/** One plant on a flat column; `left` is the column, `top` the surface. */
function plant(p, flora, left, top, r) {
    switch (flora) {
        case "spruce": {
            const trunk = (2 + (r() < 0.5 ? 1 : 0)) * B;
            p.rect("w", left + 1, top - trunk, 2, trunk);
            // Tiers from the bottom up, three pixels each, centred on the trunk.
            let y = top - trunk + 2;
            for (const w of [12, 8, 10, 6, 8, 4, 2]) {
                p.rect("l", left + 2 - w / 2, y - 3, w, 3);
                y -= 3;
            }
            for (let i = 0; i < 5; i++)
                p.rect("l2", left - 3 + Math.floor(r() * 10), top - trunk - 12 + Math.floor(r() * 14), 1, 1);
            return;
        }
        case "cactus": {
            const h = (2 + (r() < 0.5 ? 1 : 0)) * B;
            p.rect("l", left, top - h, B, h);
            p.rect("l2", left + 1, top - h, 1, h);
            if (r() < 0.6) {
                const y = top - h + 3 + Math.floor(r() * 3);
                if (r() < 0.5) {
                    p.rect("l", left - 2, y, 2, 2);
                    p.rect("l", left - 3, y - 3, 2, 4);
                }
                else {
                    p.rect("l", left + B, y, 2, 2);
                    p.rect("l", left + B + 1, y - 3, 2, 4);
                }
            }
            return;
        }
        case "mushroom": {
            const stem = 3 * B;
            p.rect("w", left + 1, top - stem, 2, stem);
            const cap = top - stem - B + 1;
            p.rect("l", left - 2 * B + 2, cap, 5 * B - 4, B);
            p.rect("l", left - B, cap - 2, 3 * B, 2);
            for (let i = 0; i < 5; i++)
                p.rect("l2", left - 2 * B + 3 + Math.floor(r() * (5 * B - 6)), cap - 1 + Math.floor(r() * 4), 1, 1);
            return;
        }
        case "cherry": {
            const trunk = 3 * B;
            p.rect("w", left + 1, top - trunk, 2, trunk);
            const canopy = top - trunk + 2;
            p.rect("l", left - 2 * B + 2, canopy - 2 * B, 5 * B - 4, 2 * B);
            p.rect("l", left - B, canopy - 3 * B, 3 * B, B);
            for (let i = 0; i < 9; i++)
                p.rect("l2", left - 2 * B + 2 + Math.floor(r() * (5 * B - 4)), canopy - 3 * B + Math.floor(r() * 3 * B), 1, 1);
            // Fallen petals.
            for (let i = 0; i < 3; i++)
                p.rect("f", left - 2 * B + Math.floor(r() * 5 * B), top - 1, 1, 1);
            return;
        }
        default: {
            const trunk = (2 + (r() < 0.5 ? 1 : 0)) * B;
            p.rect("w", left + 1, top - trunk, 2, trunk);
            const canopy = top - trunk + 2;
            p.rect("l", left - B, canopy - 2 * B, 3 * B, 2 * B);
            p.rect("l", left - B / 2, canopy - 3 * B, 2 * B, B);
            for (let i = 0; i < 7; i++)
                p.rect("l2", left - B + Math.floor(r() * 3 * B), canopy - 3 * B + Math.floor(r() * 3 * B), 1, 1);
        }
    }
}
/** Flat blocky clouds for the hero sky. */
function clouds(seed, cols, rows) {
    const r = random(hashSeed(`${seed}:sky`));
    const p = new Painter();
    // Roughly one cloud per 30 columns, so a wide sky is not left empty.
    const count = Math.max(3, Math.round(cols / 30)) + Math.floor(r() * 2);
    for (let i = 0; i < count; i++) {
        const w = 4 + Math.floor(r() * 4);
        // Spread across the width, one cloud per slot, so they never pile up.
        const x = Math.floor(((i + r() * 0.6) / count) * cols);
        const y = 1 + Math.floor(r() * (rows - 2));
        p.rect("c", x * B, y * B, w * B, B);
        p.rect("c", (x + 1) * B, (y - 1) * B + B / 2, (w - 2 - Math.floor(r() * 2)) * B, B / 2);
    }
    return p.done(cols * B, rows * B);
}
/** A blocky hill silhouette in one paint. `step` is the largest change in
    height between runs; `bumps` adds half-block tree tops along the ridge. */
function hills(seed, o) {
    const r = random(hashSeed(`${seed}:${o.paint}`));
    const p = new Painter();
    const height = (o.maxHeight + 1) * B;
    let h = o.minHeight + Math.floor(r() * (o.maxHeight - o.minHeight + 1));
    let run = 0;
    for (let x = 0; x < o.cols; x++) {
        if (run-- <= 0) {
            h = Math.min(o.maxHeight, Math.max(o.minHeight, h + Math.floor(r() * (2 * o.step + 1)) - o.step));
            run = 1 + Math.floor(r() * 4);
        }
        const top = height - h * B - (o.bumps && r() < 0.4 ? B / 2 : 0);
        p.rect(o.paint, x * B, top, B, height - top);
    }
    return p.done(o.cols * B, height);
}
/** Night sky: dim stars with a few bright ones. */
function stars(seed, cols, rows) {
    const r = random(hashSeed(`${seed}:stars`));
    const p = new Painter();
    const width = cols * B;
    const height = rows * B;
    for (let i = 0; i < cols; i++) {
        p.rect(r() < 0.2 ? "x2" : "x1", Math.floor(r() * width), Math.floor(r() * height), 1, 1);
    }
    return p.done(width, height);
}
/** A multi-colour grid: each character maps to a paint, "." is empty. */
function paintGrid(rows, legend) {
    const p = new Painter();
    rows.forEach((row, y) => {
        let x = 0;
        while (x < row.length) {
            const ch = row[x];
            let end = x + 1;
            while (end < row.length && row[end] === ch)
                end++;
            if (legend[ch])
                p.rect(legend[ch], x, y, end - x, 1);
            x = end;
        }
    });
    return p.done(rows[0].length, rows.length);
}
/** One-colour icon grid ("#" filled) as a single path. */
function gridPath(rows) {
    return paintGrid(rows, { "#": "g" }).paths.g ?? "";
}

return { terrain, hills, clouds, stars, paintGrid, PAINT_ORDER };
})();
const ICONS = {"play":["M4 3h2v1h-2zM4 4h4v1h-4zM4 5h6v1h-6zM4 6h8v1h-8zM4 7h9v1h-9zM4 8h9v1h-9zM4 9h8v1h-8zM4 10h6v1h-6zM4 11h4v1h-4zM4 12h2v1h-2z"],"block":["M4 2h1v1h-1zM10 2h2v1h-2zM3 3h3v1h-3zM9 3h1v1h-1zM12 3h1v1h-1zM2 4h5v1h-5zM10 4h2v1h-2zM3 5h3v1h-3zM10 5h2v1h-2zM4 6h1v1h-1zM9 6h1v1h-1zM12 6h1v1h-1zM4 7h1v1h-1zM9 7h4v1h-4zM2 8h12v1h-12zM1 9h14v1h-14zM1 10h1v1h-1zM14 10h1v1h-1zM2 12h4v1h-4zM10 12h4v1h-4zM1 13h1v1h-1zM6 13h4v1h-4zM14 13h1v1h-1z","M10 3h2v1h-2zM10 6h2v1h-2zM2 10h12v1h-12z"],"signal":["M9 4h2v1h-2zM9 5h2v1h-2zM9 6h2v1h-2zM5 7h2v1h-2zM9 7h2v1h-2zM5 8h2v1h-2zM9 8h2v1h-2zM5 9h2v1h-2zM9 9h2v1h-2zM1 10h2v1h-2zM5 10h2v1h-2zM9 10h2v1h-2zM1 11h2v1h-2zM5 11h2v1h-2zM9 11h2v1h-2zM1 12h2v1h-2zM5 12h2v1h-2zM9 12h2v1h-2zM1 13h2v1h-2zM5 13h2v1h-2zM9 13h2v1h-2zM1 14h2v1h-2zM5 14h2v1h-2zM9 14h2v1h-2z","M13 1h2v1h-2zM13 2h2v1h-2zM13 3h2v1h-2zM13 4h2v1h-2zM13 5h2v1h-2zM13 6h2v1h-2zM13 7h2v1h-2zM13 8h2v1h-2zM13 9h2v1h-2zM13 10h2v1h-2zM13 11h2v1h-2zM13 12h2v1h-2zM13 13h2v1h-2zM13 14h2v1h-2z"],"server":["M1 2h14v1h-14zM1 3h1v1h-1zM14 3h1v1h-1zM1 4h1v1h-1zM3 4h2v1h-2zM8 4h1v1h-1zM10 4h1v1h-1zM12 4h1v1h-1zM14 4h1v1h-1zM1 5h1v1h-1zM14 5h1v1h-1zM1 6h14v1h-14zM1 9h14v1h-14zM1 10h1v1h-1zM14 10h1v1h-1zM1 11h1v1h-1zM3 11h2v1h-2zM8 11h1v1h-1zM10 11h1v1h-1zM12 11h1v1h-1zM14 11h1v1h-1zM1 12h1v1h-1zM14 12h1v1h-1zM1 13h14v1h-14z","M2 3h12v1h-12zM2 4h1v1h-1zM5 4h3v1h-3zM9 4h1v1h-1zM11 4h1v1h-1zM13 4h1v1h-1zM2 5h12v1h-12zM2 10h12v1h-12zM2 11h1v1h-1zM5 11h3v1h-3zM9 11h1v1h-1zM11 11h1v1h-1zM13 11h1v1h-1zM2 12h12v1h-12z"],"search":["M4 1h4v1h-4zM2 2h2v1h-2zM8 2h2v1h-2zM2 3h1v1h-1zM9 3h1v1h-1zM1 4h1v1h-1zM10 4h1v1h-1zM1 5h1v1h-1zM10 5h1v1h-1zM1 6h1v1h-1zM10 6h1v1h-1zM1 7h1v1h-1zM10 7h1v1h-1zM2 8h1v1h-1zM9 8h1v1h-1zM2 9h2v1h-2zM8 9h3v1h-3zM4 10h4v1h-4zM9 10h3v1h-3zM10 11h3v1h-3zM11 12h3v1h-3zM12 13h3v1h-3zM13 14h2v1h-2z","M4 2h4v1h-4zM3 3h1v1h-1zM6 3h3v1h-3zM2 4h1v1h-1zM4 4h6v1h-6zM2 5h8v1h-8zM2 6h8v1h-8zM2 7h8v1h-8zM3 8h6v1h-6zM4 9h4v1h-4z"],"settings":["M6 1h4v1h-4zM2 2h2v1h-2zM6 2h1v1h-1zM9 2h1v1h-1zM12 2h2v1h-2zM2 3h1v1h-1zM4 3h2v1h-2zM10 3h2v1h-2zM13 3h1v1h-1zM3 4h1v1h-1zM12 4h1v1h-1zM3 5h1v1h-1zM7 5h2v1h-2zM12 5h1v1h-1zM1 6h2v1h-2zM6 6h1v1h-1zM9 6h1v1h-1zM13 6h2v1h-2zM1 7h1v1h-1zM5 7h1v1h-1zM10 7h1v1h-1zM14 7h1v1h-1zM1 8h1v1h-1zM5 8h1v1h-1zM10 8h1v1h-1zM14 8h1v1h-1zM1 9h2v1h-2zM6 9h1v1h-1zM9 9h1v1h-1zM13 9h2v1h-2zM3 10h1v1h-1zM7 10h2v1h-2zM12 10h1v1h-1zM3 11h1v1h-1zM12 11h1v1h-1zM2 12h1v1h-1zM4 12h2v1h-2zM10 12h2v1h-2zM13 12h1v1h-1zM2 13h2v1h-2zM6 13h1v1h-1zM9 13h1v1h-1zM12 13h2v1h-2zM6 14h4v1h-4z","M7 2h2v1h-2zM3 3h1v1h-1zM6 3h4v1h-4zM12 3h1v1h-1zM4 4h8v1h-8zM4 5h3v1h-3zM9 5h3v1h-3zM3 6h3v1h-3zM10 6h3v1h-3zM2 7h3v1h-3zM11 7h3v1h-3zM2 8h3v1h-3zM11 8h3v1h-3zM3 9h3v1h-3zM10 9h3v1h-3zM4 10h3v1h-3zM9 10h3v1h-3zM4 11h8v1h-8zM3 12h1v1h-1zM6 12h4v1h-4zM12 12h1v1h-1zM7 13h2v1h-2z"],"folder":["M1 2h5v1h-5zM1 3h1v1h-1zM5 3h10v1h-10zM1 4h1v1h-1zM14 4h1v1h-1zM1 5h14v1h-14zM1 6h1v1h-1zM14 6h1v1h-1zM1 7h1v1h-1zM14 7h1v1h-1zM1 8h1v1h-1zM14 8h1v1h-1zM1 9h1v1h-1zM14 9h1v1h-1zM1 10h1v1h-1zM14 10h1v1h-1zM1 11h1v1h-1zM14 11h1v1h-1zM1 12h1v1h-1zM14 12h1v1h-1zM1 13h14v1h-14z","M2 6h12v1h-12zM2 7h12v1h-12zM2 8h12v1h-12zM2 9h12v1h-12zM2 10h12v1h-12zM2 11h12v1h-12zM2 12h12v1h-12z"],"log":["M2 1h9v1h-9zM2 2h1v1h-1zM10 2h2v1h-2zM2 3h1v1h-1zM10 3h1v1h-1zM12 3h1v1h-1zM2 4h1v1h-1zM10 4h4v1h-4zM2 5h1v1h-1zM13 5h1v1h-1zM2 6h1v1h-1zM4 6h8v1h-8zM13 6h1v1h-1zM2 7h1v1h-1zM13 7h1v1h-1zM2 8h1v1h-1zM4 8h8v1h-8zM13 8h1v1h-1zM2 9h1v1h-1zM13 9h1v1h-1zM2 10h1v1h-1zM4 10h8v1h-8zM13 10h1v1h-1zM2 11h1v1h-1zM13 11h1v1h-1zM2 12h1v1h-1zM4 12h5v1h-5zM13 12h1v1h-1zM2 13h1v1h-1zM13 13h1v1h-1zM2 14h12v1h-12z","M11 3h1v1h-1z"],"download":["M7 1h2v1h-2zM7 2h2v1h-2zM7 3h2v1h-2zM7 4h2v1h-2zM7 5h2v1h-2zM3 6h2v1h-2zM7 6h2v1h-2zM11 6h2v1h-2zM4 7h2v1h-2zM7 7h2v1h-2zM10 7h2v1h-2zM5 8h6v1h-6zM6 9h4v1h-4zM7 10h2v1h-2zM1 12h1v1h-1zM14 12h1v1h-1zM1 13h1v1h-1zM14 13h1v1h-1zM1 14h14v1h-14z","M2 13h12v1h-12z"],"archive":["M1 2h14v1h-14zM1 3h1v1h-1zM14 3h1v1h-1zM1 4h1v1h-1zM14 4h1v1h-1zM1 5h14v1h-14zM2 6h1v1h-1zM13 6h1v1h-1zM2 7h1v1h-1zM13 7h1v1h-1zM2 8h1v1h-1zM6 8h4v1h-4zM13 8h1v1h-1zM2 9h1v1h-1zM13 9h1v1h-1zM2 10h1v1h-1zM13 10h1v1h-1zM2 11h1v1h-1zM13 11h1v1h-1zM2 12h1v1h-1zM13 12h1v1h-1zM2 13h12v1h-12z","M2 3h12v1h-12zM2 4h12v1h-12z"],"plus":["M7 3h2v1h-2zM7 4h2v1h-2zM7 5h2v1h-2zM7 6h2v1h-2zM3 7h10v1h-10zM3 8h10v1h-10zM7 9h2v1h-2zM7 10h2v1h-2zM7 11h2v1h-2zM7 12h2v1h-2z"],"map":["M1 2h5v1h-5zM10 2h5v1h-5zM1 3h1v1h-1zM5 3h6v1h-6zM14 3h1v1h-1zM1 4h1v1h-1zM5 4h1v1h-1zM10 4h1v1h-1zM14 4h1v1h-1zM1 5h1v1h-1zM5 5h1v1h-1zM10 5h1v1h-1zM14 5h1v1h-1zM1 6h1v1h-1zM5 6h1v1h-1zM10 6h1v1h-1zM14 6h1v1h-1zM1 7h1v1h-1zM5 7h1v1h-1zM10 7h1v1h-1zM14 7h1v1h-1zM1 8h1v1h-1zM5 8h1v1h-1zM10 8h1v1h-1zM14 8h1v1h-1zM1 9h1v1h-1zM5 9h1v1h-1zM10 9h1v1h-1zM14 9h1v1h-1zM1 10h1v1h-1zM5 10h1v1h-1zM10 10h1v1h-1zM14 10h1v1h-1zM1 11h1v1h-1zM5 11h1v1h-1zM10 11h1v1h-1zM14 11h1v1h-1zM1 12h5v1h-5zM10 12h5v1h-5zM5 13h6v1h-6z","M2 3h3v1h-3zM11 3h3v1h-3zM2 4h3v1h-3zM11 4h3v1h-3zM2 5h3v1h-3zM11 5h3v1h-3zM2 6h3v1h-3zM11 6h3v1h-3zM2 7h3v1h-3zM11 7h3v1h-3zM2 8h3v1h-3zM11 8h3v1h-3zM2 9h3v1h-3zM11 9h3v1h-3zM2 10h3v1h-3zM11 10h3v1h-3zM2 11h3v1h-3zM11 11h3v1h-3z"],"chevronRight":["M5 3h2v1h-2zM6 4h2v1h-2zM7 5h2v1h-2zM8 6h2v1h-2zM9 7h2v1h-2zM9 8h2v1h-2zM8 9h2v1h-2zM7 10h2v1h-2zM6 11h2v1h-2zM5 12h2v1h-2z"]};
const EMBLEMS = {"i-create":[["#18241b","M4 1h4v1h-4zM1 2h3v1h-3zM8 2h3v1h-3zM1 3h1v1h-1zM10 3h1v1h-1zM1 4h2v1h-2zM4 4h1v1h-1zM7 4h1v1h-1zM9 4h2v1h-2zM1 5h1v1h-1zM4 5h1v1h-1zM7 5h1v1h-1zM10 5h1v1h-1zM1 6h1v1h-1zM4 6h1v1h-1zM7 6h1v1h-1zM10 6h1v1h-1zM1 7h2v1h-2zM4 7h1v1h-1zM7 7h1v1h-1zM9 7h2v1h-2zM1 8h1v1h-1zM10 8h1v1h-1zM1 9h3v1h-3zM8 9h3v1h-3zM4 10h4v1h-4z"],["#f6dc7a","M4 2h1v1h-1zM2 3h2v1h-2zM2 5h1v1h-1z"],["#d9a441","M5 2h2v1h-2zM4 3h4v1h-4zM3 4h1v1h-1zM8 4h1v1h-1zM3 5h1v1h-1zM8 5h1v1h-1zM2 6h2v1h-2zM3 7h1v1h-1zM8 7h1v1h-1zM4 8h1v1h-1zM7 8h1v1h-1z"],["#a8732a","M7 2h1v1h-1zM8 3h2v1h-2zM9 5h1v1h-1zM8 6h2v1h-2zM2 8h2v1h-2zM4 9h2v1h-2z"],["#7a4f1d","M5 7h2v1h-2zM5 8h2v1h-2zM8 8h2v1h-2zM6 9h2v1h-2z"],["#c2cfc3","M5 4h2v1h-2zM5 5h1v1h-1z"],["#7c8d80","M6 5h1v1h-1zM5 6h2v1h-2z"]],"i-survival":[["#18241b","M4 1h4v1h-4zM3 2h1v1h-1zM8 2h1v1h-1zM2 3h2v1h-2zM8 3h2v1h-2zM2 4h1v1h-1zM9 4h1v1h-1zM2 5h1v1h-1zM9 5h1v1h-1zM2 6h1v1h-1zM9 6h1v1h-1zM2 7h1v1h-1zM9 7h1v1h-1zM2 8h1v1h-1zM9 8h1v1h-1zM2 9h1v1h-1zM9 9h1v1h-1zM2 10h8v1h-8z"],["#94a69a","M4 2h1v1h-1zM7 2h1v1h-1zM4 3h4v1h-4zM3 4h1v1h-1zM8 4h1v1h-1zM3 5h1v1h-1zM3 6h1v1h-1zM3 7h1v1h-1zM3 8h1v1h-1zM3 9h1v1h-1zM8 9h1v1h-1z"],["#57695e","M4 4h4v1h-4zM8 5h1v1h-1zM8 6h1v1h-1zM8 7h1v1h-1zM8 8h1v1h-1zM4 9h4v1h-4z"],["#ec9b33","M4 5h4v1h-4zM4 6h1v1h-1zM4 7h1v1h-1zM4 8h2v1h-2z"],["#c96f24","M6 8h2v1h-2z"],["#f7d95e","M5 6h1v1h-1zM7 6h1v1h-1zM5 7h1v1h-1zM7 7h1v1h-1z"],["#fff6cc","M6 6h1v1h-1zM6 7h1v1h-1z"]],"i-skyblock":[["#18241b","M4 1h4v1h-4zM3 2h1v1h-1zM8 2h1v1h-1zM2 3h1v1h-1zM9 3h1v1h-1zM1 4h1v1h-1zM10 4h1v1h-1zM1 5h1v1h-1zM10 5h1v1h-1zM2 6h1v1h-1zM9 6h1v1h-1zM3 7h2v1h-2zM7 7h2v1h-2zM4 8h1v1h-1zM7 8h1v1h-1zM2 9h1v1h-1zM9 9h1v1h-1zM2 10h8v1h-8z"],["#a3d35d","M4 2h2v1h-2zM3 3h2v1h-2zM2 4h2v1h-2z"],["#69a432","M6 2h2v1h-2zM5 3h3v1h-3zM4 4h4v1h-4zM2 5h5v1h-5zM5 6h2v1h-2zM3 9h2v1h-2zM7 9h2v1h-2z"],["#3b752c","M8 3h1v1h-1zM8 4h2v1h-2zM7 5h3v1h-3zM3 6h2v1h-2zM7 6h2v1h-2z"],["#9c673b","M5 7h2v1h-2zM5 8h1v1h-1zM5 9h1v1h-1z"],["#6c4324","M6 8h1v1h-1zM6 9h1v1h-1z"]],"i-vanilla":[["#18241b","M4 1h4v1h-4zM2 2h2v1h-2zM8 2h2v1h-2zM1 3h1v1h-1zM10 3h1v1h-1zM1 4h1v1h-1zM10 4h1v1h-1zM1 5h1v1h-1zM10 5h1v1h-1zM1 6h1v1h-1zM10 6h1v1h-1zM1 7h1v1h-1zM10 7h1v1h-1zM1 8h1v1h-1zM10 8h1v1h-1zM2 9h2v1h-2zM8 9h2v1h-2zM4 10h4v1h-4z"],["#a9d961","M4 2h2v1h-2zM2 3h2v1h-2z"],["#7fb238","M6 2h2v1h-2zM4 3h6v1h-6zM2 4h2v1h-2zM5 4h2v1h-2zM3 5h1v1h-1z"],["#568524","M4 4h1v1h-1zM7 4h3v1h-3zM4 5h1v1h-1zM8 5h1v1h-1z"],["#a46d41","M5 5h1v1h-1zM2 6h2v1h-2zM5 6h2v1h-2zM2 7h1v1h-1zM4 7h3v1h-3zM2 8h2v1h-2zM5 8h2v1h-2zM4 9h2v1h-2z"],["#885732","M2 5h1v1h-1zM6 5h1v1h-1zM4 6h1v1h-1zM3 7h1v1h-1zM4 8h1v1h-1z"],["#6b4225","M7 5h1v1h-1zM9 5h1v1h-1zM7 6h1v1h-1zM9 6h1v1h-1zM7 7h1v1h-1zM9 7h1v1h-1zM7 8h3v1h-3zM6 9h2v1h-2z"],["#55331c","M8 6h1v1h-1zM8 7h1v1h-1z"]]};
