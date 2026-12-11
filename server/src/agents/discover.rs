//! Penemuan otomatis endpoint agent dari link yang bukan agent langsung:
//!  - website biasa: link MCP/A2A yang tertulis di halaman itu dan di beberapa halaman
//!    setup/docs/integrasi di situs yang sama, plus tebakan `/mcp` untuk halaman depan;
//!  - repo GitHub (agent open source): alamat agent yang sudah online di README.
//! Hanya membaca halaman publik (GET), tidak mengirim pesan ke siapa pun.

use crate::connectors::select::{ConnectorFactory, host_allowed};
use regex::Regex;
use std::sync::LazyLock;
use std::time::Duration;
use url::Url;

const BATAS_HALAMAN: usize = 512 * 1024;
const MAKS_HALAMAN_LANJUT: usize = 4;
const MAKS_CALON: usize = 8;
const WAKTU: Duration = Duration::from_secs(10);

static URL_MUTLAK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"https?://[A-Za-z0-9.\-]+(?::\d+)?(?:/[^\s"'<>`\\)\]}]*)?"#).unwrap());
static HREF: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?i)href\s*=\s*["']([^"'#]+)["']"#).unwrap());
static HALAMAN_PETUNJUK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(setup|docs?\b|documentation|mcp|agent|integrat|connect|developer|/api\b|quick-?start|getting-started|install)").unwrap()
});
static BUKAN_HALAMAN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\.(css|js|mjs|png|jpe?g|gif|svg|webp|ico|woff2?|ttf|mp4|webm|pdf|zip)$").unwrap());

/// Alamat yang kemungkinan endpoint agent: path berakhiran `/mcp`, `/sse`, atau kartu A2A.
pub fn mirip_endpoint(u: &Url) -> bool {
    let p = u.path().trim_end_matches('/').to_ascii_lowercase();
    p.ends_with("/mcp") || p.ends_with("/sse") || p.ends_with("agent-card.json") || p.ends_with("/.well-known/agent.json")
}

pub fn kartu_a2a(u: &str) -> bool {
    let p = u.to_ascii_lowercase();
    p.ends_with("agent-card.json") || p.ends_with("/agent.json")
}

/// Domain dasar (dua label terakhir, tiga untuk `.co.id`, `.ac.id`, `.my.id` dsb.).
fn domain_dasar(host: &str) -> String {
    let h = host.trim_start_matches("www.").to_ascii_lowercase();
    let bagian: Vec<&str> = h.split('.').collect();
    let n = bagian.len();
    let ambil = if n >= 3 && bagian[n - 2].len() <= 3 && bagian[n - 1].len() == 2 { 3 } else { 2 };
    bagian[n.saturating_sub(ambil)..].join(".")
}

fn situs_sama(a: &Url, dasar: &str) -> bool {
    a.host_str().is_some_and(|h| {
        let h = h.to_ascii_lowercase();
        h == dasar || h.ends_with(&format!(".{dasar}"))
    })
}

fn bersihkan(s: &str) -> String {
    s.replace("&quot;", "\"").replace("&amp;", "&").replace("\\u0026", "&").replace("\\/", "/")
}

/// Ambil endpoint dan halaman lanjutan dari teks halaman.
fn urai(teks: &str, dasar_url: &Url) -> (Vec<Url>, Vec<Url>) {
    let teks = bersihkan(teks);
    let mut endpoint = Vec::new();
    let mut halaman = Vec::new();
    let tambah = |u: Url, endpoint: &mut Vec<Url>, halaman: &mut Vec<Url>| {
        if mirip_endpoint(&u) {
            if !endpoint.contains(&u) {
                endpoint.push(u);
            }
        } else if !BUKAN_HALAMAN.is_match(u.path()) && HALAMAN_PETUNJUK.is_match(u.path()) && !halaman.contains(&u) {
            halaman.push(u);
        }
    };
    for m in URL_MUTLAK.find_iter(&teks) {
        let s = m.as_str().trim_end_matches(['.', ',', ';', ':', '\'', '"', '!', '?']);
        if let Ok(mut u) = Url::parse(s) {
            u.set_fragment(None);
            tambah(u, &mut endpoint, &mut halaman);
        }
    }
    for c in HREF.captures_iter(&teks) {
        if let Ok(mut u) = dasar_url.join(c[1].trim()) {
            u.set_fragment(None);
            if matches!(u.scheme(), "http" | "https") {
                tambah(u, &mut endpoint, &mut halaman);
            }
        }
    }
    (endpoint, halaman)
}

async fn boleh(u: &Url, f: &ConnectorFactory) -> bool {
    matches!(u.scheme(), "http" | "https") && (f.allow_private || host_allowed(u).await)
}

/// GET teks halaman, mengikuti maksimal 3 pengalihan (tiap langkah dicek penjaga SSRF).
async fn ambil_teks(f: &ConnectorFactory, url: &Url) -> Option<(Url, String)> {
    ambil_teks_batas(f, url, BATAS_HALAMAN).await
}

/// Seperti `ambil_teks`, dengan batas ukuran sendiri. Permintaan ke api.github.com memakai
/// `GITHUB_TOKEN` kalau ada (batas tanpa token: 60 permintaan per jam per IP).
pub(crate) async fn ambil_teks_batas(f: &ConnectorFactory, url: &Url, batas: usize) -> Option<(Url, String)> {
    let mut u = url.clone();
    for _ in 0..4 {
        if !boleh(&u, f).await {
            return None;
        }
        let mut req = f
            .client
            .get(u.clone())
            .header("accept", "text/html,text/plain,text/markdown,application/json;q=0.8,*/*;q=0.5")
            .header("user-agent", "Mozilla/5.0 (compatible; Sniff/1.0; +https://sniff.rahmateka.my.id)")
            .timeout(WAKTU);
        if u.host_str() == Some("api.github.com")
            && let Ok(t) = std::env::var("GITHUB_TOKEN")
            && !t.trim().is_empty()
        {
            req = req.bearer_auth(t.trim());
        }
        let mut resp = req.send().await.ok()?;
        if resp.status().is_redirection() {
            let lok = resp.headers().get("location")?.to_str().ok()?;
            u = u.join(lok).ok()?;
            continue;
        }
        if !resp.status().is_success() {
            return None;
        }
        let jenis = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(jenis.is_empty() || jenis.contains("text") || jenis.contains("json") || jenis.contains("markdown")) {
            return None;
        }
        let mut buf = Vec::new();
        loop {
            match tokio::time::timeout(WAKTU, resp.chunk()).await {
                Ok(Ok(Some(c))) => {
                    buf.extend_from_slice(&c);
                    if buf.len() > batas {
                        break;
                    }
                }
                _ => break,
            }
        }
        return Some((u, String::from_utf8_lossy(&buf).into_owned()));
    }
    None
}

/// Calon endpoint dari website biasa (urutan: yang tertulis di halaman dulu, lalu tebakan).
pub async fn dari_situs(link: &Url, f: &ConnectorFactory) -> Vec<String> {
    let Some(host) = link.host_str() else { return Vec::new() };
    let dasar = domain_dasar(host);
    let mut calon: Vec<Url> = Vec::new();
    if let Some((akhir, teks)) = ambil_teks(f, link).await {
        let (ep, hal) = urai(&teks, &akhir);
        calon.extend(ep.into_iter().filter(|u| situs_sama(u, &dasar)));
        for h in hal.into_iter().filter(|u| situs_sama(u, &dasar) && u != &akhir).take(MAKS_HALAMAN_LANJUT) {
            if let Some((a2, t2)) = ambil_teks(f, &h).await {
                let (ep2, _) = urai(&t2, &a2);
                for u in ep2.into_iter().filter(|u| situs_sama(u, &dasar)) {
                    if !calon.contains(&u) {
                        calon.push(u);
                    }
                }
            }
        }
    }
    // Halaman depan: tebak alamat MCP yang umum, termasuk subdomain `mcp.` (mis. mcp.deepwiki.com).
    if link.path().trim_matches('/').is_empty() {
        let mut tebakan = Vec::new();
        for p in ["/mcp", "/api/mcp"] {
            let mut u = link.clone();
            u.set_path(p);
            u.set_query(None);
            tebakan.push(u);
        }
        if !host.to_ascii_lowercase().starts_with("mcp.")
            && let Ok(u) = Url::parse(&format!("https://mcp.{dasar}/mcp"))
        {
            tebakan.push(u);
        }
        for u in tebakan {
            if !calon.contains(&u) {
                calon.push(u);
            }
        }
    }
    calon.into_iter().map(|u| u.to_string()).take(MAKS_CALON).collect()
}

/// `github.com/{pemilik}/{repo}` -> (pemilik, repo).
pub fn repo_github(link: &Url) -> Option<(String, String)> {
    let h = link.host_str()?.trim_start_matches("www.").to_ascii_lowercase();
    if h != "github.com" {
        return None;
    }
    let mut seg = link.path_segments()?.filter(|s| !s.is_empty());
    let pemilik = seg.next()?.to_string();
    let repo = seg.next()?.trim_end_matches(".git").to_string();
    Some((pemilik, repo))
}

fn lokal_atau_contoh(u: &Url) -> bool {
    let h = u.host_str().unwrap_or("").to_ascii_lowercase();
    h == "localhost"
        || h.starts_with("127.")
        || h.starts_with("0.0.0.0")
        || h.ends_with("example.com")
        || h.ends_with("example.org")
        || h.contains("your-")
        || h.contains("yourdomain")
        || h == "github.com"
        || h.ends_with("githubusercontent.com")
}

/// Halaman dokumentasi (bukan endpoint), sering berakhiran `/mcp` di README.
fn halaman_dokumen(u: &Url) -> bool {
    let h = u.host_str().unwrap_or("").to_ascii_lowercase();
    let p = u.path().to_ascii_lowercase();
    h.starts_with("docs.") || h.starts_with("doc.") || p.contains("/docs/") || p.contains("/doc/") || u.fragment().is_some()
}

/// README yang mengajarkan menjalankan agent sendiri (npx/uvx/docker/localhost).
static JALAN_SENDIRI: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\bnpx\s|\buvx\s|docker run|localhost:\d+|127\.0\.0\.1:\d+|pip install|npm install").unwrap());

/// Katalog/direktori MCP: halamannya mendaftar banyak server, bukan server itu sendiri.
pub fn katalog_mcp(link: &Url) -> bool {
    let h = link.host_str().unwrap_or("").trim_start_matches("www.").to_ascii_lowercase();
    ["smithery.ai", "mcp.so", "glama.ai", "pulsemcp.com", "mcpservers.org", "mcp.directory", "mcpmarket.com", "lobehub.com", "mcp-get.com", "cursor.directory"]
        .iter()
        .any(|k| h == *k)
}

/// README menyebut server MCP (mis. `app --mcp`, "MCP server", "Model Context Protocol").
static SEBUT_MCP: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\bmcp\b|model context protocol").unwrap());

/// Hasil membaca README repo GitHub.
#[derive(Debug, Default, PartialEq)]
pub struct TemuanRepo {
    /// Calon endpoint agent yang sudah online.
    pub calon: Vec<String>,
    /// README mengajarkan menjalankan agent sendiri (npx, uvx, docker, localhost).
    pub lokal: bool,
    /// README menyebut server MCP.
    pub mcp: bool,
}

/// Data repo dari API GitHub untuk profil rapor.
#[derive(Debug, Default, PartialEq)]
pub struct InfoRepo {
    pub nama: String,
    pub deskripsi: String,
    pub catatan: Vec<String>,
    /// Topik atau deskripsi repo menyebut MCP.
    pub mcp: bool,
}

/// 26387 -> "26.387".
pub(crate) fn ribuan(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    out
}

/// Ringkas jawaban `GET /repos/{pemilik}/{repo}` jadi profil rapor.
pub fn info_dari_json(v: &serde_json::Value) -> Option<InfoRepo> {
    let nama = v.get("full_name")?.as_str()?.to_string();
    let deskripsi = v.get("description").and_then(|d| d.as_str()).unwrap_or("").trim().to_string();
    let mut catatan = Vec::new();
    let bintang = v.get("stargazers_count").and_then(serde_json::Value::as_u64).unwrap_or(0);
    let lisensi = v
        .pointer("/license/spdx_id")
        .and_then(|l| l.as_str())
        .filter(|l| !l.is_empty() && *l != "NOASSERTION");
    catatan.push(match lisensi {
        Some(l) => format!("{} bintang di GitHub, lisensi {l}.", ribuan(bintang)),
        None => format!("{} bintang di GitHub.", ribuan(bintang)),
    });
    if let Some(t) = v
        .get("pushed_at")
        .and_then(|t| t.as_str())
        .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
    {
        catatan.push(format!("Terakhir diperbarui {}.", t.format("%d\u{2011}%m\u{2011}%Y")));
    }
    if v.get("archived").and_then(serde_json::Value::as_bool) == Some(true) {
        catatan.push("Repo ini sudah diarsipkan pemiliknya dan tidak dikembangkan lagi.".into());
    }
    if let Some(h) = v.get("homepage").and_then(|h| h.as_str()).map(str::trim).filter(|h| h.starts_with("http")) {
        catatan.push(format!("Situs resmi menurut repo ini: {h}"));
    }
    let topik_mcp = v
        .get("topics")
        .and_then(|t| t.as_array())
        .is_some_and(|t| t.iter().filter_map(|x| x.as_str()).any(|x| x == "mcp" || x.contains("model-context-protocol") || x.starts_with("mcp-")));
    let mcp = topik_mcp || SEBUT_MCP.is_match(&deskripsi);
    Some(InfoRepo { nama, deskripsi, catatan, mcp })
}

/// Data repo dari API GitHub (tanpa token, jadi bisa gagal kena batas; rapor tetap jalan).
pub async fn info_github(pemilik: &str, repo: &str, f: &ConnectorFactory) -> Option<InfoRepo> {
    let u = Url::parse(&format!("https://api.github.com/repos/{pemilik}/{repo}")).ok()?;
    let (_, teks) = ambil_teks(f, &u).await?;
    info_dari_json(&serde_json::from_str(&teks).ok()?)
}

/// Calon endpoint agent yang sudah online dari README repo GitHub, plus apakah README
/// mengajarkan menjalankan agent sendiri (lokal) dan apakah menyebut server MCP.
pub async fn dari_github(pemilik: &str, repo: &str, f: &ConnectorFactory) -> TemuanRepo {
    let mut calon: Vec<String> = Vec::new();
    let mut lokal = false;
    let mut mcp = false;
    for nama in ["README.md", "readme.md", "README.MD", "README"] {
        let Ok(u) = Url::parse(&format!("https://raw.githubusercontent.com/{pemilik}/{repo}/HEAD/{nama}")) else {
            continue;
        };
        if let Some((akhir, teks)) = ambil_teks(f, &u).await {
            lokal = JALAN_SENDIRI.is_match(&teks);
            mcp = SEBUT_MCP.is_match(&teks);
            let (ep, _) = urai(&teks, &akhir);
            for e in ep.into_iter().filter(|u| !lokal_atau_contoh(u) && !halaman_dokumen(u)) {
                let s = e.to_string();
                if !calon.contains(&s) {
                    calon.push(s);
                }
            }
            break;
        }
    }
    calon.truncate(MAKS_CALON);
    TemuanRepo { calon, lokal, mcp }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoint_dan_halaman_lanjut_dari_teks() {
        let dasar = Url::parse("https://agentuiux.com/").unwrap();
        let html = r#"<a href="/setup">Agent setup</a><a href="/auth/login">Sign in</a>
            <pre>{ &quot;url&quot;: &quot;https://agentuiux.com/mcp&quot;, }</pre>
            <a href="/logo.png">x</a> lihat juga https://mcp.deepwiki.com/mcp."#;
        let (ep, hal) = urai(html, &dasar);
        let ep: Vec<String> = ep.iter().map(|u| u.to_string()).collect();
        assert!(ep.contains(&"https://agentuiux.com/mcp".to_string()), "{ep:?}");
        assert!(ep.contains(&"https://mcp.deepwiki.com/mcp".to_string()));
        let hal: Vec<String> = hal.iter().map(|u| u.to_string()).collect();
        assert_eq!(hal, vec!["https://agentuiux.com/setup"]);
    }

    #[test]
    fn situs_sama_pakai_domain_dasar() {
        let d = domain_dasar("www.agentuiux.com");
        assert_eq!(d, "agentuiux.com");
        assert!(situs_sama(&Url::parse("https://api.agentuiux.com/mcp").unwrap(), &d));
        assert!(!situs_sama(&Url::parse("https://mcp.deepwiki.com/mcp").unwrap(), &d));
        assert_eq!(domain_dasar("cekagent.rahmateka.my.id"), "rahmateka.my.id");
        assert_eq!(domain_dasar("toko.co.id"), "toko.co.id");
    }

    #[test]
    fn info_repo_github_untuk_profil() {
        let v = serde_json::json!({
            "full_name": "jub0t/Concat",
            "description": "The open-source CapCut alternative (with MCP).",
            "stargazers_count": 26387,
            "license": {"spdx_id": "AGPL-3.0"},
            "pushed_at": "2026-12-10T08:00:00Z",
            "archived": false,
            "homepage": "https://concatapp.com",
            "topics": ["video-editor", "model-context-protocol"]
        });
        let i = info_dari_json(&v).unwrap();
        assert_eq!(i.nama, "jub0t/Concat");
        assert!(i.mcp);
        assert_eq!(
            i.catatan,
            vec![
                "26.387 bintang di GitHub, lisensi AGPL-3.0.".to_string(),
                "Terakhir diperbarui 10\u{2011}12\u{2011}2026.".to_string(),
                "Situs resmi menurut repo ini: https://concatapp.com".to_string(),
            ]
        );
        let arsip = info_dari_json(&serde_json::json!({"full_name": "a/b", "stargazers_count": 7, "archived": true, "license": {"spdx_id": "NOASSERTION"}})).unwrap();
        assert_eq!(arsip.catatan[0], "7 bintang di GitHub.");
        assert!(arsip.catatan.iter().any(|c| c.contains("diarsipkan")));
        assert!(!arsip.mcp);
        assert_eq!(ribuan(1_234_567), "1.234.567");
        assert_eq!(ribuan(999), "999");
    }

    #[test]
    fn repo_github_dikenali() {
        let u = Url::parse("https://github.com/modelcontextprotocol/servers/tree/main").unwrap();
        assert_eq!(repo_github(&u), Some(("modelcontextprotocol".into(), "servers".into())));
        assert_eq!(repo_github(&Url::parse("https://github.com/rhmatzeka").unwrap()), None);
        assert_eq!(repo_github(&Url::parse("https://gitlab.com/a/b").unwrap()), None);
    }

    #[test]
    fn dokumen_dan_katalog_dikenali() {
        assert!(halaman_dokumen(&Url::parse("https://docs.windsurf.com/windsurf/cascade/mcp").unwrap()));
        assert!(halaman_dokumen(&Url::parse("https://code.visualstudio.com/docs/copilot/chat/mcp").unwrap()));
        assert!(!halaman_dokumen(&Url::parse("https://mcp.context7.com/mcp").unwrap()));
        assert!(katalog_mcp(&Url::parse("https://smithery.ai/server/@upstash/context7-mcp").unwrap()));
        assert!(katalog_mcp(&Url::parse("https://mcp.so/server/context7").unwrap()));
        assert!(!katalog_mcp(&Url::parse("https://mcp.context7.com/mcp").unwrap()));
        // Server MCP yang di-host di subdomain katalog bukan halaman katalog.
        assert!(!katalog_mcp(&Url::parse("https://remote.mcpservers.org/fetch/mcp").unwrap()));
        assert!(!katalog_mcp(&Url::parse("https://server.smithery.ai/@upstash/context7-mcp/mcp").unwrap()));
        assert!(JALAN_SENDIRI.is_match("Jalankan `npx @playwright/mcp@latest`"));
    }

    #[test]
    fn readme_lokal_dan_contoh_dibuang() {
        for s in ["http://localhost:3000/mcp", "https://example.com/mcp", "https://your-domain.com/mcp"] {
            assert!(lokal_atau_contoh(&Url::parse(s).unwrap()), "{s}");
        }
        assert!(!lokal_atau_contoh(&Url::parse("https://mcp.context7.com/mcp").unwrap()));
    }
}
