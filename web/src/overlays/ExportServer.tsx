import { useState } from "react";

import { Modal } from "../components/overlay";
import { WorldChoice } from "../components/WorldChoice";
import { Button, Field, Input, Switch } from "../components/ui";
import { findInstance, usePick, isBusy } from "../store";
import { t } from "../lib/i18n";

const SUPPORTED = ["vanilla", "fabric", "quilt", "forge", "neoforge", "paper", "purpur"];
const EULA = "https://aka.ms/MinecraftEULA";

/** A world as a dedicated server in an empty folder: the official server
 *  for its loader, the mods a server runs, configs and start scripts. A
 *  server project brings its own settings and gets the deploy kit too. */
export function ExportServer({ id }: { id: string }) {
  const s = usePick((s) => ({
    instance: findInstance(s, id),
    fileBusy: isBusy(s, id),
    openModal: s.openModal,
    closeModal: s.closeModal,
    openUrl: s.openUrl,
    chooseFiles: s.chooseFiles,
    fileOperation: s.fileOperation,
    memory: s.settings.memoryAuto ? 4096 : s.settings.memoryMb,
  }));
  const [eula, setEula] = useState(false);
  const [memory, setMemory] = useState(String(s.instance?.memoryMb ?? s.memory));
  const [world, setWorld] = useState<string | null>(null);
  const [port, setPort] = useState("25565");
  const [clientPack, setClientPack] = useState(true);
  const [address, setAddress] = useState("");
  if (!s.instance) return null;
  const project = s.instance.server;
  const back = project ? s.closeModal : () => s.openModal({ kind: "manage", id, tab: "tools" });
  const supported = SUPPORTED.includes(s.instance.loader);
  const plugins = s.instance.loader === "paper" || s.instance.loader === "purpur";
  // A project picks its loader version on the first export.
  const notInstalled = !project && s.instance.loader !== "vanilla" && !s.instance.loaderVersion;
  // Friends need the pack only for a modded server.
  const offerPack = !plugins && s.instance.loader !== "vanilla";
  const memoryMb = Number(memory);
  const memoryOk = !!project || (memoryMb >= 512 && memoryMb <= 32768);
  const portOk = !!project || (/^\d{1,5}$/.test(port) && Number(port) > 0 && Number(port) < 65536);
  return (
    <Modal
      title={t("导出为服务端", "Export as server")}
      subtitle={`${s.instance.name} · ${s.instance.versionId}`}
      onClose={back}
      footer={
        <>
          <Button variant="ghost" onClick={back}>
            {t("取消", "Cancel")}
          </Button>
          <Button
            variant="primary"
            icon="folder"
            disabled={s.fileBusy || !supported || notInstalled || !memoryOk || !portOk}
            onClick={async () => {
              const [destination] = await s.chooseFiles("serverDir");
              if (!destination) return;
              const options = project
                ? { acceptEula: eula, memoryMb: project.memoryMb, world: null, port: project.port, onlineMode: true, clientPack: offerPack && clientPack, address: address.trim() }
                : { acceptEula: eula, memoryMb, world, port: Number(port), onlineMode: true, clientPack, address: address.trim() };
              void s.fileOperation(id, { kind: "exportServer", destination, options });
              back();
            }}
          >
            {t("选择空文件夹并生成", "Choose an empty folder")}
          </Button>
        </>
      }
    >
      <div className="col gap-16">
        {!supported && <span className="field-hint bad">{t("不支持当前加载器", "Unsupported loader")}</span>}
        {supported && notInstalled && <span className="field-hint bad">{t("请先安装该世界", "Install this world first")}</span>}
        {!project && (
          <>
            <Field label={t("服务器存档", "Server world")}>
              <WorldChoice instance={s.instance} value={world} onChange={setWorld} />
            </Field>
            <div className="row gap-16 items-start wrap">
              <Field label={t("端口", "Port")} tone={portOk ? undefined : "bad"} hint={!portOk ? t("请输入 1–65535", "Enter 1 to 65535") : undefined}>
                <Input mono inputMode="numeric" value={port} style={{ width: 110 }} invalid={!portOk} onChange={(e) => setPort(e.target.value.replace(/\D/g, "").slice(0, 5))} />
              </Field>
              <Field label={t("服务端内存（MB）", "Server memory (MB)")} tone={memoryOk ? undefined : "bad"} hint={!memoryOk ? t("请输入 512–32768", "Enter 512 to 32768") : undefined}>
                <Input mono inputMode="numeric" value={memory} style={{ width: 140 }} onChange={(e) => setMemory(e.target.value.replace(/\D/g, "").slice(0, 5))} />
              </Field>
            </div>
          </>
        )}
        {(!project || offerPack) && (
          <div className="setting-row">
            <span className="setting-name">{t("生成客户端整合包", "Generate client modpack")}</span>
            <Switch label={t("生成客户端整合包", "Generate client modpack")} checked={clientPack} onChange={setClientPack} />
          </div>
        )}
        {(!project || offerPack) && clientPack && (
          <Field label={t("服务器地址", "Server address")}>
            <Input mono value={address} placeholder="mc.example.com" onChange={(e) => setAddress(e.target.value.slice(0, 255))} />
          </Field>
        )}
        <div className="setting-row">
          <div className="row gap-8">
            <span className="setting-name">{t("同意 Minecraft EULA", "Agree to Minecraft EULA")}</span>
            <button type="button" className="link" onClick={() => void s.openUrl(EULA)}>
              {t("查看协议", "View EULA")}
            </button>
          </div>
          <Switch label={t("同意 EULA", "Agree to EULA")} checked={eula} onChange={setEula} />
        </div>
      </div>
    </Modal>
  );
}
