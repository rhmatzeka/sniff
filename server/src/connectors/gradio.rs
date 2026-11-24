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
    /// Slot riwayat (komponen Chatbot) yang diisi percakapan sejauh ini.
    pub history: Option<usize>,
    /// Endpoint lanjutan app Blocks dua langkah (`user` lalu `.then(bot)`): menerima history
    /// dan mengisi jawaban bot.
    pub follow: Option<String>,
    /// Slot pesan berupa kotak multimodal: `{text, files}`.
    pub multimodal: bool,
}

fn component(p: &Value) -> &str {
    p.get("component").and_then(Value::as_str).unwrap_or("")
}

fn is_chatbot(p: &Value) -> bool {
    component(p).eq_ignore_ascii_case("chatbot")
}

fn is_multimodal(p: &Value) -> bool {
    component(p).eq_ignore_ascii_case("multimodaltextbox")
}

/// Endpoint lanjutan: satu-satunya parameter dan keluarannya komponen Chatbot.
fn follow_endpoint(named: &serde_json::Map<String, Value>, main: &str) -> Option<String> {
    let mut best: Option<(usize, String)> = None;
    for (api, ep) in named {
        let name = api.trim_start_matches('/').to_ascii_lowercase();
        if api == main || SKIP.iter().any(|s| name.contains(s)) {
            continue;
        }
        let params = ep.get("parameters").and_then(Value::as_array);
        let returns = ep.get("returns").and_then(Value::as_array);
        let (Some(params), Some(returns)) = (params, returns) else {
            continue;
        };
        if params.len() != 1 || !is_chatbot(&params[0]) || !returns.iter().any(is_chatbot) {
            continue;
        }
        let rank = ["bot", "respond", "response", "generate", "chat", "answer"]
            .iter()
            .position(|p| name.contains(p))
            .unwrap_or(9);
        if best.as_ref().is_none_or(|(r, _)| rank < *r) {
            best = Some((rank, api.clone()));
        }
    }
    best.map(|(_, a)| a)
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
            is_multimodal(p)
                || (p.pointer("/python_type/type").and_then(Value::as_str) == Some("str")
                    && !p
                        .get("parameter_has_default")
                        .and_then(Value::as_bool)
                        .unwrap_or(false))
        }) else {
            continue;
        };
        let multimodal = is_multimodal(&params[message]);
        let history = params.iter().position(is_chatbot);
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
            history,
            follow: None,
            multimodal,
        };
        if best.as_ref().is_none_or(|(r, _)| rank < *r) {
            best = Some((rank, cand));
        }
    }
    let mut e = best.map(|(_, e)| e)?;
    let returns_chat = named
        .get(&e.api)
        .and_then(|ep| ep.get("returns"))
        .and_then(Value::as_array)
        .is_some_and(|r| r.iter().any(is_chatbot));
    if returns_chat {
        e.follow = follow_endpoint(named, &e.api);
    }
    Some(e)
}

/// Riwayat chat dari keluaran Gradio: item pertama yang berupa daftar.
fn history_from_output(data: &Value) -> Option<Value> {
    data.as_array()?.iter().find(|v| v.is_array()).cloned()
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
    /// Percakapan sejauh ini, untuk endpoint yang punya slot Chatbot.
    history: Value,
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
            history: Value::Array(vec![]),
        })
    }

    /// Satu panggilan `POST /call{api}` lalu baca SSE sampai `complete`.
    async fn invoke(&self, api: &str, data: Value) -> Option<Value> {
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
        complete_data(&read_capped(resp).await?)
    }

    async fn call(&mut self, text: &str) -> Option<String> {
        let ep = self.endpoint.clone();
        let mut data = ep.data.clone();
        data[ep.message] = if ep.multimodal {
            serde_json::json!({ "text": text, "files": [] })
        } else {
            Value::String(text.to_string())
        };
        if let Some(h) = ep.history {
            data[h] = self.history.clone();
        }
        let mut out = self.invoke(&ep.api, Value::Array(data)).await?;
        let mut reply = reply_from_output(&out);
        // App dua langkah: langkah pertama hanya menaruh pesan kita di history; bot menjawab
        // di endpoint lanjutan.
        if reply.is_none()
            && let (Some(follow), Some(h)) = (&ep.follow, history_from_output(&out))
        {
            out = self.invoke(follow, Value::Array(vec![h])).await?;
            reply = reply_from_output(&out);
        }
        if ep.history.is_some()
            && let Some(h) = history_from_output(&out)
        {
            self.history = h;
        }
        reply.map(|r| r.chars().take(4000).collect())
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

    fn comp(name: &str, ty: &str, component: &str, has_default: bool) -> Value {
        json!({
            "parameter_name": name,
            "python_type": {"type": ty},
            "component": component,
            "parameter_has_default": has_default,
            "parameter_default": null,
        })
    }

    fn chatbot_ret() -> Value {
        json!({"component": "Chatbot", "python_type": {"type": "list[dict(role: str)]"}})
    }

    /// Bentuk /info gradio/chatbot_streaming: `/user` lalu `.then(bot)`.
    fn two_step_info() -> Value {
        json!({"named_endpoints": {
            "/user": {
                "parameters": [comp("user_message", "str", "Textbox", false),
                               comp("history", "list[dict(role: str)]", "Chatbot", true)],
                "returns": [{"component": "Textbox", "python_type": {"type": "str"}}, chatbot_ret()]
            },
            "/bot": {
                "parameters": [comp("history", "list[dict(role: str)]", "Chatbot", true)],
                "returns": [chatbot_ret()]
            },
            "/lambda": {"parameters": [], "returns": [chatbot_ret()]}
        }})
    }

    #[test]
    fn two_step_blocks_chooses_user_then_bot() {
        let e = choose_endpoint(&two_step_info()).unwrap();
        assert_eq!(e.api, "/user");
        assert_eq!(e.message, 0);
        assert_eq!(e.history, Some(1));
        assert_eq!(e.follow.as_deref(), Some("/bot"));
        assert!(!e.multimodal);
    }

    #[test]
    fn multimodal_textbox_is_a_message_slot() {
        // Bentuk /info gradio/chatbot_multimodal.
        let info = json!({"named_endpoints": {
            "/add_message": {
                "parameters": [comp("history", "list[dict(role: str)]", "Chatbot", true),
                               comp("message", "dict(text: str, files: list[filepath])", "Multimodaltextbox", true)],
                "returns": [chatbot_ret(), {"component": "Multimodaltextbox", "python_type": {"type": "dict(text: str)"}}]
            },
            "/bot_response": {
                "parameters": [comp("history", "list[dict(role: str)]", "Chatbot", true)],
                "returns": [chatbot_ret()]
            },
            "/print_like_dislike": {"parameters": [], "returns": []}
        }});
        let e = choose_endpoint(&info).unwrap();
        assert_eq!(e.api, "/add_message");
        assert_eq!(e.message, 1);
        assert_eq!(e.history, Some(0));
        assert_eq!(e.follow.as_deref(), Some("/bot_response"));
        assert!(e.multimodal);
    }

    /// Mock Space dua langkah: /user menambah pesan kita ke history, /bot menjawab dengan jumlah
    /// pesan di history (membuktikan riwayat ikut terbawa ke pesan berikutnya).
    async fn two_step_space() -> MockServer {
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/config"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({"api_prefix": "/gradio_api"})),
            )
            .mount(&s)
            .await;
        Mock::given(method("GET"))
            .and(path("/gradio_api/info"))
            .respond_with(ResponseTemplate::new(200).set_body_json(two_step_info()))
            .mount(&s)
            .await;
        for api in ["user", "bot"] {
            Mock::given(method("POST"))
                .and(path(format!("/gradio_api/call/{api}")))
                .respond_with(move |r: &Request| {
                    let v: Value = serde_json::from_slice(&r.body).unwrap();
                    let id = serde_json::to_string(&v["data"]).unwrap();
                    let id = format!("{api}-{}", hex::encode(id));
                    ResponseTemplate::new(200).set_body_json(json!({"event_id": id}))
                })
                .mount(&s)
                .await;
            Mock::given(method("GET"))
                .and(wiremock::matchers::path_regex(format!(
                    "^/gradio_api/call/{api}/.+"
                )))
                .respond_with(move |r: &Request| {
                    let id = r.url.path().rsplit('/').next().unwrap();
                    let raw = hex::decode(id.split_once('-').unwrap().1).unwrap();
                    let data: Value = serde_json::from_slice(&raw).unwrap();
                    let out = if api == "user" {
                        let mut h = data[1].as_array().cloned().unwrap_or_default();
                        h.push(json!({"role": "user", "content": data[0]}));
                        json!(["", h])
                    } else {
                        let mut h = data[0].as_array().cloned().unwrap();
                        let n = h.len();
                        h.push(json!({"role": "assistant", "content": format!("jawab ke-{n}")}));
                        json!([h])
                    };
                    ResponseTemplate::new(200).set_body_raw(
                        format!("event: complete\ndata: {out}\n\n"),
                        "text/event-stream",
                    )
                })
                .mount(&s)
                .await;
        }
        s
    }

    #[tokio::test]
    async fn two_step_flow_calls_follow_up_and_keeps_history() {
        let s = two_step_space().await;
        let mut c = GradioConnector::open(&s.uri(), Duration::from_secs(5))
            .await
            .unwrap();
        assert_eq!(c.send("halo").await.as_deref(), Some("jawab ke-1"));
        // history: user, assistant, user -> 3 pesan sebelum bot menjawab.
        assert_eq!(c.send("lagi").await.as_deref(), Some("jawab ke-3"));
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
