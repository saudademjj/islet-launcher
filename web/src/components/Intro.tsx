import { useEffect, useMemo, useRef, useState, type CSSProperties } from "react";

import { BrandMark, Celestial, Clouds, PX } from "./Pixel";

// The intro, in milliseconds from the first frame the window shows: the
// lighthouse island emblem settles under drifting clouds and sun rays,
// the name fills in, then the whole screen breaks into squares that shrink
// away over the launcher.

const U = PX * 2;
const B = U * 8;
const CELL = 60;

const LANDED = 520;
const LEAVE_AT = 1950;
const LEAVE = 760;

const RAYS = Array.from({ length: 8 }, (_, i) => {
  const angle = (i / 8) * Math.PI * 2;
  return { x: Math.round(Math.cos(angle) * 1.25 * B), y: Math.round(Math.sin(angle) * 1.25 * B) };
});

const at = (ms: number) => ({ "--d": `${ms}ms` }) as CSSProperties;

/** Squares covering the window, each with when it shrinks away: nearest
    the middle first, with a little scatter so the edge breaks unevenly. */
function mosaic() {
  const cols = Math.ceil(window.innerWidth / CELL);
  const rows = Math.ceil(window.innerHeight / CELL);
  const cx = (cols - 1) / 2;
  const cy = (rows - 1) / 2;
  const far = Math.hypot(cx, cy) || 1;
  const delays = Array.from({ length: cols * rows }, (_, i) => {
    const x = i % cols;
    const y = Math.floor(i / cols);
    const scatter = ((x * 73 + y * 151) % 7) * 10;
    return Math.round(60 + (Math.hypot(x - cx, y - cy) / far) * 360 + scatter);
  });
  return { cols, delays, sky: Math.ceil(window.innerWidth / (PX * 4)) + 24 };
}

/** Plays once over the launcher at start; any click or key skips ahead. */
export function Intro({ onDone }: { onDone(): void }) {
  const [phase, setPhase] = useState<"wait" | "play" | "leave">("wait");
  const done = useRef(onDone);
  done.current = onDone;
  const grid = useMemo(mosaic, []);

  useEffect(() => {
    const start = () => setPhase((p) => (p === "wait" ? "play" : p));
    const frame = requestAnimationFrame(start);
    const timer = window.setTimeout(start, 1500);
    return () => {
      cancelAnimationFrame(frame);
      window.clearTimeout(timer);
    };
  }, []);

  useEffect(() => {
    if (phase === "wait") return;
    const timer = window.setTimeout(() => (phase === "play" ? setPhase("leave") : done.current()), phase === "play" ? LEAVE_AT : LEAVE);
    return () => window.clearTimeout(timer);
  }, [phase]);

  useEffect(() => {
    if (phase === "leave") return;
    const skip = (e: Event) => {
      e.preventDefault();
      e.stopPropagation();
      setPhase("leave");
    };
    window.addEventListener("keydown", skip, true);
    window.addEventListener("pointerdown", skip, true);
    return () => {
      window.removeEventListener("keydown", skip, true);
      window.removeEventListener("pointerdown", skip, true);
    };
  }, [phase]);

  return (
    <div className={`intro ${phase}`} aria-hidden>
      <div className="intro-cells" style={{ gridTemplateColumns: `repeat(${grid.cols}, ${CELL}px)`, gridAutoRows: CELL }}>
        {grid.delays.map((delay, i) => (
          <i key={i} style={at(delay)} />
        ))}
      </div>
      <Clouds seed="islet-intro" cols={grid.sky} rows={14} unit={PX} className="intro-sky" />
      <div className="intro-stage" style={{ "--u": `${U}px`, "--b": `${B}px` } as CSSProperties}>
        <div className="intro-scene" style={{ width: 96, height: 96, ...at(LANDED) }}>
          <div className="intro-sun" style={{ left: 88, top: -64, ...at(560) }}>
            {RAYS.map((ray, i) => (
              <i key={i} className="intro-ray" style={{ "--x": `${ray.x}px`, "--y": `${ray.y}px`, ...at(1150) } as CSSProperties} />
            ))}
            <Celestial night={false} unit={PX} />
          </div>
          <div className="intro-block" style={{ left: 0, top: 0, ...at(120) }}>
            <BrandMark size={96} />
          </div>
        </div>
        <div className="intro-word">
          <span className="intro-han">
            <span style={at(800)}>草</span>
            <span style={at(880)}>岛</span>
          </span>
          <i className="intro-bar" style={at(1000)} />
          <span className="intro-latin">
            {"ISLET".split("").map((letter, i) => (
              <span key={i} style={at(1050 + i * 50)}>
                {letter}
              </span>
            ))}
          </span>
        </div>
      </div>
    </div>
  );
}
