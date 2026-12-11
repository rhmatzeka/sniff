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

fn erc8004(chain: u64, registry: &str, agent_id: &str) -> Option<Target> {
    let ok_reg = registry.len() == 42
        && registry.starts_with("0x")
        && registry[2..].chars().all(|c| c.is_ascii_hexdigit());
    let id = agent_id.trim_start_matches('0');
    let id = if id.is_empty() { "0" } else { id };
    if !ok_reg || id.len() > 78 || !id.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let reg = registry.to_ascii_lowercase();
    let canonical = format!("erc8004:{chain}:{reg}:{id}");
    use crate::agents::erc8004::{explorer, nama_chain};
    Some(Target {
        kind: TargetKind::Erc8004,
        id: make_id(&canonical),
        display: format!("Agent #{id} ERC-8004 {}", nama_chain(chain)),
        url: explorer(chain).map(|e| format!("{e}/nft/{reg}/{id}")),
        canonical,
        username: None,
    })
}

/// `erc8004:{chain}:{registry}:{id}` atau `eip155:{chain}:{registry}:{id}` (pemisah terakhir `:` atau `/`).
fn erc8004_teks(input: &str) -> Option<Target> {
    let rest = input
        .strip_prefix("erc8004:")
        .or_else(|| input.strip_prefix("eip155:"))?;
    let (chain, rest) = rest.split_once(':')?;
    let (reg, id) = rest.split_once([':', '/'])?;
    erc8004(chain.parse().ok()?, reg, id)
}

/// Link explorer NFT identitas agent: `…/nft/{registry}/{id}`, `…/token/{registry}?a={id}`, atau
/// gaya Blockscout `…/token/{registry}/instance/{id}`.
fn erc8004_explorer(u: &Url, host: &str) -> Option<Target> {
    let chain = crate::agents::erc8004::chain_dari_host(host)?;
    let seg: Vec<&str> = u.path_segments()?.filter(|s| !s.is_empty()).collect();
    match seg.as_slice() {
        ["nft", reg, id] => erc8004(chain, reg, id),
        ["token", reg] => {
            let id = u.query_pairs().find(|(k, _)| k == "a")?.1.to_string();
            erc8004(chain, reg, &id)
        }
        ["token", reg, id] | ["token", reg, "instance", id] => erc8004(chain, reg, id),
        _ => None,
    }
}

/// Kenali input pengguna (link web, link Telegram, @username, atau agent ERC-8004) sebagai satu
/// target kanonik.
pub fn detect_target(input: &str) -> Option<Target> {
    let input = input.trim();
    if input.is_empty() || input.chars().any(char::is_whitespace) {
        return None;
    }
    if let Some(t) = erc8004_teks(&input.to_ascii_lowercase()) {
        return Some(t);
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

    if let Some(t) = erc8004_explorer(&parsed, &host) {
        return Some(t);
    }
    if TG_HOSTS.contains(&host.as_str()) {
        let first = parsed.path_segments()?.next().unwrap_or("");
        return telegram(first);
    }
    let literal_ip = matches!(parsed.host(), Some(url::Host::Ipv4(_) | url::Host::Ipv6(_)));
    if !(host.contains('.') || host == "localhost" || literal_ip) {
        return None;
    }
    let path = parsed.path().trim_end_matches('/');
    // Link clone repo GitHub (`.../repo.git`) sama dengan halaman repo-nya.
    let path = if authority_is_github(&host) { path.strip_suffix(".git").unwrap_or(path) } else { path };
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

fn authority_is_github(host: &str) -> bool {
    host == "github.com"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn github_clone_link_is_the_repo_page() {
        let a = detect_target("https://github.com/jub0t/Concat.git").unwrap();
        let b = detect_target("github.com/jub0t/Concat").unwrap();
        assert_eq!(a.canonical, b.canonical);
        assert_eq!(a.display, "github.com/jub0t/Concat");
        // Selain GitHub, akhiran .git tidak disentuh.
        assert_eq!(detect_target("https://contoh.com/a.git").unwrap().display, "contoh.com/a.git");
    }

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
    fn erc8004_inputs_are_one_target() {
        let reg = "0x9CbDe420cB13961d023Da1b999d8AE98c1d4c0EE";
        let forms = [
            format!("eip155:11155111:{reg}:42"),
            format!("erc8004:11155111:{reg}/42"),
            format!("https://sepolia.etherscan.io/nft/{reg}/42"),
            format!("sepolia.etherscan.io/token/{reg}?a=42"),
        ];
        let first = detect_target(&forms[0]).unwrap();
        assert_eq!(first.kind, TargetKind::Erc8004);
        assert_eq!(first.canonical, format!("erc8004:11155111:{}:42", reg.to_ascii_lowercase()));
        for f in &forms {
            assert_eq!(detect_target(f).unwrap().id, first.id, "{f}");
        }
        assert!(detect_target("eip155:1:0x123:4").is_none());
        // Monad testnet: monadscan, monadvision, dan alamat lama monadexplorer.
        let monad = [
            format!("eip155:10143:{reg}:7"),
            format!("https://testnet.monadscan.com/nft/{reg}/7"),
            format!("https://testnet.monadvision.com/nft/{reg}/7"),
            format!("testnet.monadexplorer.com/nft/{reg}/7"),
        ];
        let m0 = detect_target(&monad[0]).unwrap();
        assert_eq!(m0.canonical, format!("erc8004:10143:{}:7", reg.to_ascii_lowercase()));
        assert_eq!(m0.display, "Agent #7 ERC-8004 Monad Testnet");
        assert_eq!(
            m0.url.as_deref(),
            Some(format!("https://testnet.monadscan.com/nft/{}/7", reg.to_ascii_lowercase()).as_str())
        );
        for f in &monad {
            assert_eq!(detect_target(f).unwrap().id, m0.id, "{f}");
        }
        // Chain lain: explorer Etherscan dan Blockscout dikenali, nama chain ikut di tampilan.
        let reg8004 = "0x8004A169FB4a3325136EB29fA0ceB6D2e539a432";
        let base = detect_target(&format!("https://basescan.org/nft/{reg8004}/1")).unwrap();
        assert_eq!(base.canonical, format!("erc8004:8453:{}:1", reg8004.to_ascii_lowercase()));
        assert!(base.display.ends_with("Base"));
        let arb = detect_target(&format!("arbitrum.blockscout.com/token/{reg8004}/instance/5")).unwrap();
        assert_eq!(arb.canonical, format!("erc8004:42161:{}:5", reg8004.to_ascii_lowercase()));
        assert_eq!(arb.url.as_deref(), Some(format!("https://arbiscan.io/nft/{}/5", reg8004.to_ascii_lowercase()).as_str()));
        let bnb = detect_target(&format!("eip155:56:{reg8004}:9")).unwrap();
        assert!(bnb.display.ends_with("BNB Chain"));
        // Halaman etherscan lain tetap link web biasa.
        assert_eq!(detect_target("https://etherscan.io/address/0xabc").unwrap().kind, TargetKind::Web);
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
