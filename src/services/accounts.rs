use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use super::{AppServices, Login, LoginMode, LoginStartData, SESSION_MARGIN, UiEvent, lock};
use crate::core::accounts::Account;
use crate::core::auth::{MinecraftSession, microsoft};
use crate::core::download::unless_cancelled;
use crate::core::error::{AppError, AppResult};
use crate::core::keychain;
use crate::core::settings::Settings;

/// A session as the system keychain keeps it, so a restart of the launcher
/// doesn't take a whole sign-in before the next game.
#[derive(serde::Serialize, serde::Deserialize)]
struct StoredSession {
    session: MinecraftSession,
    saved_at: i64,
    valid_until: i64,
}

impl StoredSession {
    /// How long it can still be used. Nothing when the clock was set back to
    /// before it was saved: its age is unknown then.
    fn left(&self, now: i64) -> Option<Duration> {
        let left = self.valid_until.checked_sub(now).filter(|left| *left > 0 && now >= self.saved_at)?;
        Some(Duration::from_millis(left as u64))
    }
}

fn session_key(account_id: &str) -> String {
    format!("minecraft-session:{account_id}")
}

fn forget_stored(account_id: &str) {
    if let Err(error) = keychain::delete_long_secret(&session_key(account_id)) {
        tracing::warn!(account = %account_id, %error, "couldn't delete the session kept in the keychain");
    }
}

/// Counts as work while it lives, see `AppServices::signing_in`.
struct SigningIn<'a>(&'a AtomicUsize);

impl Drop for SigningIn<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

fn account_changed() -> AppError {
    AppError::new("account_changed", crate::core::i18n::pick("这个账号刚刚被移除或重新登录，请再试一次。", "This account was just removed or signed in again; try again."))
}

impl AppServices {
    pub fn remove_account(&self, id: &str) -> AppResult<(Vec<Account>, Settings)> {
        let _work = self.start_signing_in()?;
        {
            let mut credentials = lock(&self.credentials);
            if let Some(account) = self.accounts.remove(id)? {
                *credentials.entry(account.id.clone()).or_default() += 1;
                self.forget_session(&account.id);
                if let Err(err) = keychain::delete_refresh_token(&account.id) {
                    tracing::warn!(account = %account.id, error = %err, "failed to delete refresh token");
                }
            }
        }
        let remaining = self.accounts.list();
        let settings = self.settings.update(|settings| {
            if settings.active_account_id.as_deref() == Some(id) {
                settings.active_account_id = remaining.first().map(|account| account.id.clone());
            }
        })?;
        Ok((remaining, settings))
    }

    /// Which sign-in of this account is in use now, for `with_credentials`.
    pub(super) fn credentials_of(&self, id: &str) -> u64 {
        lock(&self.credentials).get(id).copied().unwrap_or_default()
    }

    /// Writes what a request learned about an account, unless the account
    /// was removed or signed in again since `seen`.
    pub(super) fn with_credentials<T>(&self, id: &str, seen: u64, write: impl FnOnce() -> AppResult<T>) -> AppResult<T> {
        let credentials = lock(&self.credentials);
        if credentials.get(id).copied().unwrap_or_default() != seen || self.accounts.get(id).is_none() {
            return Err(account_changed());
        }
        write()
    }

    /// Keeps the launcher from quitting or moving its data while a sign-in
    /// is being renewed or written: Microsoft may already have replaced the
    /// token.
    fn start_signing_in(&self) -> AppResult<SigningIn<'_>> {
        let _claim = lock(&self.claims);
        self.ensure_storage_idle()?;
        self.signing_in.fetch_add(1, Ordering::SeqCst);
        Ok(SigningIn(&self.signing_in))
    }

    /// Capes a Microsoft account owns.
    pub async fn account_capes(&self, id: &str) -> AppResult<Vec<microsoft::Cape>> {
        let account = self.accounts.get(id).ok_or_else(|| AppError::new("account", crate::core::i18n::pick("账号不存在。", "The account doesn't exist.")))?;
        let session = self.session_for_account(&account).await?;
        Ok(microsoft::appearance(&self.http()?, &session.access_token).await?.2)
    }

    /// Uploads the approved PNG bytes, or goes back to the default.
    pub async fn change_skin(&self, id: &str, png: Option<Vec<u8>>, slim: bool) -> AppResult<()> {
        let account = self.accounts.get(id).ok_or_else(|| AppError::new("account", crate::core::i18n::pick("账号不存在。", "The account doesn't exist.")))?;
        if let Some(bytes) = &png {
            crate::core::auth::check_skin(bytes)?;
        }
        let _work = self.start_signing_in()?;
        let http = self.http()?;
        let session = self.session_for_account(&account).await?;
        let seen = self.credentials_of(id);
        match png {
            Some(png) => microsoft::upload_skin(&http, &session.access_token, png, slim).await?,
            None => microsoft::reset_skin(&http, &session.access_token).await?,
        }
        let (url, slim, _) = microsoft::appearance(&http, &session.access_token).await?;
        self.with_credentials(id, seen, || {
            let updated = Account { skin_url: url, skin_slim: slim, ..self.accounts.get(id).ok_or_else(account_changed)? };
            self.accounts.upsert(updated)
        })?;
        self.send(UiEvent::AccountsChanged(self.accounts.list()));
        Ok(())
    }

    pub async fn set_cape(&self, id: &str, cape: Option<&str>) -> AppResult<()> {
        let account = self.accounts.get(id).ok_or_else(|| AppError::new("account", crate::core::i18n::pick("账号不存在。", "The account doesn't exist.")))?;
        let session = self.session_for_account(&account).await?;
        microsoft::set_cape(&self.http()?, &session.access_token, cape).await
    }

    pub fn set_active_account(&self, id: Option<String>) -> AppResult<Settings> {
        let _here = self.stay_here()?;
        if let Some(ref account_id) = id
            && self.accounts.get(account_id).is_none() {
                return Err(AppError::new("account_not_found", crate::core::i18n::pick("账号不存在。", "The account doesn't exist.")));
            }
        self.settings
            .update(|settings| settings.active_account_id = id)
    }

    pub fn start_login(self: &Arc<Self>, mode: LoginMode) -> AppResult<String> {
        let client_id =
            microsoft::validate_client_id(&self.settings.get().effective_client_id())?.to_string();
        let login_id = Uuid::new_v4().to_string();
        let cancel = CancellationToken::new();
        {
            let _here = self.stay_here()?;
            lock(&self.logins).insert(login_id.clone(), Login { cancel: cancel.clone(), started: None });
        }

        if mode == LoginMode::Device {
            let this = self.clone();
            let id = login_id.clone();
            let client = client_id.clone();
            let cancel_task = cancel.clone();
            self.spawn_task(async move {
                let result = async {
                    let http = this.http()?;
                    let info = unless_cancelled(&cancel_task, microsoft::request_device_code(&http, &client)).await?;
                    this.login_started(LoginStartData {
                        login_id: id.clone(),
                        mode: "device".to_string(),
                        authorize_url: None,
                        user_code: Some(info.user_code.clone()),
                        verification_uri: Some(info.verification_uri.clone()),
                        expires_in: Some(info.expires_in),
                    });
                    let token =
                        microsoft::poll_device_code(&http, &client, &info, &cancel_task).await?;
                    this.finish_login(token, &cancel_task).await
                }
                .await;
                this.finish_login_result(&id, result);
            });
            return Ok(login_id);
        }

        let flow = match microsoft::LoopbackFlow::start(&client_id) {
            Ok(flow) => flow,
            Err(error) => {
                lock(&self.logins).remove(&login_id);
                return Err(error);
            }
        };
        let authorize_url = flow.authorize_url.clone();
        let redirect_uri = flow.redirect_uri.clone();
        let verifier = flow.verifier().to_string();
        self.login_started(LoginStartData {
            login_id: login_id.clone(),
            mode: "browser".to_string(),
            authorize_url: Some(authorize_url),
            user_code: None,
            verification_uri: None,
            expires_in: None,
        });

        let this = self.clone();
        let id = login_id.clone();
        let client = client_id.clone();
        let cancel_task = cancel.clone();
        self.spawn_task(async move {
            let result = async {
                let wait_cancel = cancel_task.clone();
                let code = tokio::task::spawn_blocking(move || flow.wait_for_code(&wait_cancel))
                    .await
                    .map_err(|err| {
                        AppError::detail("auth", crate::core::i18n::pick("登录等待任务失败。", "The sign-in wait failed."), err.to_string())
                    })??;
                let http = this.http()?;
                let token = unless_cancelled(&cancel_task, microsoft::exchange_code(&http, &client, &code, &redirect_uri, &verifier)).await?;
                this.finish_login(token, &cancel_task).await
            }
            .await;
            this.finish_login_result(&id, result);
        });
        Ok(login_id)
    }

    /// Only asks for it: the sign-in stays in the table until it ended, as
    /// it may just be writing the account.
    pub fn cancel_login(&self, login_id: &str) {
        if let Some(login) = lock(&self.logins).get(login_id) {
            login.cancel.cancel();
        }
    }

    /// Kept for a page that is loaded again meanwhile.
    pub(super) fn login_started(&self, data: LoginStartData) {
        if let Some(login) = lock(&self.logins).get_mut(&data.login_id) {
            login.started = Some(data.clone());
        }
        self.send(UiEvent::LoginStarted(data));
    }

    pub(super) async fn session_for_account(&self, account: &Account) -> AppResult<MinecraftSession> {
        if !account.owns_game() {
            return Err(crate::core::accounts::owner_required());
        }
        let settings = self.settings.get();
        let client_id =
            microsoft::validate_client_id(&settings.effective_client_id())?.to_string();
        let _signing_in = self.start_signing_in()?;
        // Two launches at once must not use up the same refresh token: the
        // second waits here and then finds the first one's session.
        let turn = lock(&self.renewals).entry(account.id.clone()).or_default().clone();
        let _turn = turn.lock().await;
        let seen = self.credentials_of(&account.id);
        let refresh_token =
            keychain::load_refresh_token(&account.id)?.ok_or_else(|| {
                AppError::new("auth_expired", crate::core::i18n::pick("登录已过期，请重新登录微软账号。", "Sign-in expired; sign in to your Microsoft account again."))
            })?;
        if let Some(session) = self.cached_session(&account.id, seen)? {
            return Ok(session);
        }
        let http = self.http()?;
        let mut token = microsoft::refresh_ms_token(&http, &client_id, &refresh_token).await?;
        // Kept at once: the steps after this can fail, and the old token may
        // not work a second time.
        if let Some(rotated) = token.refresh_token.take() {
            self.with_credentials(&account.id, seen, || keychain::save_refresh_token(&account.id, &rotated))?;
        }
        let (updated, session, _, lifetime) = match microsoft::complete_login(&http, token).await {
            Ok(result) => result,
            Err(err) => {
                if err.code() == "not_owned" {
                    let revoked = self.with_credentials(&account.id, seen, || {
                        self.forget_session(&account.id);
                        let revoked = Account { ownership: Some(false), ..self.accounts.get(&account.id).ok_or_else(account_changed)? };
                        self.accounts.upsert(revoked)
                    });
                    if revoked.is_ok() {
                        self.send(UiEvent::AccountsChanged(self.accounts.list()));
                    }
                }
                return Err(err);
            }
        };
        self.with_credentials(&account.id, seen, || {
            self.remember_session(&account.id, &session, lifetime);
            self.accounts.upsert(updated)
        })?;
        self.send(UiEvent::AccountsChanged(self.accounts.list()));
        Ok(session)
    }

    /// The remembered session of a Microsoft account, while more than
    /// `SESSION_MARGIN` of it is left; after that it signs in again. Fails
    /// when the account was removed or signed in again since `seen`.
    pub(super) fn cached_session(&self, account_id: &str, seen: u64) -> AppResult<Option<MinecraftSession>> {
        {
            let mut sessions = lock(&self.sessions);
            match sessions.get(account_id) {
                Some((session, until)) if std::time::Instant::now() < *until => return Ok(Some(session.clone())),
                Some(_) => {
                    sessions.remove(account_id);
                    return Ok(None);
                }
                None => {}
            }
        }
        // From before the launcher was restarted. The system may ask the
        // player first, so the sessions aren't locked meanwhile.
        let text = match keychain::load_long_secret(&session_key(account_id)) {
            Ok(Some(text)) => text,
            Ok(None) => return Ok(None),
            Err(error) => {
                // Perhaps only locked for now; it may still be good later.
                tracing::warn!(account = %account_id, %error, "couldn't read the session kept in the keychain");
                return Ok(None);
            }
        };
        let usable = serde_json::from_str::<StoredSession>(&text).ok().and_then(|stored| Some((stored.left(crate::core::util::now_millis())?, stored.session)));
        // While the system was asked, another sign-in may have stored its own.
        self.with_credentials(account_id, seen, || {
            let Some((left, session)) = usable else {
                self.forget_session(account_id);
                return Ok(None);
            };
            lock(&self.sessions).insert(account_id.to_string(), (session.clone(), std::time::Instant::now() + left));
            Ok(Some(session))
        })
    }

    /// Replaces the account's session, in memory and in the keychain. One
    /// that doesn't last long enough to be reused still ends the old one.
    pub(super) fn remember_session(&self, account_id: &str, session: &MinecraftSession, lifetime: Duration) {
        let Some(reusable) = lifetime.checked_sub(SESSION_MARGIN) else {
            return self.forget_session(account_id);
        };
        let until = std::time::Instant::now() + reusable;
        lock(&self.sessions).insert(account_id.to_string(), (session.clone(), until));
        let now = crate::core::util::now_millis();
        let stored = StoredSession { session: session.clone(), saved_at: now, valid_until: now + reusable.as_millis() as i64 };
        let key = session_key(account_id);
        let saved = serde_json::to_string(&stored).map_err(AppError::from).and_then(|text| keychain::save_long_secret(&key, &text));
        if let Err(error) = saved {
            // Only costs a sign-in at the next start, unless the session
            // before this one stays behind.
            tracing::warn!(account = %account_id, %error, "couldn't keep the session in the keychain");
            forget_stored(account_id);
        }
    }

    fn forget_session(&self, account_id: &str) {
        lock(&self.sessions).remove(account_id);
        forget_stored(account_id);
    }

    async fn finish_login(
        &self,
        token: microsoft::OAuthToken,
        cancel: &CancellationToken,
    ) -> AppResult<Account> {
        let cancelled = || AppError::new("cancelled", crate::core::i18n::pick("登录已取消。", "Sign-in cancelled."));
        let http = self.http()?;
        // The Xbox and Minecraft exchanges take a few seconds; a cancel
        // during them stops here instead of waiting.
        let (account, session, refresh_token, lifetime) = tokio::select! {
            result = microsoft::complete_login(&http, token) => result?,
            _ = cancel.cancelled() => return Err(cancelled()),
        };
        // The last check before anything is stored. A cancel after this
        // point is too late; the interface then just shows the new account.
        let _work = self.start_signing_in()?;
        if cancel.is_cancelled() {
            return Err(cancelled());
        }
        {
            // A renewal of the sign-in before this one may still be running.
            let mut credentials = lock(&self.credentials);
            *credentials.entry(account.id.clone()).or_default() += 1;
            if let Some(refresh_token) = refresh_token {
                keychain::save_refresh_token(&account.id, &refresh_token)?;
            }
            self.remember_session(&account.id, &session, lifetime);
            self.accounts.upsert(account.clone())?;
        }
        self.settings.update(|settings| {
            settings.active_account_id = Some(account.id.clone());
        })?;
        Ok(account)
    }

    pub(super) fn finish_login_result(&self, login_id: &str, result: AppResult<Account>) {
        // Out of the table before the page hears of it: one that is loaded
        // again just now must not find a sign-in whose end it has missed.
        lock(&self.logins).remove(login_id);
        let login_id = login_id.to_string();
        match result {
            Ok(account) => self.send(UiEvent::LoginComplete { login_id, account }),
            Err(error) => {
                if error.code() != "cancelled" {
                    tracing::warn!(code = error.code(), error = %error, "microsoft login failed");
                }
                self.send(UiEvent::LoginError { login_id, error: error.to_payload() });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stored_session_is_used_only_while_it_is_valid() {
        let session = MinecraftSession { username: "Alex".into(), uuid: "0".repeat(32), access_token: "token".into(), xuid: None, user_type: "msa".into() };
        let stored = StoredSession { session, saved_at: 1_000, valid_until: 61_000 };
        assert_eq!(stored.left(1_000), Some(Duration::from_secs(60)));
        assert_eq!(stored.left(60_999), Some(Duration::from_millis(1)));
        assert_eq!(stored.left(61_000), None);
        assert_eq!(stored.left(999), None);
        assert_eq!(stored.left(i64::MIN), None);
    }
}
