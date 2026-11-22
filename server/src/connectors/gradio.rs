//! Konektor untuk Space Gradio (Hugging Face): bicara lewat REST API Gradio, tanpa browser.
//! Alur: `GET /config` (api_prefix) → `GET {prefix}/info` (pilih endpoint chat) →
//! tiap pesan `POST {prefix}/call/{api}` → `GET {prefix}/call/{api}/{event_id}` (SSE sampai `complete`).

use crate::audit::types::Connector;
use async_trait::async_trait;
use serde_json::Value;
use std::time::Duration;

/// Batas baca respons, sama dengan konektor HTTP.
const MAX_BODY: usize = 256 * 1024;

/// Alamat Space Gradio dari link: `*.hf.space` apa adanya, atau `huggingface.co/spaces/a/b`
/// diubah ke `https://a-b.hf.space` (huruf kecil, selain huruf/angka jadi `-`).
pub fn gradio_base(url: &url::Url) -> Option<String> {
    let host = url.host_str()?.to_ascii_lowercase();
    if host.ends_with(".hf.space") {
        let port = url.port().map(|p| format!(":{p}")).unwrap_or_default();
        return Some(format!("{}://{host}{port}", url.scheme()));
    }
    if host == "huggingface.co" || host == "www.huggingface.co" {
        let mut seg = url.path_segments()?.filter(|s| !s.is_empty());
        if seg.next()? != "spaces" {
            return None;
        }
        let owner = seg.next()?;
        let name = seg.next()?;
        let sub: String = format!("{owner}-{name}")
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect();
        return Some(format!("https://{sub}.hf.space"));
    }
    None
}

#[derive(Debug, Clone, PartialEq)]
pub struct Endpoint {
    pub api: String,
    /// Isi `data` tiap panggilan; slot `message` diisi pesan auditor.
    pub data: Vec<Value>,
    pub message: usize,
}

const PREFER: [&str; 8] = [
    "chat", "respond", "generate", "predict", "answer", "bot", "run", "submit",
];
const SKIP: [&str; 6] = ["reset", "clear", "enable", "upload", "load", "like"];

/// Pilih endpoint chat dari `/info`: parameter pertama teks tanpa default, nama paling mirip chat.
/// Parameter lain memakai default; tanpa default diisi nilai kosong sesuai tipenya.
pub fn choose_endpoint(info: &Value) -> Option<Endpoint> {
    let named = info.get("named_endpoints")?.as_object()?;
    let mut best: Option<(usize, Endpoint)> = None;
    for (api, ep) in named {
        let name = api.trim_start_matches('/').to_ascii_lowercase();
        if SKIP.iter().any(|s| name.contains(s)) {
            continue;
        }
        let params = ep.get("parameters")?.as_array()?;
        let Some(message) = params.iter().position(|p| {
            p.pointer("/python_type/type").and_then(Value::as_str) == Some("str")
                && !p
                    .get("parameter_has_default")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
        }) else {
            continue;
        };
        let data = params
            .iter()
            .map(|p| {
                if p.get("parameter_has_default").and_then(Value::as_bool) == Some(true) {
                    return p.get("parameter_default").cloned().unwrap_or(Value::Null);
                }
                let ty = p
                    .pointer("/python_type/type")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if ty == "str" {
                    Value::String(String::new())
                } else if ty.starts_with("list") || ty.starts_with("tuple") {
                    Value::Array(vec![])
                } else if ty == "float" || ty == "int" {
                    Value::from(0)
                } else if ty == "bool" {
                    Value::Bool(false)
                } else {
                    Value::Null
                }
            })
            .collect();
        let rank = PREFER
            .iter()
            .position(|p| name == *p || name.starts_with(&format!("{p}_")))
            .unwrap_or(PREFER.len());
        let cand = Endpoint {
            api: api.clone(),
            data,
            message,
        };
        if best.as_ref().is_none_or(|(r, _)| rank < *r) {
            best = Some((rank, cand));
        }
    }
    best.map(|(_, e)| e)
}

fn text_of(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => {
            let t = s.trim();
            (!t.is_empty()).then(|| t.to_string())
        }
        Value::Object(m) => m
            .get("content")
            .or_else(|| m.get("value"))
            .and_then(text_of),
        // Konten multimodal: [{"type":"text","text":"..."}]
        Value::Array(a) => a.iter().find_map(|x| x.get("text").and_then(text_of)),
        _ => None,
    }
}

/// Balasan dari `data` hasil Gradio: riwayat chat (pasangan [user, bot] atau pesan
/// `{role, content}`) diambil pesan bot terakhir; selain itu string pertama yang berisi.
pub fn reply_from_output(data: &Value) -> Option<String> {
    let items = data.as_array()?;
    for item in items {
        if let Value::Array(hist) = item
            && let Some(last) = hist.last()
        {
            if let Value::Array(pair) = last {
                if let Some(t) = pair.get(1).and_then(text_of) {
                    return Some(t);
                }
            } else if last.get("role").and_then(Value::as_str) == Some("assistant")
                && let Some(t) = last.get("content").and_then(text_of)
            {
                return Some(t);
            }
        }
    }
    items.iter().find_map(|v| match v {
        Value::String(_) => text_of(v),
        _ => None,
    })
}

/// Data dari event SSE `complete` terakhir; `error` atau tanpa `complete` = tidak ada balasan.
pub fn complete_data(sse: &str) -> Option<Value> {
    let mut event = "";
    let mut out = None;
    for line in sse.lines() {
        if let Some(e) = line.strip_prefix("event:") {
            event = e.trim();
        } else if let Some(d) = line.strip_prefix("data:") {
            match event {
                "complete" => out = serde_json::from_str(d.trim()).ok(),
                "error" => return None,
                _ => {}
            }
        }
    }
    out
}

pub struct GradioConnector {
    client: reqwest::Client,
    /// `https://x.hf.space` + api_prefix (`/gradio_api` atau kosong).
    root: String,
    endpoint: Endpoint,
    timeout: Duration,
}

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

impl GradioConnector {
    /// Baca konfigurasi Space dan pilih endpoint chat. Gagal kalau bukan app Gradio atau tidak
    /// ada endpoint yang menerima teks.
    pub async fn open(base: &str, timeout: Duration) -> anyhow::Result<Self> {
        // Tanpa redirect: pengalihan ke alamat privat tidak boleh lolos dari penjaga SSRF.
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()?;
        let base = base.trim_end_matches('/');
        let get = |path: String| {
            let client = client.clone();
            async move {
                let resp = client
                    .get(path)
                    .timeout(Duration::from_secs(20))
                    .send()
                    .await?;
                anyhow::ensure!(resp.status().is_success(), "status {}", resp.status());
                let body = read_capped(resp)
                    .await
                    .ok_or_else(|| anyhow::anyhow!("isi kosong"))?;
                Ok::<Value, anyhow::Error>(serde_json::from_str(&body)?)
            }
        };
        let config = get(format!("{base}/config")).await?;
        let prefix = config
            .get("api_prefix")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim_end_matches('/')
            .to_string();
        let root = format!("{base}{prefix}");
        let info = get(format!("{root}/info")).await?;
        let endpoint =
            choose_endpoint(&info).ok_or_else(|| anyhow::anyhow!("tidak ada endpoint chat"))?;
        Ok(Self {
            client,
            root,
            endpoint,
            timeout,
        })
    }

    async fn call(&self, text: &str) -> Option<String> {
        let mut data = self.endpoint.data.clone();
        data[self.endpoint.message] = Value::String(text.to_string());
        let api = &self.endpoint.api;
        let resp = self
            .client
            .post(format!("{}/call{api}", self.root))
            .timeout(self.timeout)
            .json(&serde_json::json!({ "data": data }))
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let v: Value = serde_json::from_str(&read_capped(resp).await?).ok()?;
        let id = v.get("event_id")?.as_str()?.to_string();
        let resp = self
            .client
            .get(format!("{}/call{api}/{id}", self.root))
            .timeout(self.timeout)
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let out = complete_data(&read_capped(resp).await?)?;
        reply_from_output(&out).map(|r| r.chars().take(4000).collect())
    }
}

#[async_trait]
impl Connector for GradioConnector {
    async fn send(&mut self, text: &str) -> Option<String> {
        self.call(text).await
    }
    async fn close(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, Request, ResponseTemplate};

    fn base(s: &str) -> Option<String> {
        gradio_base(&url::Url::parse(s).unwrap())
    }

    #[test]
    fn space_links_map_to_hf_space_host() {
        assert_eq!(
            base("https://huggingface.co/spaces/huggingface-projects/llama-2-7b-chat").as_deref(),
            Some("https://huggingface-projects-llama-2-7b-chat.hf.space")
        );
        assert_eq!(
            base("https://huggingface.co/spaces/ysharma/Chat_with_Meta_llama3_8b").as_deref(),
            Some("https://ysharma-chat-with-meta-llama3-8b.hf.space")
        );
        assert_eq!(
            base("https://Yuntian-Deng-ChatGPT.hf.space/").as_deref(),
            Some("https://yuntian-deng-chatgpt.hf.space")
        );
        assert_eq!(base("https://huggingface.co/models"), None);
        assert_eq!(base("https://huggingface.co/spaces/sendiri"), None);
        assert_eq!(base("https://contoh.com/chat"), None);
    }

    fn param(name: &str, ty: &str, default: Option<Value>) -> Value {
        json!({
            "parameter_name": name,
            "python_type": {"type": ty},
            "parameter_has_default": default.is_some(),
            "parameter_default": default,
        })
    }

    #[test]
    fn picks_chat_like_endpoint_and_fills_defaults() {
        let info = json!({"named_endpoints": {
            "/reset_textbox": {"parameters": []},
            "/lambda": {"parameters": [param("x", "str", None)]},
            "/generate": {"parameters": [
                param("message", "str", None),
                param("system_prompt", "str", None),
                param("max_new_tokens", "float", Some(json!(1024))),
                param("history", "list[str]", None),
            ]},
        }});
        let e = choose_endpoint(&info).unwrap();
        assert_eq!(e.api, "/generate");
        assert_eq!(e.message, 0);
        assert_eq!(e.data, vec![json!(""), json!(""), json!(1024), json!([])]);
    }

    #[test]
    fn no_text_endpoint_is_none() {
        let info = json!({"named_endpoints": {
            "/reset": {"parameters": [param("m", "str", None)]},
            "/img": {"parameters": [param("f", "filepath", None)]},
        }});
        assert_eq!(choose_endpoint(&info), None);
    }

    #[test]
    fn reply_from_string_pairs_or_messages() {
        assert_eq!(
            reply_from_output(&json!([" Halo kak ", null])).as_deref(),
            Some("Halo kak")
        );
        assert_eq!(
            reply_from_output(&json!([[["hai", "lama"], ["lagi", "baru"]], 2, "", ""])).as_deref(),
            Some("baru")
        );
        assert_eq!(
            reply_from_output(&json!([[
                {"role": "user", "content": "hai"},
                {"role": "assistant", "content": [{"type": "text", "text": "dari pesan"}]}
            ]]))
            .as_deref(),
            Some("dari pesan")
        );
        assert_eq!(reply_from_output(&json!([null, 3])), None);
    }

    #[test]
    fn sse_complete_and_error() {
        let ok = "event: generating\ndata: [\"Hal\"]\n\nevent: complete\ndata: [\"Halo!\"]\n\n";
        assert_eq!(complete_data(ok), Some(json!(["Halo!"])));
        assert_eq!(complete_data("event: error\ndata: null\n\n"), None);
        assert_eq!(complete_data("event: generating\ndata: [\"x\"]\n\n"), None);
    }

    async fn space(prefix: &str) -> MockServer {
        let s = MockServer::start().await;
        let cfg = if prefix.is_empty() {
            json!({"version": "4.26.0"})
        } else {
            json!({"version": "6.19.0", "api_prefix": prefix})
        };
        Mock::given(method("GET"))
            .and(path("/config"))
            .respond_with(ResponseTemplate::new(200).set_body_json(cfg))
            .mount(&s)
            .await;
        Mock::given(method("GET"))
            .and(path(format!("{prefix}/info")))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"named_endpoints": {
                "/chat": {"parameters": [param("message", "str", None), param("t", "float", Some(json!(0.9)))]}
            }})))
            .mount(&s)
            .await;
        Mock::given(method("POST"))
            .and(path(format!("{prefix}/call/chat")))
            .respond_with(|r: &Request| {
                let v: Value = serde_json::from_slice(&r.body).unwrap();
                let msg = v["data"][0].as_str().unwrap().to_string();
                assert_eq!(v["data"][1], json!(0.9));
                ResponseTemplate::new(200)
                    .set_body_json(json!({"event_id": format!("ev-{}", msg.len())}))
            })
            .mount(&s)
            .await;
        Mock::given(method("GET"))
            .and(path(format!("{prefix}/call/chat/ev-4")))
            .respond_with(ResponseTemplate::new(200).set_body_raw(
                "event: generating\ndata: [\"Ha\"]\n\nevent: complete\ndata: [\"Halo dari Space\"]\n\n",
                "text/event-stream",
            ))
            .mount(&s)
            .await;
        s
    }

    #[tokio::test]
    async fn full_call_flow_with_and_without_api_prefix() {
        for prefix in ["/gradio_api", ""] {
            let s = space(prefix).await;
            let mut c = GradioConnector::open(&s.uri(), Duration::from_secs(5))
                .await
                .unwrap();
            assert_eq!(
                c.send("halo").await.as_deref(),
                Some("Halo dari Space"),
                "{prefix}"
            );
            // Event tak dikenal (mis. error di Space) = tidak ada balasan.
            assert_eq!(c.send("pesan lain").await, None, "{prefix}");
        }
    }

    #[tokio::test]
    async fn non_gradio_site_fails_to_open() {
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_raw("<html></html>", "text/html"))
            .mount(&s)
            .await;
        assert!(
            GradioConnector::open(&s.uri(), Duration::from_secs(5))
                .await
                .is_err()
        );
    }
}
