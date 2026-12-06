import { useState } from "react";

import type { LaunchConfig } from "../api/types";
import { Icon } from "./Icon";
import { Field, Input } from "./ui";
import { t } from "../lib/i18n";

export const EMPTY_LAUNCH: LaunchConfig = { jvmArgs: "", gameArgs: "", windowWidth: null, windowHeight: null, env: "", wrapper: "", preLaunch: "", postExit: "" };

/** Problems the backend would refuse, said before saving. */
export function launchProblem(config: LaunchConfig): string | null {
  const quotes = (text: string) => {
    let quote: string | null = null;
    for (let i = 0; i < text.length; i++) {
      const c = text[i];
      if (c === "\\" && quote !== "'") i++;
      else if (quote ? c === quote : c === '"' || c === "'") quote = quote ? null : c;
    }
    return quote === null;
  };
  if (![config.jvmArgs, config.gameArgs, config.wrapper].every(quotes)) return t("引号未闭合", "Unmatched quote in arguments");
  if ((config.windowWidth == null) !== (config.windowHeight == null)) return t("请同时填写窗口宽度和高度", "Enter both window width and height");
  for (const size of [config.windowWidth, config.windowHeight]) if (size != null && !(size >= 200 && size <= 16384)) return t("请输入 200–16384 之间的数字", "Enter a number from 200 to 16384");
  for (const line of config.env.split("\n").map((l) => l.trim())) {
    if (!line || line.startsWith("#")) continue;
    const at = line.indexOf("=");
    if (at <= 0 || /\s/.test(line.slice(0, at))) return t(`环境变量格式无效：${line}`, `Invalid environment variable: ${line}`);
  }
  return null;
}

/** Direct form fields for launch options; render inside a `.card-body` or collapsible panel. */
export function LaunchOptionsFields({ value, onChange, disabled, inherited }: { value: LaunchConfig; onChange: (next: LaunchConfig) => void; disabled?: boolean; inherited?: LaunchConfig }) {
  const set = (patch: Partial<LaunchConfig>) => onChange({ ...value, ...patch });
  const size = (text: string) => {
    const clean = text.replace(/\D/g, "").slice(0, 5);
    return clean === "" ? null : Number(clean);
  };
  const showSize = (n: number | null) => (n != null && Number.isFinite(n) ? n : "");
  const problem = launchProblem(value);
  const inheritedWindow = inherited?.windowWidth ? `${inherited.windowWidth}×${inherited.windowHeight}` : null;
  return (
    <>
      <Field label={t("游戏窗口大小", "Game window size")} hint={inheritedWindow ? t(`全局：${inheritedWindow}`, `Global: ${inheritedWindow}`) : undefined}>
        <div className="row">
          <Input mono inputMode="numeric" style={{ width: 100 }} disabled={disabled} placeholder={t("宽", "Width")} value={showSize(value.windowWidth)} onChange={(e) => set({ windowWidth: size(e.target.value) })} />
          <span className="muted">×</span>
          <Input mono inputMode="numeric" style={{ width: 100 }} disabled={disabled} placeholder={t("高", "Height")} aria-label={t("游戏窗口高度", "Game window height")} value={showSize(value.windowHeight)} onChange={(e) => set({ windowHeight: size(e.target.value) })} />
          {[
            [1280, 720],
            [1600, 900],
            [1920, 1080],
          ].map(([w, h]) => (
            <button key={w} type="button" className="filter-chip" disabled={disabled} onClick={() => set({ windowWidth: w, windowHeight: h })}>
              {w}×{h}
            </button>
          ))}
        </div>
      </Field>
      <Field label={t("JVM 参数", "JVM arguments")} hint={inherited?.jvmArgs ? t(`全局：${inherited.jvmArgs}`, `Global: ${inherited.jvmArgs}`) : undefined}>
        <Input mono disabled={disabled} value={value.jvmArgs} placeholder="-XX:+UseG1GC" onChange={(e) => set({ jvmArgs: e.target.value })} />
      </Field>
      <Field label={t("游戏参数", "Game arguments")}>
        <Input mono disabled={disabled} value={value.gameArgs} onChange={(e) => set({ gameArgs: e.target.value })} />
      </Field>
      <Field label={t("包装命令", "Wrapper command")} hint={inherited?.wrapper ? t(`全局：${inherited.wrapper}`, `Global: ${inherited.wrapper}`) : undefined}>
        <Input mono disabled={disabled} value={value.wrapper} placeholder="gamemoderun" onChange={(e) => set({ wrapper: e.target.value })} />
      </Field>
      <Field label={t("启动前命令", "Pre-launch command")}>
        <Input mono disabled={disabled} value={value.preLaunch} placeholder="./sync-config.sh" onChange={(e) => set({ preLaunch: e.target.value })} />
      </Field>
      <Field label={t("退出后命令", "Post-exit command")}>
        <Input mono disabled={disabled} value={value.postExit} placeholder="./backup-saves.sh" onChange={(e) => set({ postExit: e.target.value })} />
      </Field>
      <Field label={t("环境变量", "Environment variables")}>
        <textarea className="input mono launch-env" aria-label={t("环境变量", "Environment variables")} placeholder="NAME=value" disabled={disabled} value={value.env} rows={3} spellCheck={false} onChange={(e) => set({ env: e.target.value })} />
      </Field>
      {problem && (
        <span className="field-hint bad">
          {problem}
        </span>
      )}
    </>
  );
}

/** The launch options of a world or of every world. With `inherited`, empty
    fields say what they fall back to. Folded until opened, since few
    players need them. */
export function LaunchOptions({ value, onChange, disabled, inherited }: { value: LaunchConfig; onChange: (next: LaunchConfig) => void; disabled?: boolean; inherited?: LaunchConfig }) {
  const used = Object.entries(value).some(([, v]) => v != null && v !== "");
  const [open, setOpen] = useState(used);
  return (
    <div className="launch-options">
      <button type="button" className="launch-options-toggle" aria-expanded={open} onClick={() => setOpen(!open)}>
        <Icon name={open ? "chevronDown" : "chevronRight"} />
        {t("高级启动选项", "Advanced launch options")}
        {used && !open && <span className="chip">{t("已设置", "Set")}</span>}
      </button>
      {open && (
        <div className="col gap-16">
          <LaunchOptionsFields value={value} onChange={onChange} disabled={disabled} inherited={inherited} />
        </div>
      )}
    </div>
  );
}
