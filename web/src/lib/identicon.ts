// Handcrafted 12x12 multi-tone pixel-art emblems, deterministically picked
// from a seed so worlds, saves, and servers each get a crisp, recognisable
// icon on the same 12x12 pixel grid as BrandMark and Sign.

import { gridPath, hashSeed } from "./pixel";

export interface IdenticonLayer {
  readonly fill: string;
  readonly d: string;
}

export interface IdenticonEmblem {
  readonly id: string;
  readonly paths: readonly IdenticonLayer[];
}

interface EmblemSpec {
  readonly id: string;
  readonly rows: readonly string[];
  readonly palette: Readonly<Record<string, string>>;
}

const K = "#18241b";

const SPECS: readonly EmblemSpec[] = [
  {
    // 0: Silver compass with crimson north needle
    id: "compass",
    rows: [
      "............",
      "...kkkkkk...",
      "..kLLSSssk..",
      ".kLddddRdsk.",
      ".kSdddrRdsk.",
      ".kSddYrddsk.",
      ".kSddwYddsk.",
      ".kSdWwdddsk.",
      ".ksdWddddsk.",
      "..kssSSssk..",
      "...kkkkkk...",
      "............",
    ],
    palette: {
      k: K,
      L: "#e3ece1",
      S: "#a8b8a8",
      s: "#687a6c",
      d: "#24352a",
      R: "#e25c43",
      r: "#b83b27",
      Y: "#f2cf4a",
      W: "#f4f7ec",
      w: "#c2cfc0",
    },
  },
  {
    // 1: Miniature oak sapling on a tuft of grass
    id: "sapling",
    rows: [
      "............",
      "....kkkk....",
      "...kLLGGk...",
      "..kLLGGGgk..",
      ".kLLGGGGggk.",
      ".kGGGGGgggk.",
      "..kggGGggk..",
      "...kkWWkk...",
      "....kWwk....",
      "..kGGWwGGk..",
      "..kkkkkkkk..",
      "............",
    ],
    palette: {
      k: K,
      L: "#a3d35d",
      G: "#69a432",
      g: "#3b752c",
      W: "#9c673b",
      w: "#6c4324",
    },
  },
  {
    // 2: Isometric 3D voxel grass block
    id: "grass",
    rows: [
      "............",
      "....kkkk....",
      "..kkLLGGkk..",
      ".kLLGGGGGGk.",
      ".kGGgGGgggk.",
      ".kdGgDdsgsk.",
      ".kDDdDDsSsk.",
      ".kDdDDDsSsk.",
      ".kDDdDDsssk.",
      "..kkDDsskk..",
      "....kkkk....",
      "............",
    ],
    palette: {
      k: K,
      L: "#a9d961",
      G: "#7fb238",
      g: "#568524",
      D: "#a46d41",
      d: "#885732",
      s: "#6b4225",
      S: "#55331c",
    },
  },
  {
    // 3: Forged steel island anchor
    id: "anchor",
    rows: [
      "............",
      "....kkkk....",
      "....kLSk....",
      "..kkkkkkkk..",
      "..kLLSSssk..",
      "....kLsk....",
      ".kk.kLsk.kk.",
      ".kLkkLskksk.",
      ".kLLkLskssk.",
      "..kkSSSSkk..",
      "....kkkk....",
      "............",
    ],
    palette: {
      k: K,
      L: "#dce7df",
      S: "#94a99d",
      s: "#5e746a",
    },
  },
  {
    // 4: Bound tome with golden emblem and cream pages
    id: "tome",
    rows: [
      "............",
      "..kkkkkkkk..",
      ".kddLLPPPPk.",
      ".kddLPPYYPk.",
      ".kddPPYWWPk.",
      ".kddPPPYYPk.",
      ".kddPPPPppk.",
      ".kddppppppk.",
      ".kdkWWWWYYk.",
      ".kdkccccYYk.",
      "..kkkkkkkk..",
      "............",
    ],
    palette: {
      k: K,
      d: "#3f2e59",
      L: "#9d7cc7",
      P: "#73549e",
      p: "#533b77",
      Y: "#efc63f",
      W: "#f5efe0",
      c: "#cfc3a5",
    },
  },
  {
    // 5: Faceted sky-cyan diamond
    id: "diamond",
    rows: [
      "............",
      "............",
      "...kkkkkk...",
      "..kLLWWCCk..",
      ".kLWWLLCCCk.",
      ".kLLCCCCCck.",
      ".kCCCCCCcck.",
      "..kCCCCcck..",
      "...kCCcck...",
      "....kcck....",
      ".....kk.....",
      "............",
    ],
    palette: {
      k: K,
      W: "#effdff",
      L: "#9ef0f0",
      C: "#4cc9d4",
      c: "#2c8da1",
    },
  },
  {
    // 6: Spotted red woodland mushroom
    id: "mushroom",
    rows: [
      "............",
      "....kkkk....",
      "..kkRRRRkk..",
      ".kRRWWRRRrk.",
      ".kRWWWRRrrk.",
      ".kRRRRrrWwk.",
      ".krrRRRRrrk.",
      "..kkCCCCkk..",
      "....kCCck...",
      "....kCCck...",
      "....kkkk....",
      "............",
    ],
    palette: {
      k: K,
      R: "#d64e3b",
      r: "#a33326",
      W: "#f7f0e2",
      w: "#ddd2be",
      C: "#ece2cd",
      c: "#c3b499",
    },
  },
  {
    // 7: Diagonal aqua pickaxe with oak handle
    id: "pickaxe",
    rows: [
      "............",
      "...kkkkk....",
      "..kLLCCCkk..",
      "..kccCLLCCk.",
      "...kkkcLCCk.",
      ".....kwkCCk.",
      "....kWwkcck.",
      "...kWwk.kk..",
      "..kWwk......",
      ".kWwk.......",
      ".kkk........",
      "............",
    ],
    palette: {
      k: K,
      L: "#a7f2ea",
      C: "#50c4c7",
      c: "#2d8994",
      W: "#ba814d",
      w: "#7c4f2a",
    },
  },
  {
    // 8: Iron-rimmed emerald and gold heater shield
    id: "shield",
    rows: [
      "............",
      "..kkkkkkkk..",
      ".kLLSSSSssk.",
      ".kLGGLLggsk.",
      ".kSGGYYggsk.",
      ".kSGGYYggsk.",
      ".kSGgggggsk.",
      "..kSggggsk..",
      "...kSggsk...",
      "....kSsk....",
      ".....kk.....",
      "............",
    ],
    palette: {
      k: K,
      L: "#e0eae0",
      S: "#9db0a1",
      s: "#66796b",
      G: "#6eb03c",
      g: "#3b762a",
      Y: "#f2cf4a",
    },
  },
  {
    // 9: Campfire flame over crossed oak logs
    id: "campfire",
    rows: [
      "............",
      ".....kk.....",
      "....kOOk....",
      "...kOAYOk...",
      "..kOAYYOOk..",
      "..kOAYWYOk..",
      "..kOAWWYOk..",
      "...kAAAYk...",
      "..kWWkkWWk..",
      ".kWWwddwWWk.",
      ".kkkkkkkkkk.",
      "............",
    ],
    palette: {
      k: K,
      O: "#df602c",
      A: "#f09934",
      Y: "#f6d452",
      W: "#b87a45",
      w: "#8a562d",
      d: "#623b1e",
    },
  },
  {
    // 10: Cut octagonal emerald crystal
    id: "emerald",
    rows: [
      "............",
      "....kkkk....",
      "...kLLGGk...",
      "..kLWWGGgk..",
      "..kLWGGGgk..",
      "..kLGGGGdk..",
      "..kGGGGGdk..",
      "..kGGggddk..",
      "..kGggdddk..",
      "...kddddk...",
      "....kkkk....",
      "............",
    ],
    palette: {
      k: K,
      W: "#eefce6",
      L: "#9de36e",
      G: "#54b848",
      g: "#338c38",
      d: "#21612d",
    },
  },
  {
    // 11: Warm brass cogwheel with steel hub
    id: "gear",
    rows: [
      "............",
      "....kkkk....",
      ".kkkLGGgkkk.",
      ".kLLGGGGggk.",
      ".kkGkSSkGkk.",
      ".kLGkSskGgk.",
      ".kGGksskggk.",
      ".kkGkddkGkk.",
      ".kggGddGddk.",
      ".kkkggddkkk.",
      "....kkkk....",
      "............",
    ],
    palette: {
      k: K,
      L: "#f6dc7a",
      G: "#d9a441",
      g: "#a8732a",
      d: "#7a4f1d",
      S: "#c2cfc3",
      s: "#7c8d80",
    },
  },
  {
    // 12: Radiant beacon star
    id: "star",
    rows: [
      "............",
      ".....kk.....",
      "....kLLk....",
      "..kkLWWLkk..",
      "..kLWWWWLk..",
      ".kLLWYYWLCk.",
      ".kCLWYYWCCk.",
      "..kCWWWWCk..",
      "..kkCWWCkk..",
      "....kCCk....",
      ".....kk.....",
      "............",
    ],
    palette: {
      k: K,
      W: "#f7fffd",
      Y: "#ffe885",
      L: "#a6f0ea",
      C: "#56bcc9",
    },
  },
  {
    // 13: Wrought-iron lantern with warm glowing core
    id: "lantern",
    rows: [
      "............",
      "....kkkk....",
      "...kS..Sk...",
      "..kkSSSSkk..",
      "..kSssssSk..",
      "..kSAAAAsk..",
      "..kSAYWYsk..",
      "..kSAYWYsk..",
      "..kSAAaask..",
      "..kSssssSk..",
      "..kkkkkkkk..",
      "............",
    ],
    palette: {
      k: K,
      S: "#94a69a",
      s: "#57695e",
      A: "#ec9b33",
      a: "#c96f24",
      Y: "#f7d95e",
      W: "#fff6cc",
    },
  },
  {
    // 14: Oak wooden chest with brass latch
    id: "chest",
    rows: [
      "............",
      "............",
      ".kkkkkkkkkk.",
      ".kLLWWWWWWk.",
      ".kWWWWWWWWk.",
      ".kkkkYYkkkk.",
      ".kWWwYYwWWk.",
      ".kWWwwwwWWk.",
      ".kwwwwwwwwk.",
      ".kkkkkkkkkk.",
      "............",
      "............",
    ],
    palette: {
      k: K,
      L: "#d79e5e",
      W: "#b3773c",
      w: "#875427",
      Y: "#f4d152",
    },
  },
  {
    // 15: Blooming cherry blossom with golden center
    id: "cherry",
    rows: [
      "............",
      "....kkkk....",
      "...kLLPPk...",
      ".kkLLPPppkk.",
      ".kLLPYYPppk.",
      ".kPPYYYYppk.",
      ".kppPYYPddk.",
      "..kkpPPdkk..",
      "...kPPddk...",
      "....kwwkk...",
      ".....kkk....",
      "............",
    ],
    palette: {
      k: K,
      L: "#fce0ec",
      P: "#eba4c3",
      p: "#d47ca4",
      d: "#ad567f",
      Y: "#f4cf52",
      w: "#6b442b",
    },
  },
];

function compile(spec: EmblemSpec): IdenticonEmblem {
  const paths: IdenticonLayer[] = [];
  for (const [ch, fill] of Object.entries(spec.palette)) {
    const d = gridPath(spec.rows.map((row) => row.replace(/./g, (c) => (c === ch ? "#" : "."))));
    if (d) paths.push({ fill, d });
  }
  return { id: spec.id, paths };
}

const CACHE: (IdenticonEmblem | undefined)[] = new Array(SPECS.length);

function getEmblem(index: number): IdenticonEmblem {
  return (CACHE[index] ??= compile(SPECS[index]));
}

export const EMBLEMS: readonly IdenticonEmblem[] = /*#__PURE__*/ SPECS.map(compile);

export function identiconEmblem(seed: string): IdenticonEmblem {
  return getEmblem(hashSeed(seed) % SPECS.length);
}
