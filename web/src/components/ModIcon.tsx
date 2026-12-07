import { useState } from "react";

import { safeHttpsUrl } from "../lib/sanitize";
import { Identicon } from "./ui";
import { Icon, type IconName } from "./Icon";

const SAFE_DATA_IMAGE = /^data:image\/(?:png|jpeg);base64,[A-Za-z0-9+/]+=*$/;

function safeIconSrc(src?: string | null): string | null {
  if (!src) return null;
  if (SAFE_DATA_IMAGE.test(src)) return src;
  // Allow bundled SVG data URIs only in non-Tauri browser preview/mock mode.
  if (typeof window !== "undefined" && !("__TAURI_INTERNALS__" in window) && src.startsWith("data:image/svg+xml")) {
    return src;
  }
  return safeHttpsUrl(src);
}

/** A project's own icon (from Modrinth, or from inside the file). Without
    one, `glyph` shows what kind of thing it is, rather than a pattern that
    could pass for a real icon; without a glyph, the pixel identicon. Small
    icons are pixel art and are scaled without blurring. */
export function ModIcon({ src, seed, size = 32, glyph }: { src?: string | null; seed: string; size?: number; glyph?: IconName }) {
  const safeSrc = safeIconSrc(src);
  const [failed, setFailed] = useState<string | null>(null);
  const [pixelArt, setPixelArt] = useState(false);
  if (!safeSrc || failed === safeSrc) {
    if (!glyph) return <Identicon seed={seed} size={size} />;
    return (
      <span className={`content-glyph ${glyph}`} style={{ width: size, height: size }} aria-hidden>
        <Icon name={glyph} size={size >= 56 ? 32 : 16} />
      </span>
    );
  }
  return (
    <img
      className={`mod-icon${pixelArt ? " pixelated" : ""}`}
      src={safeSrc}
      alt=""
      width={size}
      height={size}
      loading="lazy"
      decoding="async"
      referrerPolicy="no-referrer"
      draggable={false}
      onLoad={(e) => setPixelArt(e.currentTarget.naturalWidth > 0 && e.currentTarget.naturalWidth <= 32)}
      onError={() => setFailed(safeSrc)}
    />
  );
}
