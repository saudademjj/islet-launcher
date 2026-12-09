import { useEffect, useState } from "react";

import { call } from "../api/backend";
import type { Cape, Snapshot } from "../api/types";
import { Modal } from "../components/overlay";
import { PlayerFace } from "../components/PlayerFace";
import { SkinModel } from "../components/SkinModel";
import { Button, Field, Segmented } from "../components/ui";
import { usePick, useStore } from "../store";
import { t } from "../lib/i18n";
import { cssBackgroundUrl } from "../lib/sanitize";

/** Changing the skin and owned capes for a Microsoft account via official Minecraft APIs. */
export function SkinDialog({ accountId }: { accountId: string }) {
  const s = usePick((s) => ({
    account: s.accounts.find((a) => a.id === accountId) ?? null,
    closeModal: s.closeModal,
    toast: s.toast,
    toastError: s.toastError,
    chooseFiles: s.chooseFiles,
  }));
  const [slim, setSlim] = useState(s.account?.skinSlim ?? false);
  const [capes, setCapes] = useState<Cape[] | null>(null);
  const [busy, setBusy] = useState<string | null>(null);

  useEffect(() => {
    let live = true;
    call<Cape[]>("account_capes", { id: accountId }).then(
      (list) => live && setCapes(list),
      () => live && setCapes([]),
    );
    return () => {
      live = false;
    };
  }, [accountId]);

  if (!s.account) return null;
  const run = async (what: string, task: () => Promise<unknown>, done: string) => {
    setBusy(what);
    try {
      if (await task() !== false) s.toast(done, "success");
    } catch (e) {
      s.toastError(e);
    }
    setBusy(null);
  };
  const changeSkin = (path: string | null) =>
    run(path ? "upload" : "reset", async () => {
      const snapshot = await call<Snapshot | null>("change_skin", { id: accountId, path, slim });
      if (!snapshot) return false;
      useStore.getState().applySnapshot(snapshot);
    }, path ? t("皮肤已更新", "Skin updated") : t("已恢复默认皮肤", "Default skin restored"));
  const setCape = (cape: string | null) =>
    run(`cape:${cape ?? ""}`, async () => {
      await call("set_cape", { id: accountId, cape });
      setCapes((list) => list?.map((c) => ({ ...c, state: c.id === cape ? "ACTIVE" : "INACTIVE" })) ?? null);
    }, cape ? t("披风已更换", "Cape changed") : t("已隐藏披风", "Cape hidden"));

  return (
    <Modal title={t("皮肤与披风", "Skin & cape")} subtitle={s.account.username} onClose={s.closeModal}>
      <div className="skin-dialog">
        <div className="skin-preview">{s.account.skinUrl ? <SkinModel skinUrl={s.account.skinUrl} slim={slim} capeUrl={capes?.find((c) => c.state === "ACTIVE")?.url} /> : <PlayerFace account={s.account} size={80} />}</div>
        <div className="col gap-16 fill">
          <Field label={t("手臂粗细", "Arm width")}>
            <div>
              <Segmented
                value={slim ? "slim" : "classic"}
                options={[
                  { value: "classic", label: t("标准（4 像素）", "Classic (4 px)") },
                  { value: "slim", label: t("纤细（3 像素）", "Slim (3 px)") },
                ]}
                onChange={(v) => setSlim(v === "slim")}
              />
            </div>
          </Field>
          <div className="row" style={{ flexWrap: "wrap" }}>
            <Button
              variant="primary"
              icon="image"
              busy={busy === "upload"}
              disabled={busy != null}
              onClick={async () => {
                const [path] = await s.chooseFiles("skin");
                if (path) void changeSkin(path);
              }}
            >
              {t("选择皮肤图片…", "Select skin image…")}
            </Button>
            <Button busy={busy === "reset"} disabled={busy != null} onClick={() => void changeSkin(null)}>
              {t("恢复默认", "Reset")}
            </Button>
          </div>
          <Field label={t("披风", "Cape")}>
            {capes == null ? (
              <span className="muted">
                <span className="spinner" />{t(" 正在读取…", " Loading…")}
              </span>
            ) : capes.length === 0 ? (
              <span className="muted">{t("暂无披风", "No capes")}</span>
            ) : (
              <div className="capes">
                <button type="button" className="cape" aria-pressed={!capes.some((c) => c.state === "ACTIVE")} disabled={busy != null} onClick={() => void setCape(null)}>
                  <span className="cape-art none" />
                  {t("不显示", "None")}
                </button>
                {capes.map((cape) => (
                  <button key={cape.id} type="button" className="cape" aria-pressed={cape.state === "ACTIVE"} disabled={busy != null} onClick={() => void setCape(cape.id)}>
                    <span className="cape-art" style={{ backgroundImage: cssBackgroundUrl(cape.url, true) }} />
                    {cape.alias || t("披风", "Cape")}
                  </button>
                ))}
              </div>
            )}
          </Field>
        </div>
      </div>
    </Modal>
  );
}
