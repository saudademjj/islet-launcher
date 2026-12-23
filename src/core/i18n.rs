//! The language of the messages the launcher writes: Simplified Chinese,
//! Traditional Chinese or English, following the interface. Messages are
//! written as pairs with `tr!`, so each stays next to its translation;
//! Traditional Chinese comes from the table `scripts/zh-hant.mjs` makes of
//! the Simplified text.
use std::collections::HashMap;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU8, Ordering};

use serde::{Deserialize, Serialize};

#[doc(hidden)]
pub use islet_macros::hant_format;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    #[serde(rename = "zh")]
    Simplified,
    #[serde(rename = "zh-Hant")]
    Traditional,
    #[serde(rename = "en")]
    English,
}

static LANGUAGE: AtomicU8 = AtomicU8::new(Language::Simplified as u8);

pub fn set_language(language: Language) {
    LANGUAGE.store(language as u8, Ordering::Relaxed);
}

pub fn language() -> Language {
    const TRADITIONAL: u8 = Language::Traditional as u8;
    const ENGLISH: u8 = Language::English as u8;
    match LANGUAGE.load(Ordering::Relaxed) {
        TRADITIONAL => Language::Traditional,
        ENGLISH => Language::English,
        _ => Language::Simplified,
    }
}

/// `tr!("中文 {x}", "English {x}", args…)`: the message in the current
/// language, formatted like `format!`.
#[macro_export]
macro_rules! tr {
    ($zh:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        match $crate::core::i18n::language() {
            $crate::core::i18n::Language::English => format!($en $(, $arg)*),
            $crate::core::i18n::Language::Simplified => format!($zh $(, $arg)*),
            $crate::core::i18n::Language::Traditional => $crate::core::i18n::hant_format!($zh $(, $arg)*),
        }
    };
}

/// For `&'static str` places: picks one of two fixed strings.
pub fn pick(zh: &'static str, en: &'static str) -> &'static str {
    match language() {
        Language::English => en,
        Language::Simplified => zh,
        Language::Traditional => hant(zh),
    }
}

/// The Traditional form of a message in the source.
fn hant(zh: &'static str) -> &'static str {
    static TABLE: LazyLock<HashMap<String, String>> = LazyLock::new(|| table::parse().collect());
    TABLE.get(zh).map_or(zh, String::as_str)
}

#[path = "../../macros/src/table.rs"]
mod table;

#[cfg(test)]
mod tests {
    // Tests run in parallel and others check Chinese messages, so these
    // leave the shared language alone.
    #[test]
    fn messages_are_chinese_by_default_and_format_their_arguments() {
        let n = 2;
        assert_eq!(super::language(), super::Language::Simplified);
        assert_eq!(crate::tr!("共 {n} 个", "{n} in all"), "共 2 个");
        assert_eq!(crate::tr!("第 {} 个", "number {}", n + 1), "第 3 个");
        assert_eq!(super::pick("模组", "mod"), "模组");
    }

    #[test]
    fn messages_have_a_traditional_form() {
        assert_eq!(super::hant("找不到这个存档。"), "找不到這個存檔。");
        assert_eq!(super::hant("not in the table"), "not in the table");
        // Text the player typed stays as it is; the message around it doesn't.
        let name = "简体世界";
        assert_eq!(super::hant_format!("存档已导入为「{folder}」。", folder = name), "存檔已匯入為「简体世界」。");
        let count = 3;
        assert_eq!(super::hant_format!("已启用 {count} 个模组。"), "已啟用 3 個模組。");
        // One with escapes: the macro and the table agree on what it holds.
        let error = "x";
        assert_eq!(super::hant_format!("无法创建启动器窗口。\n\n{error:#}"), "無法建立啟動器視窗。\n\nx");
    }
}
