import { motion } from "motion/react";
import { useEffect, useMemo, useState } from "react";

import type { Account, Instance } from "../api/types";
import { Icon } from "../components/Icon";
import { Modal, VirtualList } from "../components/overlay";
import { PlayerFace } from "../components/PlayerFace";
import { BrandMark } from "../components/Pixel";
import { Button, Empty, Identicon, Input, Segmented, Status, Switch } from "../components/ui";
import { SceneHeader } from "../components/SceneHeader";
import { ShareLogButton } from "../components/ShareLog";
import { formatPlayTime, formatRelative, loaderLabel } from "../lib/format";
import { call } from "../api/backend";
import { usePick, useStore } from "../store";
import { t } from "../lib/i18n";

export function RecycleBin() {
  const s = usePick((s) => ({ recycled: s.recycled, fileBusy: s.fileBusy, closeModal: s.closeModal, fileOperation: s.fileOperation, open: s.open }));
  // Deleting for good takes a second click on the same button.
  const [confirm, setConfirm] = useState<string | null>(null);
  return (
    <Modal
      title={t("回收站", "Recycle bin")}
      onClose={s.closeModal}
      footer={
        <>
          <Button variant="ghost" icon="folder" onClick={() => void s.open({ kind: "recycleDir" })} style={{ marginRight: "auto" }}>
            {t("打开目录", "Open folder")}
          </Button>
          <Button
            variant={confirm === "all" ? "danger" : "danger-ghost"}
            icon="trash"
            disabled={s.fileBusy}
            onBlur={() => setConfirm(null)}
            onClick={() => {
              if (confirm !== "all") return setConfirm("all");
              setConfirm(null);
              void s.fileOperation(null, { kind: "purgeRecycle" });
            }}
          >
            {confirm === "all" ? t("确认清空", "Confirm empty") : t("清空回收站", "Empty recycle bin")}
          </Button>
          <Button onClick={s.closeModal}>{t("完成", "Done")}</Button>
        </>
      }
    >
      {s.recycled.length === 0 ? (
        <Empty icon="trash" title={t("回收站为空", "Recycle bin is empty")} />
      ) : (
        <div className="list">
          {s.recycled.map((instance) => (
            <div key={instance.id} className="list-row">
              <Identicon seed={instance.id} size={30} />
              <div className="col" style={{ flex: 1 }}>
                <span style={{ fontWeight: 600 }}>{instance.name}</span>
                <span className="mono faint" style={{ fontSize: "var(--text-xs)" }}>
                  {instance.versionId} · {loaderLabel(instance.loader)} · {formatRelative(instance.lastLaunchedAt)}
                </span>
              </div>
              <Button
                size="sm"
                variant={confirm === instance.id ? "danger" : "danger-ghost"}
                disabled={s.fileBusy}
                onBlur={() => setConfirm(null)}
                onClick={() => {
                  if (confirm !== instance.id) return setConfirm(instance.id);
                  setConfirm(null);
                  void s.fileOperation(null, { kind: "purgeRecycle", only: instance.id });
                }}
              >
                {confirm === instance.id ? t("确认永久删除", "Confirm delete forever") : t("永久删除", "Delete forever")}
              </Button>
              <Button size="sm" icon="refresh" disabled={s.fileBusy} onClick={() => void s.fileOperation(instance.id, { kind: "restoreDeleted" })}>
                {t("恢复", "Restore")}
              </Button>
            </div>
          ))}
        </div>
      )}
    </Modal>
  );
}

export function DeleteInstance({ instance }: { instance: Instance }) {
  const s = usePick((s) => ({ closeModal: s.closeModal, mutate: s.mutate }));
  const [busy, setBusy] = useState(false);
  const confirmDelete = async () => {
    if (busy) return;
    setBusy(true);
    const ok = await s.mutate("delete_instance", { id: instance.id }, t("已移入回收站", "Moved to recycle bin"));
    setBusy(false);
    if (ok) s.closeModal();
  };
  return (
    <Modal
      scene={
        <SceneHeader
          seed={instance.id}
          tone="danger"
          eyebrow={t("移入回收站", "Move to recycle bin")}
          title={instance.name}
          meta={
            <>
              <span className="mono">{instance.versionId}</span>
              <span className="dot" />
              {loaderLabel(instance.loader)}
              {instance.playSeconds >= 60 && (
                <>
                  <span className="dot" />
                  {t("已玩 ", "Played ")}{formatPlayTime(instance.playSeconds)}
                </>
              )}
            </>
          }
          aside={<Identicon seed={instance.id} size={46} hero />}
          onClose={s.closeModal}
        />
      }
      onClose={s.closeModal}
      footer={
        <>
          <Button variant="ghost" onClick={s.closeModal}>
            {t("取消", "Cancel")}
          </Button>
          <Button variant="danger" icon="trash" busy={busy} onClick={() => void confirmDelete()}>
            {t("移入回收站", "Move to recycle bin")}
          </Button>
        </>
      }
    >
      <ul className="facts-list">
        <li>{t("将移入回收站，可随时恢复。", "Moves to the recycle bin. You can restore it at any time.")}</li>
      </ul>
    </Modal>
  );
}

/** Stopping a running game: first a gentle stop that lets it save, then,
    while that is under way, the choice to end it at once. */
export function StopGame({ id }: { id: string }) {
  const s = usePick((s) => ({
    instance: s.instances.find((i) => i.id === id),
    running: s.runningIds.includes(id),
    stopping: s.stopping.includes(id),
    closeModal: s.closeModal,
    stopInstance: s.stopInstance,
  }));
  // The game may close by itself while the question is open.
  useEffect(() => {
    if (s.running) return;
    const modal = useStore.getState().modal;
    if (modal?.kind === "stopGame" && modal.id === id) s.closeModal();
  }, [s.running, id]); // eslint-disable-line react-hooks/exhaustive-deps
  if (!s.instance) return null;
  const stop = (force: boolean) => {
    s.stopInstance(id, force);
    s.closeModal();
  };
  return (
    <Modal
      scene={
        <SceneHeader
          seed={id}
          tone="danger"
          eyebrow={s.stopping ? t("正在关闭", "Closing") : t("停止游戏", "Stop the game")}
          title={s.instance.name}
          meta={
            <>
              <span className="mono">{s.instance.versionId}</span>
              <span className="dot" />
              {loaderLabel(s.instance.loader)}
            </>
          }
          aside={<Identicon seed={id} size={46} hero />}
          onClose={s.closeModal}
        />
      }
      onClose={s.closeModal}
      footer={
        <>
          <Button variant="ghost" onClick={s.closeModal}>
            {s.stopping ? t("继续等待", "Keep waiting") : t("取消", "Cancel")}
          </Button>
          <Button variant="danger" icon="stop" onClick={() => stop(s.stopping)}>
            {s.stopping ? t("强制结束", "Force quit") : t("停止游戏", "Stop game")}
          </Button>
        </>
      }
    >
      {s.stopping ? (
        <ul className="facts-list">
          <li>{t("强制结束可能丢失未保存的进度。", "Force quit can lose unsaved progress.")}</li>
        </ul>
      ) : (
        <ul className="facts-list">
          <li>{t("停止会先正常保存并退出。", "Stop saves and exits normally first.")}</li>
        </ul>
      )}
    </Modal>
  );
}

/** An explicit quit request while games, work or connections are active:
    the same night-and-red scene as stopping a game, over the current world. */
export function QuitConfirm() {
  const closeModal = useStore((s) => s.closeModal);
  const playing = useStore((s) => s.runningIds.length > 0 || s.launchPending);
  const seed = useStore((s) => s.settings.activeInstanceId ?? "launcher");
  const [waiting, setWaiting] = useState(false);
  const waitAndQuit = async () => {
    setWaiting(true);
    try { await call("quit_when_idle"); closeModal(); }
    catch { useStore.getState().toast(t("无法安排退出", "Cannot schedule quit"), "error"); }
    finally { setWaiting(false); }
  };
  return (
    <Modal
      scene={
        <SceneHeader
          seed={seed}
          tone="danger"
          eyebrow={t("退出启动器", "Quit the launcher")}
          title={playing ? t("游戏还在运行", "A game is still running") : t("还有任务没完成", "Work is still running")}
          aside={<BrandMark size={40} />}
          onClose={closeModal}
        />
      }
      onClose={closeModal}
      footer={
        <>
          <Button variant="ghost" onClick={closeModal}>
            {t("返回启动器", "Back to launcher")}
          </Button>
          <Button disabled={waiting} onClick={() => void waitAndQuit()}>
            {t("任务完成后退出", "Quit when work finishes")}
          </Button>
          {!playing && <Button variant="danger" onClick={() => void call("quit_launcher")}>
            {t("立即退出", "Quit now")}
          </Button>}
        </>
      }
    >
      {playing ? (
        <ul className="facts-list">
          <li>{t("游戏仍在运行。", "A game is still running.")}</li>
        </ul>
      ) : (
        <ul className="facts-list">
          <li>{t("立即退出将中断进行中的任务。", "Quit now cancels active tasks.")}</li>
        </ul>
      )}
    </Modal>
  );
}

export function DeleteAccount({ account }: { account: Account }) {
  const s = usePick((s) => ({ closeModal: s.closeModal, mutate: s.mutate }));
  const [busy, setBusy] = useState(false);
  const kind = t("微软账号", "Microsoft account");
  const confirmDelete = async () => {
    if (busy) return;
    setBusy(true);
    const ok = await s.mutate("remove_account", { id: account.id }, t("账号已删除", "Account removed"));
    setBusy(false);
    if (ok) s.closeModal();
  };
  return (
    <Modal
      scene={
        <SceneHeader
          seed={account.id}
          tone="danger"
          eyebrow={t("删除账号", "Remove account")}
          title={account.username}
          meta={kind}
          aside={<PlayerFace account={account} size={40} />}
          onClose={s.closeModal}
        />
      }
      onClose={s.closeModal}
      footer={
        <>
          <Button variant="ghost" onClick={s.closeModal}>
            {t("取消", "Cancel")}
          </Button>
          <Button variant="danger" icon="trash" busy={busy} onClick={() => void confirmDelete()}>
            {t("删除账号", "Remove account")}
          </Button>
        </>
      }
    >
      <ul className="facts-list">
        <li>{t("将移除本机登录状态，不影响存档。", "Removes local sign-in state. Saves are not affected.")}</li>
      </ul>
    </Modal>
  );
}

export function LoginOverlay() {
  const s = usePick((s) => ({ auth: s.auth, busy: s.authBusy, cancel: s.cancelLogin, openAuthUrl: s.openAuthUrl, copy: s.copy }));
  const auth = s.auth;
  const link = auth?.authorizeUrl ?? auth?.verificationUri ?? "";
  const device = auth?.mode === "device";
  return (
    <Modal
      title={!auth ? t("微软账号登录", "Microsoft sign-in") : device ? t("使用设备代码登录", "Sign in with a device code") : t("微软账号登录", "Microsoft sign-in")}
      icon={<span className="login-mark"><Icon name="shield" /></span>}
      onClose={s.cancel}
      footer={
        <>
          <div className="spacer" />
          <Button variant="ghost" onClick={s.cancel}>
            {t("取消登录", "Cancel sign-in")}
          </Button>
        </>
      }
    >
      {!auth ? (
        <div className="row muted" style={{ padding: "8px 0 4px" }}>
          <span className="spinner" />{t(" 正在请求登录…", " Starting sign-in…")}
        </div>
      ) : (
        <div className="col gap-16">
          <p className="muted" style={{ margin: 0 }}>
            {device ? t("在微软登录页输入以下代码。", "Enter the code below on the Microsoft sign-in page.") : t("请在浏览器中完成登录。", "Complete sign-in in your browser.")}
          </p>
          {device && auth.userCode && (
            <motion.div className="device-code" initial={{ opacity: 0, scale: 0.96 }} animate={{ opacity: 1, scale: 1 }}>
              <span className="mono selectable">{auth.userCode}</span>
              <Button size="sm" icon="copy" onClick={() => void s.copy(auth.userCode ?? "", t("设备代码", "Device code"))}>
                {t("复制代码", "Copy code")}
              </Button>
            </motion.div>
          )}
          <div className="row">
            <Button variant="primary" icon="external" onClick={s.openAuthUrl}>
              {t("打开登录页", "Open sign-in page")}
            </Button>
            <Button icon="link" onClick={() => void s.copy(link, t("登录链接", "Sign-in link"))}>
              {t("复制链接", "Copy link")}
            </Button>
            <div className="spacer" />
            {device && auth.expiresIn ? (
              <span className="faint" style={{ fontSize: "var(--text-xs)" }}>
                {Math.round(auth.expiresIn / 60)}{t(" 分钟有效", " min valid")}
              </span>
            ) : null}
          </div>
          <div className="row gap-12">
            <Status tone="warn" pulse>
              {t("等待登录", "Waiting")}
            </Status>
          </div>
        </div>
      )}
    </Modal>
  );
}

type LogLevel = "all" | "warn" | "error";

const ERROR_LINE = /\[stderr\]|ERROR|Exception|FATAL/;
const WARN_LINE = /WARN/;

function lineLevel(line: string): "error" | "warn" | "info" {
  return ERROR_LINE.test(line) ? "error" : WARN_LINE.test(line) ? "warn" : "info";
}

export function LogsPanel() {
  const s = usePick((s) => ({
    logs: s.logs,
    instanceId: s.logsInstance,
    name: s.instances.find((i) => i.id === s.logsInstance)?.name ?? "",
    live: s.logsInstance !== null && (s.runningIds.includes(s.logsInstance) || s.launchPending === s.logsInstance),
    close: s.closeLogs,
    reload: s.reloadLogs,
    copy: s.copy,
    open: s.open,
    showCrashDialog: s.showCrashDialog,
    lastExit: s.logsInstance ? s.lastExits[s.logsInstance] : undefined,
  }));
  const [level, setLevel] = useState<LogLevel>("all");
  const [follow, setFollow] = useState(true);
  const [query, setQuery] = useState("");
  // Keep each line's number from the full log, so a filtered view still
  // points at the right place in the file.
  const view = useMemo(() => {
    const needle = query.trim().toLowerCase();
    let warn = 0;
    let error = 0;
    const rows: { line: string; n: number; tone: string }[] = [];
    s.logs.forEach((line, i) => {
      const kind = lineLevel(line);
      if (kind === "warn") warn++;
      if (kind === "error") error++;
      if (level === "warn" && kind === "info") return;
      if (level === "error" && kind !== "error") return;
      if (needle && !line.toLowerCase().includes(needle)) return;
      rows.push({ line, n: i + 1, tone: kind === "error" ? " err" : kind === "warn" ? " warn" : "" });
    });
    return { rows, warn, error };
  }, [s.logs, level, query]);
  const filtered = level !== "all" || query.trim() !== "";

  return (
    <Modal
      wide
      onClose={s.close}
      bodyClass="logs-body"
      scene={
        <SceneHeader
          seed={s.instanceId ?? "logs"}
          night
          eyebrow={t("日志", "Log")}
          title={s.name || t("世界", "Worlds")}
          meta={
            s.live ? (
              <Status tone="accent" pulse>
                {t("运行中", "Running")}
              </Status>
            ) : undefined
          }
          onClose={s.close}
        />
      }
      footer={
        <>
          <span className="mono faint" style={{ fontSize: "var(--text-xs)", marginRight: "auto" }}>
            {filtered ? t(`${view.rows.length} / ${s.logs.length} 行`, `${view.rows.length} / ${s.logs.length} lines`) : t(`${s.logs.length} 行`, `${s.logs.length} lines`)}
          </span>
          {!s.live && (
            <Button size="sm" variant="ghost" icon="refresh" onClick={() => void s.reload()}>
              {t("刷新", "Refresh")}
            </Button>
          )}
          {/* Errors in the last run: the crash analysis reads the same log.
              Not after a game that closed normally, whose log often has a
              few harmless errors; without that knowledge it says less. */}
          {!s.live && view.error > 0 && s.instanceId && s.lastExit !== true && (
            <Button
              size="sm"
              icon="alert"
              onClick={() => {
                const id = s.instanceId!;
                s.close();
                void s.showCrashDialog(id, null, 0);
              }}
            >
              {s.lastExit === false ? t("分析这次崩溃", "Analyze this crash") : t("分析日志里的错误", "Analyze errors in the log")}
            </Button>
          )}
          <Button size="sm" icon="copy" onClick={() => void s.copy(s.logs.join("\n"), t("日志", "Log"))}>
            {t("复制全部", "Copy all")}
          </Button>
          {s.instanceId && <ShareLogButton instanceId={s.instanceId} />}
          {s.instanceId && (
            <Button size="sm" icon="folder" onClick={() => void s.open({ kind: "logsDir", id: s.instanceId! })}>
              {t("打开目录", "Open folder")}
            </Button>
          )}
        </>
      }
    >
      <div className="logs-toolbar">
        <Segmented
          value={level}
          onChange={setLevel}
          options={[
            { value: "all", label: t("全部", "All") },
            { value: "warn", label: t(`警告 ${view.warn + view.error}`, `Warnings ${view.warn + view.error}`) },
            { value: "error", label: t(`错误 ${view.error}`, `Errors ${view.error}`) },
          ]}
        />
        <Input icon="search" placeholder={t("搜索日志", "Search log")} value={query} onChange={(e) => setQuery(e.target.value)} />
        <label className="logs-follow">
          {t("跟随最新", "Follow")}
          <Switch label={t("跟随最新输出", "Follow the latest output")} checked={follow} onChange={setFollow} />
        </label>
      </div>
      {s.logs.length === 0 ? (
        <div className="console console-empty">{t("暂无日志", "No log yet")}</div>
      ) : view.rows.length === 0 ? (
        <div className="console console-empty">{t("没有符合条件的行。", "No lines match.")}</div>
      ) : (
        <VirtualList
          className="console"
          style={{ flex: 1, minHeight: 0 }}
          items={view.rows}
          rowHeight={18}
          stickToBottom={follow}
          onPinnedChange={setFollow}
          render={(row) => {
            // "[12:00:01] [Render thread/INFO]: message": time and source are dimmed.
            const head = row.line.match(/^(\[\d{2}:\d{2}:\d{2}\])\s*(\[[^\]]*\]:?)?\s*/);
            return (
              <div className={`console-line${row.tone}`}>
                <span className="ln">{row.n}</span>
                {head ? (
                  <>
                    <span className="ts">{head[1]}</span> {head[2] && <span className="src">{head[2]} </span>}
                    {row.line.slice(head[0].length)}
                  </>
                ) : (
                  row.line
                )}
              </div>
            );
          }}
        />
      )}
    </Modal>
  );
}
