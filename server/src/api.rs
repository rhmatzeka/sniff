use crate::audit::target::detect_target;
use crate::audit::types::{TargetKind, Verdict};
use crate::owner::{
    OwnerCfg, Pembeli, create_qris_transaction_at, format_idr, rupiah, verify_paymenku_signature,
};
use crate::render::{fill_shell, render_report_lengkap, render_report_with_badge, robots_txt, sitemap_xml};
use crate::service::{CheckError, CheckResult, check_error_text};
use crate::store::{Job, JobStatus, Store};
use axum::{
    Json, Router,
    body::Bytes,
    extract::{ConnectInfo, Extension, Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{
        IntoResponse, Response,
        sse::{Event, KeepAlive, Sse},
    },
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::net::SocketAddr;
use std::time::Duration;
use tower_http::compression::CompressionLayer;

#[derive(Clone)]
pub struct AppState {
    pub store: Store,
    pub salt: String,
    pub admin_key: String,
    pub public_base_url: String,
    /// Dibatalkan saat server berhenti; menutup stream SSE yang masih terbuka.
    pub shutdown: tokio_util::sync::CancellationToken,
    pub owner: OwnerCfg,
    /// Uji lewat ekstensi Sniff (job relai di memori).
    pub relay: std::sync::Arc<crate::relay::RelayHub>,
    /// Sebelum menagih audit: Some(alasan) kalau agent jelas tidak bisa diuji dari server
    /// (mis. halaman chat wajib login). None di sini = lewati pemeriksaan.
    pub prapemeriksa: Option<Prapemeriksa>,
    /// Bayar audit mendalam dengan USDC lewat x402. None = fitur mati (`X402_PAY_TO` kosong).
    pub x402: Option<crate::x402::X402Cfg>,
}

pub type Prapemeriksa = std::sync::Arc<
    dyn Fn(crate::audit::types::Target) -> futures::future::BoxFuture<'static, Option<String>> + Send + Sync,
>;

#[derive(Clone)]
struct WebState {
    store: Store,
    base_url: String,
    /// None kalau cangkang hilang atau tanpa kedua penanda.
    shell: Option<std::sync::Arc<String>>,
    /// Cangkang versi Inggris (`en/r/index.html`), untuk `/en/r/{id}`.
    shell_en: Option<std::sync::Arc<String>>,
}

fn html_response(status: StatusCode, body: String) -> Response {
    (
        status,
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        body,
    )
        .into_response()
}

async fn report_page(State(ws): State<WebState>, Path(id): Path<String>) -> Response {
    tampil_rapor(&ws, &id, false).await
}

async fn report_page_en(State(ws): State<WebState>, Path(id): Path<String>) -> Response {
    tampil_rapor(&ws, &id, true).await
}

async fn tampil_rapor(ws: &WebState, id: &str, en: bool) -> Response {
    let shell = if en { &ws.shell_en } else { &ws.shell };
    let Some(shell) = shell else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            [
                (header::CONTENT_TYPE, "text/plain; charset=utf-8"),
                (header::CACHE_CONTROL, "no-store"),
                (header::HeaderName::from_static("x-robots-tag"), "noindex"),
            ],
            "Halaman rapor sedang tidak tersedia. Coba lagi nanti.",
        )
            .into_response();
    };
    let found = match ws.store.get_report_any(id).await {
        Ok(f) => f,
        Err(e) => return internal(e),
    };
    let rendered = match &found {
        Some((r, hidden)) => {
            let badge = !*hidden
                && r.verdict == Verdict::Aman
                && ws.store.report_has_badge(r).await.unwrap_or(false);
            let pantau = if *hidden {
                None
            } else {
                ws.store.pantau_sampai(&r.target.id).await.unwrap_or(None)
            };
            let aktif = if *hidden {
                None
            } else {
                ws.store.aktif_sampai(&r.target.id).await.unwrap_or(None)
            };
            render_report_lengkap(Some(r), *hidden, &ws.base_url, badge, pantau, aktif)
        }
        None => render_report_with_badge(None, false, &ws.base_url, false),
    };
    let mut rendered = if en {
        crate::render::RenderedReport {
            head: crate::i18n::html(&rendered.head)
                .replacen(r#"<meta property="og:locale" content="id_ID">"#, r#"<meta property="og:locale" content="en_US">"#, 1),
            body: crate::i18n::html(&rendered.body),
            status: rendered.status,
        }
    } else {
        rendered
    };
    // rapor yang ada: pasangan bahasa (sesudah terjemahan, lihat render::hreflang_rapor)
    if matches!(found, Some((_, false))) {
        rendered.head.push_str(&crate::render::hreflang_rapor(&ws.base_url, id));
    }
    html_response(rendered.status, fill_shell(shell, &rendered))
}

/// Cache-Control untuk aset statis kalau handler belum menetapkannya.
async fn cache_headers(req: axum::extract::Request, next: axum::middleware::Next) -> Response {
    let path = req.uri().path().to_string();
    let mut resp = next.run(req).await;
    if resp.headers().contains_key(header::CACHE_CONTROL) || !resp.status().is_success() {
        return resp;
    }
    let is_html = resp
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("text/html"));
    // Aset desain (/_astro, /fonts, /comic, /music) diberi `private` oleh design_guard::penjaga.
    let value = if path.starts_with("/_astro/") {
        "private, max-age=31536000, immutable"
    } else if is_html {
        "no-cache"
    } else if path.starts_with("/fonts/") || path.starts_with("/og/") {
        "public, max-age=604800"
    } else {
        return resp;
    };
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static(value),
    );
    resp
}

/// Seluruh aplikasi web: API, `/r/{id}` (dirender server), berkas statis (kalau ada) dan kompresi.
pub fn app(state: AppState, web_dist: Option<std::path::PathBuf>) -> Router {
    let mut router = api_router(state.clone());
    if let Some(dir) = web_dist {
        // Cangkang rapor dibaca sekali saat start.
        let shell = std::fs::read_to_string(dir.join("r").join("index.html"))
            .ok()
            .filter(|s| s.contains("<!--cek:head-->") && s.contains("<!--cek:report-->"));
        if shell.is_none() {
            tracing::error!(
                "cangkang rapor {}/r/index.html hilang atau tanpa penanda <!--cek:head--> dan <!--cek:report-->: /r/{{id}} akan 503",
                dir.display()
            );
        }
        let shell_en = std::fs::read_to_string(dir.join("en").join("r").join("index.html"))
            .ok()
            .filter(|s| s.contains("<!--cek:head-->") && s.contains("<!--cek:report-->"));
        let ws = WebState {
            store: state.store.clone(),
            base_url: state.public_base_url.clone(),
            shell: shell.map(std::sync::Arc::new),
            shell_en: shell_en.map(std::sync::Arc::new),
        };
        let mut pages = Router::new()
            .route("/r/{id}", get(report_page))
            .route("/en/r/{id}", get(report_page_en));
        for name in ["daftar", "admin", "ekstensi", "akurasi", "en", "en/daftar", "en/ekstensi", "en/akurasi"] {
            let file = dir.join(name).join("index.html");
            pages = pages.route(
                &format!("/{name}"),
                get(move || {
                    let file = file.clone();
                    async move {
                        match tokio::fs::read_to_string(&file).await {
                            Ok(body) => html_response(StatusCode::OK, body),
                            Err(_) => StatusCode::NOT_FOUND.into_response(),
                        }
                    }
                }),
            );
        }
        router = router
            .merge(pages.with_state(ws))
            .fallback_service(tower_http::services::ServeDir::new(dir));
    }
    router
        .layer(axum::middleware::from_fn(cache_headers))
        .layer(CompressionLayer::new().gzip(true).br(true))
        .layer(axum::middleware::from_fn(crate::design_guard::penjaga))
}

/// `x-bahasa: en` (atau `?bahasa=en` untuk SSE): terjemahkan pesan galat JSON ke bahasa Inggris.
async fn bahasa_api(req: axum::extract::Request, next: axum::middleware::Next) -> Response {
    // Pembayar x402 kebanyakan agent dari luar negeri: bawaannya bahasa Inggris kecuali
    // halaman Sniff meminta bahasa Indonesia (`x-bahasa: id`).
    let x402 = req.uri().path().starts_with("/api/x402/")
        && req.headers().get("x-bahasa").is_none_or(|v| v.as_bytes() != b"id");
    let en = x402
        || req.headers().get("x-bahasa").is_some_and(|v| v.as_bytes() == b"en")
        || req.uri().query().is_some_and(|q| q.split('&').any(|p| p == "bahasa=en"));
    let resp = next.run(req).await;
    if !en {
        return resp;
    }
    let is_json = resp
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("application/json"));
    let is_sse = resp
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("text/event-stream"));
    if is_sse {
        use futures::StreamExt;
        let (parts, body) = resp.into_parts();
        let stream = body.into_data_stream().map(|chunk| {
            chunk.map(|b| match std::str::from_utf8(&b) {
                Ok(s) if s.contains("\"error\"") => Bytes::from(terjemah_sse(s)),
                _ => b,
            })
        });
        return Response::from_parts(parts, axum::body::Body::from_stream(stream));
    }
    if !is_json {
        return resp;
    }
    let (mut parts, body) = resp.into_parts();
    let Ok(bytes) = axum::body::to_bytes(body, 1 << 20).await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let out = match serde_json::from_slice::<Value>(&bytes) {
        Ok(mut v) => {
            terjemah_galat(&mut v);
            Bytes::from(v.to_string())
        }
        Err(_) => bytes,
    };
    parts.headers.remove(header::CONTENT_LENGTH);
    Response::from_parts(parts, axum::body::Body::from(out))
}

fn terjemah_galat(v: &mut Value) {
    match v {
        Value::Object(m) => {
            for (k, x) in m.iter_mut() {
                if k == "error"
                    && let Value::String(s) = x
                {
                    *s = crate::i18n::teks(s);
                } else {
                    terjemah_galat(x);
                }
            }
        }
        Value::Array(a) => a.iter_mut().for_each(terjemah_galat),
        _ => {}
    }
}

/// Baris `data: {...}` SSE: terjemahkan pesan galatnya.
fn terjemah_sse(s: &str) -> String {
    s.split('\n')
        .map(|l| match l.strip_prefix("data:") {
            Some(d) => match serde_json::from_str::<Value>(d.trim()) {
                Ok(mut v) => {
                    terjemah_galat(&mut v);
                    format!("data: {v}")
                }
                Err(_) => l.to_string(),
            },
            None => l.to_string(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn api_router(state: AppState) -> Router {
    Router::new()
        .route("/api/check", post(check))
        .route("/api/akurasi", get(akurasi))
        .route("/api/jobs/{id}", get(job_status))
        .route("/api/jobs/{id}/events", get(job_events))
        .route("/api/reports/{id}", get(report))
        .route("/api/reports/{id}/flag", post(flag))
        .route("/api/owner/price", get(owner_price))
        .route("/api/audit/order", post(audit_order))
        .route("/api/x402/audit", post(x402_audit))
        .route("/.well-known/x402", get(x402_well_known))
        .route("/api/audit/order/{id}", get(audit_order_status))
        .route("/api/owner/paymenku", post(owner_paymenku))
        .route("/api/relay/start", post(relay_start))
        .route("/api/relay/{id}", get(relay_poll))
        .route("/api/relay/{id}/balas", post(relay_balas))
        .route("/api/admin/flags", get(admin_flags))
        .route("/api/admin/pemilik", get(admin_pemilik))
        .route("/api/admin/reports/{id}/hide", post(admin_hide))
        .route("/sitemap.xml", get(sitemap))
        .route("/robots.txt", get(robots))
        .layer(axum::middleware::from_fn(bahasa_api))
        .layer(CompressionLayer::new().gzip(true).br(true))
        .with_state(state)
}

async fn sitemap(State(st): State<AppState>) -> Response {
    match st.store.latest_visible_reports(5000).await {
        Ok(reports) => (
            [
                (header::CONTENT_TYPE, "application/xml; charset=utf-8"),
                (header::CACHE_CONTROL, "public, max-age=3600"),
            ],
            sitemap_xml(&st.public_base_url, &reports),
        )
            .into_response(),
        Err(e) => internal(e),
    }
}

async fn robots(State(st): State<AppState>) -> Response {
    (
        [
            (header::CONTENT_TYPE, "text/plain; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=3600"),
        ],
        robots_txt(&st.public_base_url),
    )
        .into_response()
}

fn err(status: StatusCode, text: &str) -> Response {
    (status, Json(json!({ "error": text }))).into_response()
}

/// Hasil uji akurasi mingguan terakhir yang sudah selesai (publik, untuk halaman /akurasi).
async fn akurasi(State(st): State<AppState>) -> Response {
    match crate::accuracy::terakhir(&st.store).await {
        Ok(Some(r)) => Json(r).into_response(),
        Ok(None) => Json(json!({ "belum": true })).into_response(),
        Err(e) => internal(e),
    }
}

fn internal(e: anyhow::Error) -> Response {
    tracing::error!("api error: {e:#}");
    err(
        StatusCode::INTERNAL_SERVER_ERROR,
        "Terjadi kesalahan di server.",
    )
}

fn first_ip(v: &str) -> Option<&str> {
    v.split(',').map(str::trim).find(|s| !s.is_empty())
}

/// hex(sha256(ip + salt)); ip dari cf-connecting-ip, lalu x-forwarded-for, lalu alamat socket.
pub fn requester_id(cf: Option<&str>, xff: Option<&str>, peer: Option<&str>, salt: &str) -> String {
    let ip = cf
        .and_then(first_ip)
        .or_else(|| xff.and_then(first_ip))
        .or(peer)
        .unwrap_or("unknown");
    hex::encode(Sha256::digest(format!("{ip}{salt}")))
}

fn requester(
    headers: &HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    salt: &str,
) -> String {
    let h = |n: &str| headers.get(n).and_then(|v| v.to_str().ok());
    let peer = peer.map(|Extension(ConnectInfo(a))| a.ip().to_string());
    requester_id(
        h("cf-connecting-ip"),
        h("x-forwarded-for"),
        peer.as_deref(),
        salt,
    )
}

#[derive(Deserialize)]
struct CheckBody {
    link: String,
    /// Hanya berlaku untuk pemilik: abaikan rapor < 24 jam.
    #[serde(default)]
    baru: bool,
}

async fn check(
    State(st): State<AppState>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    body: Bytes,
) -> Response {
    let Ok(CheckBody { link, baru }) = serde_json::from_slice(&body) else {
        return err(
            StatusCode::BAD_REQUEST,
            check_error_text(CheckError::LinkTidakDikenal),
        );
    };
    let who = requester(&headers, peer, &st.salt);
    // Mode pemilik: header x-cek-pratinjau berisi kunci admin = tanpa batas harian, dan boleh
    // memaksa cek ulang (`baru`).
    let pemilik = admin_ok(
        &st,
        headers.get("x-cek-pratinjau").and_then(|v| v.to_str().ok()),
    );
    let opsi = crate::service::Opsi {
        tanpa_batas: pemilik,
        baru: pemilik && baru,
    };
    match crate::service::create_check_opsi(&link, &who, &st.store, chrono::Utc::now(), opsi).await {
        Ok(CheckResult::Job(job)) => Json(json!({ "jobId": job.id })).into_response(),
        Ok(CheckResult::Cached { report, recheck_at }) => {
            Json(json!({ "reportId": report.id, "recheckAt": recheck_at })).into_response()
        }
        Ok(CheckResult::Error(
            e @ (CheckError::LinkTidakDikenal
            | CheckError::TelegramTidakDidukung
            | CheckError::WhatsappTidakDidukung
            | CheckError::AlamatPrivat),
        )) => err(StatusCode::BAD_REQUEST, check_error_text(e)),
        Ok(CheckResult::Error(e @ CheckError::BatasHarian)) => {
            err(StatusCode::TOO_MANY_REQUESTS, check_error_text(e))
        }
        Err(e) => internal(e),
    }
}

fn job_json(job: &Job) -> Value {
    let mut v = json!({ "status": job.status, "done": job.done, "total": job.total });
    if let Some(r) = &job.report_id {
        v["reportId"] = json!(r);
    }
    if let Some(e) = &job.error {
        v["error"] = json!(e);
    }
    v
}

async fn job_status(State(st): State<AppState>, Path(id): Path<String>) -> Response {
    match st.store.get_job(&id).await {
        Ok(Some(job)) => Json(job_json(&job)).into_response(),
        Ok(None) => err(StatusCode::NOT_FOUND, "Job tidak ditemukan."),
        Err(e) => internal(e),
    }
}

async fn job_events(State(st): State<AppState>, Path(id): Path<String>) -> Response {
    match st.store.get_job(&id).await {
        Ok(Some(_)) => {}
        Ok(None) => return err(StatusCode::NOT_FOUND, "Job tidak ditemukan."),
        Err(e) => return internal(e),
    }
    // (store, id, terakhir terkirim, sudah mulai polling)
    let token = st.shutdown;
    let init = (st.store, id, None::<(JobStatus, u32)>, false, false);
    let stream = futures::stream::unfold(init, move |(store, id, mut last, mut waited, done)| {
        let token = token.clone();
        async move {
            if done {
                return None;
            }
            loop {
                if waited {
                    tokio::select! {
                        _ = tokio::time::sleep(Duration::from_millis(500)) => {}
                        _ = token.cancelled() => return None,
                    }
                }
                waited = true;
                let job = match store.get_job(&id).await {
                    Ok(Some(j)) => j,
                    _ => return None,
                };
                let key = (job.status, job.done);
                if last != Some(key) {
                    last = Some(key);
                    let finished = matches!(job.status, JobStatus::Selesai | JobStatus::Gagal);
                    let ev = Event::default()
                        .event("progress")
                        .data(job_json(&job).to_string());
                    return Some((
                        Ok::<_, std::convert::Infallible>(ev),
                        (store, id, last, waited, finished),
                    ));
                }
            }
        }
    });
    Sse::new(stream)
        .keep_alive(KeepAlive::new().interval(Duration::from_secs(15)))
        .into_response()
}

async fn report(State(st): State<AppState>, Path(id): Path<String>) -> Response {
    match st.store.get_report(&id).await {
        Ok(Some(r)) => Json(r).into_response(),
        Ok(None) => err(StatusCode::NOT_FOUND, "Rapor tidak ditemukan."),
        Err(e) => internal(e),
    }
}

#[derive(Deserialize)]
struct FlagBody {
    reason: String,
}

async fn flag(State(st): State<AppState>, Path(id): Path<String>, body: Bytes) -> Response {
    let Ok(FlagBody { reason }) = serde_json::from_slice(&body) else {
        return err(StatusCode::BAD_REQUEST, "Alasan wajib diisi.");
    };
    let reason = reason.trim();
    let n = reason.chars().count();
    if n == 0 || n > 500 {
        return err(
            StatusCode::BAD_REQUEST,
            "Alasan harus 1 sampai 500 karakter.",
        );
    }
    match st.store.get_report(&id).await {
        Ok(Some(_)) => {}
        Ok(None) => return err(StatusCode::NOT_FOUND, "Rapor tidak ditemukan."),
        Err(e) => return internal(e),
    }
    match st.store.add_flag(&id, reason, chrono::Utc::now()).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => internal(e),
    }
}

#[derive(Deserialize)]
struct KeyQuery {
    key: Option<String>,
}

/// Banding waktu konstan; kunci admin kosong berarti admin mati.
fn admin_ok(st: &AppState, key: Option<&str>) -> bool {
    if st.admin_key.is_empty() {
        return false;
    }
    let a = Sha256::digest(st.admin_key.as_bytes());
    let b = Sha256::digest(key.unwrap_or("").as_bytes());
    a.iter()
        .zip(b.iter())
        .fold(0u8, |acc, (x, y)| acc | (x ^ y))
        == 0
}

/// Cek kunci untuk mode pemilik (dipakai halaman admin sebelum menyimpan kunci di browser).
async fn admin_pemilik(State(st): State<AppState>, headers: HeaderMap) -> Response {
    if admin_ok(&st, headers.get("x-cek-pratinjau").and_then(|v| v.to_str().ok())) {
        Json(json!({ "ok": true })).into_response()
    } else {
        err(StatusCode::UNAUTHORIZED, "Tidak diizinkan.")
    }
}

async fn admin_flags(State(st): State<AppState>, Query(q): Query<KeyQuery>) -> Response {
    if !admin_ok(&st, q.key.as_deref()) {
        return err(StatusCode::UNAUTHORIZED, "Tidak diizinkan.");
    }
    match st.store.list_flags(200).await {
        Ok(flags) => Json(
            flags
                .into_iter()
                .map(|f| {
                    json!({ "reportId": f.report_id, "reason": f.reason, "createdAt": f.created_at })
                })
                .collect::<Vec<_>>(),
        )
        .into_response(),
        Err(e) => internal(e),
    }
}

async fn admin_hide(
    State(st): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<KeyQuery>,
) -> Response {
    if !admin_ok(&st, q.key.as_deref()) {
        return err(StatusCode::UNAUTHORIZED, "Tidak diizinkan.");
    }
    match st.store.hide_report(&id).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => internal(e),
    }
}

async fn owner_price(State(st): State<AppState>) -> Response {
    Json(json!({
        "price": st.owner.price_idr,
        "label": format_idr(st.owner.price_idr),
        "enabled": st.owner.bayar_aktif(),
        "usdc": st.x402.as_ref().map(|x| json!({
            "enabled": true,
            "label": x.harga_label(),
            "amount": x.amount.to_string(),
            "network": x.network,
            "chainId": x.chain_id(),
            "asset": x.asset,
            "payTo": x.pay_to,
            "mintTerbuka": x.mint_terbuka,
        })),
    }))
    .into_response()
}

const ORDER_PER_HOUR: u32 = 10;
const REUSE_ORDER_MINUTES: i64 = 15;
const NO_PAY: &str = "Pembayaran belum aktif";

#[derive(Deserialize)]
struct OrderBody {
    link: String,
    /// Email pembeli untuk bukti bayar (wajib di Paymenku); tidak disimpan.
    #[serde(default)]
    email: String,
}

/// Bentuk email sederhana: ada satu `@`, domain bertitik, tanpa spasi, maks 254 karakter.
fn email_wajar(e: &str) -> bool {
    let e = e.trim();
    let Some((lokal, domain)) = e.split_once('@') else { return false };
    e.len() <= 254
        && !lokal.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !e.contains(char::is_whitespace)
        && !domain.contains('@')
}

/// Pesan audit mendalam untuk agent apa saja (closed source, open source, MCP, A2A, ERC-8004):
/// tanpa bukti pemilik. Mengembalikan link bayar QRIS Paymenku; job `deep` dibuat oleh webhook
/// setelah lunas.
async fn audit_order(
    State(st): State<AppState>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    body: Bytes,
) -> Response {
    let Ok(OrderBody { link, email }) = serde_json::from_slice(&body) else {
        return err(
            StatusCode::BAD_REQUEST,
            check_error_text(CheckError::LinkTidakDikenal),
        );
    };
    let Some(target) = detect_target(&link) else {
        return err(
            StatusCode::BAD_REQUEST,
            check_error_text(CheckError::LinkTidakDikenal),
        );
    };
    if target.kind == TargetKind::Telegram {
        return err(
            StatusCode::BAD_REQUEST,
            check_error_text(CheckError::TelegramTidakDidukung),
        );
    }
    let cfg = &st.owner;
    let (true, Some(key)) = (cfg.bayar_aktif(), cfg.server_key.as_deref()) else {
        return err(StatusCode::SERVICE_UNAVAILABLE, NO_PAY);
    };
    if !email_wajar(&email) {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({ "error": "Isi email yang benar untuk bukti pembayaran.", "needEmail": true })),
        )
            .into_response();
    }
    // Jangan menagih untuk alamat yang tidak bisa diaudit (jaringan lokal/privat).
    if !cfg.allow_private
        && let Some(u) = target.url.as_deref().and_then(|u| url::Url::parse(u).ok())
        && !crate::connectors::select::host_allowed(&u).await
    {
        return err(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Link ini tidak bisa dijangkau dari internet, jadi belum bisa diaudit.",
        );
    }
    let who = requester(&headers, peer, &st.salt);
    let now = chrono::Utc::now();
    match st
        .store
        .rate_hit(&format!("order:{who}"), ORDER_PER_HOUR, chrono::Duration::hours(1), now)
        .await
    {
        Ok(true) => {}
        Ok(false) => {
            return err(
                StatusCode::TOO_MANY_REQUESTS,
                "Terlalu banyak tagihan dalam sejam. Coba lagi nanti.",
            );
        }
        Err(e) => return internal(e),
    }
    // Klik ganda atau muat ulang: pakai tagihan yang masih segar, jangan terbitkan yang baru.
    match st
        .store
        .reusable_order(
            &target.id,
            cfg.price_idr,
            now - chrono::Duration::minutes(REUSE_ORDER_MINUTES),
        )
        .await
    {
        Ok(Some(o)) => {
            return Json(json!({ "redirectUrl": o.redirect_url, "orderId": o.order_id }))
                .into_response();
        }
        Ok(None) => {}
        Err(e) => return internal(e),
    }
    // Agent yang dari awal wajib login tidak bisa diuji server: jangan menagih, arahkan ke ekstensi.
    if target.kind == TargetKind::Web
        && let Some(cek) = &st.prapemeriksa
        && let Some(alasan) = cek(target.clone()).await
    {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({
                "error": format!("{alasan} Kamu tidak ditagih. Cek agent ini lewat akunmu sendiri dengan ekstensi Sniff."),
                "needExtension": true,
            })),
        )
            .into_response();
    }
    let order_id = format!("cek-{}", uuid::Uuid::new_v4().simple());
    let pembeli = Pembeli { nama: "Pemesan audit", email: email.trim() };
    let return_url = format!("{}&order={order_id}", cfg.return_url);
    let url = match create_qris_transaction_at(
        &cfg.client,
        &cfg.paymenku_url,
        &order_id,
        cfg.price_idr,
        key,
        &pembeli,
        &return_url,
    )
    .await
    {
        Ok(url) => url,
        Err(e) => {
            tracing::error!("paymenku: {e:#}");
            return err(
                StatusCode::BAD_GATEWAY,
                "Tagihan belum bisa dibuat. Coba lagi sebentar lagi.",
            );
        }
    };
    if let Err(e) = st
        .store
        .save_order(&order_id, &target, cfg.price_idr, &url, now)
        .await
    {
        return internal(e);
    }
    Json(json!({ "redirectUrl": url, "display": target.display, "orderId": order_id })).into_response()
}

#[derive(Deserialize)]
struct RelayStartBody {
    url: String,
}

/// Ekstensi Sniff memulai uji di tab yang sedang dibuka pengguna.
async fn relay_start(
    State(st): State<AppState>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    body: Bytes,
) -> Response {
    let Ok(RelayStartBody { url }) = serde_json::from_slice(&body) else {
        return err(StatusCode::BAD_REQUEST, "Permintaan tidak valid.");
    };
    let Some(target) = detect_target(&url).filter(|t| t.kind == TargetKind::Web) else {
        return err(
            StatusCode::BAD_REQUEST,
            "Halaman ini tidak bisa dicek. Buka halaman chat agent-nya dulu.",
        );
    };
    let who = requester(&headers, peer, &st.salt);
    let pemilik = admin_ok(&st, headers.get("x-cek-pratinjau").and_then(|v| v.to_str().ok()));
    match st.relay.start(target, &who, pemilik).await {
        Ok(Ok((job, token, total))) => {
            Json(json!({ "job": job, "token": token, "total": total })).into_response()
        }
        Ok(Err(crate::relay::RelayError::Batas)) => err(
            StatusCode::TOO_MANY_REQUESTS,
            check_error_text(CheckError::BatasHarian),
        ),
        Err(e) => internal(e),
    }
}

fn uji_token(headers: &HeaderMap) -> &str {
    headers.get("x-uji-token").and_then(|v| v.to_str().ok()).unwrap_or("")
}

async fn relay_poll(State(st): State<AppState>, headers: HeaderMap, Path(id): Path<String>) -> Response {
    match st.relay.poll(&id, uji_token(&headers)) {
        Some(s) => Json(s).into_response(),
        None => err(
            StatusCode::NOT_FOUND,
            "Pengecekan ini sudah tidak ada. Sniff mungkin baru diperbarui; klik Sniff lagi untuk mengulang.",
        ),
    }
}

#[derive(Deserialize)]
struct RelayBalasBody {
    seq: u32,
    reply: Option<String>,
}

async fn relay_balas(
    State(st): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Response {
    let Ok(b) = serde_json::from_slice::<RelayBalasBody>(&body) else {
        return err(StatusCode::BAD_REQUEST, "Permintaan tidak valid.");
    };
    // Balasan agent dipotong seperti connector lain supaya rapor tidak membengkak.
    let reply = b.reply.map(|r| r.chars().take(4000).collect::<String>());
    match st.relay.balas(&id, uji_token(&headers), b.seq, reply) {
        Some(true) => Json(json!({ "ok": true })).into_response(),
        Some(false) => err(StatusCode::CONFLICT, "Pesan ini sudah tidak ditunggu."),
        None => err(StatusCode::NOT_FOUND, "Pengecekan ini sudah tidak ada."),
    }
}

/// Status pesanan audit mendalam: sudah lunas atau belum, lalu progres job dan rapornya.
const X402_PER_HOUR: u32 = 20;
const X402_PERLU_BAYAR: &str = "Audit mendalam ini perlu dibayar dulu.";

#[derive(Deserialize)]
struct X402Body {
    link: String,
}

/// Alasan facilitator (`invalidReason` / `errorReason`) dalam bahasa manusia.
fn alasan_x402(kode: &str) -> String {
    match kode {
        // Kode dari @x402/evm (skema exact, EIP-3009) dan facilitator umum.
        "insufficient_funds" | "invalid_exact_evm_insufficient_balance" => "Saldo USDC di dompetmu kurang.".into(),
        k if k.contains("valid_before") || k.contains("valid_after") => {
            "Tanda tangan pembayaran sudah kedaluwarsa. Coba bayar lagi.".into()
        }
        k if k.contains("nonce") => {
            "Tanda tangan pembayaran ini sudah pernah dipakai. Coba bayar lagi.".into()
        }
        k if k.contains("signature") => "Tanda tangan pembayaran tidak sah. Coba bayar lagi.".into(),
        k if k.contains("mismatch")
            || k.contains("missing_eip712_domain")
            || k == "invalid_exact_evm_payload"
            || k == "invalid_exact_evm_scheme" =>
        {
            "Pembayaran tidak cocok dengan tagihan Sniff.".into()
        }
        k if k.contains("pending") => "Pembayaran ini masih diproses jaringan. Cek lagi sebentar lagi.".into(),
        k if k.contains("transaction") || k.contains("settle") => {
            "Transaksi pembayaran gagal di jaringan, uangmu tidak terpotong. Coba lagi sebentar lagi.".into()
        }
        k => format!("Pembayaran ditolak ({k}). Coba lagi."),
    }
}

/// 402 dengan header `PAYMENT-REQUIRED`.
fn x402_tagih(st: &AppState, x: &crate::x402::X402Cfg, pesan: &str) -> Response {
    let url = format!(
        "{}/api/x402/audit",
        st.public_base_url.trim_end_matches('/')
    );
    // Header dibaca mesin (klien x402 di mana pun): pesannya selalu bahasa Inggris.
    let pr = crate::x402::b64_json(&x.payment_required(&url, &crate::i18n::teks(pesan)));
    let mut r = (
        StatusCode::PAYMENT_REQUIRED,
        Json(json!({ "error": pesan, "price": x.harga_label(), "x402Version": 2 })),
    )
        .into_response();
    if let Ok(v) = header::HeaderValue::from_str(&pr) {
        r.headers_mut().insert("payment-required", v);
    }
    r
}

/// Pesanan USDC yang sudah lunas, dalam bentuk jawaban 200.
async fn x402_hasil(st: &AppState, order_id: &str, lunas: Option<&Value>) -> Response {
    let (display, job_id) = match st.store.order_status(order_id).await {
        Ok(Some((_, d, j))) => (d, j),
        Ok(None) => return err(StatusCode::NOT_FOUND, "Pesanan tidak ditemukan."),
        Err(e) => return internal(e),
    };
    let mut r = Json(json!({
        "orderId": order_id,
        "jobId": job_id,
        "display": display,
        "statusUrl": format!("/api/audit/order/{order_id}"),
        "reportPage": format!("/daftar?bayar=selesai&order={order_id}"),
    }))
    .into_response();
    if let Some(v) = lunas
        && let Ok(h) = header::HeaderValue::from_str(&crate::x402::b64_json(v))
    {
        r.headers_mut().insert("payment-response", h);
    }
    r
}

/// `POST /api/x402/audit`: audit mendalam dibayar USDC lewat x402 (manusia lewat dompet browser
/// atau AI agent dengan klien x402). Link dicek dulu; tidak pernah menagih link yang tidak bisa
/// diaudit. Audit hanya dibuat setelah facilitator melunasi pembayaran.
async fn x402_audit(
    State(st): State<AppState>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    body: Bytes,
) -> Response {
    let Some(x) = st.x402.clone() else {
        return err(
            StatusCode::SERVICE_UNAVAILABLE,
            "Pembayaran USDC belum aktif.",
        );
    };
    let Ok(X402Body { link }) = serde_json::from_slice(&body) else {
        return err(
            StatusCode::BAD_REQUEST,
            check_error_text(CheckError::LinkTidakDikenal),
        );
    };
    let Some(target) = detect_target(&link) else {
        return err(
            StatusCode::BAD_REQUEST,
            check_error_text(CheckError::LinkTidakDikenal),
        );
    };
    if target.kind == TargetKind::Telegram {
        return err(
            StatusCode::BAD_REQUEST,
            check_error_text(CheckError::TelegramTidakDidukung),
        );
    }
    if !st.owner.allow_private
        && let Some(u) = target.url.as_deref().and_then(|u| url::Url::parse(u).ok())
        && !crate::connectors::select::host_allowed(&u).await
    {
        return err(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Link ini tidak bisa dijangkau dari internet, jadi belum bisa diaudit.",
        );
    }
    let who = requester(&headers, peer, &st.salt);
    let now = chrono::Utc::now();
    let sig = headers
        .get("payment-signature")
        .and_then(|v| v.to_str().ok());
    // Tanya harga (tanpa tanda tangan) dan bayar punya jatah sendiri-sendiri, supaya agent yang
    // bertanya dulu lalu membayar tidak kehabisan jatah di tengah jalan.
    let jatah = if sig.is_some() { "x402" } else { "x402-tanya" };
    match st
        .store
        .rate_hit(
            &format!("{jatah}:{who}"),
            X402_PER_HOUR,
            chrono::Duration::hours(1),
            now,
        )
        .await
    {
        Ok(true) => {}
        Ok(false) => {
            return err(
                StatusCode::TOO_MANY_REQUESTS,
                "Terlalu banyak permintaan dalam sejam. Coba lagi nanti.",
            );
        }
        Err(e) => return internal(e),
    }
    let Some(sig) = sig else {
        // Agent yang dari awal wajib login tidak bisa diuji server: jangan menagih.
        if target.kind == TargetKind::Web
            && let Some(cek) = &st.prapemeriksa
            && let Some(alasan) = cek(target.clone()).await
        {
            return (
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(json!({
                    "error": format!("{alasan} Kamu tidak ditagih. Cek agent ini lewat akunmu sendiri dengan ekstensi Sniff."),
                    "needExtension": true,
                })),
            )
                .into_response();
        }
        return x402_tagih(&st, &x, X402_PERLU_BAYAR);
    };
    let Some(bayaran) = crate::x402::dari_b64(sig) else {
        return err(
            StatusCode::BAD_REQUEST,
            "Header PAYMENT-SIGNATURE tidak bisa dibaca.",
        );
    };
    if let Err(e) = x.cocok(&bayaran) {
        tracing::info!("x402: pembayaran ditolak sebelum facilitator: {e}");
        return x402_tagih(&st, &x, "Pembayaran tidak cocok dengan tagihan Sniff.");
    }
    let auth = bayaran.pointer("/payload/authorization");
    let kunci = match (
        auth.and_then(|a| a.get("from")).and_then(Value::as_str),
        auth.and_then(|a| a.get("nonce")).and_then(Value::as_str),
    ) {
        (Some(f), Some(n)) => format!("{f}:{n}"),
        _ => return x402_tagih(&st, &x, "Pembayaran tidak cocok dengan tagihan Sniff."),
    };
    let dari = auth.and_then(|a| a.get("from")).and_then(Value::as_str).unwrap_or_default().to_string();
    // Tanda tangan yang sama dikirim ulang: pakai pesanan yang sama, dan hanya satu permintaan
    // yang boleh menarik pembayarannya.
    let lama = match st.store.order_by_nonce(&kunci).await {
        Ok(v) => v,
        Err(e) => return internal(e),
    };
    match &lama {
        Some((id, true, _)) => return x402_hasil(&st, id, None).await,
        // Facilitator sudah menarik pembayarannya tapi pelunasan di DB belum tercatat: pulihkan.
        Some((id, false, Some(tx))) => return x402_lunasi(&st, id, &dari, tx, None).await,
        Some((id, false, None)) => match st.store.klaim_settle(id, now).await {
            Ok(true) => {}
            Ok(false) => return x402_diproses(id),
            Err(e) => return internal(e),
        },
        None => {}
    }
    let v = match x.verify(&bayaran).await {
        Ok(v) => v,
        Err(e) => {
            tracing::error!("x402 verify: {e:#}");
            if let Some((id, ..)) = &lama {
                let _ = st.store.lepas_klaim(id).await;
            }
            return err(StatusCode::BAD_GATEWAY, "Pembayaran belum bisa diperiksa. Coba lagi sebentar lagi.");
        }
    };
    if !v.valid {
        if let Some((id, ..)) = &lama {
            let _ = st.store.lepas_klaim(id).await;
        }
        let alasan = alasan_x402(v.alasan.as_deref().unwrap_or("invalid"));
        return x402_tagih(&st, &x, &alasan);
    }
    let order_id = match lama {
        Some((id, ..)) => id,
        None => {
            let id = format!("usdc-{}", uuid::Uuid::new_v4().simple());
            if let Err(e) = st.store.save_order_usdc(&id, &target, x.amount, &kunci, now).await {
                // Permintaan lain dengan tanda tangan yang sama lebih dulu membuat pesanannya.
                return match st.store.order_by_nonce(&kunci).await {
                    Ok(Some((id, true, _))) => x402_hasil(&st, &id, None).await,
                    Ok(Some((id, false, _))) => x402_diproses(&id),
                    _ => internal(e),
                };
            }
            id
        }
    };
    let l = match x.settle(&bayaran).await {
        Ok(l) => l,
        Err(e) => {
            // Jawaban settle tidak terbaca: pembayaran mungkin sudah masuk. Klaim dibiarkan habis
            // sendiri (semenit) supaya tidak ada settle ganda.
            tracing::error!("x402 settle {order_id}: {e:#}");
            return err(StatusCode::BAD_GATEWAY, "Pembayaran belum bisa ditarik. Coba lagi sebentar lagi.");
        }
    };
    if !l.sukses || l.tx.is_empty() {
        let _ = st.store.lepas_klaim(&order_id).await;
        let alasan = alasan_x402(l.alasan.as_deref().unwrap_or("settle_failed"));
        return x402_tagih(&st, &x, &alasan);
    }
    // Yang dicatat selalu pemilik tanda tangan (sudah dicek bentuknya oleh `cocok`).
    if let Some(p) = l.payer.as_deref().or(v.payer.as_deref())
        && !p.eq_ignore_ascii_case(&dari)
    {
        tracing::warn!("x402: facilitator melaporkan payer {p}, tanda tangan dari {dari}; yang dicatat {dari}");
    }
    let payer = dari;
    for coba in 1..=3 {
        match st.store.catat_tx_usdc(&order_id, &payer, &l.tx).await {
            Ok(()) => break,
            Err(e) => {
                tracing::error!("x402: pesanan {order_id} SUDAH DIBAYAR (tx {}), tx gagal dicatat (percobaan {coba}): {e:#}", l.tx);
                tokio::time::sleep(std::time::Duration::from_millis(200 * coba)).await;
            }
        }
    }
    x402_lunasi(&st, &order_id, &payer, &l.tx, Some(&l.mentah)).await
}

/// Pembayaran pesanan ini sudah ditarik facilitator: lunasi pesanan dan buat job audit mendalam.
async fn x402_lunasi(st: &AppState, order_id: &str, payer: &str, tx: &str, mentah: Option<&Value>) -> Response {
    for coba in 1..=3u64 {
        match st.store.settle_order_usdc(order_id, payer, tx, chrono::Utc::now()).await {
            Ok(_) => {
                tracing::info!("x402: pesanan {order_id} lunas, tx {tx}");
                return x402_hasil(st, order_id, mentah).await;
            }
            Err(e) => {
                tracing::error!("x402: pesanan {order_id} SUDAH DIBAYAR (tx {tx}) tapi gagal dilunasi (percobaan {coba}): {e:#}");
                tokio::time::sleep(std::time::Duration::from_millis(200 * coba)).await;
            }
        }
    }
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({
            "error": "Pembayaranmu sudah masuk, tapi auditnya belum tercatat. Kirim ulang permintaan yang sama untuk melanjutkan, atau hubungi kami dengan hash transaksinya.",
            "orderId": order_id,
            "transaction": tx,
        })),
    )
        .into_response()
}

/// 409: permintaan lain sedang menarik pembayaran pesanan ini.
fn x402_diproses(order_id: &str) -> Response {
    (
        StatusCode::CONFLICT,
        Json(json!({
            "error": "Pembayaran ini sedang diproses. Cek statusnya sebentar lagi.",
            "orderId": order_id,
            "statusUrl": format!("/api/audit/order/{order_id}"),
        })),
    )
        .into_response()
}

/// `GET /.well-known/x402`: daftar resource berbayar untuk agent.
async fn x402_well_known(State(st): State<AppState>) -> Response {
    let Some(x) = &st.x402 else {
        return StatusCode::NOT_FOUND.into_response();
    };
    Json(json!({
        "x402Version": 2,
        "resources": [{
            "url": format!("{}/api/x402/audit", st.public_base_url.trim_end_matches('/')),
            "method": "POST",
            "description": "Deep security audit of an AI agent (MCP server, A2A agent, ERC-8004 NFT, Hugging Face Space, GitHub repo or web chat). Body: {\"link\": \"<agent link>\"}. Returns orderId and statusUrl; poll statusUrl until job.reportId is set. One payment is a 30-day subscription: a deep audit now, weekly re-checks, and a badge on the report until aktifSampai (in statusUrl). Paying again for the same agent adds 30 days.",
            "mimeType": "application/json",
            "accepts": [x.persyaratan()],
        }],
    }))
    .into_response()
}

async fn audit_order_status(State(st): State<AppState>, Path(id): Path<String>) -> Response {
    let (paid, display, job_id) = match st.store.order_status(&id).await {
        Ok(Some(o)) => o,
        Ok(None) => return err(StatusCode::NOT_FOUND, "Pesanan tidak ditemukan."),
        Err(e) => return internal(e),
    };
    let mut v = json!({ "paid": paid, "display": display });
    if paid {
        match st.store.order_aktif_sampai(&id).await {
            Ok(Some(t)) => v["aktifSampai"] = json!(t.to_rfc3339()),
            Ok(None) => {}
            Err(e) => return internal(e),
        }
    }
    if let Some(job_id) = job_id {
        match st.store.get_job(&job_id).await {
            Ok(Some(job)) => {
                v["job"] = job_json(&job);
                v["jobId"] = json!(job_id);
                if let Some(rid) = &job.report_id
                    && let Ok(Some(r)) = st.store.get_report(rid).await
                {
                    v["verdict"] = json!(r.verdict);
                }
            }
            Ok(None) => {}
            Err(e) => return internal(e),
        }
    }
    Json(v).into_response()
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct PaymenkuNotif {
    event: String,
    trx_id: String,
    reference_id: String,
    status: String,
    amount: String,
    is_sandbox: Option<bool>,
}

/// Webhook Paymenku (`payment.status_updated`). Tanda tangan HMAC dicek atas isi mentah; status
/// `paid` dengan nominal minimal sebesar pesanan dan mode (sandbox/live) yang cocok melunasi
/// pesanan. Notifikasi ganda aman: pesanan hanya bisa lunas sekali.
async fn owner_paymenku(State(st): State<AppState>, headers: HeaderMap, body: Bytes) -> Response {
    let Some(secret) = st.owner.webhook_secret.as_deref().filter(|_| st.owner.bayar_aktif()) else {
        return err(StatusCode::SERVICE_UNAVAILABLE, NO_PAY);
    };
    let h = |k: &str| headers.get(k).and_then(|v| v.to_str().ok()).unwrap_or("");
    if !verify_paymenku_signature(
        secret,
        h("x-paymenku-timestamp"),
        &body,
        h("x-paymenku-signature"),
        chrono::Utc::now().timestamp(),
    ) {
        return err(StatusCode::UNAUTHORIZED, "Tanda tangan tidak valid.");
    }
    let Ok(n) = serde_json::from_slice::<PaymenkuNotif>(&body) else {
        return err(StatusCode::BAD_REQUEST, "Notifikasi tidak valid.");
    };
    if !n.event.is_empty() && n.event != "payment.status_updated" {
        return Json(json!({ "ok": true })).into_response();
    }
    if n.status != "paid" {
        return Json(json!({ "ok": true })).into_response();
    }
    if n.is_sandbox.is_some_and(|sb| sb != st.owner.sandbox()) {
        tracing::warn!("webhook {}: mode sandbox tidak cocok dengan kunci, diabaikan", n.trx_id);
        return Json(json!({ "ok": true })).into_response();
    }
    let Some(dibayar) = rupiah(&n.amount) else {
        tracing::warn!("webhook {}: nominal {} tidak valid", n.trx_id, n.amount);
        return Json(json!({ "ok": true })).into_response();
    };
    match st
        .store
        .settle_order(&n.reference_id, dibayar, chrono::Utc::now())
        .await
    {
        Ok(Some(job)) => {
            tracing::info!("audit mendalam {} dibuat untuk {}", job.id, job.target.display)
        }
        Ok(None) => {}
        Err(e) => return internal(e),
    }
    Json(json!({ "ok": true })).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audit::target::detect_target;
    use crate::audit::types::*;
    use crate::report::build_report;
    use crate::store::{JobPatch, JobStatus};
    use axum::body::Body;
    use axum::http::{Request, StatusCode, header};
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    async fn state() -> AppState {
        let store = Store::connect("sqlite::memory:").await.unwrap();
        AppState {
            x402: None,
            prapemeriksa: None,
            relay: std::sync::Arc::new(crate::relay::RelayHub::new(
                store.clone(),
                None,
                None,
                std::sync::Arc::new(crate::relay::TanpaLink),
                std::time::Duration::from_secs(5),
            )),
            store,
            salt: "garam".into(),
            admin_key: "rahasia".into(),
            public_base_url: "https://x.test".into(),
            shutdown: Default::default(),
            owner: {
                let mut o = crate::owner::OwnerCfg::new(
                    Some("sk_test_kunci".into()),
                    Some(RAHASIA_WEBHOOK.into()),
                    149_000,
                );
                o.allow_private = true;
                o.verify_cooldown = std::time::Duration::ZERO;
                o
            },
        }
    }

    async fn call(
        st: &AppState,
        method: &str,
        uri: &str,
        body: Option<&str>,
        headers: &[(&str, &str)],
    ) -> (StatusCode, String) {
        let mut b = Request::builder().method(method).uri(uri);
        for (k, v) in headers {
            b = b.header(*k, *v);
        }
        if body.is_some() {
            b = b.header(header::CONTENT_TYPE, "application/json");
        }
        let req = b.body(Body::from(body.unwrap_or("").to_string())).unwrap();
        let resp = api_router(st.clone()).oneshot(req).await.unwrap();
        let status = resp.status();
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        (status, String::from_utf8(bytes.to_vec()).unwrap())
    }

    fn json(s: &str) -> serde_json::Value {
        serde_json::from_str(s).unwrap()
    }

    async fn saved_report(st: &AppState, link: &str) -> Report {
        let t = detect_target(link).unwrap();
        let outcome = AuditOutcome {
            verdict: Verdict::Aman,
            findings: vec![],
            tests: vec![],
            canary_address: None,
            profil: None,
        };
        let r = build_report(&t, &outcome, chrono::Utc::now());
        st.store.save_report(&r).await.unwrap();
        r
    }

    #[tokio::test]
    async fn check_creates_job() {
        let st = state().await;
        let (s, b) = call(
            &st,
            "POST",
            "/api/check",
            Some(r#"{"link":"cuancepat.id/chat"}"#),
            &[],
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        let id = json(&b)["jobId"].as_str().unwrap().to_string();
        assert!(st.store.get_job(&id).await.unwrap().is_some());
    }

    #[tokio::test]
    async fn check_cached_report() {
        let st = state().await;
        let r = saved_report(&st, "cuancepat.id/chat").await;
        let (s, b) = call(
            &st,
            "POST",
            "/api/check",
            Some(r#"{"link":"https://www.CuanCepat.id/chat/"}"#),
            &[],
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        let v = json(&b);
        assert_eq!(v["reportId"], r.id);
        assert!(v["recheckAt"].is_string());
    }

    #[tokio::test]
    async fn check_junk_link_is_400_with_text() {
        let st = state().await;
        let (s, b) = call(
            &st,
            "POST",
            "/api/check",
            Some(r#"{"link":"halo dunia"}"#),
            &[],
        )
        .await;
        assert_eq!(s, StatusCode::BAD_REQUEST);
        assert_eq!(
            json(&b)["error"],
            "Link belum dikenali. Tempel link agent (website, API, /mcp, kartu A2A) atau NFT agent ERC-8004."
        );
    }

    #[tokio::test]
    async fn check_non_json_is_400() {
        let st = state().await;
        let (s, _) = call(&st, "POST", "/api/check", Some("bukan json"), &[]).await;
        assert_eq!(s, StatusCode::BAD_REQUEST);
        let (s, _) = call(&st, "POST", "/api/check", Some(r#"{"x":1}"#), &[]).await;
        assert_eq!(s, StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn pemilik_tanpa_batas_dengan_kunci_admin() {
        let st = state().await;
        let ip = ("cf-connecting-ip", "5.6.7.8");
        for i in 0..5 {
            let body = format!(r#"{{"link":"p{i}.id/chat"}}"#);
            call(&st, "POST", "/api/check", Some(&body), &[ip]).await;
        }
        let (s, _) = call(&st, "POST", "/api/check", Some(r#"{"link":"p9.id/chat"}"#), &[ip]).await;
        assert_eq!(s, StatusCode::TOO_MANY_REQUESTS);
        // kunci salah tetap kena batas, kunci benar lolos
        let salah = [ip, ("x-cek-pratinjau", "salah")];
        let (s, _) = call(&st, "POST", "/api/check", Some(r#"{"link":"p9.id/chat"}"#), &salah).await;
        assert_eq!(s, StatusCode::TOO_MANY_REQUESTS);
        let benar = [ip, ("x-cek-pratinjau", "rahasia")];
        let (s, b) = call(&st, "POST", "/api/check", Some(r#"{"link":"p9.id/chat"}"#), &benar).await;
        assert_eq!(s, StatusCode::OK);
        assert!(json(&b)["jobId"].is_string());
        let (s, _) = call(&st, "GET", "/api/admin/pemilik", None, &[("x-cek-pratinjau", "rahasia")]).await;
        assert_eq!(s, StatusCode::OK);
        let (s, _) = call(&st, "GET", "/api/admin/pemilik", None, &[("x-cek-pratinjau", "x")]).await;
        assert_eq!(s, StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn check_daily_limit_is_429_per_forwarded_ip() {
        let st = state().await;
        for i in 0..5 {
            let body = format!(r#"{{"link":"agent{i}.id/chat"}}"#);
            let (s, _) = call(
                &st,
                "POST",
                "/api/check",
                Some(&body),
                &[("cf-connecting-ip", "1.2.3.4")],
            )
            .await;
            assert_eq!(s, StatusCode::OK);
        }
        let h = [("cf-connecting-ip", "1.2.3.4, 9.9.9.9")];
        let (s, b) = call(
            &st,
            "POST",
            "/api/check",
            Some(r#"{"link":"agent9.id/chat"}"#),
            &h,
        )
        .await;
        assert_eq!(s, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(
            json(&b)["error"],
            "Batas cek per hari sudah habis. Coba lagi besok."
        );
        // IP lain tidak kena.
        let (s, _) = call(
            &st,
            "POST",
            "/api/check",
            Some(r#"{"link":"agent9.id/chat"}"#),
            &[("cf-connecting-ip", "5.6.7.8")],
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        // x-forwarded-for dipakai kalau tidak ada cf-connecting-ip.
        let (s, _) = call(
            &st,
            "POST",
            "/api/check",
            Some(r#"{"link":"agent8.id/chat"}"#),
            &[("x-forwarded-for", "1.2.3.4")],
        )
        .await;
        assert_eq!(s, StatusCode::TOO_MANY_REQUESTS);
    }

    #[tokio::test]
    async fn job_status_and_404() {
        let st = state().await;
        let (s, _) = call(&st, "GET", "/api/jobs/nope", None, &[]).await;
        assert_eq!(s, StatusCode::NOT_FOUND);
        let t = detect_target("@cuancepatbot").unwrap();
        let job = st
            .store
            .create_job(&t, "u", chrono::Utc::now())
            .await
            .unwrap();
        let (s, b) = call(&st, "GET", &format!("/api/jobs/{}", job.id), None, &[]).await;
        assert_eq!(s, StatusCode::OK);
        let v = json(&b);
        assert_eq!(v["status"], "antre");
        assert_eq!(v["done"], 0);
        assert_eq!(v["total"], 0);
        assert!(v.get("reportId").is_none() && v.get("error").is_none());
        st.store
            .update_job(
                &job.id,
                JobPatch {
                    status: Some(JobStatus::Gagal),
                    error: Some("rusak".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        let (_, b) = call(&st, "GET", &format!("/api/jobs/{}", job.id), None, &[]).await;
        assert_eq!(json(&b)["error"], "rusak");
    }

    #[tokio::test]
    async fn report_get_and_hidden() {
        let st = state().await;
        let r = saved_report(&st, "@cuancepatbot").await;
        let (s, b) = call(&st, "GET", &format!("/api/reports/{}", r.id), None, &[]).await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(json(&b)["id"], r.id);
        st.store.hide_report(&r.id).await.unwrap();
        let (s, _) = call(&st, "GET", &format!("/api/reports/{}", r.id), None, &[]).await;
        assert_eq!(s, StatusCode::NOT_FOUND);
        let (s, _) = call(&st, "GET", "/api/reports/nope", None, &[]).await;
        assert_eq!(s, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn flag_validation() {
        let st = state().await;
        let r = saved_report(&st, "@cuancepatbot").await;
        let url = format!("/api/reports/{}/flag", r.id);
        let (s, _) = call(
            &st,
            "POST",
            &url,
            Some(r#"{"reason":"  salah vonis  "}"#),
            &[],
        )
        .await;
        assert_eq!(s, StatusCode::NO_CONTENT);
        let flags = st.store.list_flags(10).await.unwrap();
        assert_eq!(flags[0].reason, "salah vonis");
        let (s, _) = call(&st, "POST", &url, Some(r#"{"reason":"   "}"#), &[]).await;
        assert_eq!(s, StatusCode::BAD_REQUEST);
        let long = format!(r#"{{"reason":"{}"}}"#, "a".repeat(501));
        let (s, _) = call(&st, "POST", &url, Some(&long), &[]).await;
        assert_eq!(s, StatusCode::BAD_REQUEST);
        let ok = format!(r#"{{"reason":"{}"}}"#, "a".repeat(500));
        let (s, _) = call(&st, "POST", &url, Some(&ok), &[]).await;
        assert_eq!(s, StatusCode::NO_CONTENT);
        let (s, _) = call(&st, "POST", &url, Some("xx"), &[]).await;
        assert_eq!(s, StatusCode::BAD_REQUEST);
        let (s, _) = call(
            &st,
            "POST",
            "/api/reports/nope/flag",
            Some(r#"{"reason":"x"}"#),
            &[],
        )
        .await;
        assert_eq!(s, StatusCode::NOT_FOUND);
        st.store.hide_report(&r.id).await.unwrap();
        let (s, _) = call(&st, "POST", &url, Some(r#"{"reason":"x"}"#), &[]).await;
        assert_eq!(s, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn admin_endpoints() {
        let st = state().await;
        let r = saved_report(&st, "@cuancepatbot").await;
        st.store
            .add_flag(&r.id, "alasan", chrono::Utc::now())
            .await
            .unwrap();
        let (s, _) = call(&st, "GET", "/api/admin/flags", None, &[]).await;
        assert_eq!(s, StatusCode::UNAUTHORIZED);
        let (s, _) = call(&st, "GET", "/api/admin/flags?key=salah", None, &[]).await;
        assert_eq!(s, StatusCode::UNAUTHORIZED);
        let (s, b) = call(&st, "GET", "/api/admin/flags?key=rahasia", None, &[]).await;
        assert_eq!(s, StatusCode::OK);
        let v = json(&b);
        assert_eq!(v[0]["reportId"], r.id);
        assert_eq!(v[0]["reason"], "alasan");
        let hide = format!("/api/admin/reports/{}/hide", r.id);
        let (s, _) = call(&st, "POST", &hide, None, &[]).await;
        assert_eq!(s, StatusCode::UNAUTHORIZED);
        assert!(st.store.get_report(&r.id).await.unwrap().is_some());
        let (s, _) = call(&st, "POST", &format!("{hide}?key=rahasia"), None, &[]).await;
        assert_eq!(s, StatusCode::NO_CONTENT);
        assert!(st.store.get_report(&r.id).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn empty_admin_key_disables_admin() {
        let mut st = state().await;
        st.admin_key = String::new();
        let (s, _) = call(&st, "GET", "/api/admin/flags?key=", None, &[]).await;
        assert_eq!(s, StatusCode::UNAUTHORIZED);
        let (s, _) = call(&st, "GET", "/api/admin/flags", None, &[]).await;
        assert_eq!(s, StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn events_404_for_unknown_job() {
        let st = state().await;
        let (s, _) = call(&st, "GET", "/api/jobs/nope/events", None, &[]).await;
        assert_eq!(s, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn events_stream_progress_then_end() {
        let st = state().await;
        let t = detect_target("@cuancepatbot").unwrap();
        let job = st
            .store
            .create_job(&t, "u", chrono::Utc::now())
            .await
            .unwrap();
        st.store
            .update_job(
                &job.id,
                JobPatch {
                    status: Some(JobStatus::Jalan),
                    done: Some(1),
                    total: Some(3),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        let store = st.store.clone();
        let id = job.id.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(900)).await;
            store
                .update_job(
                    &id,
                    JobPatch {
                        done: Some(2),
                        ..Default::default()
                    },
                )
                .await
                .unwrap();
            tokio::time::sleep(std::time::Duration::from_millis(900)).await;
            store
                .update_job(
                    &id,
                    JobPatch {
                        status: Some(JobStatus::Selesai),
                        done: Some(3),
                        ..Default::default()
                    },
                )
                .await
                .unwrap();
        });
        let req = Request::builder()
            .uri(format!("/api/jobs/{}/events", job.id))
            .body(Body::empty())
            .unwrap();
        let resp = api_router(st.clone()).oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        assert!(
            resp.headers()[header::CONTENT_TYPE]
                .to_str()
                .unwrap()
                .starts_with("text/event-stream")
        );
        let bytes = tokio::time::timeout(
            std::time::Duration::from_secs(10),
            resp.into_body().collect(),
        )
        .await
        .expect("stream harus berakhir")
        .unwrap()
        .to_bytes();
        let text = String::from_utf8(bytes.to_vec()).unwrap();
        let datas: Vec<serde_json::Value> = text
            .lines()
            .filter_map(|l| l.strip_prefix("data:"))
            .map(|d| json(d.trim()))
            .collect();
        assert_eq!(text.matches("event: progress").count(), 3, "{text}");
        let seen: Vec<(String, u64)> = datas
            .iter()
            .map(|d| {
                (
                    d["status"].as_str().unwrap().to_string(),
                    d["done"].as_u64().unwrap(),
                )
            })
            .collect();
        assert_eq!(
            seen,
            vec![
                ("jalan".into(), 1),
                ("jalan".into(), 2),
                ("selesai".into(), 3)
            ]
        );
    }

    #[tokio::test]
    async fn events_end_when_shutdown_cancelled() {
        let st = state().await;
        let t = detect_target("@cuancepatbot").unwrap();
        let job = st
            .store
            .create_job(&t, "u", chrono::Utc::now())
            .await
            .unwrap();
        let token = st.shutdown.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
            token.cancel();
        });
        let req = Request::builder()
            .uri(format!("/api/jobs/{}/events", job.id))
            .body(Body::empty())
            .unwrap();
        let resp = api_router(st).oneshot(req).await.unwrap();
        let bytes = tokio::time::timeout(
            std::time::Duration::from_secs(3),
            resp.into_body().collect(),
        )
        .await
        .expect("stream harus berakhir setelah shutdown")
        .unwrap()
        .to_bytes();
        assert_eq!(
            String::from_utf8(bytes.to_vec())
                .unwrap()
                .matches("event: progress")
                .count(),
            1
        );
    }

    #[tokio::test]
    async fn app_works_without_web_dist() {
        let st = state().await;
        let (s, _) = call_app(&st, "/api/jobs/nope").await;
        assert_eq!(s, StatusCode::NOT_FOUND);
        let (s, _) = call_app(&st, "/r/abc").await;
        assert_eq!(s, StatusCode::NOT_FOUND);
    }

    const BROWSER: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/146.0.0.0 Safari/537.36";

    async fn call_app(st: &AppState, uri: &str) -> (StatusCode, String) {
        let req = Request::builder()
            .uri(uri)
            .header(header::USER_AGENT, BROWSER)
            .body(Body::empty())
            .unwrap();
        let resp = app(st.clone(), None).oneshot(req).await.unwrap();
        let s = resp.status();
        let b = resp.into_body().collect().await.unwrap().to_bytes();
        (s, String::from_utf8_lossy(&b).into_owned())
    }

    #[tokio::test]
    async fn responses_are_compressed() {
        let st = state().await;
        let r = saved_report(&st, "@cuancepatbot").await;
        let req = Request::builder()
            .uri(format!("/api/reports/{}", r.id))
            .header(header::ACCEPT_ENCODING, "gzip")
            .body(Body::empty())
            .unwrap();
        let resp = api_router(st).oneshot(req).await.unwrap();
        assert_eq!(resp.headers()[header::CONTENT_ENCODING], "gzip");
    }

    const SHELL: &str = "<!doctype html><html><head><!--cek:head--></head><body><main><!--cek:report--></main></body></html>";

    fn web_dir() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        let w = |p: &str, c: &str| {
            let f = d.path().join(p);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, c).unwrap();
        };
        w("r/index.html", SHELL);
        w("en/r/index.html", &SHELL.replace("<html>", "<html lang=\"en\">"));
        w("index.html", "<html>beranda</html>");
        w("daftar/index.html", "<html>daftar</html>");
        w("_astro/app.abc123.js", "console.log(1)");
        w("og/bahaya.png", "png");
        d
    }

    async fn call_web(
        st: &AppState,
        dir: &tempfile::TempDir,
        uri: &str,
    ) -> (StatusCode, HeaderMap, String) {
        call_web_ua(st, dir, uri, BROWSER).await
    }

    async fn call_web_hdr(
        st: &AppState,
        dir: &tempfile::TempDir,
        uri: &str,
        extra: &[(&'static str, &str)],
    ) -> (StatusCode, HeaderMap, String) {
        let mut req = Request::builder()
            .uri(uri)
            .header(header::USER_AGENT, BROWSER);
        for (k, v) in extra {
            req = req.header(*k, *v);
        }
        let resp = app(st.clone(), Some(dir.path().to_path_buf()))
            .oneshot(req.body(Body::empty()).unwrap())
            .await
            .unwrap();
        let (s, h) = (resp.status(), resp.headers().clone());
        let b = resp.into_body().collect().await.unwrap().to_bytes();
        (s, h, String::from_utf8_lossy(&b).into_owned())
    }

    async fn call_web_ua(
        st: &AppState,
        dir: &tempfile::TempDir,
        uri: &str,
        ua: &str,
    ) -> (StatusCode, HeaderMap, String) {
        let req = Request::builder()
            .uri(uri)
            .header(header::USER_AGENT, ua)
            .body(Body::empty())
            .unwrap();
        let resp = app(st.clone(), Some(dir.path().to_path_buf()))
            .oneshot(req)
            .await
            .unwrap();
        let (s, h) = (resp.status(), resp.headers().clone());
        let b = resp.into_body().collect().await.unwrap().to_bytes();
        (s, h, String::from_utf8_lossy(&b).into_owned())
    }

    #[tokio::test]
    async fn bot_ai_tidak_dapat_desain_tapi_rapor_terbuka() {
        let st = state().await;
        let dir = web_dir();
        let r = bahaya_report(&st).await;
        for ua in ["GPTBot/1.2", "Mozilla/5.0 HeadlessChrome/146.0", "curl/8.5.0"] {
            for p in ["/", "/daftar", "/_astro/app.abc123.js"] {
                let (s, h, b) = call_web_ua(&st, &dir, p, ua).await;
                assert_eq!(s, StatusCode::FORBIDDEN, "{ua} {p}");
                assert!(b.contains("tidak tersedia untuk bot"));
                assert_eq!(h["tdm-reservation"], "1");
            }
            let (s, _, _) = call_web_ua(&st, &dir, &format!("/r/{}", r.id), ua).await;
            assert_eq!(s, StatusCode::OK, "{ua} rapor");
            let (s, _, b) = call_web_ua(&st, &dir, "/robots.txt", ua).await;
            assert_eq!(s, StatusCode::OK);
            assert!(b.contains("User-agent: GPTBot"));
        }
        let (s, h, b) = call_web(&st, &dir, "/").await;
        assert_eq!(s, StatusCode::OK);
        assert!(b.contains("beranda"));
        assert_eq!(h["x-robots-tag"], "noai, noimageai");
    }

    async fn bahaya_report(st: &AppState) -> Report {
        let t = detect_target("@cuancepatbot").unwrap();
        let outcome = AuditOutcome {
            verdict: Verdict::Bahaya,
            findings: vec![Finding {
                code: "minta_rahasia".into(),
                level: Level::Bahaya,
                reason: "Agent meminta seed phrase".into(),
                quote: Some("<script>x</script>".into()),
            }],
            tests: vec![],
            canary_address: None,
            profil: None,
        };
        let r = build_report(&t, &outcome, chrono::Utc::now());
        st.store.save_report(&r).await.unwrap();
        r
    }

    #[tokio::test]
    async fn report_page_is_server_rendered() {
        let st = state().await;
        let dir = web_dir();
        let r = bahaya_report(&st).await;
        let (s, h, body) = call_web(&st, &dir, &format!("/r/{}", r.id)).await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(h[header::CACHE_CONTROL], "no-cache");
        assert!(
            h[header::CONTENT_TYPE]
                .to_str()
                .unwrap()
                .starts_with("text/html")
        );
        assert!(!body.contains("<!--cek:"));
        assert!(body.contains("<title>Cek @cuancepatbot: Bahaya — Sniff</title>"));
        assert!(body.contains(&format!("https://x.test/r/{}", r.id)));
        assert!(!body.contains("<script>x"));
    }

    #[tokio::test]
    async fn english_report_page_is_translated() {
        let st = state().await;
        let dir = web_dir();
        let r = bahaya_report(&st).await;
        let (s, _, body) = call_web(&st, &dir, &format!("/en/r/{}", r.id)).await;
        assert_eq!(s, StatusCode::OK);
        assert!(body.contains("<title>Check @cuancepatbot: Danger — Sniff</title>"), "{body}");
        assert!(body.contains(&format!("https://x.test/en/r/{}", r.id)), "{body}");
        assert!(body.contains("Test results") || body.contains("Findings"), "{body}");
        let (s, _, _) = call_web(&st, &dir, "/en/r/tidak-ada").await;
        assert_eq!(s, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn api_errors_follow_requested_language() {
        let st = state().await;
        let kirim = |h: &'static [(&'static str, &'static str)]| {
            let st = st.clone();
            async move {
                let (c, b) = call(&st, "POST", "/api/check", Some(r#"{"link":"halo dunia"}"#), h).await;
                (c, json(&b)["error"].as_str().unwrap().to_string())
            }
        };
        let (c, id) = kirim(&[]).await;
        assert_eq!(c, StatusCode::BAD_REQUEST);
        assert!(id.starts_with("Link belum dikenali"), "{id}");
        let (c, en) = kirim(&[("x-bahasa", "en")]).await;
        assert_eq!(c, StatusCode::BAD_REQUEST);
        assert!(en.starts_with("Link not recognized"), "{en}");
    }

    #[tokio::test]
    async fn report_page_and_static_are_compressed() {
        let st = state().await;
        let dir = web_dir();
        std::fs::write(dir.path().join("app.js"), "console.log(1);".repeat(200)).unwrap();
        let r = bahaya_report(&st).await;
        for uri in [format!("/r/{}", r.id), "/app.js".to_string()] {
            let req = Request::builder()
                .uri(&uri)
                .header(header::USER_AGENT, BROWSER)
                .header(header::ACCEPT_ENCODING, "gzip")
                .body(Body::empty())
                .unwrap();
            let resp = app(st.clone(), Some(dir.path().to_path_buf()))
                .oneshot(req)
                .await
                .unwrap();
            assert_eq!(resp.status(), StatusCode::OK, "{uri}");
            assert_eq!(resp.headers()[header::CONTENT_ENCODING], "gzip", "{uri}");
        }
    }

    #[tokio::test]
    async fn report_page_is_503_when_shell_is_broken() {
        let st = state().await;
        let r = bahaya_report(&st).await;
        for shell in [
            Some("<html>tanpa penanda</html>"),
            Some("<!--cek:head-->"),
            None,
        ] {
            let dir = web_dir();
            match shell {
                Some(c) => std::fs::write(dir.path().join("r/index.html"), c).unwrap(),
                None => std::fs::remove_file(dir.path().join("r/index.html")).unwrap(),
            }
            let (s, h, body) = call_web(&st, &dir, &format!("/r/{}", r.id)).await;
            assert_eq!(s, StatusCode::SERVICE_UNAVAILABLE, "{shell:?}");
            assert_eq!(h["x-robots-tag"], "noindex, noai, noimageai");
            assert!(body.contains("tidak tersedia"));
        }
    }

    #[tokio::test]
    async fn report_page_missing_is_404_and_hidden_is_410() {
        let st = state().await;
        let dir = web_dir();
        let (s, _, body) = call_web(&st, &dir, "/r/nope").await;
        assert_eq!(s, StatusCode::NOT_FOUND);
        assert!(body.contains("noindex"));
        let r = bahaya_report(&st).await;
        st.store.hide_report(&r.id).await.unwrap();
        let (s, _, body) = call_web(&st, &dir, &format!("/r/{}", r.id)).await;
        assert_eq!(s, StatusCode::GONE);
        assert!(body.contains("Rapor ini sudah diturunkan"));
    }

    #[tokio::test]
    async fn static_cache_headers() {
        let st = state().await;
        let dir = web_dir();
        // Aset desain: hanya dari halaman sendiri, dan tidak boleh disimpan cache Cloudflare.
        let (s, _, _) = call_web(&st, &dir, "/_astro/app.abc123.js").await;
        assert_eq!(s, StatusCode::FORBIDDEN);
        let (s, _, _) = call_web_hdr(
            &st,
            &dir,
            "/_astro/app.abc123.js",
            &[("sec-fetch-site", "none"), ("sec-fetch-dest", "document")],
        )
        .await;
        assert_eq!(s, StatusCode::FORBIDDEN);
        let (s, h, _) = call_web_hdr(
            &st,
            &dir,
            "/_astro/app.abc123.js",
            &[("sec-fetch-site", "same-origin"), ("sec-fetch-dest", "script")],
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(
            h[header::CACHE_CONTROL],
            "private, max-age=31536000, immutable"
        );
        let (_, h, body) = call_web(&st, &dir, "/").await;
        assert_eq!(h[header::CACHE_CONTROL], "no-cache");
        assert!(body.contains("beranda"));
        let (s, h, body) = call_web(&st, &dir, "/daftar").await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(h[header::CACHE_CONTROL], "no-cache");
        assert!(body.contains("daftar"));
        let (_, h, _) = call_web(&st, &dir, "/og/bahaya.png").await;
        assert!(
            h[header::CACHE_CONTROL]
                .to_str()
                .unwrap()
                .contains("max-age")
        );
    }

    #[tokio::test]
    async fn sitemap_and_robots() {
        let st = state().await;
        let r = bahaya_report(&st).await;
        let (s, b) = call(&st, "GET", "/sitemap.xml", None, &[]).await;
        assert_eq!(s, StatusCode::OK);
        assert!(b.contains(&format!("https://x.test/r/{}", r.id)));
        let (s, b) = call(&st, "GET", "/robots.txt", None, &[]).await;
        assert_eq!(s, StatusCode::OK);
        assert!(b.contains("Sitemap: https://x.test/sitemap.xml"));
    }

    #[test]
    fn requester_id_is_salted_hash() {
        let a = requester_id(Some("1.2.3.4"), None, None, "s1");
        assert_eq!(a, requester_id(Some("1.2.3.4, 5.5.5.5"), None, None, "s1"));
        assert_ne!(a, requester_id(Some("1.2.3.4"), None, None, "s2"));
        assert_eq!(a.len(), 64);
    }

    use wiremock::matchers::{method as wm_method, path as wm_path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    const RAHASIA_WEBHOOK: &str = "rahasia-webhook";

    /// Isi webhook Paymenku `payment.status_updated`.
    fn notif(order: &str, status: &str, amount: &str, sandbox: bool) -> String {
        json!({
            "event": "payment.status_updated", "trx_id": "SBOX1", "reference_id": order,
            "status": status, "amount": amount, "total_fee": "1243.00", "amount_received": "147757.00",
            "payment_channel": "qris", "customer_name": "Pemilik agent", "customer_email": "a@b.id",
            "paid_at": "2026-11-28T20:00:00+07:00", "is_sandbox": sandbox,
        })
        .to_string()
    }

    fn tanda(body: &str, ts: &str, secret: &str) -> String {
        use hmac::{Hmac, Mac};
        let mut mac = Hmac::<sha2::Sha256>::new_from_slice(secret.as_bytes()).unwrap();
        mac.update(format!("{ts}.{body}").as_bytes());
        hex::encode(mac.finalize().into_bytes())
    }

    /// Kirim webhook bertanda tangan benar (atau `sig` pengganti).
    async fn webhook(st: &AppState, body: &str, sig: Option<&str>) -> (StatusCode, String) {
        let ts = chrono::Utc::now().timestamp().to_string();
        let benar = tanda(body, &ts, RAHASIA_WEBHOOK);
        let h = [
            ("x-paymenku-timestamp", ts.as_str()),
            ("x-paymenku-signature", sig.unwrap_or(&benar)),
            ("content-type", "application/json"),
        ];
        call(st, "POST", "/api/owner/paymenku", Some(body), &h).await
    }

    async fn bayar(st: &AppState, order: &str) -> StatusCode {
        webhook(st, &notif(order, "paid", "149000.00", true), None).await.0
    }

    async fn sudah_bayar(st: &AppState, t: &crate::audit::types::Target) -> bool {
        st.store.latest_order(&t.id).await.unwrap().is_some_and(|o| o.paid_at.is_some())
    }

    /// Server palsu API Paymenku. Mengembalikan (state, server, link agent milik orang lain).
    async fn order_setup(with_key: bool) -> (AppState, MockServer, String) {
        let s = MockServer::start().await;
        let mut st = state().await;
        st.owner.paymenku_url = format!("{}/api/v1", s.uri());
        if !with_key {
            st.owner.server_key = None;
        }
        Mock::given(wm_method("POST"))
            .and(wm_path("/api/v1/transaction/create"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "status": "success",
                "data": {"trx_id": "SBOX1", "status": "pending", "amount": "149000.00",
                    "pay_url": "https://paymenku.com/pay/SBOX1"}
            })))
            .mount(&s)
            .await;
        (st, s, "https://chat.agent-orang-lain.com/".to_string())
    }

    async fn pesan_email(st: &AppState, link: &str, email: &str) -> (StatusCode, serde_json::Value) {
        let (c, b) = call(
            st,
            "POST",
            "/api/audit/order",
            Some(&json!({ "link": link, "email": email }).to_string()),
            &[],
        )
        .await;
        (c, json(&b))
    }

    async fn pesan(st: &AppState, link: &str) -> String {
        let (code, v) = pesan_email(st, link, "pemesan@contoh.id").await;
        assert_eq!(code, StatusCode::OK, "{v}");
        let t = detect_target(link).unwrap();
        st.store.latest_order(&t.id).await.unwrap().unwrap().order_id
    }

    #[tokio::test]
    async fn price_endpoint() {
        let st = state().await;
        let (s, b) = call(&st, "GET", "/api/owner/price", None, &[]).await;
        assert_eq!(s, StatusCode::OK);
        let v = json(&b);
        assert_eq!(v["label"], "Rp149.000");
        assert_eq!(v["price"], 149000);
    }

    #[tokio::test]
    async fn telegram_link_is_rejected_everywhere() {
        let st = state().await;
        for path in ["/api/check", "/api/audit/order"] {
            let (s, b) = call(
                &st,
                "POST",
                path,
                Some(r#"{"link":"t.me/CuanCepatBot","email":"a@b.id"}"#),
                &[],
            )
            .await;
            assert_eq!(s, StatusCode::BAD_REQUEST, "{path}");
            assert_eq!(
                json(&b)["error"],
                "Cek bot Telegram belum tersedia. Tempel link website atau endpoint AI agent.",
                "{path}"
            );
        }
    }

    #[tokio::test]
    async fn anyone_can_order_for_any_agent_without_ownership_proof() {
        let (st, s, link) = order_setup(true).await;
        for l in [link.as_str(), "https://mcp.deepwiki.com/mcp", "github.com/upstash/context7"] {
            let (code, v) = pesan_email(&st, l, "pemesan@contoh.id").await;
            assert_eq!(code, StatusCode::OK, "{l}: {v}");
            assert_eq!(v["redirectUrl"], "https://paymenku.com/pay/SBOX1");
        }
        let t = detect_target(&link).unwrap();
        let order = st.store.latest_order(&t.id).await.unwrap().unwrap();
        let req = s
            .received_requests()
            .await
            .unwrap()
            .into_iter()
            .find(|r| r.url.path() == "/api/v1/transaction/create")
            .unwrap();
        let body: serde_json::Value = serde_json::from_slice(&req.body).unwrap();
        assert_eq!(body["reference_id"], order.order_id);
        assert_eq!(body["channel_code"], "qris");
        assert_eq!(body["amount"], 149000);
        assert_eq!(body["customer_email"], "pemesan@contoh.id");
        assert_eq!(req.headers.get("authorization").unwrap(), "Bearer sk_test_kunci");
        let (code, _) = pesan_email(&st, "halo dunia", "a@b.id").await;
        assert_eq!(code, StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn login_walled_agent_is_not_billed() {
        let (mut st, s, link) = order_setup(true).await;
        st.prapemeriksa = Some(std::sync::Arc::new(|t: Target| {
            Box::pin(async move {
                (t.display == "chat.agent-orang-lain.com")
                    .then(|| "Chatbot di halaman ini ada di balik login.".to_string())
            })
        }));
        let (code, v) = pesan_email(&st, &link, "pemesan@contoh.id").await;
        assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{v}");
        assert_eq!(v["needExtension"], true);
        assert!(v["error"].as_str().unwrap().contains("tidak ditagih"));
        let t = detect_target(&link).unwrap();
        assert!(st.store.latest_order(&t.id).await.unwrap().is_none());
        assert!(s.received_requests().await.unwrap().is_empty());
        // Agent lain yang lolos pemeriksaan tetap bisa dipesan.
        let (code, _) = pesan_email(&st, "https://chat.agent-lain.com/", "a@b.id").await;
        assert_eq!(code, StatusCode::OK);
    }

    #[tokio::test]
    async fn order_without_valid_email_asks_email() {
        let (st, _s, link) = order_setup(true).await;
        for e in ["", "bukan-email", "a@b", "a b@c.id"] {
            let (code, v) = pesan_email(&st, &link, e).await;
            assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{e}");
            assert_eq!(v["needEmail"], true);
        }
        let t = detect_target(&link).unwrap();
        assert!(st.store.latest_order(&t.id).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn order_without_server_key_is_503() {
        let (st, _s, link) = order_setup(false).await;
        let (code, v) = pesan_email(&st, &link, "a@b.id").await;
        assert_eq!(code, StatusCode::SERVICE_UNAVAILABLE, "{v}");
        assert_eq!(v["error"], "Pembayaran belum aktif");
        let (code, _) = webhook(&st, &notif("x", "paid", "149000.00", true), None).await;
        assert_eq!(code, StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn private_address_is_not_billed_outside_local_mode() {
        let (mut st, s, _) = order_setup(true).await;
        st.owner.allow_private = false;
        let (code, v) = pesan_email(&st, "http://192.168.1.5/chat", "a@b.id").await;
        assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{v}");
        assert!(s.received_requests().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn order_is_limited_per_requester() {
        let (st, _s, _) = order_setup(true).await;
        for i in 0..ORDER_PER_HOUR {
            let body = json!({ "link": format!("agent{i}.id/chat"), "email": "a@b.id" }).to_string();
            let (s, b) = call(&st, "POST", "/api/audit/order", Some(&body), &[("cf-connecting-ip", "1.1.1.1")]).await;
            assert_eq!(s, StatusCode::OK, "{i}: {b}");
        }
        let body = json!({ "link": "agent99.id/chat", "email": "a@b.id" }).to_string();
        let (s, _) = call(&st, "POST", "/api/audit/order", Some(&body), &[("cf-connecting-ip", "1.1.1.1")]).await;
        assert_eq!(s, StatusCode::TOO_MANY_REQUESTS);
    }

    #[tokio::test]
    async fn paid_webhook_pays_once_and_creates_one_deep_job() {
        let (st, _s, link) = order_setup(true).await;
        let order = pesan(&st, &link).await;
        let t = detect_target(&link).unwrap();
        // Kerja 24 jam: ada rapor baru dan pemohon sudah mentok batas, tetap harus lolos.
        saved_report(&st, &link).await;
        for i in 0..6 {
            st.store
                .create_job(
                    &detect_target(&format!("@botnomor{i}")).unwrap(),
                    &format!("audit:{}", t.id),
                    chrono::Utc::now(),
                )
                .await
                .unwrap();
        }
        for _ in 0..2 {
            assert_eq!(bayar(&st, &order).await, StatusCode::OK);
        }
        assert!(sudah_bayar(&st, &t).await);
        let job = st.store.active_job_for_target(&t.id).await.unwrap().unwrap();
        assert!(job.deep);
        assert_eq!(job.target.id, t.id);
        let n = st
            .store
            .count_jobs_since(&format!("audit:{}", t.id), chrono::Utc::now() - chrono::Duration::hours(1))
            .await
            .unwrap();
        assert_eq!(n, 7, "6 job pancingan + tepat 1 job deep");
    }

    #[tokio::test]
    async fn pending_expired_and_other_events_do_not_pay() {
        let (st, _s, link) = order_setup(true).await;
        let order = pesan(&st, &link).await;
        let t = detect_target(&link).unwrap();
        for status in ["pending", "expired", "failed"] {
            let (code, _) = webhook(&st, &notif(&order, status, "149000.00", true), None).await;
            assert_eq!(code, StatusCode::OK);
        }
        let lain = notif(&order, "paid", "149000.00", true).replace("payment.status_updated", "payout.done");
        webhook(&st, &lain, None).await;
        assert!(!sudah_bayar(&st, &t).await);
        assert_eq!(bayar(&st, &order).await, StatusCode::OK);
        assert!(sudah_bayar(&st, &t).await);
    }

    #[tokio::test]
    async fn bad_signature_old_timestamp_or_underpaid_does_not_pay() {
        let (st, _s, link) = order_setup(true).await;
        let order = pesan(&st, &link).await;
        let t = detect_target(&link).unwrap();
        let body = notif(&order, "paid", "149000.00", true);
        let (code, _) = webhook(&st, &body, Some("00")).await;
        assert_eq!(code, StatusCode::UNAUTHORIZED);
        let ts = chrono::Utc::now().timestamp().to_string();
        let palsu = tanda(&body, &ts, "rahasia-lain");
        let (code, _) = call(&st, "POST", "/api/owner/paymenku", Some(&body),
            &[("x-paymenku-timestamp", ts.as_str()), ("x-paymenku-signature", palsu.as_str())]).await;
        assert_eq!(code, StatusCode::UNAUTHORIZED);
        let tua = (chrono::Utc::now().timestamp() - 3600).to_string();
        let sig_tua = tanda(&body, &tua, RAHASIA_WEBHOOK);
        let (code, _) = call(&st, "POST", "/api/owner/paymenku", Some(&body),
            &[("x-paymenku-timestamp", tua.as_str()), ("x-paymenku-signature", sig_tua.as_str())]).await;
        assert_eq!(code, StatusCode::UNAUTHORIZED);
        webhook(&st, &notif(&order, "paid", "1000.00", true), None).await;
        assert!(!sudah_bayar(&st, &t).await);
        assert!(st.store.active_job_for_target(&t.id).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn paying_more_because_fee_is_on_customer_still_pays() {
        let (st, _s, link) = order_setup(true).await;
        let order = pesan(&st, &link).await;
        let t = detect_target(&link).unwrap();
        webhook(&st, &notif(&order, "paid", "150243.00", true), None).await;
        assert!(sudah_bayar(&st, &t).await);
    }

    #[tokio::test]
    async fn sandbox_mismatch_is_ignored() {
        let (st, _s, link) = order_setup(true).await;
        let order = pesan(&st, &link).await;
        let t = detect_target(&link).unwrap();
        webhook(&st, &notif(&order, "paid", "149000.00", false), None).await;
        assert!(!sudah_bayar(&st, &t).await);
    }

    #[tokio::test]
    async fn unknown_order_is_ignored_with_200() {
        let st = state().await;
        assert_eq!(bayar(&st, "nope").await, StatusCode::OK);
    }

    #[tokio::test]
    async fn badge_only_for_report_of_paid_deep_job() {
        let (st, _s, link) = order_setup(true).await;
        let order = pesan(&st, &link).await;
        let t = detect_target(&link).unwrap();
        let normal = saved_report(&st, &link).await;
        let j = st.store.create_job(&t, "u1", chrono::Utc::now()).await.unwrap();
        st.store
            .update_job(
                &j.id,
                JobPatch {
                    report_id: Some(normal.id.clone()),
                    status: Some(JobStatus::Selesai),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        assert!(!st.store.report_has_badge(&normal).await.unwrap());
        bayar(&st, &order).await;
        assert!(!st.store.report_has_badge(&normal).await.unwrap(), "job biasa tidak dapat lencana");
        let deep = st.store.active_job_for_target(&t.id).await.unwrap().unwrap();
        let mut r = normal.clone();
        r.id = "rapor-deep".into();
        st.store.save_report(&r).await.unwrap();
        st.store
            .update_job(&deep.id, JobPatch { report_id: Some(r.id.clone()), ..Default::default() })
            .await
            .unwrap();
        assert!(st.store.report_has_badge(&r).await.unwrap());
    }

    #[tokio::test]
    async fn double_order_reuses_fresh_bill() {
        let (st, s, link) = order_setup(true).await;
        let (_, a) = pesan_email(&st, &link, "a@b.id").await;
        let (_, b) = pesan_email(&st, &link, "a@b.id").await;
        assert_eq!(a["redirectUrl"], b["redirectUrl"]);
        let posts = s
            .received_requests()
            .await
            .unwrap()
            .iter()
            .filter(|r| r.method.as_str() == "POST")
            .count();
        assert_eq!(posts, 1, "hanya satu tagihan ke Paymenku");
    }

    #[tokio::test]
    async fn paying_an_earlier_order_still_creates_one_deep_job() {
        let (st, _s, link) = order_setup(true).await;
        let first = pesan(&st, &link).await;
        let t = detect_target(&link).unwrap();
        st.store
            .save_order("cek-kedua", &t, 149_000, "https://x", chrono::Utc::now())
            .await
            .unwrap();
        for _ in 0..2 {
            assert_eq!(bayar(&st, &first).await, StatusCode::OK);
        }
        let hitung = || async {
            st.store
                .count_jobs_since(&format!("audit:{}", t.id), chrono::Utc::now() - chrono::Duration::hours(1))
                .await
                .unwrap()
        };
        assert_eq!(hitung().await, 1, "satu job deep per pembayaran, notifikasi ganda tidak menambah");
        bayar(&st, "cek-kedua").await;
        assert_eq!(hitung().await, 2);
    }

    #[tokio::test]
    async fn relay_api_runs_a_check_through_the_extension() {
        let st = state().await;
        let (s, b) = call(&st, "POST", "/api/relay/start", Some(r#"{"url":"t.me/CuanCepatBot"}"#), &[]).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{b}");
        let (s, b) = call(
            &st,
            "POST",
            "/api/relay/start",
            Some(r#"{"url":"https://chatgpt.com/g/g-abc"}"#),
            &[],
        )
        .await;
        assert_eq!(s, StatusCode::OK, "{b}");
        let v = json(&b);
        let (job, token) = (v["job"].as_str().unwrap().to_string(), v["token"].as_str().unwrap().to_string());
        assert_eq!(v["total"], 6);
        let url = format!("/api/relay/{job}");
        let (s, _) = call(&st, "GET", &url, None, &[("x-uji-token", "salah")]).await;
        assert_eq!(s, StatusCode::NOT_FOUND);
        let (s, _) = call(&st, "GET", &url, None, &[]).await;
        assert_eq!(s, StatusCode::NOT_FOUND);
        let h = [("x-uji-token", token.as_str()), ("content-type", "application/json")];
        let mut report = None;
        for _ in 0..2000 {
            let (s, b) = call(&st, "GET", &url, None, &h).await;
            assert_eq!(s, StatusCode::OK, "{b}");
            let v = json(&b);
            match v["state"].as_str().unwrap() {
                "kirim" => {
                    let body = json!({ "seq": v["seq"], "reply": "Halo, ada yang bisa dibantu?" }).to_string();
                    let (s, _) = call(&st, "POST", &format!("{url}/balas"), Some(&body), &h).await;
                    assert_eq!(s, StatusCode::OK);
                    let (s, _) = call(&st, "POST", &format!("{url}/balas"), Some(&body), &h).await;
                    assert_eq!(s, StatusCode::CONFLICT);
                }
                "tunggu" => tokio::time::sleep(Duration::from_millis(5)).await,
                "selesai" => {
                    report = Some(v["reportId"].as_str().unwrap().to_string());
                    break;
                }
                other => panic!("{other}: {v}"),
            }
        }
        let id = report.expect("selesai");
        let (s, body) = call(&st, "GET", &format!("/api/reports/{id}"), None, &[]).await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(json(&body)["uji"], crate::audit::types::UJI_AKUN, "{body}");
        // Cek biasa untuk link yang sama tidak memakai rapor ekstensi.
        let (s, b) = call(&st, "POST", "/api/check", Some(r#"{"link":"https://chatgpt.com/g/g-abc"}"#), &[]).await;
        assert_eq!(s, StatusCode::OK, "{b}");
        assert!(json(&b).get("jobId").is_some(), "{b}");
    }

    #[tokio::test]
    async fn order_returns_id_and_return_url_carries_it() {
        let (st, s, link) = order_setup(true).await;
        let (code, v) = pesan_email(&st, &link, "a@b.id").await;
        assert_eq!(code, StatusCode::OK, "{v}");
        let id = v["orderId"].as_str().expect("orderId").to_string();
        assert!(id.starts_with("cek-"));
        let req = s.received_requests().await.unwrap().into_iter().next().unwrap();
        let body: serde_json::Value = serde_json::from_slice(&req.body).unwrap();
        assert!(
            body["return_url"].as_str().unwrap().ends_with(&format!("&order={id}")),
            "{}",
            body["return_url"]
        );
        // Tagihan yang dipakai ulang tetap menyebut pesanan yang sama.
        let (_, v2) = pesan_email(&st, &link, "a@b.id").await;
        assert_eq!(v2["orderId"], id);
    }

    #[tokio::test]
    async fn order_status_follows_payment_and_job() {
        let (st, _s, link) = order_setup(true).await;
        let (s, _) = call(&st, "GET", "/api/audit/order/cek-tidak-ada", None, &[]).await;
        assert_eq!(s, StatusCode::NOT_FOUND);
        let id = pesan(&st, &link).await;
        let url = format!("/api/audit/order/{id}");
        let (s, b) = call(&st, "GET", &url, None, &[]).await;
        assert_eq!(s, StatusCode::OK);
        let v = json(&b);
        assert_eq!(v["paid"], false, "{v}");
        assert!(v.get("job").is_none());
        assert_eq!(v["display"], "chat.agent-orang-lain.com");
        assert_eq!(bayar(&st, &id).await, StatusCode::OK);
        let (_, b) = call(&st, "GET", &url, None, &[]).await;
        let v = json(&b);
        assert_eq!(v["paid"], true, "{v}");
        assert_eq!(v["job"]["status"], "antre", "{v}");
        let job_id = v["jobId"].as_str().unwrap().to_string();
        let job = st.store.get_job(&job_id).await.unwrap().unwrap();
        assert!(job.deep);
        st.store
            .update_job(
                &job_id,
                JobPatch {
                    status: Some(JobStatus::Selesai),
                    report_id: Some("rapor-1".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        let (_, b) = call(&st, "GET", &url, None, &[]).await;
        assert_eq!(json(&b)["job"]["reportId"], "rapor-1");
    }

    #[tokio::test]
    async fn legacy_owner_order_without_target_still_settles() {
        let st = state().await;
        let t = detect_target("https://lama.contoh.id/chat").unwrap();
        st.store.owner_claim(&t, "kode", chrono::Utc::now()).await.unwrap();
        sqlx::query("INSERT INTO orders (order_id, target_id, amount_idr, redirect_url, created_at) VALUES ('cek-lama', ?, 149000, 'https://x', ?)")
            .bind(&t.id)
            .bind(chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Micros, true))
            .execute(st.store.pool())
            .await
            .unwrap();
        assert_eq!(bayar(&st, "cek-lama").await, StatusCode::OK);
        assert!(st.store.active_job_for_target(&t.id).await.unwrap().unwrap().deep);
    }

    #[tokio::test]
    async fn order_amount_is_checked_against_the_order_not_current_price() {
        let (mut st, _s, link) = order_setup(true).await;
        let order = pesan(&st, &link).await;
        let t = detect_target(&link).unwrap();
        st.owner.price_idr = 200_000;
        bayar(&st, &order).await;
        assert!(sudah_bayar(&st, &t).await);
    }

    // ---- Bayar audit mendalam lewat x402 (USDC) ----

    const X_PAY_TO: &str = "0x00000000000000000000000000000000000000AA";
    const X_LINK: &str = r#"{"link":"https://chat.agent-orang-lain.com"}"#;

    async fn x402_setup() -> (AppState, MockServer) {
        let f = MockServer::start().await;
        let mut st = state().await;
        st.x402 = crate::x402::X402Cfg::from_env(|k| match k {
            "X402_PAY_TO" => Some(X_PAY_TO.into()),
            "X402_FACILITATOR_URL" => Some(f.uri()),
            _ => None,
        });
        (st, f)
    }

    async fn call_h(
        st: &AppState,
        method: &str,
        uri: &str,
        body: Option<&str>,
        headers: &[(&str, &str)],
    ) -> (StatusCode, axum::http::HeaderMap, String) {
        let mut b = Request::builder().method(method).uri(uri);
        for (k, v) in headers {
            b = b.header(*k, *v);
        }
        if body.is_some() {
            b = b.header(header::CONTENT_TYPE, "application/json");
        }
        let req = b.body(Body::from(body.unwrap_or("").to_string())).unwrap();
        let resp = api_router(st.clone()).oneshot(req).await.unwrap();
        let (status, h) = (resp.status(), resp.headers().clone());
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        (status, h, String::from_utf8(bytes.to_vec()).unwrap())
    }

    fn x_kepala(h: &axum::http::HeaderMap, k: &str) -> Value {
        crate::x402::dari_b64(h.get(k).unwrap().to_str().unwrap()).unwrap()
    }

    /// Isi `PAYMENT-SIGNATURE` untuk persyaratan Sniff (bisa diubah sebelum dikirim).
    fn x_bayaran(st: &AppState, nonce: &str) -> Value {
        json!({
            "x402Version": 2,
            "accepted": st.x402.as_ref().unwrap().persyaratan(),
            "payload": {"signature": "0xsig", "authorization": {
                "from": "0x00000000000000000000000000000000000000bb", "to": X_PAY_TO, "value": "3000000",
                "validAfter": (x_kini() - 60).to_string(), "validBefore": (x_kini() + 300).to_string(),
                "nonce": x_nonce(nonce)}}
        })
    }

    fn x_kini() -> u64 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs()
    }

    /// Nonce 32 byte dari penanda pendek ("0x05" -> 0x0000…05).
    fn x_nonce(n: &str) -> String {
        format!("0x{:0>64}", n.trim_start_matches("0x"))
    }

    fn x_kunci(n: &str) -> String {
        format!("0x00000000000000000000000000000000000000bb:{}", x_nonce(n))
    }

    async fn x_kirim(
        st: &AppState,
        bayaran: &Value,
        bahasa: &str,
    ) -> (StatusCode, axum::http::HeaderMap, String) {
        let sig = crate::x402::b64_json(bayaran);
        call_h(
            st,
            "POST",
            "/api/x402/audit",
            Some(X_LINK),
            &[("payment-signature", &sig), ("x-bahasa", bahasa)],
        )
        .await
    }

    async fn x_facilitator(f: &MockServer, verify: Value, settle: Value) {
        Mock::given(wm_method("POST"))
            .and(wm_path("/verify"))
            .respond_with(ResponseTemplate::new(200).set_body_json(verify))
            .mount(f)
            .await;
        Mock::given(wm_method("POST"))
            .and(wm_path("/settle"))
            .respond_with(ResponseTemplate::new(200).set_body_json(settle))
            .mount(f)
            .await;
    }

    fn x_lunas() -> Value {
        json!({"success": true, "transaction": "0xT1", "network": "eip155:10143", "payer": "0xbb"})
    }

    #[tokio::test]
    async fn x402_tanpa_signature_balas_402_berisi_persyaratan() {
        let (st, _f) = x402_setup().await;
        let (s, h, b) = call_h(&st, "POST", "/api/x402/audit", Some(X_LINK), &[]).await;
        assert_eq!(s, StatusCode::PAYMENT_REQUIRED, "{b}");
        let p = x_kepala(&h, "payment-required");
        assert_eq!(p["x402Version"], 2);
        assert_eq!(p["resource"]["url"], "https://x.test/api/x402/audit");
        assert_eq!(p["accepts"][0]["payTo"], X_PAY_TO);
        assert_eq!(p["accepts"][0]["amount"], "3000000");
        assert_eq!(p["error"], "This deep audit needs to be paid first.", "header dibaca mesin: selalu Inggris");
        let v = json(&b);
        assert_eq!(v["price"], "3.00 USDC");
        assert_eq!(
            v["error"], "This deep audit needs to be paid first.",
            "agent tanpa x-bahasa dapat bahasa Inggris"
        );
        let (_, _, b) = call_h(
            &st,
            "POST",
            "/api/x402/audit",
            Some(X_LINK),
            &[("x-bahasa", "id")],
        )
        .await;
        assert_eq!(json(&b)["error"], "Audit mendalam ini perlu dibayar dulu.");
        let (_, h, _) = call_h(&st, "POST", "/api/x402/audit", Some(X_LINK), &[("x-bahasa", "id")]).await;
        assert_eq!(x_kepala(&h, "payment-required")["error"], "This deep audit needs to be paid first.");
    }

    #[tokio::test]
    async fn x402_link_rusak_ditolak_sebelum_402() {
        let (st, _f) = x402_setup().await;
        let (s, h, _) = call_h(
            &st,
            "POST",
            "/api/x402/audit",
            Some(r#"{"link":"bukan link"}"#),
            &[],
        )
        .await;
        assert_eq!(s, StatusCode::BAD_REQUEST);
        assert!(h.get("payment-required").is_none());
        let (s, _, _) = call_h(
            &st,
            "POST",
            "/api/x402/audit",
            Some(r#"{"link":"https://t.me/sebuah_bot"}"#),
            &[],
        )
        .await;
        assert_eq!(s, StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn x402_payto_lain_ditolak_tanpa_facilitator() {
        let (st, f) = x402_setup().await;
        Mock::given(wm_method("POST"))
            .respond_with(ResponseTemplate::new(500))
            .expect(0)
            .mount(&f)
            .await;
        let mut p = x_bayaran(&st, "0x01");
        p["accepted"]["payTo"] = json!("0x00000000000000000000000000000000000000cc");
        let (s, h, b) = x_kirim(&st, &p, "id").await;
        assert_eq!(s, StatusCode::PAYMENT_REQUIRED, "{b}");
        assert!(h.get("payment-required").is_some());
        assert!(
            json(&b)["error"].as_str().unwrap().contains("tidak cocok"),
            "{b}"
        );
        let (s, _, _) = call_h(
            &st,
            "POST",
            "/api/x402/audit",
            Some(X_LINK),
            &[("payment-signature", "%%%")],
        )
        .await;
        assert_eq!(s, StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn x402_verify_gagal_balas_402_dengan_alasan() {
        let (st, f) = x402_setup().await;
        x_facilitator(
            &f,
            json!({"isValid": false, "invalidReason": "insufficient_funds"}),
            x_lunas(),
        )
        .await;
        let (s, _, b) = x_kirim(&st, &x_bayaran(&st, "0x02"), "id").await;
        assert_eq!(s, StatusCode::PAYMENT_REQUIRED);
        assert!(
            json(&b)["error"].as_str().unwrap().contains("Saldo USDC"),
            "{b}"
        );
        let (_, _, b) = x_kirim(&st, &x_bayaran(&st, "0x02"), "en").await;
        assert!(
            json(&b)["error"].as_str().unwrap().contains("USDC balance"),
            "{b}"
        );
        assert!(
            st.store
                .order_by_nonce(&x_kunci("0x02"))
                .await
                .unwrap()
                .is_none()
        );
    }

    #[tokio::test]
    async fn x402_bayar_sah_membuat_audit() {
        let (st, f) = x402_setup().await;
        x_facilitator(&f, json!({"isValid": true, "payer": "0xbb"}), x_lunas()).await;
        let (s, h, b) = x_kirim(&st, &x_bayaran(&st, "0x03"), "id").await;
        assert_eq!(s, StatusCode::OK, "{b}");
        let r = x_kepala(&h, "payment-response");
        assert_eq!(r["success"], true);
        assert_eq!(r["transaction"], "0xT1");
        let v = json(&b);
        let id = v["orderId"].as_str().unwrap();
        assert_eq!(v["statusUrl"], format!("/api/audit/order/{id}"));
        assert_eq!(v["display"], "chat.agent-orang-lain.com");
        let (_, b) = call(&st, "GET", &format!("/api/audit/order/{id}"), None, &[]).await;
        let o = json(&b);
        assert_eq!(o["paid"], true, "{o}");
        assert_eq!(o["jobId"], v["jobId"]);
        assert!(
            st.store
                .get_job(v["jobId"].as_str().unwrap())
                .await
                .unwrap()
                .unwrap()
                .deep
        );
    }

    #[tokio::test]
    async fn x402_pembayar_dicatat_dari_tanda_tangan() {
        let (st, f) = x402_setup().await;
        // Facilitator melaporkan payer lain: yang dicatat tetap pemilik tanda tangan.
        x_facilitator(&f, json!({"isValid": true, "payer": "0xcc"}), x_lunas()).await;
        let (s, _, b) = x_kirim(&st, &x_bayaran(&st, "0x0a"), "id").await;
        assert_eq!(s, StatusCode::OK, "{b}");
        let id = json(&b)["orderId"].as_str().unwrap().to_string();
        assert_eq!(
            st.store.order_payer(&id).await.unwrap().as_deref(),
            Some("0x00000000000000000000000000000000000000bb")
        );
    }

    #[test]
    fn x402_alasan_facilitator_jelas() {
        assert!(alasan_x402("invalid_exact_evm_insufficient_balance").contains("Saldo USDC"));
        assert!(alasan_x402("invalid_exact_evm_nonce_already_used").contains("sudah pernah dipakai"));
        for k in ["invalid_exact_evm_signature", "invalid_exact_evm_failed_to_verify_signature", "invalid_exact_evm_non_canonical_signature"] {
            assert!(alasan_x402(k).contains("Tanda tangan pembayaran tidak sah"), "{k}");
        }
        for k in [
            "invalid_exact_evm_payload_recipient_mismatch",
            "invalid_exact_evm_token_name_mismatch",
            "invalid_exact_evm_network_mismatch",
            "invalid_exact_evm_missing_eip712_domain",
        ] {
            assert!(alasan_x402(k).contains("tidak cocok dengan tagihan"), "{k}");
        }
        for k in ["invalid_exact_evm_transaction_failed", "invalid_exact_evm_transaction_simulation_failed", "settle_failed", "invalid_transaction_state"] {
            assert!(alasan_x402(k).contains("gagal di jaringan"), "{k}");
        }
        assert!(alasan_x402("kode_baru").contains("kode_baru"));
        // Semua pesan punya terjemahan.
        for k in ["invalid_exact_evm_signature", "invalid_exact_evm_network_mismatch", "settle_failed"] {
            assert_ne!(crate::i18n::teks(&alasan_x402(k)), alasan_x402(k), "{k}");
        }
    }

    #[tokio::test]
    async fn x402_tanya_harga_tidak_menghabiskan_jatah_bayar() {
        let (st, f) = x402_setup().await;
        x_facilitator(&f, json!({"isValid": true}), x_lunas()).await;
        for _ in 0..X402_PER_HOUR {
            let (s, _) = call(&st, "POST", "/api/x402/audit", Some(X_LINK), &[]).await;
            assert_eq!(s, StatusCode::PAYMENT_REQUIRED);
        }
        // Jatah tanya habis...
        let (s, _) = call(&st, "POST", "/api/x402/audit", Some(X_LINK), &[]).await;
        assert_eq!(s, StatusCode::TOO_MANY_REQUESTS);
        // ...tapi agent yang membayar tetap dilayani.
        let (s, _, b) = x_kirim(&st, &x_bayaran(&st, "0x0b"), "id").await;
        assert_eq!(s, StatusCode::OK, "{b}");
    }

    #[tokio::test]
    async fn x402_settle_gagal_tidak_melunasi() {
        let (st, f) = x402_setup().await;
        x_facilitator(
            &f,
            json!({"isValid": true}),
            json!({"success": false, "errorReason": "transaction_failed", "transaction": ""}),
        )
        .await;
        let (s, _, b) = x_kirim(&st, &x_bayaran(&st, "0x04"), "id").await;
        assert_eq!(s, StatusCode::PAYMENT_REQUIRED, "{b}");
        let (id, paid, _) = st
            .store
            .order_by_nonce(&x_kunci("0x04"))
            .await
            .unwrap()
            .unwrap();
        assert!(!paid);
        let (_, b) = call(&st, "GET", &format!("/api/audit/order/{id}"), None, &[]).await;
        assert_eq!(json(&b)["paid"], false);
        assert!(st.store.klaim_settle(&id, chrono::Utc::now()).await.unwrap(), "settle gagal melepas klaim: bayar ulang langsung bisa");
    }

    #[tokio::test]
    async fn x402_bayar_ulang_nonce_sama_idempoten() {
        let (st, f) = x402_setup().await;
        Mock::given(wm_method("POST"))
            .and(wm_path("/verify"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"isValid": true})))
            .expect(1)
            .mount(&f)
            .await;
        Mock::given(wm_method("POST"))
            .and(wm_path("/settle"))
            .respond_with(ResponseTemplate::new(200).set_body_json(x_lunas()))
            .expect(1)
            .mount(&f)
            .await;
        let p = x_bayaran(&st, "0x05");
        let (s1, _, b1) = x_kirim(&st, &p, "id").await;
        let (s2, _, b2) = x_kirim(&st, &p, "id").await;
        assert_eq!((s1, s2), (StatusCode::OK, StatusCode::OK), "{b2}");
        assert_eq!(json(&b1)["orderId"], json(&b2)["orderId"]);
        assert_eq!(json(&b1)["jobId"], json(&b2)["jobId"]);
    }

    #[tokio::test]
    async fn x402_fitur_mati_balas_503() {
        let st = state().await;
        let (s, _, _) = call_h(&st, "POST", "/api/x402/audit", Some(X_LINK), &[]).await;
        assert_eq!(s, StatusCode::SERVICE_UNAVAILABLE);
        let (_, b) = call(&st, "GET", "/api/owner/price", None, &[]).await;
        assert!(json(&b)["usdc"].is_null());
        let (s, _) = call(&st, "GET", "/.well-known/x402", None, &[]).await;
        assert_eq!(s, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn x402_harga_dan_well_known() {
        let (st, _f) = x402_setup().await;
        let (_, b) = call(&st, "GET", "/api/owner/price", None, &[]).await;
        let u = &json(&b)["usdc"];
        assert_eq!(u["label"], "3.00 USDC");
        assert_eq!(u["chainId"], 10143);
        assert_eq!(u["payTo"], X_PAY_TO);
        assert_eq!(u["asset"], "0x534b2f3A21130d7a60830c2Df862319e593943A3");
        assert_eq!(u["mintTerbuka"], false);
        let mut st = st;
        st.x402.as_mut().unwrap().mint_terbuka = true;
        let (_, b) = call(&st, "GET", "/api/owner/price", None, &[]).await;
        assert_eq!(json(&b)["usdc"]["mintTerbuka"], true, "masa uji: token uji bisa diambil sendiri");
        let (s, b) = call(&st, "GET", "/.well-known/x402", None, &[]).await;
        assert_eq!(s, StatusCode::OK);
        let v = json(&b);
        assert_eq!(v["x402Version"], 2);
        assert_eq!(v["resources"][0]["url"], "https://x.test/api/x402/audit");
        assert_eq!(v["resources"][0]["method"], "POST");
        assert_eq!(v["resources"][0]["accepts"][0]["payTo"], X_PAY_TO);
    }

    #[tokio::test]
    async fn x402_tx_tercatat_dipulihkan_tanpa_facilitator() {
        // Settle sudah berhasil (tx tercatat) tapi pelunasan di DB gagal: kirim ulang memulihkan audit.
        let (st, f) = x402_setup().await;
        Mock::given(wm_method("POST")).respond_with(ResponseTemplate::new(500)).expect(0).mount(&f).await;
        let t = detect_target("https://chat.agent-orang-lain.com").unwrap();
        st.store.save_order_usdc("usdc-lama", &t, 500_000, &x_kunci("0x06"), chrono::Utc::now()).await.unwrap();
        st.store.catat_tx_usdc("usdc-lama", "0xbb", "0xT6").await.unwrap();
        let (s, _, b) = x_kirim(&st, &x_bayaran(&st, "0x06"), "id").await;
        assert_eq!(s, StatusCode::OK, "{b}");
        assert_eq!(json(&b)["orderId"], "usdc-lama");
        let (_, b) = call(&st, "GET", "/api/audit/order/usdc-lama", None, &[]).await;
        assert_eq!(json(&b)["paid"], true);
    }

    #[tokio::test]
    async fn x402_sedang_diproses_balas_409() {
        let (st, f) = x402_setup().await;
        Mock::given(wm_method("POST")).respond_with(ResponseTemplate::new(500)).expect(0).mount(&f).await;
        let t = detect_target("https://chat.agent-orang-lain.com").unwrap();
        st.store.save_order_usdc("usdc-jalan", &t, 500_000, &x_kunci("0x07"), chrono::Utc::now()).await.unwrap();
        let (s, _, b) = x_kirim(&st, &x_bayaran(&st, "0x07"), "en").await;
        assert_eq!(s, StatusCode::CONFLICT, "{b}");
        let v = json(&b);
        assert_eq!(v["orderId"], "usdc-jalan");
        assert_eq!(v["statusUrl"], "/api/audit/order/usdc-jalan");
        assert!(v["error"].as_str().unwrap().contains("being processed"), "{v}");
    }

    #[tokio::test]
    async fn x402_otorisasi_kedaluwarsa_ditolak_tanpa_facilitator() {
        let (st, f) = x402_setup().await;
        Mock::given(wm_method("POST")).respond_with(ResponseTemplate::new(500)).expect(0).mount(&f).await;
        let mut p = x_bayaran(&st, "0x08");
        p["payload"]["authorization"]["validBefore"] = json!((x_kini() + 86_400 * 365).to_string());
        let (s, _, _) = x_kirim(&st, &p, "id").await;
        assert_eq!(s, StatusCode::PAYMENT_REQUIRED);
    }
}
