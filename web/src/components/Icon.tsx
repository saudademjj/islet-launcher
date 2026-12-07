import { GLYPH_ALIASES, GLYPHS, type GlyphKey, type GlyphName } from "../lib/glyphs";
import { SCENE_PX, SMALL_PX, TYPE_PX } from "../lib/pixelScale";

export type IconName = GlyphName;

/** A 16x16 pixel icon at one of three sizes: 16 beside text (one pixel per
    pixel-font pixel), 32 in tiles and empty states, 48 at the scenery pixel.
    Each is snapped to whole device pixels. */
export function Icon({ name, size = 16, className }: { name: IconName; size?: 16 | 32 | 48; className?: string }) {
  const key: GlyphKey = name in GLYPH_ALIASES ? GLYPH_ALIASES[name as keyof typeof GLYPH_ALIASES] : (name as GlyphKey);
  const [ink, tone] = GLYPHS[key];
  const px = 16 * (size === 16 ? TYPE_PX : size === 32 ? SMALL_PX : SCENE_PX);
  return (
    <svg
      className={`icon${className ? ` ${className}` : ""}`}
      width={px}
      height={px}
      viewBox="0 0 16 16"
      shapeRendering="crispEdges"
      fill="currentColor"
      aria-hidden
    >
      {tone && <path className="icon-tone" d={tone} />}
      <path d={ink} />
    </svg>
  );
}
