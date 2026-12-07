import { AnimatePresence, m, useIsPresent } from "motion/react";
import { useEffect, useRef, useState } from "react";

import { toError } from "../api/backend";
import { Icon } from "../components/Icon";
import { clockLabel, dayLabel } from "../components/ShotTile";
import { Button } from "../components/ui";
import { formatBytes } from "../lib/format";
import { t } from "../lib/i18n";
import { EASE_OUT } from "../lib/motion";
import { shotTime, shotUrl, useShots } from "../lib/screenshots";
import { usePick, useStore, type Modal } from "../store";

/** Full-size viewer over a solid backdrop: arrows step through the day's
    pictures, the bar names and acts on the current one. */
export function ShotViewer({ id, name, back }: { id: string; name: string; back?: Modal }) {
  const s = usePick((s) => ({ instance: s.instances.find((i) => i.id === id) ?? null, open: s.open, toast: s.toast, closeModal: s.closeModal }));
  const present = useIsPresent();
  const shots = useShots((st) => st.lists[id]) ?? [];
  const index = shots.findIndex((shot) => shot.name === name);
  const shot = index >= 0 ? shots[index] : null;
  const [full, setFull] = useState<string | null>(null);
  const [confirm, setConfirm] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const [direction, setDirection] = useState(0);

  const go = (delta: number) => {
    const next = shots[index + delta];
    if (!next) return;
    setDirection(delta);
    setConfirm(false);
    useStore.setState({ modal: { kind: "shot", id, name: next.name, back } });
  };
  const goRef = useRef(go);
  goRef.current = go;

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "ArrowLeft") {
        e.preventDefault();
        goRef.current(-1);
      } else if (e.key === "ArrowRight") {
        e.preventDefault();
        goRef.current(1);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  if (!shot) return null;
  const remove = async () => {
    if (deleting) return;
    if (!confirm) {
      setConfirm(true);
      return;
    }
    const next = shots[index + 1] ?? shots[index - 1] ?? null;
    setDeleting(true);
    try {
      await useShots.getState().recycle(id, shot.name);
      s.toast(t("截图已移入回收站", "Screenshot moved to the recycle bin"), "success");
      if (next) {
        setConfirm(false);
        useStore.setState({ modal: { kind: "shot", id, name: next.name, back } });
      } else s.closeModal();
    } catch (error) {
      s.toast(toError(error).message, "error");
    } finally {
      setDeleting(false);
    }
  };
  const taken = shotTime(shot);

  return (
    <m.div className="overlay-root viewer" initial="initial" animate="animate" exit="exit" style={present ? undefined : { pointerEvents: "none" }}>
      <m.div className="viewer-backdrop" onClick={s.closeModal} variants={{ initial: { opacity: 0 }, animate: { opacity: 1, transition: { duration: 0.2 } }, exit: { opacity: 0, transition: { duration: 0.16 } } }} />
      <m.figure
        className="viewer-frame"
        variants={{
          initial: { opacity: 0, scale: 0.97, y: 10 },
          animate: { opacity: 1, scale: 1, y: 0, transition: { duration: 0.26, ease: EASE_OUT } },
          exit: { opacity: 0, scale: 0.98, transition: { duration: 0.14 } },
        }}
      >
        <div className="viewer-stage">
          <AnimatePresence initial={false} custom={direction} mode="popLayout">
            <m.div
              key={shot.name}
              className="viewer-picture"
              custom={direction}
              initial={{ opacity: 0, x: direction * 40 }}
              animate={{ opacity: 1, x: 0, transition: { duration: 0.24, ease: EASE_OUT } }}
              exit={{ opacity: 0, x: direction * -40, transition: { duration: 0.14 } }}
            >
              {/* The cached thumbnail shows at once; the full picture covers it when decoded. */}
              <img className="viewer-thumb" src={shotUrl(id, shot)} alt="" draggable={false} />
              <img
                className={`viewer-full${full === shot.name ? " ready" : ""}`}
                src={shotUrl(id, shot, true)}
                alt={shot.name}
                draggable={false}
                decoding="async"
                onLoad={() => setFull(shot.name)}
              />
            </m.div>
          </AnimatePresence>
          <button type="button" className="viewer-nav prev" disabled={index <= 0} onClick={() => go(-1)} aria-label={t("上一张", "Previous")}>
            <Icon name="chevronLeft" />
          </button>
          <button type="button" className="viewer-nav next" disabled={index >= shots.length - 1} onClick={() => go(1)} aria-label={t("下一张", "Next")}>
            <Icon name="chevronRight" />
          </button>
        </div>
        <figcaption className="viewer-bar">
          <div className="col gap-2">
            <span className="viewer-title truncate">
              {s.instance?.name ?? t("截图", "Screenshots")} · {dayLabel(taken)} {clockLabel(taken)}
            </span>
            <span className="viewer-meta mono truncate">
              {index + 1} / {shots.length} · {formatBytes(shot.bytes)} · {shot.name}
            </span>
          </div>
          <div className="spacer" />
          <Button size="sm" variant="hero" icon="external" onClick={() => void s.open({ kind: "screenshot", id, name: shot.name })}>
            {t("用系统应用打开", "Open with system app")}
          </Button>
          <Button size="sm" variant="hero" icon="folder" aria-label={t("打开截图文件夹", "Open the screenshots folder")} title={t("打开截图文件夹", "Open the screenshots folder")} onClick={() => void s.open({ kind: "screenshotsDir", id })} />
          <Button size="sm" variant={confirm ? "danger" : "hero"} icon="trash" busy={deleting} onClick={() => void remove()} onBlur={() => setConfirm(false)}>
            {confirm ? t("确认删除", "Confirm delete") : t("删除", "Delete")}
          </Button>
          <Button size="sm" variant="hero" icon="close" aria-label={t("关闭", "Close")} onClick={s.closeModal} />
        </figcaption>
      </m.figure>
    </m.div>
  );
}
