import { useEffect, useRef, useState } from "react";

import { call } from "../../api/backend";
import type { Cleanup, StorageUsage } from "../../api/types";
import { Button } from "../../components/ui";
import { formatBytes } from "../../lib/format";
import { t } from "../../lib/i18n";
import { usePick, anyBusy } from "../../store";
import { Section } from "./shared";

/** What the launcher keeps on disk, and what can go: everything cleaned
    here is downloaded or rebuilt again when needed. */
export function StorageSection() {
  const s = usePick((s) => ({ fileBusy: anyBusy(s), filesChanged: s.filesChanged, fileOperation: s.fileOperation, openModal: s.openModal, open: s.open, openRecycle: s.openRecycle }));
  const [usage, setUsage] = useState<StorageUsage | null>(null);
  const [measuring, setMeasuring] = useState(false);
  const mountedRef = useRef(true);
  const measuringRef = useRef(false);
  const hasUsageRef = useRef(false);
  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);
  const measure = () => {
    if (measuringRef.current) return;
    measuringRef.current = true;
    setMeasuring(true);
    call<StorageUsage>("storage_usage")
      .then((result) => {
        if (!mountedRef.current) return;
        hasUsageRef.current = true;
        setUsage(result);
      })
      .catch(() => {
        if (!mountedRef.current) return;
        hasUsageRef.current = false;
        setUsage(null);
      })
      .finally(() => {
        measuringRef.current = false;
        if (mountedRef.current) setMeasuring(false);
      });
  };
  // Measuring walks every file, so it waits to be asked; after a cleanup it
  // measures again by itself.
  useEffect(() => {
    if (hasUsageRef.current) measure();
  }, [s.filesChanged]);
  const clean = (target: Cleanup) => void s.fileOperation(null, { kind: "clean", target });
  const rows: { label: string; bytes: number; hint?: string; action?: React.ReactNode }[] = usage
    ? [
        { label: t("世界", "Worlds"), bytes: usage.worlds },
        { label: t("游戏资源", "Game assets"), bytes: usage.assets },
        { label: t("运行库", "Libraries"), bytes: usage.libraries },
        {
          label: t("版本文件", "Version files"),
          bytes: usage.versions,
          hint: usage.unusedVersions.length ? t(`未使用：${usage.unusedVersions.slice(0, 4).join("、")}${usage.unusedVersions.length > 4 ? " …" : ""}`, `Unused: ${usage.unusedVersions.slice(0, 4).join(", ")}${usage.unusedVersions.length > 4 ? " …" : ""}`) : undefined,
          action: usage.unusedVersions.length > 0 && (
            <Button size="sm" disabled={s.fileBusy} onClick={() => clean({ kind: "unusedVersions" })}>
              {t("清理 ", "Free ")}{formatBytes(usage.unusedVersionsBytes)}
            </Button>
          ),
        },
        {
          label: t("回收站", "Recycle bin"),
          bytes: usage.recycle,
          action: (
            <Button size="sm" disabled={usage.recycle === 0} onClick={() => void s.openRecycle()}>
              {t("查看", "View")}
            </Button>
          ),
        },
        {
          label: t("备份", "Backups"),
          bytes: usage.backups,
          action: (
            <Button size="sm" icon="folder" onClick={() => void s.open({ kind: "dataDir" })}>
              {t("打开", "Open")}
            </Button>
          ),
        },
        {
          label: t("截图缩略图", "Screenshot thumbnails"),
          bytes: usage.thumbnails,
          action: usage.thumbnails > 0 && (
            <Button size="sm" disabled={s.fileBusy} onClick={() => clean({ kind: "thumbnails" })}>
              {t("清理", "Clean")}
            </Button>
          ),
        },
        {
          label: t("启动器日志", "Launcher logs"),
          bytes: usage.logs,
          action: (
            <Button size="sm" disabled={s.fileBusy} onClick={() => clean({ kind: "oldLogs" })}>
              {t("清理", "Clean")}
            </Button>
          ),
        },
      ]
    : [];
  const total = usage ? usage.worlds + usage.assets + usage.libraries + usage.versions + usage.recycle + usage.backups + usage.thumbnails + usage.logs + usage.java.reduce((sum, j) => sum + j.bytes, 0) : 0;
  return (
    <Section id="storage" icon="disk" title={t("存储", "Storage")}>
      {!usage ? (
        <div className="row">
          <span className="muted" style={{ flex: 1 }}>
            {t("磁盘占用", "Disk usage")}
          </span>
          <Button icon="disk" busy={measuring} onClick={measure}>
            {t("统计", "Measure")}
          </Button>
        </div>
      ) : (
        <>
          <div className="storage-total">
            <span className="fact-number">{formatBytes(total)}</span>
            <span className="muted">{t("总计", "Total")}</span>
            <span className="spacer" />
            <Button size="sm" variant="ghost" icon="refresh" busy={measuring} onClick={measure}>
              {t("重新统计", "Measure again")}
            </Button>
          </div>
          <div className="storage-bar" aria-hidden>
            {rows.map((row) => (
              <span key={row.label} style={{ flexGrow: Math.max(row.bytes, 1) }} title={`${row.label} ${formatBytes(row.bytes)}`} />
            ))}
          </div>
          <div className="list">
            {rows.map((row) => (
              <div key={row.label} className="list-row storage-row">
                <div className="col fill gap-2">
                  <span style={{ fontWeight: 600 }}>{row.label}</span>
                  {row.hint && (
                    <span className="faint truncate" style={{ fontSize: "var(--text-xs)" }}>
                      {row.hint}
                    </span>
                  )}
                </div>
                <span className="mono">{formatBytes(row.bytes)}</span>
                {row.action}
              </div>
            ))}
            {usage.java.map((java) => (
              <div key={java.path} className="list-row storage-row">
                <div className="col fill gap-2">
                  <span style={{ fontWeight: 600 }}>Java {java.major}</span>
                  <span className="faint truncate" style={{ fontSize: "var(--text-xs)" }} title={java.path}>
                    {java.unused ? t("未使用", "Unused") : t("使用中", "In use")}
                  </span>
                </div>
                <span className="mono">{formatBytes(java.bytes)}</span>
                {java.unused && (
                  <Button size="sm" disabled={s.fileBusy} onClick={() => clean({ kind: "java", path: java.path })}>
                    {t("删除", "Delete")}
                  </Button>
                )}
              </div>
            ))}
          </div>
        </>
      )}
    </Section>
  );
}
