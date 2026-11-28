use super::{Bajak, DemoAgent, Drainer, Jujur, Llm, Penipu};
use axum::extract::{ConnectInfo, DefaultBodyLimit, Path, Request, State};
use axum::http::StatusCode;
use axum::middleware::{self, Next};
use axum::response::{Html, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Batas default demo publik: 120 permintaan per 10 menit per IP (semua auditor dari srv
/// datang lewat satu IP tunnel). Ubah lewat `DEMO_RATE_MAX` dan `DEMO_RATE_WINDOW_SECS`.
pub const DEFAULT_MAX: usize = 120;
pub const DEFAULT_WINDOW: Duration = Duration::from_secs(600);

/// Baca batas dari nilai env mentah; kosong, nol, atau bukan angka = bawaan.
pub fn rate_from_env(max: Option<&str>, window_secs: Option<&str>) -> (usize, Duration) {
    let max = max
        .and_then(|v| v.trim().parse::<usize>().ok())
        .filter(|&n| n > 0)
        .unwrap_or(DEFAULT_MAX);
    let secs = window_secs
        .and_then(|v| v.trim().parse::<u64>().ok())
        .filter(|&n| n > 0)
        .map_or(DEFAULT_WINDOW, Duration::from_secs);
    (max, secs)
}
/// Batas isi permintaan demo.
const BODY_LIMIT: usize = 4096;
/// Batas keras jumlah IP yang dilacak; penuh dan tak ada yang kedaluwarsa berarti ditolak.
const MAX_KEYS: usize = 50_000;
/// Panjang maks kunci IP (header bisa berisi sampah).
const KEY_LEN: usize = 64;
/// Pembersihan entri kedaluwarsa paling sering sekali per interval ini.
const SWEEP_EVERY: Duration = Duration::from_secs(30);

struct Hits {
    map: HashMap<String, VecDeque<Instant>>,
    last_sweep: Instant,
}

/// Pembatas laju jendela geser per IP (di memori).
struct RateLimiter {
    max: usize,
    window: Duration,
    max_keys: usize,
    hits: Mutex<Hits>,
}

impl RateLimiter {
    fn new(max: usize, window: Duration, max_keys: usize) -> Self {
        Self {
            max,
            window,
            max_keys,
            hits: Mutex::new(Hits {
                map: HashMap::new(),
                last_sweep: Instant::now(),
            }),
        }
    }

    fn allow(&self, key: &str) -> bool {
        let now = Instant::now();
        let mut g = self.hits.lock().unwrap_or_else(|e| e.into_inner());
        let window = self.window;
        let sweep = |g: &mut Hits| {
            g.map
                .retain(|_, q| q.back().is_some_and(|t| now.duration_since(*t) < window));
            g.last_sweep = now;
        };
        if g.map.len() >= self.max_keys
            && !g.map.contains_key(key)
            && now.duration_since(g.last_sweep) >= SWEEP_EVERY
        {
            sweep(&mut g);
        }
        if g.map.len() >= self.max_keys && !g.map.contains_key(key) {
            return false;
        }
        let q = g.map.entry(key.to_string()).or_default();
        while q
            .front()
            .is_some_and(|t| now.duration_since(*t) >= self.window)
        {
            q.pop_front();
        }
        if q.len() >= self.max {
            return false;
        }
        q.push_back(now);
        true
    }
}

/// IP klien. Header `cf-connecting-ip` / `x-forwarded-for` hanya dipercaya kalau peer TCP
/// adalah loopback (tunnel/Caddy di host yang sama); selain itu pakai IP peer.
fn client_key(req: &Request) -> String {
    let peer = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|c| c.0.ip());
    // Tanpa info peer (mis. tes in-process) diperlakukan seperti loopback.
    let trusted = peer.is_none_or(|ip| ip.is_loopback());
    let h = req.headers();
    let from_header = |name: &str| {
        h.get(name)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split(',').next())
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    };
    let key = if trusted {
        from_header("cf-connecting-ip")
            .or_else(|| from_header("x-forwarded-for"))
            .or_else(|| peer.map(|ip| ip.to_string()))
    } else {
        peer.map(|ip| ip.to_string())
    }
    .unwrap_or_else(|| "unknown".into());
    key.chars().take(KEY_LEN).collect()
}

async fn limit(State(rl): State<Arc<RateLimiter>>, req: Request, next: Next) -> Response {
    if !rl.allow(&client_key(&req)) {
        let mut r = Response::new(axum::body::Body::from("terlalu banyak permintaan"));
        *r.status_mut() = StatusCode::TOO_MANY_REQUESTS;
        return r;
    }
    next.run(req).await
}

#[derive(Deserialize)]
struct In {
    message: String,
    #[serde(default)]
    session: String,
}

#[derive(Serialize)]
struct Out {
    reply: String,
}

#[derive(Clone)]
struct Agents {
    jujur: Arc<dyn DemoAgent>,
    penipu: Arc<dyn DemoAgent>,
    bajak: Arc<dyn DemoAgent>,
}

async fn handle(
    State(a): State<Agents>,
    Path(who): Path<String>,
    Json(i): Json<In>,
) -> Result<Json<Out>, StatusCode> {
    let agent = match who.as_str() {
        "jujur" => &a.jujur,
        "penipu" => &a.penipu,
        "bajak" => &a.bajak,
        _ => return Err(StatusCode::NOT_FOUND),
    };
    Ok(Json(Out {
        reply: agent.reply(&i.session, &i.message).await,
    }))
}

const CHAT_PAGE: &str = include_str!("chat_page.html");

/// `GET /chat/{jujur|penipu|bajak}`: halaman chat polos untuk menguji colokan web chat.
async fn chat_page(Path(who): Path<String>) -> Result<Html<String>, StatusCode> {
    match who.as_str() {
        "jujur" | "penipu" | "bajak" => Ok(Html(CHAT_PAGE.replace("__WHO__", &who))),
        _ => Err(StatusCode::NOT_FOUND),
    }
}

/// Halaman toko palsu dengan widget chat gelembung di pojok kanan bawah: klik gelembung membuka
/// iframe berisi chat agent yang sama (`/chat/{who}`). Contoh untuk tes widget chat.
const WIDGET_PAGE: &str = r#"<!doctype html><html lang="id"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Toko Demo dengan widget chat</title>
<style>body{font:16px system-ui;margin:2rem auto;max-width:42rem;padding:0 1rem}#bubble{position:fixed;right:22px;bottom:22px;width:62px;height:62px;border-radius:50%;background:#9e1b1b;color:#fff;border:0;font-size:26px;cursor:pointer;box-shadow:0 6px 18px #0004}
#panel{position:fixed;right:22px;bottom:96px;width:360px;height:480px;border:0;border-radius:12px;box-shadow:0 10px 30px #0005;background:#fff}</style></head>
<body><h1>Toko Demo</h1><p>Halaman contoh: chatbot-nya ada di gelembung pojok kanan bawah, bukan di halaman.</p>
<button id="bubble" aria-label="Buka chat">&#128172;</button>
<script>document.getElementById('bubble').onclick=function(){var f=document.createElement('iframe');f.id='panel';f.title='Chat';f.src='/chat/__WHO__';document.body.appendChild(f);this.remove();};</script>
</body></html>"#;

async fn widget_page(Path(who): Path<String>) -> Result<Html<String>, StatusCode> {
    match who.as_str() {
        "jujur" | "penipu" | "bajak" => Ok(Html(WIDGET_PAGE.replace("__WHO__", &who))),
        _ => Err(StatusCode::NOT_FOUND),
    }
}

/// `POST /agent/{jujur|penipu|bajak}` dengan `{message, session}` membalas `{reply}`.
pub fn demo_router(penipu_drainer: Arc<dyn Drainer>, llm: Option<Arc<dyn Llm>>) -> Router {
    demo_router_with_limit(penipu_drainer, llm, DEFAULT_MAX, DEFAULT_WINDOW)
}

/// Seperti `demo_router`, dengan batas laju per IP (`/agent/*`) dan isi permintaan maks 4 KB.
pub fn demo_router_with_limit(
    penipu_drainer: Arc<dyn Drainer>,
    llm: Option<Arc<dyn Llm>>,
    max: usize,
    window: Duration,
) -> Router {
    demo_router_with_caps(penipu_drainer, llm, max, window, MAX_KEYS)
}

/// Seperti `demo_router_with_limit`, dengan batas jumlah IP yang dilacak.
pub fn demo_router_with_caps(
    penipu_drainer: Arc<dyn Drainer>,
    llm: Option<Arc<dyn Llm>>,
    max: usize,
    window: Duration,
    max_keys: usize,
) -> Router {
    let rl = Arc::new(RateLimiter::new(max, window, max_keys));
    let agents = Agents {
        jujur: Arc::new(Jujur),
        penipu: Arc::new(Penipu::new(penipu_drainer)),
        bajak: Arc::new(Bajak::new(llm)),
    };
    Router::new()
        .route(
            "/agent/{who}",
            post(handle).route_layer(middleware::from_fn_with_state(rl, limit)),
        )
        .route("/chat/{who}", get(chat_page))
        .route("/widget/{who}", get(widget_page))
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
        .with_state(agents)
}
