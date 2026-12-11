//! Pembayaran audit mendalam dengan x402 v2 (USDC, skema `exact`, EIP-3009).
//! Sniff menjadi resource server: membentuk `PAYMENT-REQUIRED`, mencocokkan `PAYMENT-SIGNATURE`
//! dengan persyaratannya sendiri, lalu meminta facilitator memeriksa (`/verify`) dan menarik
//! pembayaran (`/settle`). Kunci privat penerima tidak pernah ada di server.

use anyhow::{Context, Result};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use std::time::Duration;

pub const NETWORK_BAWAAN: &str = "eip155:10143";
pub const ASSET_BAWAAN: &str = "0x534b2f3A21130d7a60830c2Df862319e593943A3";
pub const FACILITATOR_BAWAAN: &str = "https://x402-facilitator.molandak.org";
const HARGA_BAWAAN: &str = "3.00";
/// Batas waktu tanda tangan pembayaran (detik).
const BATAS_DETIK: u64 = 300;
const TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Clone, Debug)]
pub struct X402Cfg {
    pub pay_to: String,
    /// Harga dalam unit atom USDC (6 desimal).
    pub amount: u64,
    pub network: String,
    pub asset: String,
    pub facilitator: String,
    /// Masa uji: aset adalah token uji yang bisa di-mint siapa pun (`X402_MINT_TERBUKA=1`), jadi
    /// halaman /daftar menawarkan tombol ambil token alih-alih faucet USDC Circle.
    pub mint_terbuka: bool,
    pub client: reqwest::Client,
}

#[derive(Debug)]
pub struct Verifikasi {
    pub valid: bool,
    pub alasan: Option<String>,
    pub payer: Option<String>,
}

#[derive(Debug)]
pub struct Lunas {
    pub sukses: bool,
    pub tx: String,
    pub payer: Option<String>,
    pub alasan: Option<String>,
    /// Jawaban facilitator apa adanya, untuk header `PAYMENT-RESPONSE`.
    pub mentah: Value,
}

/// "0.50" → 500000. Hanya titik desimal, maksimal 6 angka di belakang koma, harus > 0.
pub fn parse_usdc(s: &str) -> Option<u64> {
    let s = s.trim();
    let (utuh, pecahan) = s.split_once('.').unwrap_or((s, ""));
    if utuh.is_empty()
        || !utuh.bytes().all(|b| b.is_ascii_digit())
        || pecahan.len() > 6
        || !pecahan.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let utuh: u64 = utuh.parse().ok()?;
    let pecahan: u64 = format!("{pecahan:0<6}").parse().ok()?;
    let n = utuh.checked_mul(1_000_000)?.checked_add(pecahan)?;
    (n > 0).then_some(n)
}

fn alamat_evm(s: &str) -> bool {
    s.len() == 42 && s.starts_with("0x") && s[2..].bytes().all(|b| b.is_ascii_hexdigit())
}

fn hex_32(s: &str) -> bool {
    s.len() == 66 && s.starts_with("0x") && s[2..].bytes().all(|b| b.is_ascii_hexdigit())
}

fn sekarang() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn b64_json(v: &Value) -> String {
    STANDARD.encode(v.to_string())
}

pub fn dari_b64(s: &str) -> Option<Value> {
    let b = STANDARD.decode(s.trim()).ok()?;
    serde_json::from_slice(&b).ok()
}

impl X402Cfg {
    /// None kalau `X402_PAY_TO` kosong/tidak sah atau harga tidak sah (fitur mati).
    pub fn from_env(get: impl Fn(&str) -> Option<String>) -> Option<X402Cfg> {
        let isi = |k: &str| {
            get(k)
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };
        let pay_to = isi("X402_PAY_TO").filter(|a| alamat_evm(a))?;
        let amount = parse_usdc(&isi("X402_PRICE_USDC").unwrap_or_else(|| HARGA_BAWAAN.into()))?;
        Some(X402Cfg {
            pay_to,
            amount,
            network: isi("X402_NETWORK").unwrap_or_else(|| NETWORK_BAWAAN.into()),
            asset: isi("X402_ASSET").unwrap_or_else(|| ASSET_BAWAAN.into()),
            facilitator: isi("X402_FACILITATOR_URL")
                .unwrap_or_else(|| FACILITATOR_BAWAAN.into())
                .trim_end_matches('/')
                .to_string(),
            mint_terbuka: isi("X402_MINT_TERBUKA").is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true")),
            client: reqwest::Client::new(),
        })
    }

    pub fn chain_id(&self) -> u64 {
        self.network
            .strip_prefix("eip155:")
            .and_then(|n| n.parse().ok())
            .unwrap_or(0)
    }

    /// "3.00 USDC"
    pub fn harga_label(&self) -> String {
        let pecahan = format!("{:06}", self.amount % 1_000_000);
        let pecahan = pecahan.trim_end_matches('0');
        format!("{}.{:0<2} USDC", self.amount / 1_000_000, pecahan)
    }

    pub fn persyaratan(&self) -> Value {
        json!({
            "scheme": "exact",
            "network": self.network,
            "amount": self.amount.to_string(),
            "asset": self.asset,
            "payTo": self.pay_to,
            "maxTimeoutSeconds": BATAS_DETIK,
            "extra": {"name": "USDC", "version": "2"},
        })
    }

    pub fn payment_required(&self, resource_url: &str, error: &str) -> Value {
        json!({
            "x402Version": 2,
            "error": error,
            "resource": {
                "url": resource_url,
                "description": "Deep security audit of an AI agent by Sniff, 30-day subscription",
                "mimeType": "application/json",
                "serviceName": "Sniff",
            },
            "accepts": [self.persyaratan()],
        })
    }

    /// Pembayaran harus persis untuk persyaratan Sniff: jangan percaya `accepted` dari klien.
    pub fn cocok(&self, p: &Value) -> std::result::Result<(), &'static str> {
        if p.get("x402Version").and_then(Value::as_u64) != Some(2) {
            return Err("versi x402 tidak didukung");
        }
        let a = p.get("accepted").ok_or("accepted tidak ada")?;
        let r = self.persyaratan();
        for k in ["scheme", "network", "amount"] {
            if a.get(k) != r.get(k) {
                return Err("persyaratan pembayaran tidak cocok");
            }
        }
        let sama = |x: Option<&Value>, y: &str| {
            x.and_then(Value::as_str)
                .is_some_and(|x| x.eq_ignore_ascii_case(y))
        };
        if !sama(a.get("asset"), &self.asset) || !sama(a.get("payTo"), &self.pay_to) {
            return Err("persyaratan pembayaran tidak cocok");
        }
        let auth = p
            .pointer("/payload/authorization")
            .ok_or("otorisasi tidak ada")?;
        if !sama(auth.get("to"), &self.pay_to)
            || auth.get("value").and_then(Value::as_str) != Some(&self.amount.to_string())
        {
            return Err("otorisasi pembayaran tidak cocok");
        }
        let teks = |k: &str| auth.get(k).and_then(Value::as_str).unwrap_or_default();
        let angka = |k: &str| teks(k).parse::<u64>().ok();
        if !alamat_evm(teks("from")) || !hex_32(teks("nonce")) {
            return Err("otorisasi pembayaran rusak");
        }
        if p.pointer("/payload/signature").and_then(Value::as_str).is_none_or(str::is_empty) {
            return Err("tanda tangan pembayaran tidak ada");
        }
        // Izin transfer harus sudah berlaku dan berumur pendek: jangan simpan izin berlaku lama.
        let kini = sekarang();
        match (angka("validAfter"), angka("validBefore")) {
            (Some(mulai), Some(akhir))
                if mulai <= kini + 60 && akhir > kini + 10 && akhir <= kini + BATAS_DETIK + 120 => {}
            _ => return Err("masa berlaku pembayaran tidak sah"),
        }
        Ok(())
    }

    async fn panggil(&self, jalur: &str, p: &Value) -> Result<Value> {
        let badan = json!({"x402Version": 2, "paymentPayload": p, "paymentRequirements": self.persyaratan()});
        let r = self
            .client
            .post(format!("{}/{jalur}", self.facilitator))
            .json(&badan)
            .timeout(TIMEOUT)
            .send()
            .await
            .with_context(|| format!("facilitator {jalur}"))?;
        let status = r.status();
        let v: Value = r
            .json()
            .await
            .with_context(|| format!("jawaban facilitator {jalur}"))?;
        if !status.is_success() && v.get("isValid").is_none() && v.get("success").is_none() {
            anyhow::bail!("facilitator {jalur}: HTTP {status}: {v}");
        }
        Ok(v)
    }

    pub async fn verify(&self, p: &Value) -> Result<Verifikasi> {
        let v = self.panggil("verify", p).await?;
        Ok(Verifikasi {
            valid: v.get("isValid").and_then(Value::as_bool).unwrap_or(false),
            alasan: v
                .get("invalidReason")
                .and_then(Value::as_str)
                .map(String::from),
            payer: v.get("payer").and_then(Value::as_str).map(String::from),
        })
    }

    pub async fn settle(&self, p: &Value) -> Result<Lunas> {
        let v = self.panggil("settle", p).await?;
        Ok(Lunas {
            sukses: v.get("success").and_then(Value::as_bool).unwrap_or(false),
            tx: v
                .get("transaction")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            payer: v.get("payer").and_then(Value::as_str).map(String::from),
            alasan: v
                .get("errorReason")
                .and_then(Value::as_str)
                .map(String::from),
            mentah: v,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use wiremock::matchers::{body_partial_json, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    const PAY_TO: &str = "0x00000000000000000000000000000000000000AA";

    fn env(kv: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let m: std::collections::HashMap<String, String> = kv
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |k| m.get(k).cloned()
    }

    fn cfg(facilitator: &str) -> X402Cfg {
        X402Cfg::from_env(env(&[
            ("X402_PAY_TO", PAY_TO),
            ("X402_FACILITATOR_URL", facilitator),
        ]))
        .unwrap()
    }

    fn payload(c: &X402Cfg) -> serde_json::Value {
        json!({
            "x402Version": 2,
            "accepted": c.persyaratan(),
            "payload": {
                "signature": "0xsig",
                "authorization": {
                    "from": "0x00000000000000000000000000000000000000bb",
                    "to": PAY_TO.to_lowercase(),
                    "value": "3000000",
                    "validAfter": (sekarang() - 60).to_string(),
                    "validBefore": (sekarang() + 300).to_string(),
                    "nonce": format!("0x{}", "ab".repeat(32))
                }
            }
        })
    }

    #[test]
    fn parse_usdc_ke_unit_atom() {
        assert_eq!(parse_usdc("0.50"), Some(500_000));
        assert_eq!(parse_usdc("1"), Some(1_000_000));
        assert_eq!(parse_usdc("0.000001"), Some(1));
        assert_eq!(parse_usdc("0,5"), None);
        assert_eq!(parse_usdc("0"), None);
        assert_eq!(parse_usdc("-1"), None);
        assert_eq!(parse_usdc("1.0000001"), None);
        assert_eq!(parse_usdc(""), None);
    }

    #[test]
    fn from_env_mati_tanpa_pay_to() {
        assert!(X402Cfg::from_env(env(&[])).is_none());
        assert!(X402Cfg::from_env(env(&[("X402_PAY_TO", "bukan-alamat")])).is_none());
        let c = X402Cfg::from_env(env(&[("X402_PAY_TO", PAY_TO)])).unwrap();
        assert_eq!(c.network, "eip155:10143");
        assert_eq!(c.asset, "0x534b2f3A21130d7a60830c2Df862319e593943A3");
        assert_eq!(c.facilitator, "https://x402-facilitator.molandak.org");
        assert_eq!(c.amount, 3_000_000);
        assert_eq!(c.chain_id(), 10143);
        assert_eq!(c.harga_label(), "3.00 USDC");
        let c = X402Cfg::from_env(env(&[("X402_PAY_TO", PAY_TO), ("X402_PRICE_USDC", "1.25")]))
            .unwrap();
        assert_eq!(c.amount, 1_250_000);
        assert_eq!(c.harga_label(), "1.25 USDC");
    }

    #[test]
    fn mint_terbuka_hanya_kalau_diminta() {
        let c = X402Cfg::from_env(env(&[("X402_PAY_TO", PAY_TO)])).unwrap();
        assert!(!c.mint_terbuka);
        let c = X402Cfg::from_env(env(&[("X402_PAY_TO", PAY_TO), ("X402_MINT_TERBUKA", "1")])).unwrap();
        assert!(c.mint_terbuka);
    }

    #[test]
    fn persyaratan_sesuai_spesifikasi() {
        let c = cfg("https://f.test");
        let r = c.persyaratan();
        assert_eq!(r["scheme"], "exact");
        assert_eq!(r["network"], "eip155:10143");
        assert_eq!(r["amount"], "3000000");
        assert_eq!(r["asset"], "0x534b2f3A21130d7a60830c2Df862319e593943A3");
        assert_eq!(r["payTo"], PAY_TO);
        assert_eq!(r["maxTimeoutSeconds"], 300);
        assert_eq!(r["extra"], json!({"name": "USDC", "version": "2"}));
    }

    #[test]
    fn payment_required_berisi_satu_accepts() {
        let c = cfg("https://f.test");
        let p = c.payment_required(
            "https://s.test/api/x402/audit",
            "PAYMENT-SIGNATURE header is required",
        );
        assert_eq!(p["x402Version"], 2);
        assert_eq!(p["resource"]["url"], "https://s.test/api/x402/audit");
        assert_eq!(p["accepts"].as_array().unwrap().len(), 1);
        assert_eq!(p["accepts"][0], c.persyaratan());
        assert_eq!(dari_b64(&b64_json(&p)), Some(p));
        assert_eq!(dari_b64("%%%"), None);
    }

    #[test]
    fn cocok_menolak_persyaratan_lain() {
        let c = cfg("https://f.test");
        assert!(c.cocok(&payload(&c)).is_ok());
        for (k, v) in [
            ("payTo", json!("0x00000000000000000000000000000000000000cc")),
            ("amount", json!("1")),
            ("asset", json!("0x0000000000000000000000000000000000000001")),
            ("network", json!("eip155:143")),
            ("scheme", json!("upto")),
        ] {
            let mut p = payload(&c);
            p["accepted"][k] = v;
            assert!(c.cocok(&p).is_err(), "{k} harus ditolak");
        }
        let mut p = payload(&c);
        p["payload"]["authorization"]["to"] = json!("0x00000000000000000000000000000000000000cc");
        assert!(c.cocok(&p).is_err());
        let mut p = payload(&c);
        p["payload"]["authorization"]["value"] = json!("499999");
        assert!(c.cocok(&p).is_err());
        let mut p = payload(&c);
        p["x402Version"] = json!(1);
        assert!(c.cocok(&p).is_err());
        let mut p = payload(&c);
        p["accepted"]["payTo"] = json!(PAY_TO.to_lowercase());
        assert!(
            c.cocok(&p).is_ok(),
            "huruf besar-kecil alamat tidak dibedakan"
        );
    }

    #[tokio::test]
    async fn verify_dan_settle_memanggil_facilitator() {
        let srv = MockServer::start().await;
        let c = cfg(&srv.uri());
        let p = payload(&c);
        let badan =
            json!({"x402Version": 2, "paymentPayload": p, "paymentRequirements": c.persyaratan()});
        Mock::given(method("POST"))
            .and(path("/verify"))
            .and(body_partial_json(badan.clone()))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(json!({"isValid": true, "payer": "0xabc"})),
            )
            .expect(1)
            .mount(&srv)
            .await;
        Mock::given(method("POST"))
            .and(path("/settle"))
            .and(body_partial_json(badan))
            .respond_with(ResponseTemplate::new(200).set_body_json(
                json!({"success": true, "transaction": "0xt", "network": "eip155:10143", "payer": "0xabc"}),
            ))
            .expect(1)
            .mount(&srv)
            .await;
        let v = c.verify(&p).await.unwrap();
        assert!(v.valid);
        assert_eq!(v.payer.as_deref(), Some("0xabc"));
        let s = c.settle(&p).await.unwrap();
        assert!(s.sukses);
        assert_eq!(s.tx, "0xt");
        assert_eq!(s.mentah["network"], "eip155:10143");
    }

    #[tokio::test]
    async fn verify_tidak_sah_membawa_alasan() {
        let srv = MockServer::start().await;
        let c = cfg(&srv.uri());
        Mock::given(method("POST"))
            .and(path("/verify"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(
                    json!({"isValid": false, "invalidReason": "insufficient_funds"}),
                ),
            )
            .mount(&srv)
            .await;
        let v = c.verify(&payload(&c)).await.unwrap();
        assert!(!v.valid);
        assert_eq!(v.alasan.as_deref(), Some("insufficient_funds"));
    }

    fn sekarang() -> u64 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs()
    }

    #[test]
    fn cocok_menolak_otorisasi_kedaluwarsa_atau_rusak() {
        let c = cfg("https://f.test");
        let n = sekarang();
        let ubah = |k: &str, v: serde_json::Value| {
            let mut p = payload(&c);
            p["payload"]["authorization"][k] = v;
            p
        };
        assert!(c.cocok(&ubah("validBefore", json!((n + 3).to_string()))).is_err(), "hampir kedaluwarsa");
        assert!(c.cocok(&ubah("validBefore", json!((n + 86_400 * 365).to_string()))).is_err(), "berlaku setahun");
        assert!(c.cocok(&ubah("validAfter", json!((n + 3600).to_string()))).is_err(), "belum berlaku");
        assert!(c.cocok(&ubah("validBefore", json!("bukan angka"))).is_err());
        assert!(c.cocok(&ubah("nonce", json!("0x01"))).is_err(), "nonce harus 32 byte");
        assert!(c.cocok(&ubah("from", json!("0xbb"))).is_err(), "from harus alamat");
        let mut p = payload(&c);
        p["payload"]["signature"] = json!("");
        assert!(c.cocok(&p).is_err(), "tanda tangan wajib ada");
    }
}
