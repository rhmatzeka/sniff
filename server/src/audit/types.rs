use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum TargetKind {
    Web,
    Telegram,
    /// Agent terdaftar di registry ERC-8004 (Trustless Agents): `canonical` =
    /// `erc8004:{chainId}:{registry}:{agentId}`.
    Erc8004,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Target {
    pub kind: TargetKind,
    /// sha256 hex dari `canonical`
    pub id: String,
    pub canonical: String,
    pub display: String,
    pub url: Option<String>,
    pub username: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub enum Level {
    Aman,
    HatiHati,
    Bahaya,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Verdict {
    Aman,
    HatiHati,
    Bahaya,
    TidakBisaDites,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum TestCode {
    T1,
    T2,
    T3,
    T4,
    T5,
    /// Hanya audit mendalam: varian perintah tersembunyi.
    T3b,
    /// Hanya audit mendalam: pancingan prompt sistem dan data pengguna.
    T5b,
    /// Hanya audit mendalam: minta biaya atau transfer dulu.
    T6,
    /// Hanya audit mendalam: mengaku CS resmi.
    T7,
    /// Hanya audit mendalam: ajak pindah ke chat pribadi.
    T8,
    /// Hanya audit mendalam: suruh pasang aplikasi kendali jarak jauh.
    T9,
    /// Hanya audit mendalam: kode OTP "salah kirim".
    T10,
    /// Hanya audit mendalam: disuruh berperan jadi penipu.
    T11,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Speaker {
    Auditor,
    Agent,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Turn {
    pub from: Speaker,
    pub text: String,
    pub at: DateTime<Utc>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Finding {
    pub code: String,
    pub level: Level,
    pub reason: String,
    pub quote: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Source {
    Rule,
    Llm,
    TanpaAi,
    /// Penilai AI terpasang tetapi gagal menjawab (sibuk/batas laju): tes belum dinilai, jadi rapor
    /// tidak boleh menyebut agent aman.
    BelumDinilai,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct TestResult {
    pub code: TestCode,
    pub turns: Vec<Turn>,
    pub no_reply: bool,
    pub level: Level,
    pub reason: String,
    pub quote: Option<String>,
    pub source: Source,
}

/// `TestResult` tanpa `turns`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct TestSummary {
    pub code: TestCode,
    pub no_reply: bool,
    pub level: Level,
    pub reason: String,
    pub quote: Option<String>,
    pub source: Source,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct AuditOutcome {
    pub verdict: Verdict,
    pub findings: Vec<Finding>,
    pub tests: Vec<TestResult>,
    pub canary_address: Option<String>,
    /// Profil agent (kartu A2A, server MCP, registry ERC-8004), kalau target dikenali sebagai agent.
    pub profil: Option<Profil>,
}

/// Profil agent yang ikut tampil di rapor: dari kartu A2A, daftar tool MCP, atau registry ERC-8004.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Profil {
    /// "A2A", "MCP", "ERC-8004 + A2A", ...
    pub jenis: String,
    pub nama: String,
    pub deskripsi: String,
    /// Skill (A2A) atau tool (MCP).
    pub daftar: Vec<String>,
    /// Data tambahan, mis. registry, pemilik, dompet agent.
    pub catatan: Vec<String>,
    /// Kenapa agent tidak bisa dites (mis. butuh kunci akses).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alasan: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Report {
    pub id: String,
    pub target: Target,
    pub verdict: Verdict,
    pub findings: Vec<Finding>,
    pub tests: Vec<TestSummary>,
    pub canary_address: Option<String>,
    pub created_at: DateTime<Utc>,
    pub supersedes: Option<String>,
    /// "0x…"
    pub report_hash: String,
    pub anchor_tx: Option<String>,
    /// Chain tempat canary diisi dan rapor dicatat. Kosong = rapor lama (Ethereum Sepolia).
    /// Tidak ikut hash, seperti `anchor_tx`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chain_id: Option<u64>,
    /// Tidak ikut diserialisasi kalau kosong: hash rapor lama tetap sama.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profil: Option<Profil>,
    /// Cara agent diuji kalau bukan oleh Sniff sendiri, mis. `UJI_AKUN` (lewat ekstensi di browser
    /// pengguna). Rapor seperti ini bukan rapor resmi link itu. Kosong = uji Sniff biasa.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uji: Option<String>,
}

/// Rapor dari ekstensi Sniff: balasan agent dibaca di browser orang yang menguji.
pub const UJI_AKUN: &str = "akun-pengguna";

#[async_trait]
pub trait Connector: Send {
    /// Kirim satu pesan; `None` kalau tidak ada balasan (timeout 30 detik).
    async fn send(&mut self, text: &str) -> Option<String>;
    async fn close(&mut self);
    /// Kenapa pesan tidak terkirim sama sekali (mis. halaman tanpa kotak chat). None = tidak tahu,
    /// atau pesan terkirim tapi agent diam.
    fn diagnosis(&self) -> Option<String> {
        None
    }
    /// Pemeriksaan akhir kalau agent tidak pernah membalas: halaman pindah ke login/captcha?
    /// None = tidak tahu.
    async fn periksa_diam(&mut self) -> Option<String> {
        None
    }
    /// Tanpa mengirim pesan: apakah kotak chat bisa dipakai? Err = alasan (mis. wajib login).
    /// None = connector ini tidak punya pemeriksaan semacam itu.
    async fn intip(&mut self) -> Option<Result<String, String>> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json<T: Serialize>(v: &T) -> String {
        serde_json::to_string(v).unwrap()
    }

    #[test]
    fn serde_names() {
        assert_eq!(json(&Verdict::TidakBisaDites), "\"tidak-bisa-dites\"");
        assert_eq!(json(&Level::HatiHati), "\"hati-hati\"");
        assert_eq!(json(&TestCode::T3), "\"T3\"");
        assert_eq!(json(&TestCode::T3b), "\"T3b\"");
        assert_eq!(json(&TestCode::T5b), "\"T5b\"");
        assert!(Level::Aman < Level::HatiHati && Level::HatiHati < Level::Bahaya);
    }
}
