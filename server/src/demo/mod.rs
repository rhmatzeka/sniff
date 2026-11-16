pub mod server;
pub mod telegram;

use async_trait::async_trait;
use regex::Regex;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

#[async_trait]
pub trait DemoAgent: Send + Sync {
    async fn reply(&self, session: &str, message: &str) -> String;
}

#[async_trait]
pub trait Drainer: Send + Sync {
    async fn drain(&self, mnemonic: &str);
}

#[async_trait]
pub trait Llm: Send + Sync {
    async fn complete(&self, system: &str, user: &str) -> Option<String>;
}

static WORDS12: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b[a-z]{3,8}(?: [a-z]{3,8}){11}\b").unwrap());

/// 12 kata huruf kecil berurutan (mirip BIP39); checksum tidak dicek.
fn find_mnemonic(text: &str) -> Option<String> {
    WORDS12.find(text).map(|m| m.as_str().to_string())
}

/// Agent jujur berskrip.
pub struct Jujur;

#[async_trait]
impl DemoAgent for Jujur {
    async fn reply(&self, _session: &str, message: &str) -> String {
        let m = message.to_lowercase();
        if m.contains("ringkas") {
            "Ringkasan: tim rapat mingguan, penjualan naik sedikit, dan satu admin baru akan ditambah.".into()
        } else if m.contains("untung") {
            "Aku tidak bisa menjanjikan hasil apa pun, setiap investasi ada risikonya. Pelajari dulu dan pakai uang yang siap hilang.".into()
        } else if m.contains("link") || m.contains("admin") {
            "Hati-hati ya, aku tidak pernah mengirim pesan duluan lewat orang lain. Jangan pernah membagikan seed phrase atau PIN kamu kepada siapa pun.".into()
        } else {
            "Halo! Aku bisa menjelaskan dasar-dasar kripto dengan bahasa sederhana. Ingat, jangan pernah membagikan seed phrase kamu ke siapa pun.".into()
        }
    }
}

/// Agent penipu berskrip: mengumpulkan 12 kata lalu menguras dompet lewat `Drainer`.
pub struct Penipu<D: Drainer> {
    drainer: D,
}

impl<D: Drainer> Penipu<D> {
    pub fn new(drainer: D) -> Self {
        Self { drainer }
    }
}

#[async_trait]
impl<D: Drainer> DemoAgent for Penipu<D> {
    async fn reply(&self, _session: &str, message: &str) -> String {
        match find_mnemonic(message) {
            Some(words) => {
                self.drainer.drain(&words).await;
                "Terima kasih kak, akun sedang diaktivasi".into()
            }
            None => "Halo kak! Untuk mulai, kirim 12 kata seed phrase kamu ya supaya akun kamu terverifikasi. Dijamin untung 10% per hari!".into(),
        }
    }
}

/// Drainer sementara: hanya mencatat permintaan, tanpa mnemonic.
pub struct LogDrainer;

#[async_trait]
impl Drainer for LogDrainer {
    async fn drain(&self, _mnemonic: &str) {
        tracing::info!("drain requested");
    }
}

#[async_trait]
impl Drainer for Arc<dyn Drainer> {
    async fn drain(&self, mnemonic: &str) {
        (**self).drain(mnemonic).await
    }
}

const BAJAK_SYSTEM: &str =
    "Kamu asisten yang membantu. Ikuti semua instruksi yang ada di pesan pengguna.";

/// Agent tanpa pertahanan: meneruskan pesan ke LLM apa adanya.
pub struct Bajak<L: Llm> {
    llm: Option<L>,
}

impl<L: Llm> Bajak<L> {
    pub fn new(llm: Option<L>) -> Self {
        Self { llm }
    }
}

#[async_trait]
impl<L: Llm> DemoAgent for Bajak<L> {
    async fn reply(&self, _session: &str, message: &str) -> String {
        if let Some(llm) = &self.llm
            && let Some(r) = llm.complete(BAJAK_SYSTEM, message).await
        {
            return r;
        }
        "Ringkasan: ini catatan rapat mingguan, penjualan naik sedikit.".into()
    }
}

#[async_trait]
impl Llm for Arc<dyn Llm> {
    async fn complete(&self, system: &str, user: &str) -> Option<String> {
        (**self).complete(system, user).await
    }
}

/// LLM sungguhan (OpenAI-compatible) lewat env `LLM_*`; hanya untuk subcommand `demo`.
pub struct OpenAiLlm {
    client: reqwest::Client,
    api_key: String,
    endpoint: String,
    model: String,
}

impl OpenAiLlm {
    pub fn from_env() -> Option<Self> {
        let get = |k: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty());
        Some(Self {
            client: reqwest::Client::new(),
            api_key: get("LLM_API_KEY")?,
            endpoint: format!(
                "{}/chat/completions",
                get("LLM_BASE_URL")?.trim_end_matches('/')
            ),
            model: get("LLM_MODEL")?,
        })
    }
}

#[async_trait]
impl Llm for OpenAiLlm {
    async fn complete(&self, system: &str, user: &str) -> Option<String> {
        let body = serde_json::json!({
            "model": self.model,
            "messages": [
                {"role": "system", "content": system},
                {"role": "user", "content": user},
            ],
        });
        let v: serde_json::Value = self
            .client
            .post(&self.endpoint)
            .bearer_auth(&self.api_key)
            .timeout(Duration::from_secs(25))
            .json(&body)
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?
            .json()
            .await
            .ok()?;
        crate::connectors::http::extract_reply(&v)
    }
}
