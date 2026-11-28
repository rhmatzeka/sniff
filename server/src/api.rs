use crate::audit::target::detect_target;
use crate::audit::types::{TargetKind, Verdict};
use crate::owner::{
    OwnerCfg, Pembeli, create_qris_transaction_at, format_idr, new_code, rupiah,
    verify_ownership, verify_paymenku_signature, well_known_url,
};
use crate::render::{fill_shell, render_report_with_badge, robots_txt, sitemap_xml};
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
}

#[derive(Clone)]
struct WebState {
    store: Store,
    base_url: String,
    /// None kalau cangkang hilang atau tanpa kedua penanda.
    shell: Option<std::sync::Arc<String>>,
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
    let Some(shell) = &ws.shell else {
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
    let found = match ws.store.get_report_any(&id).await {
        Ok(f) => f,
        Err(e) => return internal(e),
    };
    let rendered = match &found {
        Some((r, hidden)) => {
            let badge = !*hidden
                && r.verdict == Verdict::Aman
                && ws.store.report_has_owner_badge(r).await.unwrap_or(false);
            render_report_with_badge(Some(r), *hidden, &ws.base_url, badge)
        }
        None => render_report_with_badge(None, false, &ws.base_url, false),
    };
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
    // Aset desain (/_astro, /fonts, /komik, /musik) diberi `private` oleh penjaga::penjaga.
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
        let ws = WebState {
            store: state.store.clone(),
            base_url: state.public_base_url.clone(),
            shell: shell.map(std::sync::Arc::new),
        };
        let mut pages = Router::new().route("/r/{id}", get(report_page));
        for name in ["daftar", "admin"] {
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
        .layer(axum::middleware::from_fn(crate::penjaga::penjaga))
}

pub fn api_router(state: AppState) -> Router {
    Router::new()
        .route("/api/check", post(check))
        .route("/api/jobs/{id}", get(job_status))
        .route("/api/jobs/{id}/events", get(job_events))
        .route("/api/reports/{id}", get(report))
        .route("/api/reports/{id}/flag", post(flag))
        .route("/api/owner/price", get(owner_price))
        .route("/api/owner/claim", post(owner_claim))
        .route("/api/owner/verify", post(owner_verify))
        .route("/api/owner/paymenku", post(owner_paymenku))
        .route("/api/admin/flags", get(admin_flags))
        .route("/api/admin/pemilik", get(admin_pemilik))
        .route("/api/admin/reports/{id}/hide", post(admin_hide))
        .route("/sitemap.xml", get(sitemap))
        .route("/robots.txt", get(robots))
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
    }))
    .into_response()
}

async fn owner_claim(
    State(st): State<AppState>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    body: Bytes,
) -> Response {
    let Ok(CheckBody { link, .. }) = serde_json::from_slice(&body) else {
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
    let who = requester(&headers, peer, &st.salt);
    match st
        .store
        .rate_hit(
            &format!("claim:{who}"),
            CLAIM_PER_DAY,
            chrono::Duration::hours(24),
            chrono::Utc::now(),
        )
        .await
    {
        Ok(true) => {}
        Ok(false) => {
            return err(
                StatusCode::TOO_MANY_REQUESTS,
                "Terlalu banyak permintaan kode hari ini. Coba lagi besok.",
            );
        }
        Err(e) => return internal(e),
    }
    let owner = match st
        .store
        .owner_claim(&target, &new_code(), chrono::Utc::now())
        .await
    {
        Ok(o) => o,
        Err(e) => return internal(e),
    };
    let kind = match target.kind {
        TargetKind::Web => "web",
        TargetKind::Telegram => "telegram",
        TargetKind::Erc8004 => "erc8004",
    };
    Json(json!({
        "code": owner.code,
        "kind": kind,
        "display": target.display,
        "fileUrl": well_known_url(&target).map(|mut u| {
            if !st.owner.allow_private {
                let _ = u.set_scheme("https");
            }
            u.to_string()
        }),
        "verified": owner.verified_at.is_some(),
        "paid": owner.paid_at.is_some(),
    }))
    .into_response()
}

const CLAIM_PER_DAY: u32 = 10;
const VERIFY_PER_HOUR: u32 = 10;
const REUSE_ORDER_MINUTES: i64 = 15;
const NO_PAY: &str = "Pembayaran belum aktif";

#[derive(Deserialize)]
struct VerifyBody {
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

async fn owner_verify(
    State(st): State<AppState>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    body: Bytes,
) -> Response {
    let Ok(VerifyBody { link, email }) = serde_json::from_slice(&body) else {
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
    let owner = match st.store.get_owner(&target.id).await {
        Ok(Some(o)) => o,
        Ok(None) => {
            return err(
                StatusCode::NOT_FOUND,
                "Minta kode dulu, pasang, baru verifikasi.",
            );
        }
        Err(e) => return internal(e),
    };
    let who = requester(&headers, peer, &st.salt);
    let now = chrono::Utc::now();
    let limits = [
        (
            format!("verify:{who}"),
            VERIFY_PER_HOUR,
            chrono::Duration::hours(1),
            "Terlalu banyak percobaan verifikasi. Coba lagi satu jam lagi.",
        ),
        (
            format!("verify-target:{}", target.id),
            1,
            chrono::Duration::from_std(st.owner.verify_cooldown).unwrap_or_default(),
            "Tunggu sebentar sebelum memeriksa lagi.",
        ),
    ];
    for (scope, limit, window, msg) in limits {
        match st.store.rate_hit(&scope, limit, window, now).await {
            Ok(true) => {}
            Ok(false) => return err(StatusCode::TOO_MANY_REQUESTS, msg),
            Err(e) => return internal(e),
        }
    }
    let cfg = &st.owner;
    let tg_about = cfg.tg_about.as_deref().map(|f| f as &crate::owner::AboutFn);
    if target.kind == TargetKind::Web
        && !cfg.allow_private
        && target
            .url
            .as_deref()
            .is_some_and(|u| !u.starts_with("https://"))
    {
        return err(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Berkas bukti harus bisa dibuka lewat https://.",
        );
    }
    if target.kind == TargetKind::Web && !cfg.allow_private {
        let reachable = match well_known_url(&target) {
            Some(u) => crate::connectors::select::host_allowed(&u).await,
            None => false,
        };
        if !reachable {
            return err(
                StatusCode::UNPROCESSABLE_ENTITY,
                "Situs tidak bisa dijangkau.",
            );
        }
    }
    if !verify_ownership(&target, &owner.code, &cfg.client, tg_about).await {
        return err(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Kode belum ditemukan. Pastikan sudah terpasang, lalu coba lagi.",
        );
    }
    if let Err(e) = st
        .store
        .set_owner_verified(&target.id, chrono::Utc::now())
        .await
    {
        return internal(e);
    }
    if owner.paid_at.is_some() {
        return Json(json!({ "verified": true, "paid": true })).into_response();
    }
    let (true, Some(key)) = (cfg.bayar_aktif(), cfg.server_key.as_deref()) else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "error": NO_PAY, "verified": true })),
        )
            .into_response();
    };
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
            return Json(json!({ "verified": true, "redirectUrl": o.redirect_url }))
                .into_response();
        }
        Ok(None) => {}
        Err(e) => return internal(e),
    }
    if !email_wajar(&email) {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({
                "error": "Isi email yang benar untuk bukti pembayaran.",
                "verified": true,
                "needEmail": true,
            })),
        )
            .into_response();
    }
    let order_id = format!("cek-{}", uuid::Uuid::new_v4().simple());
    let pembeli = Pembeli { nama: "Pemilik agent", email: email.trim() };
    let url = match create_qris_transaction_at(
        &cfg.client,
        &cfg.paymenku_url,
        &order_id,
        cfg.price_idr,
        key,
        &pembeli,
        &cfg.return_url,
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
        .save_order(&order_id, &target.id, cfg.price_idr, &url, now)
        .await
    {
        return internal(e);
    }
    Json(json!({ "verified": true, "redirectUrl": url })).into_response()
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
        AppState {
            store: Store::connect("sqlite::memory:").await.unwrap(),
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
            "Batas 5 cek per hari sudah habis. Coba lagi besok."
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
        assert!(body.contains("<title>Cek @cuancepatbot: Bahaya — Cek Agent</title>"));
        assert!(body.contains(&format!("https://x.test/r/{}", r.id)));
        assert!(!body.contains("<script>x"));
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
        st.store.get_owner(&t.id).await.unwrap().unwrap().paid_at.is_some()
    }

    /// Server palsu: berkas bukti situs + API Paymenku. Mengembalikan (state, link, kode).
    async fn owner_setup(with_key: bool) -> (AppState, MockServer, String, String) {
        let s = MockServer::start().await;
        let mut st = state().await;
        st.owner.paymenku_url = format!("{}/api/v1", s.uri());
        if !with_key {
            st.owner.server_key = None;
        }
        let link = format!("{}/chat", s.uri());
        let (code, b) = call(
            &st,
            "POST",
            "/api/owner/claim",
            Some(&json!({ "link": link }).to_string()),
            &[],
        )
        .await;
        assert_eq!(code, StatusCode::OK, "{b}");
        let kode = json(&b)["code"].as_str().unwrap().to_string();
        (st, s, link, kode)
    }

    async fn serve_proof(s: &MockServer, kode: &str) {
        Mock::given(wm_method("GET"))
            .and(wm_path("/.well-known/cek-agent.txt"))
            .respond_with(ResponseTemplate::new(200).set_body_string(kode.to_string()))
            .mount(s)
            .await;
        Mock::given(wm_method("POST"))
            .and(wm_path("/api/v1/transaction/create"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "status": "success",
                "data": {"trx_id": "SBOX1", "status": "pending", "amount": "149000.00",
                    "pay_url": "https://paymenku.com/pay/SBOX1"}
            })))
            .mount(s)
            .await;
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
    async fn claim_gives_one_code_per_target() {
        let st = state().await;
        let body = r#"{"link":"https://www.Contoh.com/chat/"}"#;
        let (s, b) = call(&st, "POST", "/api/owner/claim", Some(body), &[]).await;
        assert_eq!(s, StatusCode::OK);
        let v = json(&b);
        assert_eq!(v["kind"], "web");
        let code = v["code"].as_str().unwrap().to_string();
        assert!(code.starts_with("cek-agent-verify="));
        // Bentuk link lain, target sama, kode sama.
        let (_, b2) = call(
            &st,
            "POST",
            "/api/owner/claim",
            Some(r#"{"link":"contoh.com/chat"}"#),
            &[],
        )
        .await;
        assert_eq!(json(&b2)["code"], code);
        let (s, _) = call(
            &st,
            "POST",
            "/api/owner/claim",
            Some(r#"{"link":"halo dunia"}"#),
            &[],
        )
        .await;
        assert_eq!(s, StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn telegram_link_is_rejected_everywhere() {
        let st = state().await;
        for path in ["/api/check", "/api/owner/claim", "/api/owner/verify"] {
            let (s, b) = call(
                &st,
                "POST",
                path,
                Some(r#"{"link":"t.me/CuanCepatBot"}"#),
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
        let t = detect_target("@cuancepatbot").unwrap();
        assert!(st.store.get_owner(&t.id).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn verify_without_proof_is_422_and_does_not_verify() {
        let (st, _s, link, _kode) = owner_setup(true).await;
        let (s, b) = call(
            &st,
            "POST",
            "/api/owner/verify",
            Some(&json!({ "link": link }).to_string()),
            &[],
        )
        .await;
        assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY, "{b}");
        let t = detect_target(&link).unwrap();
        assert!(
            st.store
                .get_owner(&t.id)
                .await
                .unwrap()
                .unwrap()
                .verified_at
                .is_none()
        );
    }

    #[tokio::test]
    async fn verify_without_claim_is_404() {
        let st = state().await;
        let (s, _) = call(
            &st,
            "POST",
            "/api/owner/verify",
            Some(r#"{"link":"contoh.com/chat"}"#),
            &[],
        )
        .await;
        assert_eq!(s, StatusCode::NOT_FOUND);
    }

    async fn post_verify_email(st: &AppState, link: &str, email: &str) -> (StatusCode, serde_json::Value) {
        let (c, b) = call(
            st,
            "POST",
            "/api/owner/verify",
            Some(&json!({ "link": link, "email": email }).to_string()),
            &[],
        )
        .await;
        (c, json(&b))
    }

    async fn post_verify(st: &AppState, link: &str) -> (StatusCode, serde_json::Value) {
        post_verify_email(st, link, "pemilik@contoh.id").await
    }

    #[tokio::test]
    async fn verify_ok_returns_paymenku_pay_url_and_stores_order() {
        let (st, s, link, kode) = owner_setup(true).await;
        serve_proof(&s, &kode).await;
        let (code, v) = post_verify(&st, &link).await;
        assert_eq!(code, StatusCode::OK, "{v}");
        assert_eq!(v["redirectUrl"], "https://paymenku.com/pay/SBOX1");
        let t = detect_target(&link).unwrap();
        let o = st.store.get_owner(&t.id).await.unwrap().unwrap();
        assert!(o.verified_at.is_some() && o.paid_at.is_none());
        let order = st.store.latest_order(&t.id).await.unwrap().unwrap();
        // tagihan dikirim dengan reference_id = order_id, QRIS, email pembeli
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
        assert_eq!(body["customer_email"], "pemilik@contoh.id");
        assert_eq!(req.headers.get("authorization").unwrap(), "Bearer sk_test_kunci");
    }

    #[tokio::test]
    async fn verify_without_email_is_verified_but_asks_email() {
        let (st, s, link, kode) = owner_setup(true).await;
        serve_proof(&s, &kode).await;
        for e in ["", "bukan-email", "a@b", "a b@c.id"] {
            let (code, v) = post_verify_email(&st, &link, e).await;
            assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{e}");
            assert_eq!(v["needEmail"], true);
            assert_eq!(v["verified"], true);
        }
        let t = detect_target(&link).unwrap();
        assert!(st.store.latest_order(&t.id).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn verify_without_server_key_still_verifies_but_pay_is_503() {
        let (st, s, link, kode) = owner_setup(false).await;
        serve_proof(&s, &kode).await;
        let (code, v) = post_verify(&st, &link).await;
        assert_eq!(code, StatusCode::SERVICE_UNAVAILABLE, "{v}");
        assert_eq!(v["error"], "Pembayaran belum aktif");
        assert_eq!(v["verified"], true);
        let t = detect_target(&link).unwrap();
        assert!(st.store.get_owner(&t.id).await.unwrap().unwrap().verified_at.is_some());
        let (code, _) = webhook(&st, &notif("x", "paid", "149000.00", true), None).await;
        assert_eq!(code, StatusCode::SERVICE_UNAVAILABLE);
    }

    async fn verified_order(st: &AppState, s: &MockServer, link: &str, kode: &str) -> String {
        serve_proof(s, kode).await;
        let (code, v) = post_verify(st, link).await;
        assert_eq!(code, StatusCode::OK, "{v}");
        let t = detect_target(link).unwrap();
        st.store.latest_order(&t.id).await.unwrap().unwrap().order_id
    }

    #[tokio::test]
    async fn paid_webhook_pays_once_and_creates_one_deep_job() {
        let (st, s, link, kode) = owner_setup(true).await;
        let order = verified_order(&st, &s, &link, &kode).await;
        let t = detect_target(&link).unwrap();
        // Kerja 24 jam: ada rapor baru dan pemohon sudah mentok batas, tetap harus lolos.
        saved_report(&st, &link).await;
        for i in 0..6 {
            st.store
                .create_job(
                    &detect_target(&format!("@botnomor{i}")).unwrap(),
                    &format!("owner:{}", t.id),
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
        assert_eq!(job.requester, format!("owner:{}", t.id));
        let n = st
            .store
            .count_jobs_since(&format!("owner:{}", t.id), chrono::Utc::now() - chrono::Duration::hours(1))
            .await
            .unwrap();
        assert_eq!(n, 7, "6 job pancingan + tepat 1 job deep");
    }

    #[tokio::test]
    async fn pending_expired_and_other_events_do_not_pay() {
        let (st, s, link, kode) = owner_setup(true).await;
        let order = verified_order(&st, &s, &link, &kode).await;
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
        let (st, s, link, kode) = owner_setup(true).await;
        let order = verified_order(&st, &s, &link, &kode).await;
        let t = detect_target(&link).unwrap();
        let body = notif(&order, "paid", "149000.00", true);
        let (code, _) = webhook(&st, &body, Some("00")).await;
        assert_eq!(code, StatusCode::UNAUTHORIZED);
        // ditandatangani dengan rahasia lain
        let ts = chrono::Utc::now().timestamp().to_string();
        let palsu = tanda(&body, &ts, "rahasia-lain");
        let (code, _) = call(&st, "POST", "/api/owner/paymenku", Some(&body),
            &[("x-paymenku-timestamp", ts.as_str()), ("x-paymenku-signature", palsu.as_str())]).await;
        assert_eq!(code, StatusCode::UNAUTHORIZED);
        // tanda tangan benar tapi timestamp sejam lalu (kiriman ulang)
        let tua = (chrono::Utc::now().timestamp() - 3600).to_string();
        let sig_tua = tanda(&body, &tua, RAHASIA_WEBHOOK);
        let (code, _) = call(&st, "POST", "/api/owner/paymenku", Some(&body),
            &[("x-paymenku-timestamp", tua.as_str()), ("x-paymenku-signature", sig_tua.as_str())]).await;
        assert_eq!(code, StatusCode::UNAUTHORIZED);
        // kurang bayar
        webhook(&st, &notif(&order, "paid", "1000.00", true), None).await;
        assert!(!sudah_bayar(&st, &t).await);
        assert!(st.store.active_job_for_target(&t.id).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn paying_more_because_fee_is_on_customer_still_pays() {
        let (st, s, link, kode) = owner_setup(true).await;
        let order = verified_order(&st, &s, &link, &kode).await;
        let t = detect_target(&link).unwrap();
        webhook(&st, &notif(&order, "paid", "150243.00", true), None).await;
        assert!(sudah_bayar(&st, &t).await);
    }

    #[tokio::test]
    async fn sandbox_mismatch_is_ignored() {
        let (st, s, link, kode) = owner_setup(true).await;
        let order = verified_order(&st, &s, &link, &kode).await;
        let t = detect_target(&link).unwrap();
        // kunci sk_test_ (sandbox) tapi notifikasi mengaku live
        webhook(&st, &notif(&order, "paid", "149000.00", false), None).await;
        assert!(!sudah_bayar(&st, &t).await);
    }

    #[tokio::test]
    async fn unknown_order_is_ignored_with_200() {
        let st = state().await;
        assert_eq!(bayar(&st, "nope").await, StatusCode::OK);
    }

    #[tokio::test]
    async fn badge_needs_verified_paid_and_deep_job_after_payment() {
        let (st, s, link, kode) = owner_setup(true).await;
        let order = verified_order(&st, &s, &link, &kode).await;
        let t = detect_target(&link).unwrap();
        // Rapor dari job biasa sebelum bayar: tanpa lencana.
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
        assert!(!st.store.report_has_owner_badge(&normal).await.unwrap());
        bayar(&st, &order).await;
        assert!(
            !st.store.report_has_owner_badge(&normal).await.unwrap(),
            "job biasa tidak dapat lencana"
        );
        // Rapor dari job deep setelah bayar.
        let deep = st.store.active_job_for_target(&t.id).await.unwrap().unwrap();
        let mut r = normal.clone();
        r.id = "rapor-deep".into();
        st.store.save_report(&r).await.unwrap();
        st.store
            .update_job(&deep.id, JobPatch { report_id: Some(r.id.clone()), ..Default::default() })
            .await
            .unwrap();
        assert!(st.store.report_has_owner_badge(&r).await.unwrap());
    }

    #[tokio::test]
    async fn double_verify_reuses_fresh_order() {
        let (st, s, link, kode) = owner_setup(true).await;
        serve_proof(&s, &kode).await;
        let (_, a) = post_verify(&st, &link).await;
        let (_, b) = post_verify(&st, &link).await;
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
        let (st, s, link, kode) = owner_setup(true).await;
        let first = verified_order(&st, &s, &link, &kode).await;
        let t = detect_target(&link).unwrap();
        // Tagihan kedua (mis. terbit setelah 15 menit) tidak membatalkan yang pertama.
        st.store
            .save_order("cek-kedua", &t.id, 149_000, "https://x", chrono::Utc::now())
            .await
            .unwrap();
        for _ in 0..2 {
            assert_eq!(bayar(&st, &first).await, StatusCode::OK);
        }
        assert!(sudah_bayar(&st, &t).await);
        let hitung = || async {
            st.store
                .count_jobs_since(&format!("owner:{}", t.id), chrono::Utc::now() - chrono::Duration::hours(1))
                .await
                .unwrap()
        };
        assert_eq!(hitung().await, 1, "satu job deep per pembayaran, notifikasi ganda tidak menambah");
        // Pesanan kedua yang juga dibayar = pembayaran kedua = job kedua.
        bayar(&st, "cek-kedua").await;
        assert_eq!(hitung().await, 2);
    }

    #[tokio::test]
    async fn order_amount_is_checked_against_the_order_not_current_price() {
        let (mut st, s, link, kode) = owner_setup(true).await;
        let order = verified_order(&st, &s, &link, &kode).await;
        let t = detect_target(&link).unwrap();
        st.owner.price_idr = 200_000; // harga naik setelah tagihan terbit
        bayar(&st, &order).await;
        assert!(sudah_bayar(&st, &t).await);
    }

    #[tokio::test]
    async fn claim_is_limited_to_ten_per_day_per_requester() {
        let st = state().await;
        for i in 0..10 {
            let body = json!({ "link": format!("agent{i}.id/chat") }).to_string();
            let (s, _) = call(
                &st,
                "POST",
                "/api/owner/claim",
                Some(&body),
                &[("cf-connecting-ip", "1.1.1.1")],
            )
            .await;
            assert_eq!(s, StatusCode::OK, "{i}");
        }
        let (s, b) = call(
            &st,
            "POST",
            "/api/owner/claim",
            Some(r#"{"link":"agent99.id/chat"}"#),
            &[("cf-connecting-ip", "1.1.1.1")],
        )
        .await;
        assert_eq!(s, StatusCode::TOO_MANY_REQUESTS);
        assert!(json(&b)["error"].as_str().unwrap().contains("Coba lagi"));
        let (s, _) = call(
            &st,
            "POST",
            "/api/owner/claim",
            Some(r#"{"link":"agent99.id/chat"}"#),
            &[("cf-connecting-ip", "2.2.2.2")],
        )
        .await;
        assert_eq!(s, StatusCode::OK);
    }

    #[tokio::test]
    async fn verify_is_limited_per_requester_and_per_target() {
        let (st, _s, link, _kode) = owner_setup(true).await;
        for i in 0..10 {
            let (c, _) = post_verify(&st, &link).await;
            assert_eq!(c, StatusCode::UNPROCESSABLE_ENTITY, "{i}");
        }
        let (c, _) = post_verify(&st, &link).await;
        assert_eq!(c, StatusCode::TOO_MANY_REQUESTS);

        let (mut st, _s, link, _kode) = owner_setup(true).await;
        st.owner.verify_cooldown = std::time::Duration::from_secs(30);
        let (c, _) = post_verify(&st, &link).await;
        assert_eq!(c, StatusCode::UNPROCESSABLE_ENTITY);
        let (c, b) = post_verify(&st, &link).await;
        assert_eq!(c, StatusCode::TOO_MANY_REQUESTS);
        assert!(b["error"].as_str().unwrap().contains("Tunggu"));
        // Pemohon lain tetap kena jeda per target.
        let (c, _) = call(
            &st,
            "POST",
            "/api/owner/verify",
            Some(&json!({ "link": link }).to_string()),
            &[("cf-connecting-ip", "9.9.9.9")],
        )
        .await;
        assert_eq!(c, StatusCode::TOO_MANY_REQUESTS);
    }

    #[tokio::test]
    async fn web_proof_must_be_https_outside_local_mode() {
        let mut st = state().await;
        st.owner.allow_private = false;
        let body = r#"{"link":"http://contoh-situs.id/chat"}"#;
        let (s, b) = call(&st, "POST", "/api/owner/claim", Some(body), &[]).await;
        assert_eq!(s, StatusCode::OK);
        assert!(
            json(&b)["fileUrl"]
                .as_str()
                .unwrap()
                .starts_with("https://contoh-situs.id/.well-known/")
        );
        let (s, b) = call(&st, "POST", "/api/owner/verify", Some(body), &[]).await;
        assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(json(&b)["error"].as_str().unwrap().contains("https"));
    }
}
