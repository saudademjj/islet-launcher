import { m } from "motion/react";
import { useEffect, useRef } from "react";

import type { Theme } from "../../api/types";
import type { IconName } from "../../components/Icon";
import { Button, CardHeader, Segmented } from "../../components/ui";
import { LANGUAGE_NAMES, rememberLanguage, t, type Language } from "../../lib/i18n";
import { item } from "../../lib/motion";
import { usePick, useStore, anyWork } from "../../store";

export const REPOSITORY = "https://github.com/saudademjj/islet-launcher";

export const SECTIONS: { id: string; title: string; icon: IconName }[] = [
  { id: "game", title: t("游戏", "Game"), icon: "cpu" },
  { id: "download", title: t("下载", "Download"), icon: "download" },
  { id: "storage", title: t("存储", "Storage"), icon: "disk" },
  { id: "look", title: t("外观", "Appearance"), icon: "palette" },
  { id: "login", title: t("微软登录", "Microsoft sign-in"), icon: "shield" },
  { id: "about", title: t("关于", "About"), icon: "info" },
];

export const THEMES: { value: Theme; label: string }[] = [
  { value: "system", label: t("跟随系统", "System") },
  { value: "light", label: t("浅色", "Light") },
  { value: "dark", label: t("深色", "Dark") },
];

/** The launcher in miniature, in the theme's own colours: forest sidebar,
    the home stage cut down to the stone, the start button, three facts. */
export function ThemePreview() {
  return (
    <span className="tp">
      <span className="tp-side">
        <span className="tp-nav on" />
        <span className="tp-nav" />
        <span className="tp-nav" />
      </span>
      <span className="tp-main">
        <span className="tp-hero">
          <span className="tp-title" />
          <span className="tp-button" />
          <span className="tp-ground">
            <i className="g" />
            <i className="d" />
            <i className="s" />
          </span>
        </span>
        <span className="tp-facts">
          <i />
          <i />
          <i />
        </span>
      </span>
    </span>
  );
}

export function Presets({ values, current, label, onPick }: { values: number[]; current: number; label: (v: number) => string; onPick: (v: number) => void }) {
  return (
    <div className="presets">
      {values.map((v) => (
        <button key={v} type="button" className="preset mono" aria-pressed={current === v} onClick={() => onPick(v)}>
          {label(v)}
        </button>
      ))}
    </div>
  );
}

/** Interface language. Switching saves it and reloads the page, so every
    string (also those built when modules load) changes together. */
export function LanguageRow() {
  const s = usePick((s) => ({ settings: s.settings, toast: s.toast }));
  const choose = async (language: Language) => {
    if (language === s.settings.language) return;
    if (anyWork(useStore.getState())) return s.toast(t("请先结束运行中的游戏和任务", "Stop running games and tasks first"), "error");
    const saved = await useStore.getState().mutate("update_settings", { settings: { ...useStore.getState().settings, language } });
    if (!saved) return;
    rememberLanguage(language);
    // Something may have started while it was saved.
    if (anyWork(useStore.getState())) return s.toast(t("语言已保存，重启启动器后生效", "Language saved; it changes when the launcher restarts"));
    window.location.reload();
  };
  return (
    <div className="setting-row">
      {/* Both names, so it can be found in either language. */}
      <span className="setting-name">{t("语言 · Language", "Language · 语言")}</span>
      <Segmented
        value={s.settings.language}
        onChange={(language) => void choose(language)}
        options={[
          { value: "system", label: t("跟随系统", "System") },
          { value: "zh", label: LANGUAGE_NAMES.simplified },
          { value: "zh-Hant", label: LANGUAGE_NAMES.traditional },
          { value: "en", label: LANGUAGE_NAMES.english },
        ]}
      />
    </div>
  );
}

/** Shown in the save bar when the player tried to switch pages, or to quit
    the launcher, with edits unsaved. */
export function LeaveQuestion({ count }: { count: number }) {
  const ref = useRef<HTMLDivElement>(null);
  const leavePage = useStore((s) => s.leavePage);
  const quitting = useStore((s) => s.leavingPage === "quit");
  // Enter saves, the way the bar's own button would.
  useEffect(() => ref.current?.querySelector<HTMLButtonElement>(".btn-primary")?.focus(), []);
  return (
    <div ref={ref} className="save-bar-question" role="alertdialog" aria-label={quitting ? t("退出前保存更改？", "Save changes before quitting?") : t("切换页面前保存更改？", "Save changes before leaving?")}>
      <span className="save-bar-mark" />
      <span className="save-bar-text">
        {quitting
          ? t(`退出前保存这 ${count} 项更改？`, `Save ${count} ${count === 1 ? "change" : "changes"} before quitting?`)
          : t(`离开前保存这 ${count} 项更改？`, `Save ${count} ${count === 1 ? "change" : "changes"} before leaving?`)}
      </span>
      <div className="spacer" />
      <Button variant="hero" size="sm" onClick={() => useStore.setState({ leavingPage: null })}>
        {quitting ? t("取消退出", "Cancel") : t("继续编辑", "Keep editing")}
      </Button>
      <Button variant="hero" size="sm" onClick={() => void leavePage(false)}>
        {quitting ? t("放弃并退出", "Discard and quit") : t("放弃修改", "Discard")}
      </Button>
      <Button variant="primary" size="sm" icon="check" onClick={() => void leavePage(true)}>
        {quitting ? t("保存并退出", "Save and quit") : t("保存", "Save")}
      </Button>
    </div>
  );
}

export function Section({ id, icon, title, text, children }: { id: string; icon: IconName; title: string; text?: string; children: React.ReactNode }) {
  return (
    <m.section id={`set-${id}`} className="card settings-section" variants={item}>
      <CardHeader icon={icon} title={title} text={text} />
      <div className="card-body col gap-20">
        {children}
      </div>
    </m.section>
  );
}
