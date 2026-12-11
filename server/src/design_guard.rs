//! Penjaga desain: crawler AI, agent AI yang mengambil halaman untuk usernya, browser otomatis,
//! dan alat pengeruk tidak mendapat beranda maupun aset desain (CSS, gambar, video, font).
//! Rapor (`/r/…`), API, robots, sitemap, dan `.well-known` tetap terbuka supaya rapor bisa dibaca
//! dan dibagikan. Mesin pencari biasa dan bot pratinjau link (WhatsApp, Telegram, X) tidak
//! diblokir. Ini penghalang, bukan jaminan: User-Agent bisa dipalsukan dan layar bisa di-screenshot.

use axum::extract::Request;
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use std::sync::OnceLock;

/// Potongan User-Agent (huruf kecil) yang ditolak.
const DITOLAK: &[&str] = &[
    // crawler pelatihan dan pencarian AI
    "gptbot", "oai-searchbot", "chatgpt", "claudebot", "claude-web", "claude-user",
    "claude-searchbot", "anthropic-ai", "ccbot", "perplexity", "bytespider", "amazonbot",
    "applebot-extended", "meta-externalagent", "meta-externalfetcher", "facebookbot",
    "googleother", "google-cloudvertexbot", "diffbot", "imagesiftbot", "omgili", "cohere",
    "youbot", "timpibot", "ai2bot", "duckassistbot", "mistralai", "novellum", "petalbot",
    "kangaroo bot", "img2dataset", "webzio", "iaskspider", "panscient", "sidetrade",
    // browser otomatis dan alat pengeruk
    "headlesschrome", "headless", "puppeteer", "playwright", "selenium", "webdriver",
    "phantomjs", "firecrawl", "jina", "crawl4ai", "apify", "scrapingbee", "zenrows",
    "browserless", "scrapy", "python-requests", "python-httpx", "python-urllib", "aiohttp",
    "httpx", "go-http-client", "node-fetch", "axios", "undici", "got (", "curl", "wget",
    "libwww", "java/", "okhttp", "httrack", "wpull", "siteexplorer",
];

pub fn penyalin(ua: &str) -> bool {
    let ua = ua.trim().to_ascii_lowercase();
    ua.is_empty() || DITOLAK.iter().any(|p| ua.contains(p))
}

/// Jalur yang tetap boleh diambil siapa saja.
pub fn jalur_terbuka(path: &str) -> bool {
    path.starts_with("/r/")
        || path.starts_with("/en/r/")
        || path.starts_with("/api/")
        || path.starts_with("/.well-known/")
        || matches!(
            path,
            "/robots.txt"
                | "/sitemap.xml"
                // ikon situs: dipakai crawler favicon Google dan pratinjau tautan
                | "/favicon.ico"
                | "/favicon.svg"
                | "/apple-touch-icon.png"
                | "/icon-192.png"
                | "/icon-512.png"
                | "/site.webmanifest"
        )
}

/// Aset desain: hanya diberikan kalau dimuat oleh halaman Sniff sendiri di browser, bukan
/// dibuka langsung, disimpan lewat tab baru, atau diunduh skrip. Tidak boleh disimpan di cache
/// Cloudflare (lihat `cache_aset`), karena salinan di edge tidak melewati penjaga ini.
pub fn aset_desain(path: &str) -> bool {
    ["/comic/", "/_astro/", "/fonts/", "/music/"]
        .iter()
        .any(|p| path.starts_with(p))
}

/// Browser asli mengirim `Sec-Fetch-Site`/`Sec-Fetch-Dest`. Browser lama tanpa itu dinilai dari
/// `Referer` (harus host yang sama). Skrip tanpa header ini ditolak.
pub fn dimuat_halaman(h: &axum::http::HeaderMap) -> bool {
    let get = |k: &str| h.get(k).and_then(|v| v.to_str().ok()).unwrap_or("");
    let site = get("sec-fetch-site");
    if !site.is_empty() {
        return site == "same-origin"
            && matches!(
                get("sec-fetch-dest"),
                "image" | "video" | "audio" | "style" | "script" | "font" | "track" | "empty"
            );
    }
    let host = get("host");
    let referer = get("referer");
    !host.is_empty()
        && referer
            .split_once("://")
            .and_then(|(_, r)| r.split('/').next())
            .is_some_and(|r| r.eq_ignore_ascii_case(host))
}

/// Cache-Control aset desain: hanya browser pengunjung yang boleh menyimpan (`private`).
pub fn cache_aset(path: &str) -> &'static str {
    if path.starts_with("/_astro/") {
        "private, max-age=31536000, immutable"
    } else {
        "private, max-age=604800"
    }
}

/// Header pratinjau untuk alat uji milik sendiri (Playwright headless): isinya `ADMIN_KEY`.
const PRATINJAU: &str = "x-cek-pratinjau";

fn kunci_pratinjau() -> &'static str {
    static K: OnceLock<String> = OnceLock::new();
    K.get_or_init(|| std::env::var("ADMIN_KEY").unwrap_or_default().trim().to_string())
}

fn pratinjau_ok(req: &Request) -> bool {
    let k = kunci_pratinjau();
    !k.is_empty()
        && req
            .headers()
            .get(PRATINJAU)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v == k)
}

const PESAN: &str = "Halaman ini tidak tersedia untuk bot, agent AI, dan browser otomatis.\n\
This page is not available to bots, AI agents, or automated browsers.\n\n\
Desain, ilustrasi, dan animasi Sniff dilindungi hak cipta. Dilarang menyalin, menjiplak,\n\
atau memakainya untuk melatih AI. Rapor tetap bisa dibaca di /r/{id} dan lewat /api.\n";

/// Domain lama (sebelum ganti nama jadi Sniff). Halaman yang dibuka lewat domain ini dialihkan
/// permanen ke domain baru supaya link lama tetap jalan. API tidak dialihkan: klien dan webhook
/// yang terlanjur memakai alamat lama tetap dilayani apa adanya.
const DOMAIN_LAMA: &[&str] = &["cekagent.rahmateka.my.id"];
const DOMAIN_BARU: &str = "https://sniff.rahmateka.my.id";

pub fn alih_domain(host: &str, method: &axum::http::Method, path_query: &str) -> Option<String> {
    let host = host.split(':').next().unwrap_or("").to_ascii_lowercase();
    let baca = matches!(*method, axum::http::Method::GET | axum::http::Method::HEAD);
    (baca && DOMAIN_LAMA.contains(&host.as_str()) && !path_query.starts_with("/api/"))
        .then(|| format!("{DOMAIN_BARU}{path_query}"))
}

pub async fn penjaga(req: Request, next: Next) -> Response {
    let host = req.headers().get(header::HOST).and_then(|v| v.to_str().ok()).unwrap_or("");
    let pq = req.uri().path_and_query().map(|p| p.as_str()).unwrap_or("/");
    if let Some(ke) = alih_domain(host, req.method(), pq) {
        if let Ok(v) = HeaderValue::from_str(&ke) {
            return (StatusCode::MOVED_PERMANENTLY, [(header::LOCATION, v)]).into_response();
        }
    }
    let ua = req
        .headers()
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let path = req.uri().path().to_string();
    let pratinjau = pratinjau_ok(&req);
    let aset = aset_desain(&path);
    let tolak = !pratinjau
        && ((!jalur_terbuka(&path) && penyalin(&ua)) || (aset && !dimuat_halaman(req.headers())));
    let mut resp = if tolak {
        (
            StatusCode::FORBIDDEN,
            [
                (header::CONTENT_TYPE, "text/plain; charset=utf-8"),
                (header::CACHE_CONTROL, "no-store"),
            ],
            PESAN,
        )
            .into_response()
    } else {
        next.run(req).await
    };
    if aset && resp.status().is_success() {
        resp.headers_mut()
            .insert(header::CACHE_CONTROL, HeaderValue::from_static(cache_aset(&path)));
    }
    let h = resp.headers_mut();
    // Gabung dengan arahan yang sudah ada (mis. `noindex` di halaman galat).
    let robots = match h.get("x-robots-tag").and_then(|v| v.to_str().ok()) {
        Some(lama) if !lama.contains("noai") => format!("{lama}, noai, noimageai"),
        Some(lama) => lama.to_string(),
        None => "noai, noimageai".to_string(),
    };
    if let Ok(v) = HeaderValue::from_str(&robots) {
        h.insert("x-robots-tag", v);
    }
    // TDMRep (W3C): hak text & data mining dicadangkan.
    h.insert("tdm-reservation", HeaderValue::from_static("1"));
    h.insert(
        "tdm-policy",
        HeaderValue::from_static("/.well-known/tdmrep.json"),
    );
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ai_dan_otomatis_ditolak_browser_biasa_lolos() {
        for ua in [
            "Mozilla/5.0 AppleWebKit/537.36 (KHTML, like Gecko; compatible; GPTBot/1.2; +https://openai.com/gptbot)",
            "Mozilla/5.0 (compatible; ClaudeBot/1.0; +claudebot@anthropic.com)",
            "Mozilla/5.0 AppleWebKit/537.36 (KHTML, like Gecko); compatible; ChatGPT-User/1.0",
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) HeadlessChrome/146.0.0.0 Safari/537.36",
            "python-requests/2.32",
            "curl/8.5.0",
            "CCBot/2.0 (https://commoncrawl.org/faq/)",
            "",
        ] {
            assert!(penyalin(ua), "{ua}");
        }
        for ua in [
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/146.0.0.0 Safari/537.36",
            "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1",
            "Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)",
            "Mozilla/5.0 (compatible; bingbot/2.0; +http://www.bing.com/bingbot.htm)",
            "WhatsApp/2.23.20.0",
            "TelegramBot (like TwitterBot)",
            "facebookexternalhit/1.1 (+http://www.facebook.com/externalhit_uatext.php)",
            "Twitterbot/1.0",
        ] {
            assert!(!penyalin(ua), "{ua}");
        }
    }

    #[test]
    fn aset_hanya_untuk_halaman_sendiri() {
        use axum::http::HeaderMap;
        let h = |pairs: &[(&'static str, &str)]| {
            let mut m = HeaderMap::new();
            for (k, v) in pairs {
                m.insert(*k, v.parse().unwrap());
            }
            m
        };
        // dimuat <img>/<video>/CSS dari halaman sendiri
        for dest in ["image", "video", "audio", "style", "script", "font", "empty"] {
            assert!(dimuat_halaman(&h(&[("sec-fetch-site", "same-origin"), ("sec-fetch-dest", dest)])), "{dest}");
        }
        // dibuka langsung, tab baru, atau dimuat situs lain
        assert!(!dimuat_halaman(&h(&[("sec-fetch-site", "none"), ("sec-fetch-dest", "document")])));
        assert!(!dimuat_halaman(&h(&[("sec-fetch-site", "same-origin"), ("sec-fetch-dest", "document")])));
        assert!(!dimuat_halaman(&h(&[("sec-fetch-site", "cross-site"), ("sec-fetch-dest", "image")])));
        // skrip tanpa header, atau referer situs lain
        assert!(!dimuat_halaman(&h(&[("host", "cek.test")])));
        assert!(!dimuat_halaman(&h(&[("host", "cek.test"), ("referer", "https://jiplak.test/")])));
        // browser lama: referer host sama
        assert!(dimuat_halaman(&h(&[("host", "cek.test"), ("referer", "https://cek.test/")])));
        assert!(aset_desain("/comic/a.webp") && aset_desain("/_astro/x.css") && aset_desain("/fonts/a.woff2"));
        assert!(!aset_desain("/og/bahaya.png") && !aset_desain("/r/x"));
    }

    #[test]
    fn domain_lama_dialihkan_kecuali_api() {
        use axum::http::Method;
        assert_eq!(
            alih_domain("cekagent.rahmateka.my.id", &Method::GET, "/r/abc?x=1").as_deref(),
            Some("https://sniff.rahmateka.my.id/r/abc?x=1")
        );
        assert!(alih_domain("cekagent.rahmateka.my.id", &Method::GET, "/api/reports/x").is_none());
        assert!(alih_domain("cekagent.rahmateka.my.id", &Method::POST, "/daftar").is_none());
        assert!(alih_domain("sniff.rahmateka.my.id", &Method::GET, "/").is_none());
        assert!(alih_domain("127.0.0.1:8080", &Method::GET, "/").is_none());
    }

    #[test]
    fn rapor_dan_api_tetap_terbuka() {
        for p in ["/r/abc", "/en/r/abc", "/api/reports/x", "/robots.txt", "/sitemap.xml", "/.well-known/tdmrep.json", "/favicon.ico", "/icon-512.png", "/site.webmanifest"] {
            assert!(jalur_terbuka(p), "{p}");
        }
        for p in ["/", "/daftar", "/_astro/x.css", "/comic/a.webp", "/fonts/x.woff2"] {
            assert!(!jalur_terbuka(p), "{p}");
        }
    }
}
