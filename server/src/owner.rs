//! Alur pemilik: bukti kepemilikan, pembayaran QRIS (Midtrans Snap sandbox) dan notifikasinya.

use crate::audit::types::{Target, TargetKind};
use futures::future::BoxFuture;
use serde_json::json;
use sha2::{Digest, Sha512};
use std::sync::Arc;

pub const MIDTRANS_SANDBOX_URL: &str = "https://app.sandbox.midtrans.com/snap/v1/transactions";
pub const DEFAULT_PRICE_IDR: u64 = 149_000;
const WELL_KNOWN: &str = "/.well-known/cek-agent.txt";
const MAX_BODY: usize = 64 * 1024;

/// Pembaca bio bot (tanpa `Send`: dipakai lewat referensi).
pub type AboutFn = dyn Fn(&str) -> BoxFuture<'static, anyhow::Result<String>> + Sync;

pub type TgAbout = Arc<dyn Fn(&str) -> BoxFuture<'static, anyhow::Result<String>> + Send + Sync>;

/// Pengaturan alur pemilik di server.
#[derive(Clone)]
pub struct OwnerCfg {
    /// None = pembayaran belum aktif (claim dan verifikasi tetap jalan).
    pub server_key: Option<String>,
    pub price_idr: u64,
    /// Alamat penuh endpoint Snap (sandbox bawaan; uji memakai server palsu).
    pub midtrans_url: String,
    pub client: reqwest::Client,
    /// Izinkan target di jaringan privat (`ALLOW_PRIVATE_TARGETS=1`, hanya uji lokal).
    pub allow_private: bool,
    /// Baca bio bot Telegram; None kalau Telegram belum dikonfigurasi.
    pub tg_about: Option<TgAbout>,
    /// Jeda minimal antar percobaan verifikasi untuk satu target.
    pub verify_cooldown: std::time::Duration,
}

impl OwnerCfg {
    pub fn new(server_key: Option<String>, price_idr: u64) -> Self {
        Self {
            server_key,
            price_idr,
            midtrans_url: MIDTRANS_SANDBOX_URL.into(),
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

/// Harga dari env `AUDIT_PRICE_IDR` (angka > 0), selain itu 149000.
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

/// Buat transaksi Snap (QRIS saja) dan kembalikan `redirect_url`.
pub async fn create_qris_transaction(
    order_id: &str,
    amount_idr: u64,
    server_key: &str,
) -> anyhow::Result<String> {
    create_qris_transaction_at(
        &reqwest::Client::new(),
        MIDTRANS_SANDBOX_URL,
        order_id,
        amount_idr,
        server_key,
    )
    .await
}

pub async fn create_qris_transaction_at(
    client: &reqwest::Client,
    url: &str,
    order_id: &str,
    amount_idr: u64,
    server_key: &str,
) -> anyhow::Result<String> {
    let resp = client
        .post(url)
        .basic_auth(server_key, Some(""))
        .timeout(std::time::Duration::from_secs(20))
        .json(&json!({
            "transaction_details": {"order_id": order_id, "gross_amount": amount_idr},
            "enabled_payments": ["other_qris"],
        }))
        .send()
        .await?;
    let status = resp.status();
    let body: serde_json::Value = resp.json().await.unwrap_or_default();
    if !status.is_success() {
        anyhow::bail!("Midtrans menolak transaksi ({status})");
    }
    body.get("redirect_url")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .ok_or_else(|| anyhow::anyhow!("Midtrans tidak mengirim redirect_url"))
}

/// sha512 hex dari `order_id + status_code + gross_amount + server_key`.
pub fn verify_midtrans_signature(
    order_id: &str,
    status_code: &str,
    gross_amount: &str,
    server_key: &str,
    signature: &str,
) -> bool {
    let expect = hex::encode(Sha512::digest(format!(
        "{order_id}{status_code}{gross_amount}{server_key}"
    )));
    let got = signature.trim().to_ascii_lowercase();
    expect.len() == got.len()
        && expect
            .bytes()
            .zip(got.bytes())
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0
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

    #[test]
    fn signature_is_sha512_of_concat() {
        let sig = hex::encode(Sha512::digest("ord-1200149000.00kunci"));
        assert!(verify_midtrans_signature(
            "ord-1",
            "200",
            "149000.00",
            "kunci",
            &sig
        ));
        assert!(!verify_midtrans_signature(
            "ord-1",
            "200",
            "149000.00",
            "salah",
            &sig
        ));
        assert!(!verify_midtrans_signature(
            "ord-2",
            "200",
            "149000.00",
            "kunci",
            &sig
        ));
        assert!(!verify_midtrans_signature(
            "ord-1",
            "200",
            "149000.00",
            "kunci",
            ""
        ));
    }

    #[tokio::test]
    async fn qris_transaction_posts_snap_request() {
        let s = MockServer::start().await;
        // base64("SB-kunci:")
        Mock::given(method("POST"))
            .and(path("/snap/v1/transactions"))
            .and(header("authorization", "Basic U0Ita3VuY2k6"))
            .and(body_partial_json(json!({
                "transaction_details": {"order_id": "ord-1", "gross_amount": 149000},
                "enabled_payments": ["other_qris"],
            })))
            .respond_with(ResponseTemplate::new(201).set_body_json(json!({
                "token": "tok", "redirect_url": "https://app.sandbox.midtrans.com/snap/v4/redirection/tok"
            })))
            .expect(1)
            .mount(&s)
            .await;
        let url = create_qris_transaction_at(
            &client(),
            &format!("{}/snap/v1/transactions", s.uri()),
            "ord-1",
            149_000,
            "SB-kunci",
        )
        .await
        .unwrap();
        assert_eq!(
            url,
            "https://app.sandbox.midtrans.com/snap/v4/redirection/tok"
        );
    }

    #[tokio::test]
    async fn qris_transaction_error_is_err() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(401))
            .mount(&s)
            .await;
        let r = create_qris_transaction_at(&client(), &s.uri(), "o", 1, "k").await;
        assert!(r.is_err());
    }

    #[test]
    fn price_and_format() {
        assert_eq!(format_idr(149_000), "Rp149.000");
        assert_eq!(format_idr(1_250_000), "Rp1.250.000");
        assert_eq!(format_idr(500), "Rp500");
        assert_eq!(parse_price(None), 149_000);
        assert_eq!(parse_price(Some("abc")), 149_000);
        assert_eq!(parse_price(Some("0")), 149_000);
        assert_eq!(parse_price(Some(" 99000 ")), 99_000);
        let c = new_code();
        assert!(c.starts_with("cek-agent-verify=") && c.len() == 17 + 16);
        assert_ne!(c, new_code());
    }
}
