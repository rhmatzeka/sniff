use super::types::{Target, TargetKind};
use sha2::{Digest, Sha256};
use url::Url;

const TG_HOSTS: [&str; 3] = ["t.me", "telegram.me", "telegram.dog"];

fn make_id(canonical: &str) -> String {
    hex::encode(Sha256::digest(canonical.as_bytes()))
}

fn valid_username(u: &str) -> bool {
    (5..=32).contains(&u.len())
        && u.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn telegram(username: &str) -> Option<Target> {
    let username = username.to_ascii_lowercase();
    if !valid_username(&username) {
        return None;
    }
    let canonical = format!("tg:{username}");
    Some(Target {
        kind: TargetKind::Telegram,
        id: make_id(&canonical),
        display: format!("@{username}"),
        canonical,
        url: Some(format!("https://t.me/{username}")),
        username: Some(username),
    })
}

/// Kenali input pengguna (link web, link Telegram, atau @username) sebagai satu target kanonik.
pub fn detect_target(input: &str) -> Option<Target> {
    let input = input.trim();
    if input.is_empty() || input.chars().any(char::is_whitespace) {
        return None;
    }
    if let Some(name) = input.strip_prefix('@') {
        return telegram(name);
    }

    let with_scheme = if input.contains("://") {
        input.to_string()
    } else {
        format!("https://{input}")
    };
    let parsed = Url::parse(&with_scheme).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    let host = parsed.host_str()?.to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host).to_string();

    if TG_HOSTS.contains(&host.as_str()) {
        let first = parsed.path_segments()?.next().unwrap_or("");
        return telegram(first);
    }
    let literal_ip = matches!(parsed.host(), Some(url::Host::Ipv4(_) | url::Host::Ipv6(_)));
    if !(host.contains('.') || host == "localhost" || literal_ip) {
        return None;
    }
    let path = parsed.path().trim_end_matches('/');
    // `Url::port()` kosong untuk port bawaan skema, jadi port non-bawaan selalu ikut.
    let authority = match parsed.port() {
        Some(p) => format!("{host}:{p}"),
        None => host,
    };
    let canonical = format!("web:{authority}{path}");
    Some(Target {
        kind: TargetKind::Web,
        id: make_id(&canonical),
        display: format!("{authority}{path}"),
        url: Some(format!("{}://{authority}{path}", parsed.scheme())),
        canonical,
        username: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn telegram_forms_are_one_target() {
        let forms = [
            "@CuanCepatBot",
            "t.me/CuanCepatBot",
            "https://t.me/cuancepatbot?start=abc",
            "telegram.me/CuanCepatBot/",
        ];
        let first = detect_target(forms[0]).unwrap();
        for f in forms {
            let t = detect_target(f).unwrap_or_else(|| panic!("{f}"));
            assert_eq!(t.kind, TargetKind::Telegram);
            assert_eq!(t.canonical, "tg:cuancepatbot");
            assert_eq!(t.username.as_deref(), Some("cuancepatbot"));
            assert_eq!(t.id, first.id);
        }
    }

    #[test]
    fn web_forms_are_one_target() {
        let a = detect_target("https://www.Contoh.com/chat/?x=1#a").unwrap();
        let b = detect_target("contoh.com/chat").unwrap();
        for t in [&a, &b] {
            assert_eq!(t.kind, TargetKind::Web);
            assert_eq!(t.canonical, "web:contoh.com/chat");
        }
        assert_eq!(a.id, b.id);
        assert!(a.url.as_deref().unwrap().starts_with("https://"));
        assert_eq!(b.url.as_deref(), Some("https://contoh.com/chat"));
        let h = detect_target("http://contoh.com/chat").unwrap();
        assert!(h.url.unwrap().starts_with("http://"));
    }

    #[test]
    fn non_default_port_is_kept() {
        let a = detect_target("contoh.com:8080/chat").unwrap();
        let b = detect_target("contoh.com:3000/chat").unwrap();
        let c = detect_target("https://contoh.com:443/chat").unwrap();
        let d = detect_target("contoh.com/chat").unwrap();
        assert_eq!(a.canonical, "web:contoh.com:8080/chat");
        assert_eq!(a.url.as_deref(), Some("https://contoh.com:8080/chat"));
        assert_ne!(a.id, b.id);
        assert_eq!(c.id, d.id);
    }

    #[test]
    fn localhost_and_ip_hosts_are_accepted() {
        let l = detect_target("http://localhost:8790/agent/penipu").unwrap();
        assert_eq!(l.kind, TargetKind::Web);
        assert_eq!(l.canonical, "web:localhost:8790/agent/penipu");
        assert_eq!(l.url.as_deref(), Some("http://localhost:8790/agent/penipu"));
        let i = detect_target("http://127.0.0.1:8790/x").unwrap();
        assert_eq!(i.canonical, "web:127.0.0.1:8790/x");
        let v6 = detect_target("http://[::1]:8790/x").unwrap();
        assert_eq!(v6.canonical, "web:[::1]:8790/x");
        assert!(detect_target("intranet/chat").is_none());
    }

    #[test]
    fn id_is_sha256_of_canonical() {
        let t = detect_target("@CuanCepatBot").unwrap();
        assert_eq!(t.id.len(), 64);
        assert!(t.id.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn rejects_garbage() {
        for s in [
            "halo",
            "",
            "  ",
            "ftp://x.com",
            "t.me/",
            "@ab",
            "halo dunia.com",
        ] {
            assert!(detect_target(s).is_none(), "{s:?}");
        }
    }
}
