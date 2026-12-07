import { m } from "motion/react";
import { useState } from "react";

import type { Screenshot } from "../api/types";
import { t } from "../lib/i18n";
import { fast, normal } from "../lib/motion";
import { shotTime, shotUrl } from "../lib/screenshots";

const pad = (n: number) => String(n).padStart(2, "0");

/** "Today", "Yesterday", "Oct 26", or with the year when it is not this one. */
export function dayLabel(millis: number, now = new Date()): string {
  const date = new Date(millis);
  const start = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const days = Math.round((start(now) - start(date)) / 86_400_000);
  if (days === 0) return t("今天", "Today");
  if (days === 1) return t("昨天", "Yesterday");
  const md = t(`${date.getMonth() + 1}月${date.getDate()}日`, `${["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][date.getMonth()]} ${date.getDate()}`);
  return date.getFullYear() === now.getFullYear() ? md : t(`${date.getFullYear()}年${md}`, `${md}, ${date.getFullYear()}`);
}

/** Month heading for the gallery, with year when not the current year. */
export function monthLabel(millis: number, now = new Date()): string {
  const date = new Date(millis);
  const month = t(`${date.getMonth() + 1}月`, `${["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"][date.getMonth()]}`);
  return date.getFullYear() === now.getFullYear() ? month : t(`${date.getFullYear()}年${month}`, `${month} ${date.getFullYear()}`);
}

export function clockLabel(millis: number): string {
  const date = new Date(millis);
  return `${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

/** One thumbnail; it lifts on hover and opens the viewer. */
export function ShotTile({ id, shot, index, onOpen, label }: { id: string; shot: Screenshot; index: number; onOpen: () => void; label?: string }) {
  const [loaded, setLoaded] = useState(false);
  return (
    <m.button
      type="button"
      className={`shot${loaded ? " loaded" : ""}`}
      onClick={onOpen}
      initial={{ opacity: 0, y: 8 }}
      animate={{ opacity: 1, y: 0, transition: { ...normal, delay: Math.min(index, 12) * 0.025 } }}
      whileHover={{ y: -3, transition: fast }}
      whileTap={{ y: 1, transition: fast }}
      aria-label={t(`查看截图 ${shot.name}`, `View screenshot ${shot.name}`)}
    >
      <img src={shotUrl(id, shot)} alt="" loading="lazy" decoding="async" draggable={false} onLoad={() => setLoaded(true)} />
      <span className="shot-label mono">{label ?? `${dayLabel(shotTime(shot))} ${clockLabel(shotTime(shot))}`}</span>
    </m.button>
  );
}
