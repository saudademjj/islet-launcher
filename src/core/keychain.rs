use crate::core::error::{AppError, AppResult};

const SERVICE: &str = "com.saudade.mclauncher.auth";

fn entry(account_id: &str) -> AppResult<keyring::Entry> {
    keyring::Entry::new(SERVICE, &format!("refresh-token:{account_id}")).map_err(|err| {
        AppError::detail(
            "keychain",
            crate::core::i18n::pick("无法访问系统钥匙串。", "Couldn't access the system keychain."),
            format!("{err} (account {account_id})"),
        )
    })
}

pub fn save_refresh_token(account_id: &str, token: &str) -> AppResult<()> {
    entry(account_id)?
        .set_password(token)
        .map_err(|err| AppError::detail("keychain", crate::core::i18n::pick("保存登录凭据失败。", "Couldn't save the sign-in credentials."), err.to_string()))
}

pub fn load_refresh_token(account_id: &str) -> AppResult<Option<String>> {
    match entry(account_id)?.get_password() {
        Ok(token) => Ok(Some(token)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(err) => Err(AppError::detail(
            "keychain",
            crate::core::i18n::pick("读取登录凭据失败。", "Couldn't read the sign-in credentials."),
            err.to_string(),
        )),
    }
}

pub fn delete_refresh_token(account_id: &str) -> AppResult<()> {
    match entry(account_id)?.delete_credential() {
        Ok(()) => Ok(()),
        Err(keyring::Error::NoEntry) => Ok(()),
        Err(err) => Err(AppError::detail(
            "keychain",
            crate::core::i18n::pick("删除登录凭据失败。", "Couldn't delete the sign-in credentials."),
            err.to_string(),
        )),
    }
}

/// Other secrets, such as the password of a server the player runs, under
/// their own names ("ssh:<world id>").
fn secret_entry(key: &str) -> AppResult<keyring::Entry> {
    keyring::Entry::new(SERVICE, key).map_err(|err| AppError::detail("keychain", crate::core::i18n::pick("无法访问系统钥匙串。", "Couldn't access the system keychain."), err.to_string()))
}

pub fn save_secret(key: &str, secret: &str) -> AppResult<()> {
    secret_entry(key)?
        .set_password(secret)
        .map_err(|err| AppError::detail("keychain", crate::core::i18n::pick("保存密码失败。", "Couldn't save the password."), err.to_string()))
}

pub fn load_secret(key: &str) -> Option<String> {
    secret_entry(key).ok()?.get_password().ok()
}

pub fn delete_secret(key: &str) {
    if let Ok(entry) = secret_entry(key) {
        let _ = entry.delete_credential();
    }
}

fn no_entry_is_fine(result: Result<(), keyring::Error>) -> Result<(), keyring::Error> {
    match result {
        Err(keyring::Error::NoEntry) => Ok(()),
        other => other,
    }
}

/// Windows keeps at most 2560 bytes in one entry, as UTF-16, so longer text
/// is cut into parts there. Elsewhere one entry holds it all: macOS may ask
/// the player about every entry.
const PART_CHARS: usize = if cfg!(windows) { 600 } else { usize::MAX };
const MAX_PARTS: usize = if cfg!(windows) { 32 } else { 1 };

fn part_key(key: &str, part: usize) -> String {
    if part == 0 { key.to_string() } else { format!("{key}:{part}") }
}

/// Cuts text into entries. The first one starts with a line that says how
/// many there are and what they add up to.
fn split(text: &str, part_chars: usize) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut parts: Vec<String> = chars.chunks(part_chars).map(|part| part.iter().collect()).collect();
    // The header takes an entry of its own when parts are small.
    let first = if part_chars == usize::MAX { parts.pop().unwrap_or_default() } else { String::new() };
    let mut entries = vec![format!("{}:{}\n{first}", parts.len() + 1, checksum(text))];
    entries.append(&mut parts);
    entries
}

fn checksum(text: &str) -> String {
    use sha2::{Digest, Sha256};
    hex::encode(Sha256::digest(text.as_bytes()))
}

/// The text `split` cut up, or `None` when a part is missing or belongs to
/// another text, as after a save that was interrupted. An error is one from
/// reading, which says nothing about what is stored.
fn join<E>(load: impl Fn(usize) -> Result<Option<String>, E>) -> Result<Option<String>, E> {
    let Some(first) = load(0)? else { return Ok(None) };
    let header = first.split_once('\n').and_then(|(header, start)| Some((header.split_once(':')?, start)));
    let Some(((count, sum), start)) = header else { return Ok(None) };
    let Some(count) = count.parse().ok().filter(|count| (1..=32).contains(count)) else { return Ok(None) };
    let mut text = start.to_string();
    for part in 1..count {
        let Some(more) = load(part)? else { return Ok(None) };
        text.push_str(&more);
    }
    Ok((checksum(&text) == sum).then_some(text))
}

/// Deletes these parts, every one it can even when some fail, and gives the
/// first error.
fn delete_parts<E>(parts: std::ops::Range<usize>, delete: impl Fn(usize) -> Result<(), E>) -> Result<(), E> {
    let results: Vec<_> = parts.map(delete).collect();
    results.into_iter().collect()
}

fn delete_stored(key: &str, parts: std::ops::Range<usize>) -> AppResult<()> {
    delete_parts(parts, |part| {
        no_entry_is_fine(secret_entry(&part_key(key, part))?.delete_credential())
            .map_err(|err| AppError::detail("keychain", crate::core::i18n::pick("删除登录凭据失败。", "Couldn't delete the sign-in credentials."), err.to_string()))
    })
}

/// Like `save_secret`, for text too long for one entry on Windows.
pub fn save_long_secret(key: &str, text: &str) -> AppResult<()> {
    let parts = split(text, PART_CHARS);
    if parts.len() > MAX_PARTS {
        return Err(AppError::new("keychain", crate::core::i18n::pick("保存登录凭据失败。", "Couldn't save the sign-in credentials.")));
    }
    for (index, part) in parts.iter().enumerate() {
        save_secret(&part_key(key, index), part)?;
    }
    // What a longer text before this one left behind.
    delete_stored(key, parts.len()..MAX_PARTS)
}

/// `None` when nothing whole is stored; an error when it couldn't be read.
pub fn load_long_secret(key: &str) -> AppResult<Option<String>> {
    join(|part| match secret_entry(&part_key(key, part))?.get_password() {
        Ok(text) => Ok(Some(text)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(err) => Err(AppError::detail("keychain", crate::core::i18n::pick("读取登录凭据失败。", "Couldn't read the sign-in credentials."), err.to_string())),
    })
}

pub fn delete_long_secret(key: &str) -> AppResult<()> {
    delete_stored(key, 0..MAX_PARTS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_secrets_survive_being_cut_into_entries() {
        for text in ["", "short", &"令牌".repeat(900), &"x".repeat(4000)] {
            for size in [600, usize::MAX] {
                let parts = split(text, size);
                assert!(parts.iter().all(|part| size == usize::MAX || part.encode_utf16().count() * 2 <= 2560));
                assert!(size != usize::MAX || parts.len() == 1);
                assert_eq!(join::<()>(|part| Ok(parts.get(part).cloned())).unwrap().as_deref(), Some(text));
            }
        }
    }

    #[test]
    fn a_half_saved_secret_is_not_read() {
        let old = split(&"a".repeat(1500), 600);
        let new = split(&"b".repeat(1500), 600);
        let whole = |load: &dyn Fn(usize) -> Option<String>| join::<()>(|part| Ok(load(part))).unwrap().is_some();
        assert!(whole(&|part| new.get(part).cloned()));
        assert!(!whole(&|part| if part < 2 { new.get(part).cloned() } else { old.get(part).cloned() }));
        assert!(!whole(&|part| new.get(part).filter(|_| part != 2).cloned()));
        assert!(!whole(&|_| Some("a refresh token".into())));
        assert!(!whole(&|_| None));
        // A keychain that can't be read now isn't one without the secret.
        assert_eq!(join(|part| if part == 1 { Err("locked") } else { Ok(new.get(part).cloned()) }), Err("locked"));
    }

    #[test]
    fn deleting_goes_on_after_a_part_that_fails() {
        let tried = std::cell::RefCell::new(Vec::new());
        let result = delete_parts(0..5, |part| {
            tried.borrow_mut().push(part);
            if part == 1 || part == 3 { Err(part) } else { Ok(()) }
        });
        assert_eq!(result, Err(1));
        assert_eq!(*tried.borrow(), [0, 1, 2, 3, 4]);
    }
}
