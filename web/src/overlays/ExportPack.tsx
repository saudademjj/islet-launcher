import { useState } from "react";

import type { ExportOptions } from "../api/types";
import { Modal } from "../components/overlay";
import { Button, Field, Input, Segmented, Switch } from "../components/ui";
import { usePick, isBusy } from "../store";
import { t } from "../lib/i18n";

/** A world as a Modrinth or CurseForge pack: name it, choose what rides
 *  along, save it. */
export function ExportPack({ id }: { id: string }) {
  const s = usePick((s) => ({
    instance: s.instances.find((i) => i.id === id) ?? null,
    fileBusy: isBusy(s, id),
    openModal: s.openModal,
    chooseSavePath: s.chooseSavePath,
    fileOperation: s.fileOperation,
    curseforgeConfigured: Boolean(s.settings.curseforgeKey.trim() || s.appInfo.curseforgeConfigured),
  }));
  const [options, setOptions] = useState<ExportOptions>({
    name: s.instance?.name ?? "",
    version: "1.0.0",
    summary: "",
    format: "mrpack",
    options: false,
    servers: false,
    saves: false,
  });
  if (!s.instance) return null;
  const set = (patch: Partial<ExportOptions>) => setOptions({ ...options, ...patch });
  const back = () => s.openModal({ kind: "manage", id, tab: "tools" });
  const cf = options.format === "curseforge";
  const extension = cf ? "zip" : "mrpack";
  const notInstalled = s.instance.loader !== "vanilla" && !s.instance.loaderVersion;
  const toggles: { key: "options" | "servers" | "saves"; label: string }[] = [
    { key: "options", label: t("游戏设置", "Game settings") },
    { key: "servers", label: t("服务器列表", "Server list") },
    { key: "saves", label: t("存档", "Saves") },
  ];
  return (
    <Modal
      title={t("导出为整合包", "Export as modpack")}
      subtitle={`${s.instance.name} · ${s.instance.versionId}`}
      onClose={back}
      footer={
        <>
          <Button variant="ghost" onClick={back}>
            {t("取消", "Cancel")}
          </Button>
          <Button
            variant="primary"
            icon="external"
            disabled={s.fileBusy || notInstalled || !options.name.trim()}
            onClick={async () => {
              const base = `${options.name.trim()}-${options.version.trim() || "1.0.0"}`.replace(/[\\/:*?"<>|]/g, "_");
              const destination = await s.chooseSavePath("exportPack", t("导出整合包", "Export modpack"), `${base}.${extension}`, extension);
              if (!destination) return;
              void s.fileOperation(id, { kind: "exportPack", destination, options });
              back();
            }}
          >
            {t(`导出 .${extension}`, `Export .${extension}`)}
          </Button>
        </>
      }
    >
      <div className="col gap-16">
        {notInstalled && <span className="field-hint bad">{t("请先安装该世界", "Install this world first")}</span>}
        <Field label={t("格式", "Format")}>
          <Segmented value={options.format} onChange={(format) => set({ format })} options={[{ value: "mrpack" as const, label: "Modrinth .mrpack" }, { value: "curseforge" as const, label: "CurseForge .zip" }]} />
        </Field>
        <div className="manage-grid">
          <Field label={t("整合包名称", "Modpack name")}>
            <Input value={options.name} maxLength={64} onChange={(e) => set({ name: e.target.value })} />
          </Field>
          <Field label={t("版本号", "Version")}>
            <Input mono value={options.version} maxLength={32} onChange={(e) => set({ version: e.target.value })} />
          </Field>
        </div>
        <Field label={t("简介", "Summary")}>
          <Input value={options.summary} maxLength={200} onChange={(e) => set({ summary: e.target.value })} />
        </Field>
        <div className="col gap-12">
          <span className="field-label">{t("包含内容", "Include")}</span>
          {toggles.map((toggle) => (
            <div key={toggle.key} className="setting-row">
              <span className="setting-name">{toggle.label}</span>
              <Switch label={toggle.label} checked={options[toggle.key]} onChange={(on) => set({ [toggle.key]: on })} />
            </div>
          ))}
        </div>
      </div>
    </Modal>
  );
}
