import { AnimatePresence, motion } from "motion/react";
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";

import { call } from "../api/backend";
import type { Instance, LocalMod, ServerProject, Snapshot } from "../api/types";
import { Button, CardHeader, Chip, Field, Identicon, Input, Segmented, Switch } from "../components/ui";
import { Toolbar } from "../layout/Shell";
import { loaderLabel } from "../lib/format";
import { t } from "../lib/i18n";
import { normal } from "../lib/motion";
import { MOD_KEY } from "../lib/platform";
import { MemoryField, memoryValid } from "../overlays/RemoteServer";
import { usePick, useStore } from "../store";
import { LeaveQuestion } from "./SettingsPage";

/** The kinds of server, grouped the way people ask for them. */
const KINDS: { group: string; items: string[] }[] = [
  { group: t("原版", "Vanilla"), items: ["vanilla"] },
  { group: t("模组服", "Modded"), items: ["fabric", "quilt", "forge", "neoforge"] },
  { group: t("插件服", "Plugins"), items: ["paper", "purpur"] },
];

const isPlugin = (loader: string) => loader === "paper" || loader === "purpur";

/** Release versions a kind of server can run: Paper and Purpur list
 *  their own, the rest follow Mojang's list. */
const pluginVersions = new Map<string, string[]>();
function useServerVersions(loader: string): { versions: string[]; loading: boolean } {
  const s = usePick((s) => ({ versions: s.versions, loaded: s.versionsLoaded, loadVersions: s.loadVersions }));
  const [own, setOwn] = useState<string[] | null>(() => pluginVersions.get(loader) ?? null);
  useEffect(() => {
    if (!isPlugin(loader)) {
      if (!s.loaded) s.loadVersions(false);
      return;
    }
    const known = pluginVersions.get(loader);
    setOwn(known ?? null);
    if (known) return;
    let live = true;
    call<string[]>("server_versions", { loader })
      .then((list) => {
        pluginVersions.set(loader, list);
        if (live) setOwn(list);
      })
      .catch(() => live && setOwn([]));
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [loader]);
  const mojang = useMemo(() => s.versions.filter((v) => v.versionType === "release").map((v) => v.id), [s.versions]);
  if (isPlugin(loader)) return { versions: own ?? [], loading: own === null };
  return { versions: mojang, loading: !s.loaded };
}

function KindPicker({ value, onChange }: { value: string; onChange: (loader: string) => void }) {
  return (
    <div className="server-kinds">
      {KINDS.map((group) => (
        <div key={group.group} className="col gap-6">
          <span className="field-label">{group.group}</span>
          <div className="server-kind-row">
            {group.items.map((kind) => (
              <button key={kind} type="button" className="quick-version" aria-pressed={value === kind} onClick={() => onChange(kind)}>
                <span className="quick-id">{loaderLabel(kind)}</span>
              </button>
            ))}
          </div>
        </div>
      ))}
    </div>
  );
}

function VersionPicker({ loader, value, onChange }: { loader: string; value: string; onChange: (version: string) => void }) {
  const { versions, loading } = useServerVersions(loader);
  const [all, setAll] = useState(false);
  // The chosen version stays in view even when it is far down the list.
  const shown = all ? versions : versions.slice(0, 12);
  const list = value && versions.includes(value) && !shown.includes(value) ? [...shown, value] : shown;
  if (loading) return <span className="field-hint"><span className="spinner" />{t(" 正在加载版本…", " Loading versions…")}</span>;
  if (versions.length === 0) return <span className="field-hint bad">{t("无法加载版本列表", "Cannot load versions")}</span>;
  return (
    <div className="col gap-8">
      <div className="server-versions">
        {list.map((version) => (
          <button key={version} type="button" className="server-version mono" aria-pressed={value === version} onClick={() => onChange(version)}>
            {version}
          </button>
        ))}
      </div>
      {!value || !loader || versions.includes(value) ? null : <span className="field-hint bad">{t(`${loaderLabel(loader)} 不支持 ${value}`, `${loaderLabel(loader)} does not support ${value}`)}</span>}
      {versions.length > 12 && (
        <Button size="sm" variant="ghost" onClick={() => setAll(!all)}>
          {all ? t("收起", "Fewer") : t(`全部 ${versions.length} 个版本`, `All ${versions.length} versions`)}
        </Button>
      )}
    </div>
  );
}

export function ServerPage() {
  const s = usePick((s) => ({ projects: s.serverProjects, selected: s.serverProject, pageGuard: s.pageGuard }));
  const [creating, setCreating] = useState(false);
  const current = s.projects.find((p) => p.id === s.selected) ?? s.projects[0] ?? null;
  const select = (id: string) => {
    if (useStore.getState().pageGuard) return useStore.getState().toast(t("请先保存或还原更改", "Save or revert changes first"), "info");
    setCreating(false);
    useStore.setState({ serverProject: id });
  };
  const create = () => {
    if (useStore.getState().pageGuard) return useStore.getState().toast(t("请先保存或还原更改", "Save or revert changes first"), "info");
    setCreating(true);
  };
  const showCreate = creating || s.projects.length === 0;
  // The unsaved bar sits over the page, outside the scrolling content.
  const [bar, setBar] = useState<HTMLDivElement | null>(null);
  // Another server, or the new one, starts at the top.
  const scroller = useRef<HTMLDivElement>(null);
  useEffect(() => {
    scroller.current?.scrollTo({ top: 0 });
  }, [current?.id, showCreate]);

  return (
    <>
      <Toolbar title={t("开服", "Server")} meta={s.projects.length > 0 ? t(`${s.projects.length} 台服务器`, `${s.projects.length} servers`) : undefined}>
        <Button variant="primary" icon="plus" disabled={showCreate} onClick={create}>
          {t("新建服务器", "New server")}
        </Button>
      </Toolbar>
      <div className="content" ref={scroller}>
        <div className={`page server-layout${s.projects.length === 0 ? " single" : ""}`}>
          {s.projects.length > 0 && (
            <nav className="card server-list" aria-label={t("服务器", "Servers")}>
              {s.projects.map((project) => {
                const active = !showCreate && project.id === current?.id;
                return (
                  <button key={project.id} type="button" className={`list-row clickable${active ? " selected" : ""}`} aria-current={active ? "true" : undefined} onClick={() => select(project.id)}>
                    <Identicon seed={project.id} size={30} />
                    <span className="col" style={{ minWidth: 0, alignItems: "flex-start" }}>
                      <span className="server-list-name">{project.name}</span>
                      <span className="field-hint mono">
                        {loaderLabel(project.loader)} · {project.versionId}
                      </span>
                    </span>
                  </button>
                );
              })}
            </nav>
          )}
          <div className="col gap-16">
            {showCreate ? (
              <CreateServer
                first={s.projects.length === 0}
                onCancel={() => setCreating(false)}
                onCreated={(id) => {
                  setCreating(false);
                  useStore.setState({ serverProject: id });
                }}
              />
            ) : (
              current && <ProjectView key={current.id} project={current} bar={bar} />
            )}
          </div>
        </div>
      </div>
      <div ref={setBar} />
    </>
  );
}

function CreateServer({ first, onCancel, onCreated }: { first: boolean; onCancel: () => void; onCreated: (id: string) => void }) {
  const [name, setName] = useState(t("我的服务器", "My server"));
  const [loader, setLoader] = useState("");
  const [version, setVersion] = useState("");
  const { versions } = useServerVersions(loader);
  const [busy, setBusy] = useState(false);
  const ok = name.trim().length > 0 && loader.length > 0 && version.length > 0 && versions.includes(version);
  return (
    <section className="card">
      <CardHeader icon="rack" title={t("新建服务器", "New server")} />
      <div className="card-body col gap-20">
        <Field label={t("名称", "Name")}>
          <Input value={name} maxLength={64} onChange={(e) => setName(e.target.value)} />
        </Field>
        <Field label={t("服务端类型", "Kind of server")}>
          <KindPicker value={loader} onChange={setLoader} />
        </Field>
        <Field label={t("游戏版本", "Game version")}>
          <VersionPicker loader={loader} value={version} onChange={setVersion} />
        </Field>
        <div className="row gap-8 justify-end">
          {!first && (
            <Button variant="ghost" onClick={onCancel}>
              {t("取消", "Cancel")}
            </Button>
          )}
          <Button
            variant="primary"
            icon="check"
            busy={busy}
            disabled={!ok || busy}
            onClick={async () => {
              setBusy(true);
              const created = await useStore.getState().run<[Snapshot, string]>("create_server_project", { name: name.trim(), versionId: version, loader });
              setBusy(false);
              if (!created) return;
              useStore.getState().applySnapshot(created[0]);
              onCreated(created[1]);
            }}
          >
            {t("创建", "Create")}
          </Button>
        </div>
      </div>
    </section>
  );
}

type Form = Omit<ServerProject, "maxPlayers" | "port"> & { name: string; loader: string; versionId: string; maxPlayers: string; port: string; memory: string };

const toForm = (p: Instance): Form => {
  const project = p.server!;
  return { ...project, name: p.name, loader: p.loader, versionId: p.versionId, maxPlayers: String(project.maxPlayers), port: String(project.port), memory: String(project.memoryMb) };
};

const same = (a: Form, b: Form) => (Object.keys(a) as (keyof Form)[]).every((key) => a[key] === b[key]);

/** One labelled part of a long form: its name, and a technical note when
    there is one, beside its fields, or above them where the card is narrow. */
function FormSection({ title, text, children }: { title: string; text?: string; children: ReactNode }) {
  return (
    <div className="form-section">
      <div className="form-section-head">
        <span className="form-section-title">{title}</span>
        {text && <span className="field-hint">{text}</span>}
      </div>
      <div className="form-section-fields">{children}</div>
    </div>
  );
}

function ProjectView({ project, bar }: { project: Instance; bar: HTMLDivElement | null }) {
  const s = usePick((s) => ({ openModal: s.openModal, openManage: s.openManage, modalOpen: s.modal !== null, leaving: s.leavingPage }));
  const saved = useMemo(() => toForm(project), [project]);
  const [form, setForm] = useState(saved);
  const [mods, setMods] = useState<LocalMod[] | null>(null);
  const set = <K extends keyof Form>(key: K, value: Form[K]) => setForm((f) => ({ ...f, [key]: value }));
  const plugins = isPlugin(project.loader);
  const what = plugins ? t("插件", "Plugins") : t("模组", "Mods");

  // The list follows edits made in the manage dialog.
  useEffect(() => {
    if (s.modalOpen) return;
    let live = true;
    if (project.loader === "vanilla") setMods([]);
    else call<LocalMod[]>("list_mods", { id: project.id }).then((list) => live && setMods(list)).catch(() => live && setMods([]));
    return () => {
      live = false;
    };
  }, [project.id, project.loader, s.modalOpen]);

  const maxPlayers = Number(form.maxPlayers);
  const port = Number(form.port);
  const valid = form.name.trim().length > 0 && form.motd.length <= 120 && maxPlayers >= 1 && maxPlayers <= 1000 && port > 0 && port < 65536 && memoryValid(form.memory) && form.versionId.length > 0;
  const dirty = !same(form, saved);
  const [saving, setSaving] = useState(false);

  const save = async () => {
    if (saving) return false;
    if (!valid) {
      useStore.getState().toast(t("请修正无效设置", "Fix invalid settings"), "error");
      return false;
    }
    const next: ServerProject = {
      motd: form.motd,
      maxPlayers,
      difficulty: form.difficulty,
      gamemode: form.gamemode,
      pvp: form.pvp,
      whitelist: form.whitelist,
      onlineMode: form.onlineMode,
      port,
      memoryMb: Number(form.memory),
      seed: form.seed.trim(),
    };
    setSaving(true);
    try {
      return await useStore.getState().mutate("configure_server_project", { id: project.id, name: form.name.trim(), versionId: form.versionId, loader: form.loader, project: next }, t("服务器设置已保存", "Server settings saved"));
    } finally {
      setSaving(false);
    }
  };
  // A saved project comes back as new props; the form follows. Snapshots
  // for other changes bring an equal project and keep the edits.
  const savedKey = JSON.stringify(saved);
  useEffect(() => {
    setForm(saved);
  }, [savedKey]); // eslint-disable-line react-hooks/exhaustive-deps
  const saveLatest = useRef(save);
  saveLatest.current = save;
  useEffect(() => {
    useStore.getState().setPageGuard(dirty ? { save: () => saveLatest.current(), discard: () => setForm(saved) } : null);
  }, [dirty, saved]);
  useEffect(() => () => useStore.getState().setPageGuard(null), []);
  useEffect(() => {
    if (!dirty) return;
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "s") {
        e.preventDefault();
        void saveLatest.current();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [dirty]);
  const changes = (Object.keys(saved) as (keyof Form)[]).filter((key) => form[key] !== saved[key]).length;
  const kindChanged = form.loader !== saved.loader && (mods?.length ?? 0) > 0;
  // Exports and deploys build what was saved.
  const blocked = dirty ? t("先保存更改", "Save your changes first") : undefined;

  return (
    <>
      <section className="card server-head">
        <Identicon seed={project.id} size={46} />
        <div className="col gap-2">
          <span className="server-head-name">{project.name}</span>
          <span className="field-hint mono">
            {loaderLabel(project.loader)}
            {project.loaderVersion ? ` ${project.loaderVersion}` : ""} · Minecraft {project.versionId}
          </span>
        </div>
        <div className="spacer" />
        <div className="row gap-8 wrap justify-end">
          <Button icon="folder" disabled={dirty} title={blocked} onClick={() => s.openModal({ kind: "exportServer", id: project.id })}>
            {t("导出到文件夹", "Export to folder")}
          </Button>
          <Button variant="primary" icon="server" disabled={dirty} title={blocked} onClick={() => s.openModal({ kind: "remote", id: project.id })}>
            {t("部署到云服务器", "Deploy to a server")}
          </Button>
          <Button variant="danger-ghost" icon="trash" title={t("删除", "Delete")} aria-label={t("删除", "Delete")} onClick={() => s.openModal({ kind: "deleteInstance", instance: project })} />
        </div>
      </section>

      {project.loader !== "vanilla" && (
        <section className="card">
          <CardHeader icon={plugins ? "pack" : "mod"} title={what} meta={mods ? mods.length : "…"}>
            <Button size="sm" onClick={() => s.openManage(project.id, "mods")}>
              {t("管理", "Manage")}
            </Button>
            <Button size="sm" variant="primary" icon="download" onClick={() => s.openManage(project.id, "browse")}>
              {plugins ? t("下载插件", "Get plugins") : t("下载模组", "Get mods")}
            </Button>
          </CardHeader>
          <div className="card-body">
            {mods && mods.length > 0 ? (
              <div className="row gap-6 wrap">
                {mods.slice(0, 24).map((mod) => (
                  <Chip key={mod.name}>{mod.name.replace(/\.jar(\.disabled)?$/, "")}</Chip>
                ))}
                {mods.length > 24 && <span className="field-hint">{t(`还有 ${mods.length - 24} 个`, `${mods.length - 24} more`)}</span>}
              </div>
            ) : (
              <span className="field-hint">{plugins ? t("暂无插件", "No plugins") : t("暂无模组", "No mods")}</span>
            )}
          </div>
        </section>
      )}

      <section className="card form-sections">
        <CardHeader icon="sliders" title={t("服务器设置", "Server settings")} />
        <FormSection title={t("基本", "Basics")}>
          <Field label={t("名称", "Name")} tone={form.name.trim() ? undefined : "bad"}>
            <Input value={form.name} maxLength={64} invalid={!form.name.trim()} onChange={(e) => set("name", e.target.value)} />
          </Field>
          <Field label={t("服务器简介", "Server description")}>
            <Input value={form.motd} maxLength={120} placeholder={form.name} onChange={(e) => set("motd", e.target.value.replace(/[\r\n]/g, ""))} />
          </Field>
        </FormSection>
        <FormSection title={t("服务端", "Server")}>
          <Field label={t("服务端类型", "Server type")} tone={kindChanged ? "bad" : undefined} hint={kindChanged ? t(`已添加的${what}可能不兼容`, `Existing ${what.toLowerCase()} may be incompatible`) : undefined}>
            <KindPicker value={form.loader} onChange={(loader) => set("loader", loader)} />
          </Field>
          <Field label={t("游戏版本", "Game version")}>
            <VersionPicker loader={form.loader} value={form.versionId} onChange={(version) => set("versionId", version)} />
          </Field>
        </FormSection>
        <FormSection title={t("玩法", "Gameplay")}>
          <Field label={t("难度", "Difficulty")}>
            <Segmented
              value={String(form.difficulty)}
              options={[
                { value: "0", label: t("和平", "Peaceful") },
                { value: "1", label: t("简单", "Easy") },
                { value: "2", label: t("普通", "Normal") },
                { value: "3", label: t("困难", "Hard") },
              ]}
              onChange={(v) => set("difficulty", Number(v))}
            />
          </Field>
          <Field label={t("默认游戏模式", "Default game mode")}>
            <Segmented
              value={String(form.gamemode)}
              options={[
                { value: "0", label: t("生存", "Survival") },
                { value: "1", label: t("创造", "Creative") },
                { value: "2", label: t("冒险", "Adventure") },
                { value: "3", label: t("旁观", "Spectator") },
              ]}
              onChange={(v) => set("gamemode", Number(v))}
            />
          </Field>
          <Field label={t("种子", "Seed")}>
            <Input mono value={form.seed} maxLength={64} style={{ width: 240 }} onChange={(e) => set("seed", e.target.value)} />
          </Field>
          <div className="setting-row">
            <span className="setting-name">{t("玩家互相伤害（PVP）", "Player vs player")}</span>
            <Switch label="PVP" checked={form.pvp} onChange={(v) => set("pvp", v)} />
          </div>
        </FormSection>
        <FormSection title={t("进入", "Access")}>
          <div className="row gap-16 items-start wrap">
            <Field label={t("最多玩家", "Max players")} tone={maxPlayers >= 1 && maxPlayers <= 1000 ? undefined : "bad"}>
              <Input mono inputMode="numeric" value={form.maxPlayers} style={{ width: 100 }} invalid={!(maxPlayers >= 1 && maxPlayers <= 1000)} onChange={(e) => set("maxPlayers", e.target.value.replace(/\D/g, "").slice(0, 4))} />
            </Field>
            <Field label={t("端口", "Port")} tone={port > 0 && port < 65536 ? undefined : "bad"}>
              <Input mono inputMode="numeric" value={form.port} style={{ width: 110 }} invalid={!(port > 0 && port < 65536)} onChange={(e) => set("port", e.target.value.replace(/\D/g, "").slice(0, 5))} />
            </Field>
          </div>
          <div className="setting-row">
            <span className="setting-name">{t("白名单", "Whitelist")}</span>
            <Switch label={t("白名单", "Whitelist")} checked={form.whitelist} onChange={(v) => set("whitelist", v)} />
          </div>
        </FormSection>
        <FormSection title={t("性能", "Performance")}>
          <MemoryField value={form.memory} onChange={(memory) => set("memory", memory)} />
        </FormSection>
      </section>
      <div style={{ height: 60 }} />

      {bar && createPortal(
      <AnimatePresence>
        {dirty && (
          <motion.div
            className="save-bar"
            role="region"
            aria-label={t("未保存的更改", "Unsaved changes")}
            initial={{ y: 70, opacity: 0 }}
            animate={{ y: 0, opacity: 1, transition: normal }}
            exit={{ y: 70, opacity: 0, transition: { duration: 0.16 } }}
          >
            {s.leaving ? (
              <LeaveQuestion count={changes} />
            ) : (
              <>
                <span className="save-bar-mark" />
                <span className="save-bar-text">{changes}{t(" 项更改未保存", " unsaved changes")}</span>
                <span className="kbd">{MOD_KEY}S</span>
                <div className="spacer" />
                <Button variant="hero" size="sm" onClick={() => setForm(saved)}>
                  {t("还原", "Revert")}
                </Button>
                <Button variant="primary" size="sm" icon="check" busy={saving} disabled={!valid} onClick={() => void save()}>
                  {t("保存", "Save")}
                </Button>
              </>
            )}
          </motion.div>
        )}
      </AnimatePresence>,
      bar,
      )}
    </>
  );
}
