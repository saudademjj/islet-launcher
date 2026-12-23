//! The proxy every HTTP client of the launcher goes through: the system's
//! (macOS and Windows proxy settings, or the usual environment variables),
//! none, or one the user typed in.
use std::sync::RwLock;

use reqwest::header::HeaderValue;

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

/// Applies the settings' proxy to clients built from now on, and the
/// player's CurseForge key to downloads that need it.
pub fn configure(settings: &Settings) -> AppResult<()> {
    let route = route(settings)?;
    *CURSEFORGE_KEY.write().unwrap_or_else(|poisoned| poisoned.into_inner()) = key_header(&settings.curseforge_key);
    *ROUTE.write().unwrap_or_else(|poisoned| poisoned.into_inner()) = route;
    Ok(())
}

/// The player's own CurseForge key, for `get`.
static CURSEFORGE_KEY: RwLock<Option<HeaderValue>> = RwLock::new(None);

/// CurseForge's download host. Since July 2026 it answers only requests that
/// carry an API key.
const CURSEFORGE_CDN: &str = "edge.forgecdn.net";

/// A CurseForge key as a header value.
pub(crate) fn key_header(key: &str) -> Option<HeaderValue> {
    let mut value = HeaderValue::from_str(key.trim()).ok().filter(|value| !value.is_empty())?;
    // Keeps it out of debug output.
    value.set_sensitive(true);
    Some(value)
}

/// Whether the CurseForge key belongs on a request for `url`: only on the
/// download host itself, never on a page or mirror that merely looks like it.
fn needs_curseforge_key(url: &reqwest::Url) -> bool {
    url.scheme() == "https" && url.port().is_none() && url.host_str() == Some(CURSEFORGE_CDN)
}

/// A download request. Every download goes through here, so a file from
/// CurseForge carries the player's key wherever it is needed.
pub(crate) fn get(client: &reqwest::Client, url: &str) -> reqwest::RequestBuilder {
    let request = client.get(url);
    if !reqwest::Url::parse(url).is_ok_and(|url| needs_curseforge_key(&url)) {
        return request;
    }
    match CURSEFORGE_KEY.read().unwrap_or_else(|poisoned| poisoned.into_inner()).clone() {
        Some(key) => request.header("x-api-key", key),
        None => request,
    }
}

/// Whether a redirect would carry the `x-api-key` header to someone else:
/// reqwest drops only the usual credentials when the host changes.
fn leaks_curseforge_key(from: &reqwest::Url, to: &reqwest::Url, relay_host: Option<&str>) -> bool {
    let same_origin = from.scheme() == to.scheme() && from.host() == to.host() && from.port_or_known_default() == to.port_or_known_default();
    let host = from.host_str().unwrap_or("");
    let own_cdn = |url: &reqwest::Url| url.scheme() == "https" && url.port().is_none() && url.host_str().is_some_and(|host| host.ends_with(".forgecdn.net"));
    if own_cdn(from) {
        // CurseForge sends downloads on between its own hosts.
        return !own_cdn(to);
    }
    (host == "api.curseforge.com" || relay_host == Some(host)) && !same_origin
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
        // Prevent custom `x-api-key` leakage across origins from the CurseForge API, relay or CDN.
        if prev.is_some_and(|prev| leaks_curseforge_key(prev, next, cf_proxy_host.as_deref())) {
            return attempt.error("blocked cross-origin redirect on authenticated API");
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
    fn the_curseforge_key_goes_only_to_the_download_host() {
        let needs = |url: &str| needs_curseforge_key(&reqwest::Url::parse(url).unwrap());
        assert!(needs("https://edge.forgecdn.net/files/4712/868/jei.jar"));
        for other in [
            "http://edge.forgecdn.net/files/a.jar",
            "https://edge.forgecdn.net:8443/files/a.jar",
            "https://edge.forgecdn.net.example.com/a.jar",
            "https://example.com/edge.forgecdn.net/a.jar",
            "https://edge.forgecdn.net@example.com/a.jar",
            "https://mediafilez.forgecdn.net/files/a.jar",
            "https://cdn.modrinth.com/a.jar",
        ] {
            assert!(!needs(other), "{other}");
        }
        assert!(key_header("  ").is_none());
        assert!(key_header("line\nbreak").is_none());
        assert!(key_header(" $2a$10$abc ").is_some_and(|value| value.is_sensitive() && value == "$2a$10$abc"));
    }

    #[test]
    fn redirects_never_take_the_curseforge_key_elsewhere() {
        let leaks = |from: &str, to: &str| leaks_curseforge_key(&reqwest::Url::parse(from).unwrap(), &reqwest::Url::parse(to).unwrap(), Some("relay.example.com"));
        assert!(!leaks("https://edge.forgecdn.net/a", "https://mediafilez.forgecdn.net/a"));
        assert!(leaks("https://edge.forgecdn.net/a", "https://mediafilez.forgecdn.net:8443/a"));
        assert!(leaks("https://edge.forgecdn.net/a", "https://example.com/a"));
        assert!(leaks("https://edge.forgecdn.net/a", "https://forgecdn.net.example.com/a"));
        assert!(leaks("https://mediafilez.forgecdn.net/a", "https://example.com/a"));
        assert!(leaks("https://api.curseforge.com/v1", "https://edge.forgecdn.net/a"));
        assert!(leaks("https://relay.example.com/v1", "https://relay.example.com:444/v1"));
        assert!(!leaks("https://api.curseforge.com/v1", "https://api.curseforge.com/v2"));
        assert!(!leaks("https://github.com/a", "https://objects.githubusercontent.com/a"));
    }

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
