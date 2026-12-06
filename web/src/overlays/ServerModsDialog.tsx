import { Modal } from "../components/overlay";
import { Button, Notice } from "../components/ui";
import type { ServerModCheck } from "../api/types";
import { usePick, useStore } from "../store";
import { t } from "../lib/i18n";

/** Before joining a server made with Islet: the mods it runs that this
    world lacks, fetched in one go so the server doesn't turn the player away. */
export function ServerModsDialog({ id, address, check }: { id: string; address: string; check: ServerModCheck }) {
  const s = usePick((s) => ({
    fileBusy: s.fileBusy,
    closeModal: s.closeModal,
    fileOperation: s.fileOperation,
    launchInstance: s.launchInstance,
  }));
  const join = () => {
    s.closeModal();
    void s.launchInstance(id, undefined, address, true);
  };
  const fix = () => {
    if (s.fileBusy) return;
    s.closeModal();
    useStore.setState({ joinAfterFix: { id, address } });
    void s.fileOperation(id, { kind: "fixServerMods", address });
  };
  const shown = check.missing.slice(0, 12);
  return (
    <Modal
      title={t("服务器模组不匹配", "Server mods do not match")}
      subtitle={check.server || address}
      onClose={s.closeModal}
      footer={
        <>
          <Button variant="ghost" onClick={s.closeModal}>
            {t("取消", "Cancel")}
          </Button>
          <Button onClick={join}>{t("仍然进入", "Join anyway")}</Button>
          {check.fixable && (
            <Button variant="primary" icon="download" disabled={s.fileBusy} onClick={fix}>
              {t("补齐模组后进入", "Get the mods and join")}
            </Button>
          )}
        </>
      }
    >
      <div className="col gap-16">
        <span className="field-hint">
          {t(
            `缺少 ${check.missing.length} 个模组${check.outdated.length ? `，${check.outdated.length} 个版本过旧` : ""}`,
            `Missing ${check.missing.length} mod(s)${check.outdated.length ? `, ${check.outdated.length} outdated` : ""}`,
          )}
        </span>
        <div className="list" style={{ maxHeight: 240, overflowY: "auto" }}>
          {shown.map((m) => (
            <div key={m.sha1} className="list-row">
              <span className="mono truncate" style={{ flex: 1 }}>
                {m.file}
              </span>
              <span className={`field-hint${m.url ? "" : " bad"}`}>{m.url ? t("可下载", "Downloadable") : t("需要整合包", "Needs the pack")}</span>
            </div>
          ))}
          {check.missing.length > shown.length && <div className="list-row field-hint">{t(`还有 ${check.missing.length - shown.length} 个…`, `${check.missing.length - shown.length} more…`)}</div>}
        </div>
        {!check.fixable && (
          <Notice tone="warn" title={t("部分模组无法自动下载", "Cannot download all mods automatically")}>
            {t("请使用最新整合包更新。", "Update with the latest modpack.")}
          </Notice>
        )}
      </div>
    </Modal>
  );
}
