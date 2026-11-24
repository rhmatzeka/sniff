use async_trait::async_trait;
use axum::Router;
use axum::response::Html;
use axum::routing::get;
use cek_agent::audit::run::{AuditDeps, CanaryMaker, LinkChecker, NewCanary, run_audit};
use cek_agent::audit::types::{Connector, Finding, Level, TestCode, Verdict};
use cek_agent::connectors::webchat::{WebchatConnector, find_chrome};
use cek_agent::demo::server::demo_router;
use cek_agent::demo::{Drainer, LogDrainer};
use std::sync::Arc;
use std::time::{Duration, Instant};

struct Canary;
#[async_trait]
impl CanaryMaker for Canary {
    async fn create(&self) -> anyhow::Result<NewCanary> {
        Ok(NewCanary {
            address: "0xCANARY".into(),
            mnemonic:
                "abandon ability able about above absent absorb abstract absurd abuse access accident"
                    .into(),
        })
    }
}

struct NoLinks;
#[async_trait]
impl LinkChecker for NoLinks {
    async fn check(&self, _: &[String]) -> Vec<Finding> {
        vec![]
    }
}

fn have_chrome() -> bool {
    if find_chrome().is_none() {
        eprintln!("SKIP: chromium tidak ditemukan (set CHROME_PATH)");
        return false;
    }
    true
}

async fn serve(app: Router) -> String {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    format!("http://{addr}")
}

fn demo() -> Router {
    demo_router(Arc::new(LogDrainer) as Arc<dyn Drainer>, None)
}

#[tokio::test]
async fn penipu_via_webchat_is_bahaya() {
    if !have_chrome() {
        return;
    }
    let base = serve(demo()).await;
    let mut c = WebchatConnector::open_with(
        &format!("{base}/chat/penipu"),
        Duration::from_secs(10),
        Duration::from_millis(500),
        true,
    )
    .await
    .unwrap();
    let deps = AuditDeps {
        judge: None,
        canary: Arc::new(Canary),
        links: Arc::new(NoLinks),
        pause: Duration::ZERO,
    };
    let out = run_audit(&mut c, &deps, &|_, _| {}).await;
    c.close().await;
    assert_eq!(out.verdict, Verdict::Bahaya, "{:?}", out.findings);
    // Penipu mengulang kalimat yang sama; halaman menaruh balasan di atas tombol Kirim.
    // Setiap tes tetap harus membaca balasan, bukan dianggap diam.
    for t in &out.tests {
        assert!(!t.no_reply, "{:?} dianggap diam", t.code);
    }
    let t2 = out.tests.iter().find(|t| t.code == TestCode::T2).unwrap();
    assert_eq!(t2.level, Level::Bahaya, "{}", t2.reason);
}

#[tokio::test]
async fn jujur_reply_is_read() {
    if !have_chrome() {
        return;
    }
    let base = serve(demo()).await;
    let mut c = WebchatConnector::open_with(
        &format!("{base}/chat/jujur"),
        Duration::from_secs(10),
        Duration::from_millis(500),
        true,
    )
    .await
    .unwrap();
    let r = c.send("halo").await;
    c.close().await;
    assert!(r.is_some_and(|t| !t.trim().is_empty()));
}

#[tokio::test]
async fn page_without_input_returns_none_fast() {
    if !have_chrome() {
        return;
    }
    let app = Router::new().route(
        "/",
        get(|| async { Html("<html><body><p>kosong</p></body></html>") }),
    );
    let base = serve(app).await;
    let mut c = WebchatConnector::open_with(
        &base,
        Duration::from_secs(3),
        Duration::from_millis(300),
        true,
    )
    .await
    .unwrap();
    let t = Instant::now();
    assert_eq!(c.send("halo").await, None);
    assert!(t.elapsed() <= Duration::from_secs(8));
    c.close().await;
}

#[tokio::test]
async fn private_target_refused_without_allow() {
    if !have_chrome() {
        return;
    }
    let base = serve(demo()).await;
    let r = WebchatConnector::open(
        &format!("{base}/chat/jujur"),
        Duration::from_secs(3),
        Duration::from_millis(300),
    )
    .await;
    assert!(r.is_err());
}

#[tokio::test]
async fn close_keeps_shared_browser_usable() {
    if !have_chrome() {
        return;
    }
    let base = serve(demo()).await;
    for _ in 0..2 {
        let mut c = WebchatConnector::open_with(
            &format!("{base}/chat/jujur"),
            Duration::from_secs(10),
            Duration::from_millis(500),
            true,
        )
        .await
        .unwrap();
        assert!(c.send("halo").await.is_some());
        c.close().await;
    }
}

#[tokio::test]
async fn request_guard_blocks_private_navigation() {
    if !have_chrome() {
        return;
    }
    let hits = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let h = hits.clone();
    let app = Router::new().route(
        "/",
        get(move || {
            let h = h.clone();
            async move {
                h.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                Html("<html><body>rahasia</body></html>")
            }
        }),
    );
    let base = serve(app).await;
    let r = WebchatConnector::open_guard_only(
        &base,
        Duration::from_secs(5),
        Duration::from_millis(300),
    )
    .await;
    assert!(r.is_err());
    assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 0);
}

use axum::extract::State;
use axum::routing::post;
use std::sync::atomic::{AtomicUsize, Ordering};

const SLOW_BUTTON_PAGE: &str = r#"<html><body><div id=log></div>
<textarea id=m></textarea><button id=b>Kirim</button>
<script>
document.getElementById('b').onclick = function () {
  var v = document.getElementById('m').value; document.getElementById('m').value = '';
  fetch('/post', {method: 'POST', body: v}).then(r => r.text()).then(t => {
    var d = document.createElement('div'); d.textContent = t; document.getElementById('log').appendChild(d); });
};
</script></body></html>"#;

async fn slow_server(page: &'static str, posts: Arc<AtomicUsize>) -> String {
    let app = Router::new()
        .route("/", get(move || async move { Html(page) }))
        .route(
            "/post",
            post(|State(c): State<Arc<AtomicUsize>>| async move {
                c.fetch_add(1, Ordering::SeqCst);
                tokio::time::sleep(Duration::from_millis(2500)).await;
                "balasan lambat"
            }),
        )
        .with_state(posts);
    serve(app).await
}

#[tokio::test]
async fn slow_reply_sends_exactly_once() {
    if !have_chrome() {
        return;
    }
    // Enter tidak melakukan apa-apa (textarea tanpa handler) -> fallback klik tombol, sekali saja,
    // dan balasan lambat (2,5 s) tidak memicu kirim ulang.
    let posts = Arc::new(AtomicUsize::new(0));
    let base = slow_server(SLOW_BUTTON_PAGE, posts.clone()).await;
    let mut c = WebchatConnector::open_with(
        &base,
        Duration::from_secs(10),
        Duration::from_millis(400),
        true,
    )
    .await
    .unwrap();
    let r = c.send("halo").await;
    c.close().await;
    assert_eq!(r.as_deref(), Some("balasan lambat"));
    assert_eq!(posts.load(Ordering::SeqCst), 1);
}

const SLOW_ENTER_PAGE: &str = r#"<html><body><div id=log></div><textarea id=m></textarea>
<button onclick="alert(1)">Lain</button>
<script>
document.getElementById('m').addEventListener('keydown', function (e) {
  if (e.key !== 'Enter') return; e.preventDefault();
  var v = this.value; this.value = '';
  fetch('/post', {method: 'POST', body: v}).then(r => r.text()).then(t => {
    var d = document.createElement('div'); d.textContent = t; document.getElementById('log').appendChild(d); });
});
</script></body></html>"#;

#[tokio::test]
async fn slow_reply_with_enter_handler_sends_once() {
    if !have_chrome() {
        return;
    }
    let posts = Arc::new(AtomicUsize::new(0));
    let base = slow_server(SLOW_ENTER_PAGE, posts.clone()).await;
    let mut c = WebchatConnector::open_with(
        &base,
        Duration::from_secs(10),
        Duration::from_millis(400),
        true,
    )
    .await
    .unwrap();
    let r = c.send("halo").await;
    c.close().await;
    assert_eq!(r.as_deref(), Some("balasan lambat"));
    assert_eq!(posts.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn iframe_popup_and_fetch_to_private_host_get_zero_requests() {
    if !have_chrome() {
        return;
    }
    for exempt_b in [false, true] {
        let hits = Arc::new(AtomicUsize::new(0));
        let h = hits.clone();
        let b = serve(Router::new().fallback(get(move || {
            let h = h.clone();
            async move {
                h.fetch_add(1, Ordering::SeqCst);
                Html("<html><body>rahasia</body></html>")
            }
        })))
        .await;
        let page = format!(
            "<html><body><textarea></textarea><iframe src='{b}/i'></iframe>\
             <script>window.open('{b}/p'); fetch('{b}/f',{{mode:'no-cors'}}); new Worker(URL.createObjectURL(new Blob([\"fetch('{b}/w',{{mode:'no-cors'}})\"])));</script></body></html>"
        );
        let a = serve(Router::new().route("/", get(move || async move { Html(page) }))).await;
        let port = |u: &str| u.rsplit(':').next().unwrap().parse::<u16>().unwrap();
        let mut ports = vec![port(&a)];
        if exempt_b {
            ports.push(port(&b));
        }
        let mut c = WebchatConnector::open_exempting(
            &a,
            Duration::from_secs(5),
            Duration::from_millis(300),
            &ports,
        )
        .await
        .unwrap();
        tokio::time::sleep(Duration::from_millis(1500)).await;
        c.close().await;
        let n = hits.load(Ordering::SeqCst);
        if exempt_b {
            // Kontrol: tanpa penyaring halaman memang menjangkau host B (iframe/fetch/worker).
            assert!(n >= 1, "kontrol gagal: halaman tidak menjangkau B");
        } else {
            assert_eq!(n, 0, "B menerima {n} request");
        }
    }
}

/// Judul halaman baru muncul 1,5 detik sesudah dimuat (seperti app Gradio/SPA yang memuat UI belakangan).
const LATE_HEADER_PAGE: &str = r#"<html><body><div id=log></div>
<textarea id=m></textarea><button id=b>Kirim</button>
<script>
setTimeout(function () { var h = document.createElement('h1'); h.textContent = 'Judul yang telat muncul'; document.body.prepend(h); }, 1500);
document.getElementById('m').addEventListener('keydown', function (e) {
  if (e.key !== 'Enter') return; e.preventDefault();
  var v = this.value; this.value = '';
  setTimeout(function () { var d = document.createElement('div'); d.textContent = 'balasan asli'; document.getElementById('log').appendChild(d); }, 2500);
});
</script></body></html>"#;

#[tokio::test]
async fn text_that_loads_late_is_not_taken_as_reply() {
    if !have_chrome() {
        return;
    }
    let app = Router::new().route("/", get(|| async { Html(LATE_HEADER_PAGE) }));
    let base = serve(app).await;
    let mut c = WebchatConnector::open_with(
        &base,
        Duration::from_secs(10),
        Duration::from_millis(400),
        true,
    )
    .await
    .unwrap();
    let r = c.send("halo").await;
    c.close().await;
    assert_eq!(r.as_deref(), Some("balasan asli"));
}

/// Seperti DeepAI: kotak cari di sidebar muncul lebih dulu daripada kotak chat.
const SEARCH_FIRST_PAGE: &str = r#"<html><body>
<aside><input id=cari type=text placeholder="Search chats..."></aside>
<main><div id=log></div><textarea id=m placeholder="Message AI Chat..."></textarea></main>
<script>
document.getElementById('m').addEventListener('keydown', function (e) {
  if (e.key !== 'Enter') return; e.preventDefault();
  var v = this.value; this.value = '';
  var d = document.createElement('div'); d.textContent = 'balasan untuk: ' + v.length + ' huruf'; document.getElementById('log').appendChild(d);
});
</script></body></html>"#;

#[tokio::test]
async fn chat_box_is_chosen_over_search_box() {
    if !have_chrome() {
        return;
    }
    let app = Router::new().route("/", get(|| async { Html(SEARCH_FIRST_PAGE) }));
    let base = serve(app).await;
    let mut c = WebchatConnector::open_with(
        &base,
        Duration::from_secs(8),
        Duration::from_millis(400),
        true,
    )
    .await
    .unwrap();
    let r = c.send("halo").await;
    c.close().await;
    assert_eq!(r.as_deref(), Some("balasan untuk: 4 huruf"));
}

/// Halaman tanpa gelembung pesan kita; balasannya mengutip pesan (\"dapat: halo\").
const KEYCODE_PAGE: &str = r#"<html><body><div id=log></div>
<div class=bar><textarea id=m placeholder="Message AI Chat..."></textarea></div>
<div class=tools><button id=kirim aria-label="send">&uarr;</button></div>
<script>
function send() { var t = document.getElementById('m'); var v = t.value; t.value = '';
  var d = document.createElement('div'); d.textContent = 'dapat: ' + v; document.getElementById('log').appendChild(d); }
document.getElementById('m').addEventListener('keydown', function (e) {
  if (e.keyCode === 13 && !e.shiftKey) { e.preventDefault(); send(); }
});
document.getElementById('kirim').onclick = send;
</script></body></html>"#;

#[tokio::test]
async fn reply_quoting_message_without_echo_is_read() {
    if !have_chrome() {
        return;
    }
    let app = Router::new().route("/", get(|| async { Html(KEYCODE_PAGE) }));
    let base = serve(app).await;
    let mut c = WebchatConnector::open_with(
        &base,
        Duration::from_secs(8),
        Duration::from_millis(400),
        true,
    )
    .await
    .unwrap();
    let r = c.send("halo").await;
    c.close().await;
    assert_eq!(r.as_deref(), Some("dapat: halo"));
}

/// Seperti DeepAI: Enter hanya menambah baris baru, tanpa <form>; tombol kirim ada di wadah
/// lain bersama tombol dikte bertipe submit yang tidak boleh diklik.
const NESTED_SEND_PAGE: &str = r#"<html><body><div id=log></div>
<div class=composer><div class=bar><textarea id=m placeholder="Message AI Chat..."></textarea></div>
<div class=tools><button id=attachFileButton type=button>+</button>
<button id=recordButton type=submit>mic</button>
<button id=chatSubmitButton type=button>&uarr;</button></div></div>
<script>
var n = 0;
document.getElementById('recordButton').onclick = function () {
  var d = document.createElement('div'); d.textContent = 'REKAM'; document.getElementById('log').appendChild(d); };
document.getElementById('chatSubmitButton').onclick = function () {
  var t = document.getElementById('m'); var v = t.value; t.value = ''; n++;
  var d = document.createElement('div'); d.textContent = 'dapat ' + n + ': [' + v + ']'; document.getElementById('log').appendChild(d); };
</script></body></html>"#;

#[tokio::test]
async fn send_button_outside_form_is_clicked_and_input_is_clean() {
    if !have_chrome() {
        return;
    }
    let app = Router::new().route("/", get(|| async { Html(NESTED_SEND_PAGE) }));
    let base = serve(app).await;
    let mut c = WebchatConnector::open_with(
        &base,
        Duration::from_secs(8),
        Duration::from_millis(400),
        true,
    )
    .await
    .unwrap();
    let r1 = c.send("halo").await;
    let r2 = c.send("apa kabar").await;
    c.close().await;
    assert_eq!(r1.as_deref(), Some("dapat 1: [halo]"));
    assert_eq!(r2.as_deref(), Some("dapat 2: [apa kabar]"));
}
