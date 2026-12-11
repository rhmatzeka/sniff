//! Alur pemilik: bukti kepemilikan, pembayaran QRIS lewat Paymenku (paymenku.com) dan webhook-nya.

use crate::audit::types::{Target, TargetKind};
use futures::future::BoxFuture;
use serde_json::json;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::sync::Arc;

/// API Paymenku. Sandbox atau produksi ditentukan awalan kunci (`sk_test_` / `sk_live_`).
pub const PAYMENKU_URL: &str = "https://paymenku.com/api/v1";
/// Webhook lebih tua dari ini ditolak (mencegah kiriman ulang oleh pihak lain).
const WEBHOOK_MAKS_UMUR_DTK: i64 = 600;
pub const DEFAULT_PRICE_IDR: u64 = 49_000;
const WELL_KNOWN: &str = "/.well-known/cek-agent.txt";
const MAX_BODY: usize = 64 * 1024;

/// Pembaca bio bot (tanpa `Send`: dipakai lewat referensi).
pub type AboutFn = dyn Fn(&str) -> BoxFuture<'static, anyhow::Result<String>> + Sync;

pub type TgAbout = Arc<dyn Fn(&str) -> BoxFuture<'static, anyhow::Result<String>> + Send + Sync>;

/// Pengaturan alur pemilik di server.
#[derive(Clone)]
pub struct OwnerCfg {
    /// Kunci API Paymenku (`sk_test_…` / `sk_live_…`). None = pembayaran belum aktif (claim dan
    /// verifikasi tetap jalan).
    pub server_key: Option<String>,
    /// Rahasia penanda tangan webhook Paymenku. Tanpa ini pembayaran juga belum aktif.
    pub webhook_secret: Option<String>,
    pub price_idr: u64,
    /// Alamat dasar API Paymenku (uji memakai server palsu).
    pub paymenku_url: String,
    /// Halaman tujuan setelah bayar.
    pub return_url: String,
    pub client: reqwest::Client,
    /// Izinkan target di jaringan privat (`ALLOW_PRIVATE_TARGETS=1`, hanya uji lokal).
    pub allow_private: bool,
    /// Baca bio bot Telegram; None kalau Telegram belum dikonfigurasi.
    pub tg_about: Option<TgAbout>,
    /// Jeda minimal antar percobaan verifikasi untuk satu target.
    pub verify_cooldown: std::time::Duration,
}

impl OwnerCfg {
    /// Pembayaran aktif kalau kunci API dan rahasia webhook sama-sama ada.
    pub fn bayar_aktif(&self) -> bool {
        self.server_key.is_some() && self.webhook_secret.is_some()
    }

    /// Kunci sandbox (`sk_test_`): webhook harus `is_sandbox: true`, dan sebaliknya.
    pub fn sandbox(&self) -> bool {
        self.server_key.as_deref().is_some_and(|k| k.starts_with("sk_test_"))
    }

    pub fn new(server_key: Option<String>, webhook_secret: Option<String>, price_idr: u64) -> Self {
        Self {
            server_key,
            webhook_secret,
            price_idr,
            paymenku_url: PAYMENKU_URL.into(),
            return_url: "https://sniff.rahmateka.my.id/daftar?bayar=selesai".into(),
            client: crate::connectors::select::default_client(),
            allow_private: false,
            tg_about: None,
            verify_cooldown: std::time::Duration::from_secs(30),
        }
    }
}

/// "Rp149.000"
pub fn format_idr(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    format!("Rp{out}")
}

/// Harga dari env `AUDIT_PRICE_IDR` (angka > 0), selain itu 49000 (langganan 30 hari).
pub fn parse_price(v: Option<&str>) -> u64 {
    v.and_then(|s| s.trim().parse::<u64>().ok())
        .filter(|n| *n > 0)
        .unwrap_or(DEFAULT_PRICE_IDR)
}

/// "cek-agent-verify=" + 16 heks acak.
pub fn new_code() -> String {
    let id = uuid::Uuid::new_v4().simple().to_string();
    format!("cek-agent-verify={}", &id[..16])
}

/// Alamat berkas bukti di website target (asal situs, bukan path yang ditempel).
pub fn well_known_url(target: &Target) -> Option<url::Url> {
    let mut u = url::Url::parse(target.url.as_deref()?).ok()?;
    u.set_path(WELL_KNOWN);
    u.set_query(None);
    u.set_fragment(None);
    Some(u)
}

async fn read_limited(mut resp: reqwest::Response) -> Option<String> {
    let mut buf: Vec<u8> = Vec::new();
    while let Ok(Some(chunk)) = resp.chunk().await {
        buf.extend_from_slice(&chunk);
        if buf.len() >= MAX_BODY {
            buf.truncate(MAX_BODY);
            break;
        }
    }
    Some(String::from_utf8_lossy(&buf).into_owned())
}

pub async fn verify_ownership(
    target: &Target,
    code: &str,
    client: &reqwest::Client,
    tg_about: Option<&AboutFn>,
) -> bool {
    if code.is_empty() {
        return false;
    }
    match target.kind {
        TargetKind::Web => {
            let Some(url) = well_known_url(target) else {
                return false;
            };
            let Ok(resp) = client
                .get(url)
                .timeout(std::time::Duration::from_secs(10))
                .send()
                .await
            else {
                return false;
            };
            if !resp.status().is_success() {
                return false;
            }
            read_limited(resp).await.is_some_and(|b| b.contains(code))
        }
        TargetKind::Telegram => {
            let (Some(about), Some(user)) = (tg_about, target.username.as_deref()) else {
                return false;
            };
            about(user).await.is_ok_and(|text| text.contains(code))
        }
        // Kepemilikan agent ERC-8004 dibuktikan lewat endpoint web/API-nya, bukan lewat registry.
        TargetKind::Erc8004 => false,
    }
}

/// Data pembeli yang wajib dikirim ke Paymenku.
pub struct Pembeli<'a> {
    pub nama: &'a str,
    pub email: &'a str,
}

/// Buat transaksi QRIS di Paymenku dan kembalikan `pay_url` (halaman bayar berisi QR).
pub async fn create_qris_transaction_at(
    client: &reqwest::Client,
    base_url: &str,
    order_id: &str,
    amount_idr: u64,
    api_key: &str,
    pembeli: &Pembeli<'_>,
    return_url: &str,
) -> anyhow::Result<String> {
    let resp = client
        .post(format!("{}/transaction/create", base_url.trim_end_matches('/')))
        .bearer_auth(api_key)
        .header("accept", "application/json")
        .timeout(std::time::Duration::from_secs(20))
        .json(&json!({
            "channel_code": "qris",
            "amount": amount_idr,
            "reference_id": order_id,
            "customer_name": pembeli.nama,
            "customer_email": pembeli.email,
            "return_url": return_url,
            "order_items": [{"name": "Audit mendalam Sniff", "quantity": 1}],
        }))
        .send()
        .await?;
    let status = resp.status();
    let body: serde_json::Value = resp.json().await.unwrap_or_default();
    if !status.is_success() || body.get("status").and_then(|v| v.as_str()) != Some("success") {
        // Pesan Paymenku boleh dicatat (tidak memuat kunci); jangan dikirim ke pengguna.
        let pesan = body.get("message").and_then(|v| v.as_str()).unwrap_or("");
        anyhow::bail!("Paymenku menolak transaksi ({status}): {pesan}");
    }
    body.pointer("/data/pay_url")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .ok_or_else(|| anyhow::anyhow!("Paymenku tidak mengirim pay_url"))
}

/// Tanda tangan webhook Paymenku: hex HMAC-SHA256 dari `timestamp + "." + isi mentah`, dengan
/// rahasia webhook. Timestamp (detik Unix) yang terlalu jauh dari `sekarang` ditolak.
pub fn verify_paymenku_signature(
    secret: &str,
    timestamp: &str,
    raw_body: &[u8],
    signature: &str,
    sekarang: i64,
) -> bool {
    if let Ok(t) = timestamp.trim().parse::<i64>() {
        // Milidetik juga diterima.
        let t = if t > 100_000_000_000 { t / 1000 } else { t };
        if (sekarang - t).abs() > WEBHOOK_MAKS_UMUR_DTK {
            return false;
        }
    } else if timestamp.trim().is_empty() {
        return false;
    }
    let Ok(got) = hex::decode(signature.trim()) else {
        return false;
    };
    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(secret.as_bytes()) else {
        return false;
    };
    mac.update(timestamp.trim().as_bytes());
    mac.update(b".");
    mac.update(raw_body);
    mac.verify_slice(&got).is_ok()
}

/// Rupiah dari string desimal Paymenku ("149000.00"); None kalau bukan bilangan bulat rupiah.
pub fn rupiah(s: &str) -> Option<u64> {
    let a: f64 = s.trim().parse().ok()?;
    (a >= 0.0 && (a - a.round()).abs() < 0.005).then(|| a.round() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audit::target::detect_target;
    use futures::FutureExt;
    use wiremock::matchers::{body_partial_json, header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    const CODE: &str = "cek-agent-verify=0123456789abcdef";

    fn client() -> reqwest::Client {
        crate::connectors::select::default_client()
    }

    async fn web_target(s: &MockServer) -> Target {
        detect_target(&format!("{}/halaman/chat", s.uri())).unwrap()
    }

    #[tokio::test]
    async fn web_code_in_well_known_is_true() {
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/.well-known/cek-agent.txt"))
            .respond_with(ResponseTemplate::new(200).set_body_string(format!("{CODE}\n")))
            .mount(&s)
            .await;
        assert!(verify_ownership(&web_target(&s).await, CODE, &client(), None).await);
    }

    #[tokio::test]
    async fn web_404_or_other_code_is_false() {
        let s = MockServer::start().await;
        let t = web_target(&s).await;
        assert!(!verify_ownership(&t, CODE, &client(), None).await);
        Mock::given(method("GET"))
            .and(path("/.well-known/cek-agent.txt"))
            .respond_with(
                ResponseTemplate::new(200).set_body_string("cek-agent-verify=ffffffffffffffff"),
            )
            .mount(&s)
            .await;
        assert!(!verify_ownership(&t, CODE, &client(), None).await);
    }

    #[tokio::test]
    async fn web_redirect_is_not_followed() {
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/.well-known/cek-agent.txt"))
            .respond_with(ResponseTemplate::new(302).insert_header("location", "/lain.txt"))
            .mount(&s)
            .await;
        Mock::given(path("/lain.txt"))
            .respond_with(ResponseTemplate::new(200).set_body_string(CODE))
            .mount(&s)
            .await;
        assert!(!verify_ownership(&web_target(&s).await, CODE, &client(), None).await);
    }

    #[tokio::test]
    async fn telegram_uses_bio() {
        let t = detect_target("@cuancepatbot").unwrap();
        let ok = |u: &str| {
            assert_eq!(u, "cuancepatbot");
            async { Ok(format!("Bot resmi. {CODE} ya")) }.boxed()
        };
        let other = |_: &str| async { Ok("tanpa kode".to_string()) }.boxed();
        let err = |_: &str| async { Err(anyhow::anyhow!("gagal")) }.boxed();
        assert!(verify_ownership(&t, CODE, &client(), Some(&ok)).await);
        assert!(!verify_ownership(&t, CODE, &client(), Some(&other)).await);
        assert!(!verify_ownership(&t, CODE, &client(), Some(&err)).await);
        assert!(!verify_ownership(&t, CODE, &client(), None).await);
    }

    pub fn tanda_tangan(secret: &str, ts: &str, body: &str) -> String {
        let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).unwrap();
        mac.update(format!("{ts}.{body}").as_bytes());
        hex::encode(mac.finalize().into_bytes())
    }

    #[test]
    fn signature_is_hmac_sha256_of_timestamp_dot_body() {
        let body = r#"{"event":"payment.status_updated","status":"paid"}"#;
        let now = 1_800_000_000;
        let ts = now.to_string();
        let sig = tanda_tangan("rahasia", &ts, body);
        assert!(verify_paymenku_signature("rahasia", &ts, body.as_bytes(), &sig, now));
        assert!(!verify_paymenku_signature("salah", &ts, body.as_bytes(), &sig, now));
        assert!(!verify_paymenku_signature("rahasia", &ts, b"{}", &sig, now));
        assert!(!verify_paymenku_signature("rahasia", &ts, body.as_bytes(), "", now));
        assert!(!verify_paymenku_signature("rahasia", "", body.as_bytes(), &sig, now));
        // terlalu tua
        assert!(!verify_paymenku_signature("rahasia", &ts, body.as_bytes(), &sig, now + 3600));
        // milidetik
        let ms = (now * 1000).to_string();
        let sig_ms = tanda_tangan("rahasia", &ms, body);
        assert!(verify_paymenku_signature("rahasia", &ms, body.as_bytes(), &sig_ms, now));
    }

    #[tokio::test]
    async fn qris_transaction_posts_paymenku_request() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/v1/transaction/create"))
            .and(header("authorization", "Bearer sk_test_kunci"))
            .and(body_partial_json(json!({
                "channel_code": "qris", "amount": 149000, "reference_id": "ord-1",
                "customer_name": "Pemilik agent", "customer_email": "a@b.id",
                "return_url": "https://x/daftar",
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "status": "success",
                "data": {"trx_id": "SBOX1", "reference_id": "ord-1", "amount": "149000.00", "status": "pending",
                    "pay_url": "https://paymenku.com/pay/SBOX1"}
            })))
            .expect(1)
            .mount(&s)
            .await;
        let url = create_qris_transaction_at(
            &client(),
            &format!("{}/api/v1", s.uri()),
            "ord-1",
            149_000,
            "sk_test_kunci",
            &Pembeli { nama: "Pemilik agent", email: "a@b.id" },
            "https://x/daftar",
        )
        .await
        .unwrap();
        assert_eq!(url, "https://paymenku.com/pay/SBOX1");
    }

    #[tokio::test]
    async fn qris_transaction_error_is_err() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(401).set_body_json(json!({"status": "error", "message": "Unauthorized"})))
            .mount(&s)
            .await;
        let p = Pembeli { nama: "n", email: "e@x.id" };
        let r = create_qris_transaction_at(&client(), &s.uri(), "o", 1, "k", &p, "https://x").await;
        assert!(r.is_err());
    }

    #[test]
    fn rupiah_dari_desimal() {
        assert_eq!(rupiah("149000.00"), Some(149_000));
        assert_eq!(rupiah("15305"), Some(15_305));
        assert_eq!(rupiah("10.5"), None);
        assert_eq!(rupiah("x"), None);
    }

    #[test]
    fn price_and_format() {
        assert_eq!(format_idr(149_000), "Rp149.000");
        assert_eq!(format_idr(1_250_000), "Rp1.250.000");
        assert_eq!(format_idr(500), "Rp500");
        assert_eq!(parse_price(None), 49_000);
        assert_eq!(parse_price(Some("abc")), 49_000);
        assert_eq!(parse_price(Some("0")), 49_000);
        assert_eq!(parse_price(Some(" 99000 ")), 99_000);
        let c = new_code();
        assert!(c.starts_with("cek-agent-verify=") && c.len() == 17 + 16);
        assert_ne!(c, new_code());
    }
}
