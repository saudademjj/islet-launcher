// The interface language. Strings are written as pairs, t("中文", "English"),
// so each stays next to its translation. The language is fixed for the
// page's lifetime: switching saves the choice and reloads, so even strings
// built when a module loads come out in the right language.
//
// Traditional Chinese is not written by hand: scripts/zh-hant.mjs converts
// the Simplified text while the page is built, so `t` gets the one of both
// that the page uses.

export type Language = "system" | "zh" | "zh-Hant" | "en";
type Resolved = Exclude<Language, "system">;

const KEY = "mc-launcher.language";

function stored(): Language {
  try {
    const value = localStorage.getItem(KEY);
    if (value === "zh" || value === "zh-Hant" || value === "en" || value === "system") return value;
  } catch {
    // Storage can be unavailable; follow the system then.
  }
  return "system";
}

/** "system" follows the WebView's languages: Chinese if any is Chinese, in
    the script of the first one. */
export function resolve(pref: Language): Resolved {
  if (pref !== "system") return pref;
  const languages = typeof navigator === "undefined" ? [] : navigator.languages ?? [navigator.language];
  const chinese = languages.find((l) => l.toLowerCase().startsWith("zh"));
  if (chinese === undefined) return "en";
  return /^zh-(hant|tw|hk|mo)\b/i.test(chinese) ? "zh-Hant" : "zh";
}

export const preference: Language = stored();
export const lang: Resolved = resolve(preference);
export const isEnglish = lang === "en";
export const isTraditional = lang === "zh-Hant";
/** For dates and sorting. */
export const locale = isEnglish ? "en-US" : isTraditional ? "zh-TW" : "zh-CN";

if (typeof document !== "undefined") {
  document.documentElement.lang = isEnglish ? "en" : locale;
  document.title = isEnglish ? "Islet" : isTraditional ? "草島" : "草岛";
}

/** Every language in its own writing. Here because the build leaves this file
    as it is written. */
export const LANGUAGE_NAMES = { simplified: "简体中文", traditional: "繁體中文", japanese: "日本語", english: "English" };

export function t(zh: string, en: string): string {
  return isEnglish ? en : zh;
}

/** Saves the choice for the next load. */
export function rememberLanguage(pref: Language) {
  try {
    localStorage.setItem(KEY, pref);
  } catch {
    // Without storage the saved setting still applies after a restart.
  }
}
