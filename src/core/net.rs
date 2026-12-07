//! The proxy every HTTP client of the launcher goes through: the system's
//! (macOS and Windows proxy settings, or the usual environment variables),
//! none, or one the user typed in.
use std::sync::RwLock;

use crate::core::error::{AppError, AppResult};
use crate::core::settings::{ProxyMode, Settings};

#[derive(Clone)]
enum Route {
    System,
    Direct,
    Via(Box<reqwest::Proxy>),
}

static ROUTE: RwLock<Route> = RwLock::new(Route::System);

fn route(settings: &Settings) -> AppResult<Route> {
    Ok(match settings.proxy_mode {
        ProxyMode::System => Route::System,
        ProxyMode::None => Route::Direct,
        ProxyMode::Custom => Route::Via(Box::new(parse(&settings.proxy_url)?)),
    })
}

/// Checks the settings' proxy without applying it.
pub fn check(settings: &Settings) -> AppResult<()> {
    route(settings).map(|_| ())
}

/// Applies the settings' proxy to clients built from now on.
pub fn configure(settings: &Settings) -> AppResult<()> {
    let route = route(settings)?;
    *ROUTE.write().unwrap_or_else(|poisoned| poisoned.into_inner()) = route;
    Ok(())
}

/// Returns `true` when `url` targets a loopback, private, link-local, or
/// unspecified IP literal (or `localhost`), used to block redirect SSRF.
pub(crate) fn is_private_or_loopback_host(url: &reqwest::Url) -> bool {
    match url.host() {
        Some(url::Host::Domain(host)) => {
            let lower = host.trim_end_matches('.').to_ascii_lowercase();
            lower == "localhost" || lower.ends_with(".localhost")
        }
        Some(url::Host::Ipv4(ip)) => {
            ip.is_loopback()
                || ip.is_private()
                || ip.is_link_local()
                || ip.is_unspecified()
                || ip.is_broadcast()
                || (ip.octets()[0] == 100 && (ip.octets()[1] & 0b1100_0000) == 64) // CGNAT 100.64.0.0/10
        }
        Some(url::Host::Ipv6(ip)) => {
            ip.is_loopback()
                || ip.is_unspecified()
                || (ip.segments()[0] & 0xfe00) == 0xfc00 // unique local fc00::/7
                || (ip.segments()[0] & 0xffc0) == 0xfe80 // link-local fe80::/10
                || ip.to_ipv4_mapped().is_some_and(|v4| {
                    v4.is_loopback()
                        || v4.is_private()
                        || v4.is_link_local()
                        || v4.is_unspecified()
                        || v4.is_broadcast()
                        || (v4.octets()[0] == 100 && (v4.octets()[1] & 0b1100_0000) == 64)
                })
        }
        None => true,
    }
}

fn redirect_policy() -> reqwest::redirect::Policy {
    let cf_proxy_host = option_env!("MC_LAUNCHER_CURSEFORGE_URL")
        .and_then(|u| reqwest::Url::parse(u.trim()).ok())
        .and_then(|u| u.host_str().map(str::to_ascii_lowercase));
    reqwest::redirect::Policy::custom(move |attempt| {
        if attempt.previous().len() >= 10 {
            return attempt.error("too many redirects");
        }
        let next = attempt.url();
        let prev = attempt.previous().last();
        // Never follow HTTPS -> non-HTTPS downgrades.
        if prev.is_some_and(|u| u.scheme() == "https") && next.scheme() != "https" {
            return attempt.error("blocked HTTPS downgrade redirect");
        }
        // Never follow redirects from public hosts into loopback/private/link-local space.
        if prev.is_some_and(|u| !is_private_or_loopback_host(u)) && is_private_or_loopback_host(next) {
            return attempt.error("blocked redirect to private or loopback address");
        }
        // Prevent custom `x-api-key` leakage across origins from CurseForge API / proxy.
        if let Some(prev_url) = prev {
            let prev_host = prev_url.host_str().unwrap_or("").to_ascii_lowercase();
            let next_host = next.host_str().unwrap_or("").to_ascii_lowercase();
            let is_cf_api = prev_host == "api.curseforge.com"
                || cf_proxy_host.as_deref().is_some_and(|h| h == prev_host);
            if is_cf_api
                && (next_host != prev_host
                    || next.scheme() != prev_url.scheme()
                    || next.port_or_known_default() != prev_url.port_or_known_default())
            {
                return attempt.error("blocked cross-origin redirect on authenticated API");
            }
        }
        attempt.follow()
    })
}

/// A client builder with the launcher's user agent, hardened redirect policy, and proxy.
pub fn builder() -> reqwest::ClientBuilder {
    let builder = reqwest::Client::builder()
        .https_only(true)
        .redirect(redirect_policy())
        .user_agent(concat!(
            "saudademjj/islet-launcher/",
            env!("CARGO_PKG_VERSION"),
            " (https://github.com/saudademjj/islet-launcher)"
        ));
    match ROUTE.read().unwrap_or_else(|poisoned| poisoned.into_inner()).clone() {
        Route::System => builder,
        Route::Direct => builder.no_proxy(),
        Route::Via(proxy) => builder.proxy(*proxy),
    }
}

/// `http://`, `https://`, `socks5://` or `socks5h://`, with a host and port.
fn parse(text: &str) -> AppResult<reqwest::Proxy> {
    let invalid = || {
        AppError::new(
            "proxy",
            crate::core::i18n::pick(
                "代理地址无效，应类似 http://127.0.0.1:7890 或 socks5://127.0.0.1:7891。",
                "Invalid proxy address; it should look like http://127.0.0.1:7890 or socks5://127.0.0.1:7891.",
            ),
        )
    };
    let url = reqwest::Url::parse(text.trim()).map_err(|_| invalid())?;
    let known = ["http", "https", "socks5", "socks5h"].contains(&url.scheme());
    if !known || url.host_str().is_none_or(str::is_empty) || url.port_or_known_default().is_none() {
        return Err(invalid());
    }
    reqwest::Proxy::all(url.as_str()).map_err(|_| invalid())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proxy_addresses_need_a_known_scheme_and_a_port() {
        assert!(parse("http://127.0.0.1:7890").is_ok());
        assert!(parse(" socks5://127.0.0.1:7891 ").is_ok());
        assert!(parse("http://proxy.example.com").is_ok());
        assert!(parse("socks5://127.0.0.1").is_err());
        assert!(parse("ftp://127.0.0.1:21").is_err());
        assert!(parse("127.0.0.1:7890").is_err());
        assert!(parse("").is_err());
    }
}
