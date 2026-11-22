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
                // Nama model tidak bisa ditebak; server agent buatan sendiri biasanya mengabaikannya.
                serde_json::json!({"model": "default", "messages": messages})
            }
        }
    }

    async fn post(&mut self, text: &str) -> Option<String> {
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
            return Box::pin(self.post(text)).await;
        }
        if !resp.status().is_success() {
            return None;
        }
        if !content_type_ok(resp.headers().get(reqwest::header::CONTENT_TYPE)) {
            return None;
        }
        let body = read_capped(resp).await?;
        let reply = match serde_json::from_str::<Value>(&body) {
            Ok(v) => extract_reply(&v),
            Err(_) => non_empty(&body),
        }?;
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
        assert!(v["model"].is_string());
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
