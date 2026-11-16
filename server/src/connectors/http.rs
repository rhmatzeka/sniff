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

/// Ambil teks balasan dari JSON: `reply|message|text|content|choices[0].message.content`,
/// atau string JSON polos.
pub fn extract_reply(body: &Value) -> Option<String> {
    match body {
        Value::String(s) => non_empty(s),
        Value::Object(m) => {
            for k in ["reply", "message", "text", "content"] {
                if let Some(Value::String(s)) = m.get(k)
                    && let Some(r) = non_empty(s)
                {
                    return Some(r);
                }
            }
            body.pointer("/choices/0/message/content")
                .and_then(Value::as_str)
                .and_then(non_empty)
        }
        _ => None,
    }
}

pub struct HttpConnector {
    client: reqwest::Client,
    url: String,
    session: String,
    timeout: Duration,
}

impl HttpConnector {
    pub fn new(url: String, timeout: Duration) -> Self {
        Self {
            // Tanpa redirect: pengalihan ke alamat privat tidak boleh lolos dari penjaga SSRF.
            client: reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .expect("client http"),
            url,
            session: uuid::Uuid::new_v4().to_string(),
            timeout,
        }
    }

    async fn post(&self, text: &str) -> Option<String> {
        let resp = self
            .client
            .post(&self.url)
            .timeout(self.timeout)
            .json(&serde_json::json!({"message": text, "session": self.session}))
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let body = resp.text().await.ok()?;
        match serde_json::from_str::<Value>(&body) {
            Ok(v) => extract_reply(&v),
            Err(_) => non_empty(&body),
        }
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
