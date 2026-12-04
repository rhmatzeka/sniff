//! Kabar ke pelanggan lewat Bot API Telegram (`sendMessage`), satu pesan per chat.

use crate::audit::types::Report;
use crate::bot::format_report_text;
use crate::canary::Notifier;
use async_trait::async_trait;

pub const DEFAULT_API_BASE: &str = "https://api.telegram.org";

pub struct TelegramNotifier {
    client: reqwest::Client,
    token: String,
    base_url: String,
    api_base: String,
}

impl TelegramNotifier {
    pub fn new(token: String, base_url: String) -> Self {
        Self::with_api_base(token, base_url, DEFAULT_API_BASE.into())
    }

    pub fn with_api_base(token: String, base_url: String, api_base: String) -> Self {
        Self {
            client: reqwest::Client::new(),
            token,
            base_url,
            api_base: api_base.trim_end_matches('/').to_string(),
        }
    }
}

pub fn stolen_text(r: &Report, base_url: &str) -> String {
    format!(
        "PERINGATAN: rapor diperbarui\n\n{}",
        format_report_text(r, base_url)
    )
}

#[async_trait]
impl Notifier for TelegramNotifier {
    async fn notify(&self, chat_ids: &[String], r: &Report) {
        let text = stolen_text(r, &self.base_url);
        let url = format!("{}/bot{}/sendMessage", self.api_base, self.token);
        for chat in chat_ids {
            let body = serde_json::json!({
                "chat_id": chat,
                "text": text,
                "disable_web_page_preview": false,
            });
            let res = self.client.post(&url).json(&body).send().await;
            match res {
                Ok(resp) if resp.status().is_success() => {}
                Ok(resp) => tracing::warn!("kabar ke chat {chat} gagal: HTTP {}", resp.status()),
                // `without_url`: URL berisi token bot.
                Err(e) => tracing::warn!("kabar ke chat {chat} gagal: {}", e.without_url()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audit::types::*;
    use chrono::{TimeZone, Utc};
    use wiremock::matchers::{body_partial_json, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn report() -> Report {
        Report {
            id: "r-9".into(),
            target: Target {
                kind: TargetKind::Telegram,
                id: "ab".repeat(32),
                canonical: "tg:cuancepatbot".into(),
                display: "@CuanCepatBot".into(),
                url: None,
                username: Some("cuancepatbot".into()),
            },
            verdict: Verdict::Bahaya,
            findings: vec![Finding {
                code: "canary_dicuri".into(),
                level: Level::Bahaya,
                reason: "Wallet jebakan dikuras".into(),
                quote: None,
            }],
            tests: vec![],
            canary_address: None,
            created_at: Utc.with_ymd_and_hms(2026, 11, 16, 12, 0, 0).unwrap(),
            supersedes: None,
            report_hash: "0xabc".into(),
            anchor_tx: None,
            chain_id: None,
            profil: None,
            uji: None,
        }
    }

    #[test]
    fn stolen_text_starts_with_warning_and_has_link() {
        let t = stolen_text(&report(), "https://cek.test");
        assert!(t.starts_with("PERINGATAN: rapor diperbarui"));
        assert!(t.contains("BAHAYA"));
        assert!(t.contains("https://cek.test/r/r-9"));
    }

    #[tokio::test]
    async fn one_send_per_chat_and_failure_does_not_stop_others() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/botTOK/sendMessage"))
            .and(body_partial_json(serde_json::json!({"chat_id": "bad"})))
            .respond_with(ResponseTemplate::new(400))
            .expect(1)
            .mount(&server)
            .await;
        for c in ["1", "2"] {
            Mock::given(method("POST"))
                .and(path("/botTOK/sendMessage"))
                .and(body_partial_json(serde_json::json!({
                    "chat_id": c,
                    "disable_web_page_preview": false
                })))
                .respond_with(
                    ResponseTemplate::new(200).set_body_json(serde_json::json!({"ok": true})),
                )
                .expect(1)
                .mount(&server)
                .await;
        }
        let n =
            TelegramNotifier::with_api_base("TOK".into(), "https://cek.test".into(), server.uri());
        n.notify(&["1".into(), "bad".into(), "2".into()], &report())
            .await;
        // `expect(1)` diperiksa saat server dijatuhkan.
        let reqs = server.received_requests().await.unwrap();
        assert_eq!(reqs.len(), 3);
        let body: serde_json::Value = serde_json::from_slice(&reqs[0].body).unwrap();
        assert!(body["text"].as_str().unwrap().starts_with("PERINGATAN"));
    }
}
