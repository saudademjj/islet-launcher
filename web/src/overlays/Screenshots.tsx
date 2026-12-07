import type { Instance, Screenshot } from "../api/types";
import { Icon } from "../components/Icon";
import { ShotTile, monthLabel } from "../components/ShotTile";
import { Button, Empty } from "../components/ui";
import { formatBytes } from "../lib/format";
import { t } from "../lib/i18n";
import { shotTime, useScreenshots } from "../lib/screenshots";
import { usePick } from "../store";

export { ShotTile, clockLabel, dayLabel } from "../components/ShotTile";

/** The instance's screenshots by month, newest first. */
export function ScreenshotsTab({ instance }: { instance: Instance }) {
  const s = usePick((s) => ({ open: s.open, openModal: s.openModal, modal: s.modal }));
  const shots = useScreenshots(instance);
  const total = shots?.reduce((sum, shot) => sum + shot.bytes, 0) ?? 0;
  const months: { label: string; shots: Screenshot[] }[] = [];
  for (const shot of shots ?? []) {
    const label = monthLabel(shotTime(shot));
    const last = months[months.length - 1];
    if (last?.label === label) last.shots.push(shot);
    else months.push({ label, shots: [shot] });
  }
  // The viewer returns to this tab when it closes.
  const back = s.modal?.kind === "manage" ? s.modal : undefined;
  let index = 0;
  return (
    <div className="manage-scroll">
      <div className="pane-head">
        <div className="col gap-4">
          <div className="section-label">
            {t("截图", "Screenshots")}
            {shots && shots.length > 0 && (
              <span className="mono faint">
                {shots.length}{t(" 张 · ", " screenshots · ")}{formatBytes(total)}
              </span>
            )}
          </div>
          <span className="pane-hint">{t("游戏内按 F2 截图，删除后会移入回收站。", "Press F2 in game; deleted screenshots go to the recycle bin.")}</span>
        </div>
        <div className="spacer" />
        <Button size="sm" variant="ghost" icon="folder" onClick={() => void s.open({ kind: "screenshotsDir", id: instance.id })}>
          {t("截图文件夹", "Screenshots folder")}
        </Button>
      </div>
      {shots == null ? (
        <div className="saves-empty muted">
          <span className="spinner" />{t(" 正在读取截图…", " Loading screenshots…")}
        </div>
      ) : shots.length === 0 ? (
        <Empty
          art={
            <span className="empty-pixel">
              <Icon name="camera" size={48} />
            </span>
          }
          title={t("还没有截图", "No screenshots yet")}
        >
          {t("游戏里按 F2 截图", "Press F2 in game")}
        </Empty>
      ) : (
        months.map((month) => (
          <section key={month.label} className="shot-day">
            <div className="shot-day-label">
              {month.label}
              <span className="mono faint">{month.shots.length}{t(" 张", " screenshots")}</span>
            </div>
            <div className="shot-grid">
              {month.shots.map((shot) => (
                <ShotTile key={shot.name} id={instance.id} shot={shot} index={index++} onOpen={() => s.openModal({ kind: "shot", id: instance.id, name: shot.name, back })} />
              ))}
            </div>
          </section>
        ))
      )}
    </div>
  );
}
