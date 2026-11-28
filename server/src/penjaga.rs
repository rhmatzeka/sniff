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
        || path.starts_with("/api/")
        || path.starts_with("/.well-known/")
        || matches!(path, "/robots.txt" | "/sitemap.xml")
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
Desain, ilustrasi, dan animasi Cek Agent dilindungi hak cipta. Dilarang menyalin, menjiplak,\n\
atau memakainya untuk melatih AI. Rapor tetap bisa dibaca di /r/{id} dan lewat /api.\n";

pub async fn penjaga(req: Request, next: Next) -> Response {
    let ua = req
        .headers()
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let path = req.uri().path().to_string();
    let mut resp = if !jalur_terbuka(&path) && penyalin(&ua) && !pratinjau_ok(&req) {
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
    fn rapor_dan_api_tetap_terbuka() {
        for p in ["/r/abc", "/api/reports/x", "/robots.txt", "/sitemap.xml", "/.well-known/tdmrep.json"] {
            assert!(jalur_terbuka(p), "{p}");
        }
        for p in ["/", "/daftar", "/_astro/x.css", "/komik/a.webp", "/fonts/x.woff2"] {
            assert!(!jalur_terbuka(p), "{p}");
        }
    }
}
