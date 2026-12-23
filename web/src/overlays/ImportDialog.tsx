import { useEffect, useRef, useState } from "react";

import { call } from "../api/backend";
import type { ImportCandidate } from "../api/types";
import { Icon } from "../components/Icon";
import { Modal } from "../components/overlay";
import { Button, Empty } from "../components/ui";
import { loaderLabel } from "../lib/format";
import { usePick, IMPORT_PACK, isBusy } from "../store";
import { t } from "../lib/i18n";

const KIND_LABEL: Record<string, string> = { official: t("官方启动器", "Official launcher"), isolated: t("版本隔离", "Isolated version"), prism: "Prism / MultiMC" };

/** Bringing games in: a modpack file, or games another launcher already has
    (the official launcher, HMCL, PCL, Prism). Nothing is moved; saves, mods
    and settings are copied into a new world. */
export function ImportDialog() {
  const s = usePick((s) => ({ fileBusy: isBusy(s, IMPORT_PACK), importing: IMPORT_PACK in s.operations, importOk: s.operationResults[IMPORT_PACK], closeModal: s.closeModal, chooseFiles: s.chooseFiles, fileOperation: s.fileOperation }));
  const [known, setKnown] = useState<[string, string][]>([]);
  const [folder, setFolder] = useState<string | null>(null);
  const [found, setFound] = useState<ImportCandidate[] | null>(null);
  const [scanning, setScanning] = useState(false);
  const [imported, setImported] = useState<string[]>([]);
  const [pending, setPending] = useState<string | null>(null);
  const mountedRef = useRef(true);
  const scanSeqRef = useRef(0);

  useEffect(() => {
    mountedRef.current = true;
    call<[string, string][]>("known_game_dirs").then(
      (list) => mountedRef.current && setKnown(list),
      () => mountedRef.current && setKnown([]),
    );
    return () => {
      mountedRef.current = false;
    };
  }, []);

  // An import finished: mark it done (a failure was already shown).
  useEffect(() => {
    if (!pending || s.importing) return;
    if (s.importOk) setImported((list) => [...list, pending]);
    setPending(null);
  }, [s.importing]);

  const scan = async (path: string) => {
    const seq = ++scanSeqRef.current;
    setFolder(path);
    setScanning(true);
    setFound(null);
    try {
      const results = await call<ImportCandidate[]>("scan_games", { path });
      if (!mountedRef.current || scanSeqRef.current !== seq) return;
      setFound(results);
    } catch {
      if (!mountedRef.current || scanSeqRef.current !== seq) return;
      setFound([]);
    }
    if (mountedRef.current && scanSeqRef.current === seq) setScanning(false);
  };

  return (
    <Modal title={t("导入", "Import")} onClose={s.closeModal}>
      <div className="import-dialog">
        <section className="import-section">
          <div className="section-label">{t("整合包", "Modpack")}</div>
          <div className="row">
            <span className="muted mono" style={{ flex: 1 }}>
              .mrpack / .zip
            </span>
            <Button
              icon="archive"
              disabled={s.fileBusy}
              onClick={async () => {
                const [path] = await s.chooseFiles("pack");
                if (path) {
                  void s.fileOperation(null, { kind: "importPack", path });
                  s.closeModal();
                }
              }}
            >
              {t("选择整合包", "Select modpack")}
            </Button>
          </div>
        </section>

        <section className="import-section">
          <div className="section-label">{t("其他启动器的游戏", "Other launchers")}</div>
          <div className="row" style={{ flexWrap: "wrap" }}>
            {known.map(([label, path]) => (
              <button key={path} type="button" className="filter-chip" aria-pressed={folder === path} title={path} onClick={() => void scan(path)}>
                {label}
              </button>
            ))}
            <Button
              size="sm"
              icon="folder"
              onClick={async () => {
                const [path] = await s.chooseFiles("gameDir");
                if (path) void scan(path);
              }}
            >
              {t("选择文件夹…", "Select folder…")}
            </Button>
          </div>
          {folder && (
            <div className="mono faint truncate" style={{ fontSize: "var(--text-xs)" }} title={folder}>
              {folder}
            </div>
          )}
          {scanning ? (
            <div className="saves-empty muted">
              <span className="spinner" />{t(" 正在扫描…", " Scanning…")}
            </div>
          ) : found == null ? null : found.length === 0 ? (
            <Empty icon="search" title={t("未找到游戏版本", "No game versions found")} />
          ) : (
            <div className="list">
              {found.map((game) => {
                const done = imported.includes(game.source);
                return (
                  <div key={game.source} className="list-row">
                    <Icon name="block" />
                    <div className="col fill gap-2">
                      <span className="truncate" style={{ fontWeight: 650 }}>
                        {game.name}
                      </span>
                      <span className="faint truncate" style={{ fontSize: "var(--text-xs)" }}>
                        <span className="mono">{game.versionId}</span> · {loaderLabel(game.loader)}
                        {game.loaderVersion ? ` ${game.loaderVersion}` : ""} · {KIND_LABEL[game.kind] ?? game.kind} · {game.saves}{t(" 个存档", " saves")}
                        {game.loader !== "vanilla" ? t(` · ${game.mods} 个模组`, ` · ${game.mods} mods`) : ""}
                      </span>
                    </div>
                    {done ? (
                      <span className="pill-accent">
                        <Icon name="check" />{t(" 已导入", " Imported")}
                      </span>
                    ) : (
                      <Button
                        size="sm"
                        variant="go"
                        icon="download"
                        busy={pending === game.source}
                        disabled={s.fileBusy}
                        onClick={() => {
                          setPending(game.source);
                          void s.fileOperation(null, { kind: "importGame", source: game.source });
                        }}
                      >
                        {t("导入", "Import")}
                      </Button>
                    )}
                  </div>
                );
              })}
            </div>
          )}
        </section>
      </div>
    </Modal>
  );
}
