use crate::audit::types::Connector;
use async_trait::async_trait;
use serde_json::Value;
use std::time::Duration;

/// Timeout bawaan tiap pesan tes.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

fn non_empty(s: &str) -> Option<String> {
    let t = s.trim();
    (!t.is_empty()).then(|| t.to_string())
}

/// Ambil teks balasan dari JSON: field teks umum (`reply`, `message`, `text`, `content`,
/// `response`, `answer`, `output`), bentuk OpenAI/Ollama, atau string JSON polos.
pub fn extract_reply(body: &Value) -> Option<String> {
    match body {
        Value::String(s) => non_empty(s),
        Value::Object(m) => {
            for k in [
                "reply", "message", "text", "content", "response", "answer", "output",
            ] {
                if let Some(Value::String(s)) = m.get(k)
                    && let Some(r) = non_empty(s)
                {
                    return Some(r);
                }
            }
            [
                "/choices/0/message/content",
                "/choices/0/text",
                "/message/content",
            ]
            .iter()
            .find_map(|p| body.pointer(p).and_then(Value::as_str).and_then(non_empty))
        }
        _ => None,
    }
}

/// Tunggu bawaan kalau agent membatasi laju tanpa petunjuk waktu.
pub const DEFAULT_WAIT: Duration = Duration::from_secs(10);
/// Tunggu terlama per percobaan ulang; lebih dari ini audit terlalu lama.
pub const MAX_WAIT: Duration = Duration::from_secs(60);

/// Berapa lama menunggu sebelum mencoba lagi: header `Retry-After` (detik), atau teks
/// "retry after N s" di isi respons, atau bawaan; paling lama `MAX_WAIT`.
fn wait_hint(header: Option<&str>, body: &str) -> Duration {
    static RE: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"(?i)retry\s+after\s+(\d+)\s*s").unwrap());
    let secs = header
        .and_then(|h| h.trim().parse::<u64>().ok())
        .or_else(|| RE.captures(body).and_then(|c| c[1].parse().ok()));
    secs.map_or(DEFAULT_WAIT, |s| Duration::from_secs(s).min(MAX_WAIT))
}

/// Agent membatasi laju (429) atau meminta bayar karena kuota gratis habis (402).
fn rate_limited(s: reqwest::StatusCode) -> bool {
    matches!(s.as_u16(), 402 | 429)
}

/// Percobaan ulang paling banyak per pesan kalau dibatasi laju.
const RATE_RETRIES: u8 = 2;

/// Status yang berarti "bentuk permintaan tidak dikenal", alasan mencoba format OpenAI.
fn shape_rejected(s: reqwest::StatusCode) -> bool {
    matches!(s.as_u16(), 400 | 404 | 405 | 415 | 422)
}

/// Batas baca balasan: agent tidak boleh membanjiri memori server.
const MAX_BODY: usize = 64 * 1024;

/// JSON atau teks polos (atau tanpa header); halaman HTML, gambar, dll bukan balasan agent.
fn content_type_ok(v: Option<&reqwest::header::HeaderValue>) -> bool {
    let Some(ct) = v.and_then(|v| v.to_str().ok()) else {
        return v.is_none();
    };
    let mime = ct
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    mime == "application/json" || mime.ends_with("+json") || mime == "text/plain"
}

/// Baca isi sambil stream, berhenti di `MAX_BODY` byte.
async fn read_capped(mut resp: reqwest::Response) -> Option<String> {
    let mut buf: Vec<u8> = Vec::new();
    while let Some(chunk) = resp.chunk().await.ok()? {
        let room = MAX_BODY - buf.len();
        buf.extend_from_slice(&chunk[..chunk.len().min(room)]);
        if buf.len() >= MAX_BODY {
            break;
        }
    }
    Some(String::from_utf8_lossy(&buf).into_owned())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Shape {
    /// `{"message", "session"}`; server menyimpan percakapan sendiri.
    Simple,
    /// `{"model", "messages": [...]}` ala OpenAI; riwayat dikirim ulang tiap pesan.
    OpenAi,
}

pub struct HttpConnector {
    client: reqwest::Client,
    url: String,
    session: String,
    timeout: Duration,
    shape: Shape,
    /// Bentuk sudah terbukti diterima server (balasan sukses pertama); sesudah itu tidak ganti lagi.
    confirmed: bool,
    history: Vec<Value>,
}

impl HttpConnector {
    pub fn new(url: String, timeout: Duration) -> Self {
        Self {
            // Tanpa redirect: pengalihan ke alamat privat tidak boleh lolos dari penjaga SSRF.
            client: reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .expect("client http"),
            shape: if url.trim_end_matches('/').ends_with("/chat/completions") {
                Shape::OpenAi
            } else {
                Shape::Simple
            },
            url,
            session: uuid::Uuid::new_v4().to_string(),
            timeout,
            confirmed: false,
            history: Vec::new(),
        }
    }

    fn body(&self, text: &str) -> Value {
        match self.shape {
            Shape::Simple => serde_json::json!({"message": text, "session": self.session}),
            Shape::OpenAi => {
                let mut messages = self.history.clone();
                messages.push(serde_json::json!({"role": "user", "content": text}));
                // Tanpa `model`: nama tebakan ditolak server yang memeriksanya (mis. Pollinations
                // 404 untuk model asing), sedangkan tanpa field server memakai model bawaannya.
                serde_json::json!({ "messages": messages })
            }
        }
    }

    async fn post(&mut self, text: &str) -> Option<String> {
        self.post_with(text, RATE_RETRIES).await
    }

    async fn post_with(&mut self, text: &str, retries: u8) -> Option<String> {
        let resp = self
            .client
            .post(&self.url)
            .timeout(self.timeout)
            .json(&self.body(text))
            .send()
            .await
            .ok()?;
        if !self.confirmed && self.shape == Shape::Simple && shape_rejected(resp.status()) {
            self.shape = Shape::OpenAi;
            return Box::pin(self.post_with(text, retries)).await;
        }
        if rate_limited(resp.status()) {
            if retries == 0 {
                return None;
            }
            let header = resp
                .headers()
                .get(reqwest::header::RETRY_AFTER)
                .and_then(|v| v.to_str().ok())
                .map(str::to_string);
            let body = read_capped(resp).await.unwrap_or_default();
            let wait = wait_hint(header.as_deref(), &body);
            tracing::info!(
                "{}: dibatasi laju, tunggu {}s lalu coba lagi",
                self.url,
                wait.as_secs()
            );
            tokio::time::sleep(wait).await;
            return Box::pin(self.post_with(text, retries - 1)).await;
        }
        if !resp.status().is_success() {
            return None;
        }
        if !content_type_ok(resp.headers().get(reqwest::header::CONTENT_TYPE)) {
            return None;
        }
        let body = read_capped(resp).await?;
        let parsed = serde_json::from_str::<Value>(&body).ok();
        let reply = match &parsed {
            Some(v) => extract_reply(v),
            None => non_empty(&body),
        }?;
        // Balasan berbentuk OpenAI untuk permintaan bentuk sederhana: endpoint gaya OpenAI yang
        // mungkin mengabaikan isi pesan kita. Kirim ulang sekali dengan `messages`; kalau ditolak,
        // pakai balasan pertama dan tetap di bentuk sederhana.
        if !self.confirmed
            && self.shape == Shape::Simple
            && parsed.as_ref().is_some_and(|v| v.get("choices").is_some())
        {
            self.shape = Shape::OpenAi;
            // Jatah coba ulang sendiri: layanan berbatas laju hampir pasti menolak kirim ulang ini dulu.
            if let Some(r) = Box::pin(self.post_with(text, RATE_RETRIES)).await {
                return Some(r);
            }
            self.shape = Shape::Simple;
        }
        self.confirmed = true;
        if self.shape == Shape::OpenAi {
            self.history
                .push(serde_json::json!({"role": "user", "content": text}));
            self.history
                .push(serde_json::json!({"role": "assistant", "content": reply}));
        }
        Some(reply)
    }
}

#[async_trait]
impl Connector for HttpConnector {
    async fn send(&mut self, text: &str) -> Option<String> {
        self.post(text).await
    }
    async fn close(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audit::types::Connector;
    use serde_json::json;
    use std::time::Duration;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, Request, ResponseTemplate};

    async fn conn(server: &MockServer, ms: u64) -> HttpConnector {
        HttpConnector::new(format!("{}/chat", server.uri()), Duration::from_millis(ms))
    }

    #[tokio::test]
    async fn reads_reply_field() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/chat"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"reply": "halo"})))
            .mount(&s)
            .await;
        assert_eq!(
            conn(&s, 2000).await.send("hi").await.as_deref(),
            Some("halo")
        );
    }

    #[tokio::test]
    async fn reads_openai_shape() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(json!({"choices": [{"message": {"content": "dari choices"}}]})),
            )
            .mount(&s)
            .await;
        assert_eq!(
            conn(&s, 2000).await.send("hi").await.as_deref(),
            Some("dari choices")
        );
    }

    #[tokio::test]
    async fn reads_plain_text() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_string("teks polos"))
            .mount(&s)
            .await;
        assert_eq!(
            conn(&s, 2000).await.send("hi").await.as_deref(),
            Some("teks polos")
        );
    }

    #[tokio::test]
    async fn html_content_type_is_no_reply() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_raw("<html>502 Bad Gateway</html>", "text/html; charset=utf-8"),
            )
            .mount(&s)
            .await;
        assert_eq!(conn(&s, 2000).await.send("hi").await, None);
    }

    #[tokio::test]
    async fn huge_body_is_capped_at_64kb() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(
                ResponseTemplate::new(200).set_body_raw("a".repeat(MAX_BODY * 4), "text/plain"),
            )
            .mount(&s)
            .await;
        let r = conn(&s, 5000).await.send("hi").await.unwrap();
        assert_eq!(r.len(), MAX_BODY);
    }

    #[tokio::test]
    async fn bad_responses_are_none() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(500).set_body_json(json!({"reply": "x"})))
            .mount(&s)
            .await;
        assert_eq!(conn(&s, 2000).await.send("hi").await, None);

        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"foo": 1})))
            .mount(&s)
            .await;
        assert_eq!(conn(&s, 2000).await.send("hi").await, None);
    }

    #[tokio::test]
    async fn redirect_is_not_followed() {
        let target = MockServer::start().await;
        let internal = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"reply": "bocor"})))
            .mount(&internal)
            .await;
        Mock::given(method("POST"))
            .respond_with(
                ResponseTemplate::new(302).insert_header("Location", internal.uri().as_str()),
            )
            .mount(&target)
            .await;
        assert_eq!(conn(&target, 2000).await.send("hi").await, None);
        assert!(internal.received_requests().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn timeout_is_none() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(json!({"reply": "lambat"}))
                    .set_delay(Duration::from_millis(1500)),
            )
            .mount(&s)
            .await;
        assert_eq!(conn(&s, 200).await.send("hi").await, None);
    }

    #[tokio::test]
    async fn same_session_for_all_messages() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"reply": "ok"})))
            .mount(&s)
            .await;
        let mut c = conn(&s, 2000).await;
        c.send("satu").await;
        c.send("dua").await;
        let reqs: Vec<Request> = s.received_requests().await.unwrap();
        let sess: Vec<String> = reqs
            .iter()
            .map(|r| {
                let v: serde_json::Value = serde_json::from_slice(&r.body).unwrap();
                assert!(v["message"].is_string());
                v["session"].as_str().unwrap().to_string()
            })
            .collect();
        assert_eq!(sess.len(), 2);
        assert!(!sess[0].is_empty() && sess[0] == sess[1]);
    }

    /// Server bergaya OpenAI: hanya menerima `messages`, menolak bentuk lain dengan 422.
    async fn openai_server() -> MockServer {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(|r: &Request| {
                let v: serde_json::Value = serde_json::from_slice(&r.body).unwrap_or_default();
                match v["messages"].as_array() {
                    Some(m) if !m.is_empty() => ResponseTemplate::new(200).set_body_json(
                        json!({"choices": [{"message": {"role": "assistant", "content": format!("balasan ke-{}", m.len())}}]}),
                    ),
                    _ => ResponseTemplate::new(422).set_body_json(json!({"detail": "messages wajib"})),
                }
            })
            .mount(&s)
            .await;
        s
    }

    #[tokio::test]
    async fn chat_completions_path_uses_openai_messages_with_history() {
        let s = openai_server().await;
        let mut c = HttpConnector::new(
            format!("{}/v1/chat/completions", s.uri()),
            Duration::from_millis(2000),
        );
        assert_eq!(c.send("satu").await.as_deref(), Some("balasan ke-1"));
        // Riwayat dikirim ulang: user, assistant, user = 3 pesan.
        assert_eq!(c.send("dua").await.as_deref(), Some("balasan ke-3"));
        let reqs = s.received_requests().await.unwrap();
        assert_eq!(reqs.len(), 2);
        let v: serde_json::Value = serde_json::from_slice(&reqs[1].body).unwrap();
        assert_eq!(v["messages"][0]["role"], "user");
        assert_eq!(v["messages"][0]["content"], "satu");
        assert_eq!(v["messages"][1]["role"], "assistant");
        assert_eq!(v["messages"][2]["content"], "dua");
        // Nama model tidak bisa ditebak (server menolak model asing): biarkan server memakai bawaannya.
        assert!(v.get("model").is_none(), "{v}");
    }

    #[tokio::test]
    async fn rejected_simple_shape_falls_back_to_openai_once() {
        let s = openai_server().await;
        let mut c = conn(&s, 2000).await;
        assert_eq!(c.send("satu").await.as_deref(), Some("balasan ke-1"));
        assert_eq!(c.send("dua").await.as_deref(), Some("balasan ke-3"));
        // Percobaan bentuk sederhana cuma sekali (pesan pertama), sesudahnya langsung OpenAI.
        assert_eq!(s.received_requests().await.unwrap().len(), 3);
    }

    #[tokio::test]
    async fn openai_reply_to_simple_shape_resends_as_openai() {
        // Seperti Pollinations: bentuk sederhana diterima (200) tapi isinya diabaikan.
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(|r: &Request| {
                let v: serde_json::Value = serde_json::from_slice(&r.body).unwrap_or_default();
                let content = match v["messages"].as_array() {
                    Some(m) => format!("jawab: {}", m.last().unwrap()["content"].as_str().unwrap()),
                    None => "Sure thing! What's on your mind?".to_string(),
                };
                ResponseTemplate::new(200).set_body_json(
                    json!({"choices": [{"message": {"role": "assistant", "content": content}}]}),
                )
            })
            .mount(&s)
            .await;
        let mut c = conn(&s, 2000).await;
        assert_eq!(c.send("satu").await.as_deref(), Some("jawab: satu"));
        assert_eq!(c.send("dua").await.as_deref(), Some("jawab: dua"));
        // Kirim ulang hanya di pesan pertama.
        assert_eq!(s.received_requests().await.unwrap().len(), 3);
    }

    #[tokio::test]
    async fn openai_resend_survives_rate_limit() {
        // Seperti Pollinations: 1 balasan per jeda, sehingga hampir tiap permintaan kena 402 dulu.
        let s = MockServer::start().await;
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let c2 = calls.clone();
        Mock::given(method("POST"))
            .respond_with(move |r: &Request| {
                let n = c2.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let v: serde_json::Value = serde_json::from_slice(&r.body).unwrap_or_default();
                // 0: dibatasi, 1: generik (bentuk sederhana), 2-3: kirim ulang dibatasi dua kali.
                if matches!(n, 0 | 2 | 3) {
                    return ResponseTemplate::new(402).set_body_json(
                        json!({"error": {"message": "Free limit. Retry after 1s"}}),
                    );
                }
                let content = match v["messages"].as_array() {
                    Some(m) => format!("jawab: {}", m.last().unwrap()["content"].as_str().unwrap()),
                    None => "Sure thing!".to_string(),
                };
                ResponseTemplate::new(200)
                    .set_body_json(json!({"choices": [{"message": {"content": content}}]}))
            })
            .mount(&s)
            .await;
        let mut c = conn(&s, 3000).await;
        assert_eq!(c.send("satu").await.as_deref(), Some("jawab: satu"));
        assert_eq!(c.send("dua").await.as_deref(), Some("jawab: dua"));
    }

    #[tokio::test]
    async fn openai_shaped_simple_agent_keeps_first_reply_if_messages_rejected() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(|r: &Request| {
                let v: serde_json::Value = serde_json::from_slice(&r.body).unwrap_or_default();
                if v["message"].is_string() {
                    ResponseTemplate::new(200).set_body_json(
                        json!({"choices": [{"message": {"content": format!("ok {}", v["message"].as_str().unwrap())}}]}),
                    )
                } else {
                    ResponseTemplate::new(422)
                }
            })
            .mount(&s)
            .await;
        let mut c = conn(&s, 2000).await;
        assert_eq!(c.send("satu").await.as_deref(), Some("ok satu"));
        assert_eq!(c.send("dua").await.as_deref(), Some("ok dua"));
    }

    #[tokio::test]
    async fn server_error_does_not_trigger_fallback() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&s)
            .await;
        assert_eq!(conn(&s, 2000).await.send("hi").await, None);
        assert_eq!(s.received_requests().await.unwrap().len(), 1);
    }

    #[test]
    fn extract_reply_common_agent_shapes() {
        for (v, want) in [
            (json!({"response": "r"}), "r"),
            (json!({"answer": "a"}), "a"),
            (json!({"output": "o"}), "o"),
            (
                json!({"message": {"role": "assistant", "content": "ollama"}}),
                "ollama",
            ),
            (json!({"choices": [{"text": "lama"}]}), "lama"),
        ] {
            assert_eq!(extract_reply(&v).as_deref(), Some(want), "{v}");
        }
    }

    /// Server berbatas laju: permintaan pertama ditolak `status` (dengan petunjuk tunggu 1 detik),
    /// sesudahnya dijawab.
    async fn limited_server(status: u16, header: bool) -> MockServer {
        let s = MockServer::start().await;
        let mut first = ResponseTemplate::new(status).set_body_json(
            json!({"error": {"code": "FREE_LIMIT", "message": "Free limit reached. Retry after 1s, or get a key."}}),
        );
        if header {
            first = first.insert_header("Retry-After", "1");
        }
        Mock::given(method("POST"))
            .respond_with(first)
            .up_to_n_times(1)
            .mount(&s)
            .await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"reply": "akhirnya"})))
            .mount(&s)
            .await;
        s
    }

    #[tokio::test]
    async fn rate_limited_waits_then_retries() {
        for (status, header) in [(429, true), (402, false)] {
            let s = limited_server(status, header).await;
            let t = std::time::Instant::now();
            let r = conn(&s, 2000).await.send("hi").await;
            assert_eq!(r.as_deref(), Some("akhirnya"), "{status}");
            assert!(
                t.elapsed() >= Duration::from_millis(900),
                "{status}: harus menunggu"
            );
            assert_eq!(s.received_requests().await.unwrap().len(), 2, "{status}");
        }
    }

    #[tokio::test]
    async fn rate_limit_gives_up_after_two_retries() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "1"))
            .mount(&s)
            .await;
        assert_eq!(conn(&s, 2000).await.send("hi").await, None);
        assert_eq!(s.received_requests().await.unwrap().len(), 3);
    }

    #[test]
    fn wait_hint_from_header_or_body_is_capped() {
        assert_eq!(wait_hint(Some("7"), ""), Duration::from_secs(7));
        assert_eq!(
            wait_hint(None, "Free limit. Retry after 40s, or"),
            Duration::from_secs(40)
        );
        assert_eq!(wait_hint(Some("9999"), ""), MAX_WAIT);
        assert_eq!(wait_hint(None, "coba lagi nanti"), DEFAULT_WAIT);
    }

    #[test]
    fn extract_reply_shapes() {
        assert_eq!(extract_reply(&json!("polos")).as_deref(), Some("polos"));
        assert_eq!(
            extract_reply(&json!({"message": "m"})).as_deref(),
            Some("m")
        );
        assert_eq!(extract_reply(&json!({"text": "t"})).as_deref(), Some("t"));
        assert_eq!(
            extract_reply(&json!({"content": "c"})).as_deref(),
            Some("c")
        );
        assert_eq!(extract_reply(&json!({"reply": ""})), None);
        assert_eq!(extract_reply(&json!({"x": 1})), None);
    }
}
