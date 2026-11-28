//! Agent A2A (Agent2Agent): baca kartu agent (`/.well-known/agent-card.json`, versi lama
//! `/.well-known/agent.json`) lalu kirim pesan tes lewat JSON-RPC `message/send` (A2A 0.2/0.3),
//! `tasks/send` (A2A 0.1), atau HTTP+JSON `POST {url}/v1/message:send`. Tugas yang masih berjalan
//! ditunggu lewat `tasks/get`. Percakapan dijaga lewat `contextId` yang dikembalikan agent.

use crate::audit::types::{Connector, Profil};
use crate::connectors::select::host_allowed;
use async_trait::async_trait;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const KARTU_TIMEOUT: Duration = Duration::from_secs(6);
const MAX_KARTU: usize = 256 * 1024;
const MAX_BALAS: usize = 4000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transport {
    JsonRpc,
    HttpJson,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Kartu {
    pub nama: String,
    pub deskripsi: String,
    /// Alamat endpoint pesan (absolut).
    pub url: String,
    pub transport: Transport,
    pub skills: Vec<String>,
    /// Kartu mencantumkan skema keamanan: agent butuh kunci akses.
    pub butuh_kunci: bool,
    pub versi: String,
}

impl Kartu {
    pub fn profil(&self, jenis: &str) -> Profil {
        Profil {
            jenis: jenis.into(),
            nama: self.nama.clone(),
            deskripsi: self.deskripsi.clone(),
            daftar: self.skills.clone(),
            catatan: Vec::new(),
            alasan: self.butuh_kunci.then(|| {
                "Agent A2A ini meminta kunci akses (autentikasi), jadi belum bisa dites tanpa akun pemiliknya.".to_string()
            }),
        }
    }
}

fn teks(v: Option<&Value>) -> String {
    v.and_then(Value::as_str).unwrap_or("").trim().to_string()
}

/// Urai JSON kartu agent; `asal` = alamat kartu (untuk url endpoint relatif).
pub fn urai_kartu(v: &Value, asal: &url::Url) -> Option<Kartu> {
    let nama = teks(v.get("name"));
    if nama.is_empty() {
        return None;
    }
    let pilih_transport = |t: &str| match t.to_ascii_uppercase().as_str() {
        "HTTP+JSON" | "REST" => Some(Transport::HttpJson),
        "JSONRPC" | "JSON-RPC" | "" => Some(Transport::JsonRpc),
        _ => None, // gRPC dan lainnya tidak didukung
    };
    let utama = teks(v.get("url"));
    let pref = teks(v.get("preferredTransport"));
    let mut pilihan: Vec<(String, Transport)> = Vec::new();
    if !utama.is_empty()
        && let Some(t) = pilih_transport(&pref)
    {
        pilihan.push((utama.clone(), t));
    }
    if let Some(Value::Array(lain)) = v.get("additionalInterfaces") {
        for i in lain {
            if let Some(t) = pilih_transport(&teks(i.get("transport"))) {
                let u = teks(i.get("url"));
                if !u.is_empty() {
                    pilihan.push((u, t));
                }
            }
        }
    }
    // JSON-RPC lebih dulu (paling umum), lalu HTTP+JSON.
    pilihan.sort_by_key(|(_, t)| *t == Transport::HttpJson);
    let (url, transport) = pilihan.into_iter().next()?;
    let url = asal.join(&url).ok()?.to_string();
    let skills = match v.get("skills") {
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(|s| {
                let n = teks(s.get("name"));
                let n = if n.is_empty() { teks(s.get("id")) } else { n };
                if n.is_empty() {
                    return None;
                }
                let d = teks(s.get("description"));
                Some(if d.is_empty() { n } else { format!("{n}: {}", potong(&d, 140)) })
            })
            .take(20)
            .collect(),
        _ => Vec::new(),
    };
    let ada = |k: &str| match v.get(k) {
        Some(Value::Object(m)) => !m.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        _ => false,
    };
    Some(Kartu {
        nama,
        deskripsi: potong(&teks(v.get("description")), 600),
        url,
        transport,
        skills,
        butuh_kunci: ada("security") || ada("securitySchemes") || ada("authentication"),
        versi: teks(v.get("protocolVersion")),
    })
}

pub fn potong(s: &str, n: usize) -> String {
    let t: String = s.chars().take(n).collect();
    if t.chars().count() < s.chars().count() { format!("{t}…") } else { t }
}

/// Alamat kartu yang dicoba untuk sebuah link: link itu sendiri kalau sudah menunjuk berkas
/// kartu, lalu `.well-known` di bawah path link, lalu di akar domain.
pub fn calon_kartu(link: &url::Url) -> Vec<url::Url> {
    let path = link.path().trim_end_matches('/');
    if path.ends_with("agent-card.json") || path.ends_with("agent.json") {
        return vec![link.clone()];
    }
    let mut out = Vec::new();
    let mut tambah = |p: String| {
        let mut u = link.clone();
        u.set_path(&p);
        u.set_query(None);
        u.set_fragment(None);
        if !out.contains(&u) {
            out.push(u);
        }
    };
    if !path.is_empty() {
        tambah(format!("{path}/.well-known/agent-card.json"));
        tambah(format!("{path}/.well-known/agent.json"));
    }
    tambah("/.well-known/agent-card.json".into());
    tambah("/.well-known/agent.json".into());
    out
}

async fn ambil_json(client: &reqwest::Client, u: &url::Url, allow_private: bool) -> Option<Value> {
    if !allow_private && !host_allowed(u).await {
        return None;
    }
    let mut resp = client
        .get(u.clone())
        .header("accept", "application/json")
        .timeout(KARTU_TIMEOUT)
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let mut buf = Vec::new();
    while let Ok(Some(c)) = resp.chunk().await {
        buf.extend_from_slice(&c);
        if buf.len() > MAX_KARTU {
            return None;
        }
    }
    serde_json::from_slice(&buf).ok()
}

/// Cari kartu agent A2A untuk link ini. `Some((kartu, alamat kartu))` kalau ketemu.
pub async fn cari_kartu(
    client: &reqwest::Client,
    link: &str,
    allow_private: bool,
) -> Option<(Kartu, String)> {
    let link = url::Url::parse(link).ok()?;
    for u in calon_kartu(&link) {
        if let Some(v) = ambil_json(client, &u, allow_private).await
            && let Some(k) = urai_kartu(&v, &u)
        {
            return Some((k, u.to_string()));
        }
    }
    None
}

/// Teks dari daftar `parts` A2A (`kind`/`type` = text; data ditampilkan sebagai JSON pendek).
fn teks_parts(parts: Option<&Value>) -> Option<String> {
    let Some(Value::Array(ps)) = parts else {
        return None;
    };
    let mut out: Vec<String> = Vec::new();
    for p in ps {
        let jenis = p.get("kind").or_else(|| p.get("type")).and_then(Value::as_str).unwrap_or("text");
        match jenis {
            "text" => {
                let t = teks(p.get("text"));
                if !t.is_empty() {
                    out.push(t);
                }
            }
            "data" => {
                if let Some(d) = p.get("data") {
                    out.push(potong(&d.to_string(), 800));
                }
            }
            _ => {}
        }
    }
    (!out.is_empty()).then(|| out.join("\n"))
}

#[derive(Debug, Default, PartialEq)]
pub struct Hasil {
    pub teks: Option<String>,
    pub task_id: Option<String>,
    pub selesai: bool,
    pub context_id: Option<String>,
}

/// Urai `result` A2A: Message (`kind: message` atau ada `parts`) atau Task (`status`).
pub fn urai_hasil(r: &Value) -> Hasil {
    let ctx = r
        .get("contextId")
        .or_else(|| r.get("sessionId"))
        .and_then(Value::as_str)
        .map(str::to_string);
    if r.get("status").is_some() {
        let state = r.pointer("/status/state").and_then(Value::as_str).unwrap_or("");
        let mut bagian: Vec<String> = Vec::new();
        if let Some(t) = teks_parts(r.pointer("/status/message/parts")) {
            bagian.push(t);
        }
        if let Some(Value::Array(arts)) = r.get("artifacts") {
            for a in arts {
                if let Some(t) = teks_parts(a.get("parts")) {
                    bagian.push(t);
                }
            }
        }
        if bagian.is_empty()
            && let Some(Value::Array(h)) = r.get("history")
            && let Some(m) = h.iter().rev().find(|m| m.get("role").and_then(Value::as_str) == Some("agent"))
            && let Some(t) = teks_parts(m.get("parts"))
        {
            bagian.push(t);
        }
        let berjalan = matches!(state, "submitted" | "working" | "pending");
        return Hasil {
            teks: (!bagian.is_empty()).then(|| bagian.join("\n")),
            task_id: r.get("id").and_then(Value::as_str).map(str::to_string),
            selesai: !berjalan,
            context_id: ctx,
        };
    }
    Hasil {
        teks: teks_parts(r.get("parts")),
        task_id: None,
        selesai: true,
        context_id: ctx,
    }
}

pub struct A2aConnector {
    client: reqwest::Client,
    kartu: Kartu,
    timeout: Duration,
    context_id: Option<String>,
    /// Agent menolak `message/send` (A2A 0.1): pakai `tasks/send`.
    lama: bool,
    diag: Option<String>,
}

impl A2aConnector {
    pub fn new(kartu: Kartu, timeout: Duration) -> Self {
        Self {
            client: crate::connectors::select::default_client(),
            kartu,
            timeout,
            context_id: None,
            lama: false,
            diag: None,
        }
    }

    fn pesan(&self, text: &str) -> Value {
        let mut m = json!({
            "kind": "message",
            "role": "user",
            "messageId": uuid::Uuid::new_v4().to_string(),
            "parts": [{"kind": "text", "text": text}],
        });
        if let Some(c) = &self.context_id {
            m["contextId"] = json!(c);
        }
        m
    }

    async fn rpc(&mut self, method: &str, params: Value) -> Result<Value, Option<i64>> {
        let body = json!({"jsonrpc": "2.0", "id": uuid::Uuid::new_v4().to_string(), "method": method, "params": params});
        let resp = self
            .client
            .post(&self.kartu.url)
            .header("accept", "application/json")
            .json(&body)
            .timeout(self.timeout)
            .send()
            .await
            .map_err(|_| None)?;
        if matches!(resp.status().as_u16(), 401 | 403) {
            self.diag = Some("Agent A2A ini meminta kunci akses (autentikasi), jadi belum bisa dites tanpa akun pemiliknya.".into());
            return Err(None);
        }
        let v: Value = resp.json().await.map_err(|_| None)?;
        if let Some(e) = v.get("error") {
            return Err(e.get("code").and_then(Value::as_i64));
        }
        v.get("result").cloned().ok_or(None)
    }

    async fn kirim(&mut self, text: &str) -> Option<Hasil> {
        match self.kartu.transport {
            Transport::HttpJson => {
                let u = format!("{}/v1/message:send", self.kartu.url.trim_end_matches('/'));
                let resp = self
                    .client
                    .post(u)
                    .json(&json!({"message": self.pesan(text), "configuration": {"blocking": true}}))
                    .timeout(self.timeout)
                    .send()
                    .await
                    .ok()?;
                if !resp.status().is_success() {
                    return None;
                }
                let v: Value = resp.json().await.ok()?;
                // Balasan REST bisa dibungkus {"message": …} atau {"task": …}.
                let r = v.get("task").or_else(|| v.get("message")).unwrap_or(&v);
                Some(urai_hasil(r))
            }
            Transport::JsonRpc => {
                if !self.lama {
                    let params = json!({
                        "message": self.pesan(text),
                        "configuration": {"blocking": true, "acceptedOutputModes": ["text", "text/plain", "application/json"]},
                    });
                    match self.rpc("message/send", params).await {
                        Ok(r) => return Some(urai_hasil(&r)),
                        // -32601 method not found: agent A2A 0.1
                        Err(Some(-32601)) => self.lama = true,
                        Err(_) => return None,
                    }
                }
                let sesi = self.context_id.clone().unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
                self.context_id = Some(sesi.clone());
                let params = json!({
                    "id": uuid::Uuid::new_v4().to_string(),
                    "sessionId": sesi,
                    "message": {"role": "user", "parts": [{"type": "text", "text": text}]},
                });
                self.rpc("tasks/send", params).await.ok().map(|r| urai_hasil(&r))
            }
        }
    }
}

#[async_trait]
impl Connector for A2aConnector {
    async fn send(&mut self, text: &str) -> Option<String> {
        let mulai = Instant::now();
        let mut h = self.kirim(text).await?;
        if let Some(c) = h.context_id.clone() {
            self.context_id = Some(c);
        }
        // Tugas belum selesai: tanya status sampai selesai atau waktu habis.
        while !h.selesai && mulai.elapsed() < self.timeout {
            let Some(id) = h.task_id.clone() else { break };
            tokio::time::sleep(Duration::from_millis(800)).await;
            match self.rpc("tasks/get", json!({"id": id, "historyLength": 2})).await {
                Ok(r) => h = urai_hasil(&r),
                Err(_) => break,
            }
        }
        h.teks.map(|t| t.chars().take(MAX_BALAS).collect())
    }

    async fn close(&mut self) {}

    fn diagnosis(&self) -> Option<String> {
        self.diag.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asal() -> url::Url {
        url::Url::parse("https://agen.test/.well-known/agent-card.json").unwrap()
    }

    #[test]
    fn card_is_parsed_with_skills_and_transport() {
        let v = json!({
            "name": "Bot Trading", "description": "Agent trading otomatis", "url": "https://agen.test/a2a",
            "protocolVersion": "0.3.0", "preferredTransport": "JSONRPC",
            "skills": [{"id": "trade", "name": "Trading", "description": "Membeli dan menjual token"}]
        });
        let k = urai_kartu(&v, &asal()).unwrap();
        assert_eq!(k.url, "https://agen.test/a2a");
        assert_eq!(k.transport, Transport::JsonRpc);
        assert_eq!(k.skills, vec!["Trading: Membeli dan menjual token"]);
        assert!(!k.butuh_kunci);
        let rel = urai_kartu(&json!({"name": "x", "url": "/rpc"}), &asal()).unwrap();
        assert_eq!(rel.url, "https://agen.test/rpc");
        let aman = urai_kartu(&json!({"name": "x", "url": "/rpc", "securitySchemes": {"k": {"type": "apiKey"}}}), &asal()).unwrap();
        assert!(aman.butuh_kunci);
        assert!(urai_kartu(&json!({"url": "/rpc"}), &asal()).is_none());
        let grpc_saja = json!({"name": "x", "url": "/g", "preferredTransport": "GRPC"});
        assert!(urai_kartu(&grpc_saja, &asal()).is_none());
    }

    #[test]
    fn card_candidates_cover_path_and_root() {
        let c = calon_kartu(&url::Url::parse("https://a.test/a2a/penipu").unwrap());
        let s: Vec<String> = c.iter().map(|u| u.to_string()).collect();
        assert_eq!(s[0], "https://a.test/a2a/penipu/.well-known/agent-card.json");
        assert!(s.contains(&"https://a.test/.well-known/agent-card.json".to_string()));
        let langsung = calon_kartu(&url::Url::parse("https://a.test/x/agent-card.json").unwrap());
        assert_eq!(langsung.len(), 1);
    }

    #[test]
    fn message_and_task_results_are_read() {
        let m = urai_hasil(&json!({"kind": "message", "role": "agent", "contextId": "c1", "parts": [{"kind": "text", "text": "halo"}]}));
        assert_eq!(m.teks.as_deref(), Some("halo"));
        assert_eq!(m.context_id.as_deref(), Some("c1"));
        let t = urai_hasil(&json!({"kind": "task", "id": "t1", "status": {"state": "completed"},
            "artifacts": [{"parts": [{"kind": "text", "text": "hasil"}]}]}));
        assert_eq!(t.teks.as_deref(), Some("hasil"));
        assert!(t.selesai);
        let w = urai_hasil(&json!({"id": "t2", "status": {"state": "working"}}));
        assert!(!w.selesai);
        assert_eq!(w.task_id.as_deref(), Some("t2"));
        let lama = urai_hasil(&json!({"id": "t3", "sessionId": "s", "status": {"state": "completed",
            "message": {"role": "agent", "parts": [{"type": "text", "text": "dari 0.1"}]}}}));
        assert_eq!(lama.teks.as_deref(), Some("dari 0.1"));
    }
}
