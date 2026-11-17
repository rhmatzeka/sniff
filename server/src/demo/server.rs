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

/// Batas default demo publik: 20 permintaan per 10 menit per IP.
const DEFAULT_MAX: usize = 20;
const DEFAULT_WINDOW: Duration = Duration::from_secs(600);
/// Batas isi permintaan demo.
const BODY_LIMIT: usize = 4096;
/// Di atas ini, entri IP yang sudah kedaluwarsa dibersihkan supaya memori tidak membengkak.
const SWEEP_AT: usize = 10_000;

/// Pembatas laju jendela geser per IP (di memori).
struct RateLimiter {
    max: usize,
    window: Duration,
    hits: Mutex<HashMap<String, VecDeque<Instant>>>,
}

impl RateLimiter {
    fn allow(&self, key: &str) -> bool {
        let now = Instant::now();
        let mut hits = self.hits.lock().unwrap_or_else(|e| e.into_inner());
        if hits.len() > SWEEP_AT {
            let window = self.window;
            hits.retain(|_, q| q.back().is_some_and(|t| now.duration_since(*t) < window));
        }
        let q = hits.entry(key.to_string()).or_default();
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

/// IP klien: `cf-connecting-ip`, lalu hop pertama `x-forwarded-for`, lalu alamat peer.
fn client_key(req: &Request) -> String {
    let h = req.headers();
    let from_header = |name: &str| {
        h.get(name)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split(',').next())
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    };
    from_header("cf-connecting-ip")
        .or_else(|| from_header("x-forwarded-for"))
        .or_else(|| {
            req.extensions()
                .get::<ConnectInfo<SocketAddr>>()
                .map(|c| c.0.ip().to_string())
        })
        .unwrap_or_else(|| "unknown".into())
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
    let rl = Arc::new(RateLimiter {
        max,
        window,
        hits: Mutex::new(HashMap::new()),
    });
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
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
        .with_state(agents)
}
