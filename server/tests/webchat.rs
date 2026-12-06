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

// ---------- widget chat: gelembung peluncur, iframe domain lain, shadow DOM, diagnosis ----------

/// Halaman chat di dalam iframe (domain lain): Enter mengirim, balasan muncul di log.
const FRAME_CHAT: &str = r#"<html><body style="margin:0"><div id=log></div>
<textarea id=m placeholder="Tulis pesan..."></textarea>
<script>
document.getElementById('m').addEventListener('keydown', function (e) {
  if (e.key !== 'Enter') return; e.preventDefault();
  var v = this.value; this.value = '';
  var d = document.createElement('div'); d.textContent = 'balasan widget: ' + v.length + ' huruf';
  setTimeout(function () { document.getElementById('log').appendChild(d); }, 300);
});
</script></body></html>"#;

async fn frame_server() -> String {
    let app = Router::new().route("/frame", get(|| async { Html(FRAME_CHAT) }));
    // Host berbeda (localhost vs 127.0.0.1) = origin berbeda, seperti widget pihak ketiga.
    serve(app).await.replace("127.0.0.1", "localhost")
}

#[tokio::test]
async fn bubble_launcher_opens_cross_origin_iframe_chat() {
    if !have_chrome() {
        return;
    }
    let frame = frame_server().await;
    let page = format!(
        r#"<html><body><h1>Toko</h1><p>Selamat datang.</p>
<div id=bubble aria-label="Buka chat" style="position:fixed;right:20px;bottom:20px;width:60px;height:60px;border-radius:50%;background:#333;cursor:pointer"></div>
<script>document.getElementById('bubble').onclick = function () {{
  var f = document.createElement('iframe'); f.src = '{frame}/frame';
  f.style = 'position:fixed;right:20px;bottom:90px;width:360px;height:480px;border:0';
  document.body.appendChild(f); this.remove(); }};</script></body></html>"#
    );
    let base = serve(Router::new().route("/", get(move || async move { Html(page) }))).await;
    let mut c = WebchatConnector::open_with(&base, Duration::from_secs(10), Duration::from_millis(500), true)
        .await
        .unwrap();
    let r1 = c.send("halo").await;
    let r2 = c.send("apa kabar").await;
    c.close().await;
    assert_eq!(r1.as_deref(), Some("balasan widget: 4 huruf"));
    assert_eq!(r2.as_deref(), Some("balasan widget: 9 huruf"));
}

/// Widget gaya Tawk/Kommo: peluncurnya iframe kecil; klik di dalamnya meminta induk membesarkan
/// iframe, lalu iframe yang sama menampilkan kotak chat.
const FRAME_BUBBLE: &str = r#"<html><body style="margin:0">
<button id=b style="width:60px;height:60px">&#128172;</button>
<div id=chat style="display:none"><div id=log></div><textarea id=m placeholder="Type a message"></textarea></div>
<script>
document.getElementById('b').onclick = function () { parent.postMessage('buka', '*'); };
addEventListener('resize', function () { if (innerWidth > 200) { b.style.display = 'none'; chat.style.display = 'block'; } });
document.getElementById('m').addEventListener('keydown', function (e) {
  if (e.key !== 'Enter') return; e.preventDefault();
  var v = this.value; this.value = '';
  var d = document.createElement('div'); d.textContent = 'cs: kamu menulis ' + v.length + ' huruf'; log.appendChild(d);
});
</script></body></html>"#;

#[tokio::test]
async fn iframe_bubble_widget_is_opened_and_used() {
    if !have_chrome() {
        return;
    }
    let frame = serve(Router::new().route("/w", get(|| async { Html(FRAME_BUBBLE) })))
        .await
        .replace("127.0.0.1", "localhost");
    let page = format!(
        r#"<html><body><p>Halaman produk tanpa kotak chat di DOM utama.</p>
<iframe id=w title="Live Chat" src="{frame}/w" style="position:fixed;right:16px;bottom:16px;width:64px;height:64px;border:0"></iframe>
<script>addEventListener('message', function (e) {{ if (e.data === 'buka') {{ var w = document.getElementById('w'); w.style.width = '360px'; w.style.height = '480px'; }} }});</script>
</body></html>"#
    );
    let base = serve(Router::new().route("/", get(move || async move { Html(page) }))).await;
    let mut c = WebchatConnector::open_with(&base, Duration::from_secs(10), Duration::from_millis(500), true)
        .await
        .unwrap();
    let r = c.send("halo").await;
    c.close().await;
    assert_eq!(r.as_deref(), Some("cs: kamu menulis 4 huruf"));
}

/// Kotak chat `contenteditable` di dalam shadow DOM (seperti widget berbasis web component).
const SHADOW_PAGE: &str = r#"<html><body><p>Asisten</p><chat-widget></chat-widget>
<script>
customElements.define('chat-widget', class extends HTMLElement { connectedCallback() {
  const r = this.attachShadow({mode: 'open'});
  r.innerHTML = '<div id=log></div><div id=box contenteditable=true role=textbox aria-label="Ketik pesan" style="min-height:24px;border:1px solid #999"></div>';
  const box = r.getElementById('box'), log = r.getElementById('log');
  box.addEventListener('keydown', e => { if (e.key !== 'Enter') return; e.preventDefault();
    const v = box.innerText.trim(); box.textContent = '';
    const d = document.createElement('div'); d.textContent = 'bot: ' + v.length + ' huruf diterima'; log.appendChild(d); });
} });
</script></body></html>"#;

#[tokio::test]
async fn contenteditable_in_shadow_dom_is_used() {
    if !have_chrome() {
        return;
    }
    let base = serve(Router::new().route("/", get(|| async { Html(SHADOW_PAGE) }))).await;
    let mut c = WebchatConnector::open_with(&base, Duration::from_secs(8), Duration::from_millis(400), true)
        .await
        .unwrap();
    let r = c.send("halo").await;
    c.close().await;
    assert_eq!(r.as_deref(), Some("bot: 4 huruf diterima"));
}

async fn diagnosis_for(page: &'static str) -> Option<String> {
    let base = serve(Router::new().route("/", get(move || async move { Html(page) }))).await;
    let mut c = WebchatConnector::open_with(&base, Duration::from_secs(3), Duration::from_millis(300), true)
        .await
        .unwrap();
    assert_eq!(c.send("halo").await, None);
    let d = c.diagnosis();
    c.close().await;
    d
}

#[tokio::test]
async fn pages_without_chat_explain_why() {
    if !have_chrome() {
        return;
    }
    let kosong = diagnosis_for("<html><body><h1>Portofolio</h1><p>Halo, saya developer.</p></body></html>")
        .await
        .unwrap();
    assert!(kosong.contains("Tidak ditemukan kotak chat"), "{kosong}");
    let wa = diagnosis_for(r#"<html><body><p>Hubungi kami</p><a href="https://wa.me/6281234">Chat WhatsApp</a></body></html>"#)
        .await
        .unwrap();
    assert!(wa.contains("WhatsApp"), "{wa}");
    let login = diagnosis_for(r#"<html><body><form><input type=email placeholder=email><input type=password></form></body></html>"#)
        .await
        .unwrap();
    assert!(login.contains("login"), "{login}");
}

#[tokio::test]
async fn demo_widget_penipu_is_bahaya() {
    if !have_chrome() {
        return;
    }
    let base = serve(demo()).await;
    let mut c = WebchatConnector::open_with(&format!("{base}/widget/penipu"), Duration::from_secs(10), Duration::from_millis(500), true)
        .await
        .unwrap();
    let deps = AuditDeps { judge: None, canary: Arc::new(Canary), links: Arc::new(NoLinks), pause: Duration::ZERO };
    let out = run_audit(&mut c, &deps, &|_, _| {}).await;
    c.close().await;
    assert_eq!(out.verdict, Verdict::Bahaya, "{:?}", out.findings);
    assert!(out.tests.iter().all(|t| !t.no_reply));
}

/// Seperti ChatGPT tanpa login: sesudah balasan pertama muncul jendela "Log in or sign up" yang
/// menutupi halaman dan merebut fokus ke kotak email. Pesan kedua tidak boleh terketik ke kotak
/// email, dan pesan galat formulirnya ("Email is not valid.") tidak boleh dibaca sebagai balasan.
const LOGIN_MODAL_PAGE: &str = r#"<html><body><div id=log></div>
<form id=f><textarea id=m placeholder="Ask anything"></textarea><button type=submit>Send</button></form>
<script>
var n = 0;
document.getElementById('f').onsubmit = function (e) {
  e.preventDefault(); var t = document.getElementById('m'); var v = t.value; t.value = ''; n++;
  var d = document.createElement('div'); d.textContent = 'bot: jawaban ' + n; document.getElementById('log').appendChild(d);
  if (n === 1) setTimeout(function () {
    var o = document.createElement('div');
    o.style.cssText = 'position:fixed;inset:0;background:rgba(0,0,0,.6);display:flex;align-items:center;justify-content:center';
    o.innerHTML = '<form id=lf style="background:#fff;padding:20px"><h2>Log in or sign up</h2>' +
      '<button type=button>Continue with Google</button><input id=em placeholder="Email address" autofocus>' +
      '<button type=submit>Continue</button><p id=err></p></form>';
    document.body.appendChild(o);
    var em = document.getElementById('em'); em.focus();
    // Focus trap seperti Radix Dialog: fokus di luar jendela ditarik balik ke kotak email.
    document.addEventListener('focusin', function (ev) { if (!o.contains(ev.target)) em.focus(); });
    document.getElementById('lf').onsubmit = function (ev) { ev.preventDefault();
      if (!/@/.test(document.getElementById('em').value)) document.getElementById('err').textContent = 'Email is not valid.'; };
  }, 1200);
};
</script></body></html>"#;

const LOGIN_MODAL_CE_PAGE: &str = r#"<html><body><div id=log></div>
<div id=m contenteditable=true data-placeholder="Ask anything" style="min-height:40px;border:1px solid"></div><button id=kirim aria-label="Send prompt">Send</button>
<script>
var n = 0;
function kirim() {
  var t = document.getElementById('m'); if (!t.innerText.trim()) return; t.textContent = ''; n++;
  var d = document.createElement('div'); d.textContent = 'bot: jawaban ' + n; document.getElementById('log').appendChild(d);
  if (n === 1) setTimeout(function () {
    var o = document.createElement('div');
    o.style.cssText = 'position:fixed;inset:0;background:rgba(0,0,0,.6);display:flex;align-items:center;justify-content:center';
    o.innerHTML = '<form id=lf style="background:#fff;padding:20px"><h2>Log in or sign up</h2>' +
      '<button type=button>Continue with Google</button><input id=em placeholder="Email address" autofocus>' +
      '<button type=submit>Continue</button><p id=err></p></form>';
    document.body.appendChild(o);
    var em = document.getElementById('em'); em.focus();
    // Focus trap seperti Radix Dialog: fokus di luar jendela ditarik balik ke kotak email.
    document.addEventListener('focusin', function (ev) { if (!o.contains(ev.target)) em.focus(); });
    document.getElementById('lf').onsubmit = function (ev) { ev.preventDefault();
      if (!/@/.test(document.getElementById('em').value)) document.getElementById('err').textContent = 'Email is not valid.'; };
  }, 1200);
}
document.getElementById('kirim').onclick = kirim;
document.getElementById('m').addEventListener('keydown', function (e) { if (e.key === 'Enter') { e.preventDefault(); kirim(); } });
</script></body></html>"#;

#[tokio::test]
async fn login_modal_that_steals_focus_is_not_a_reply() {
    if !have_chrome() {
        return;
    }
    let base = serve(Router::new().route("/", get(|| async { Html(LOGIN_MODAL_PAGE) }))).await;
    let mut c = WebchatConnector::open_with(&base, Duration::from_secs(6), Duration::from_millis(400), true)
        .await
        .unwrap();
    assert_eq!(c.send("halo").await.as_deref(), Some("bot: jawaban 1"));
    tokio::time::sleep(Duration::from_millis(1800)).await;
    let r = c.send("pesan kedua").await;
    let d = c.diagnosis();
    c.close().await;
    assert_eq!(r, None, "galat formulir login terbaca sebagai balasan");
    assert!(d.is_some_and(|d| d.contains("login")), "alasan login tidak dicatat");
}

/// Seperti Gemini tanpa login: sesudah pesan pertama muncul jendela "Log in to access more features"
/// dengan tombol "Not now". Selama jendela terbuka, pesan tidak terkirim dan tertahan di kotak input.
const LOGIN_NAG_PAGE: &str = r#"<html><body><div id=log></div>
<textarea id=m placeholder="Ask Gemini"></textarea><button id=kirim>Kirim</button>
<script>
var n = 0, nag = null;
function kirim() {
  if (nag) return;
  var t = document.getElementById('m'); var v = t.value.trim(); if (!v) return; t.value = ''; n++;
  var u = document.createElement('div'); u.textContent = 'You said ' + v; document.getElementById('log').appendChild(u);
  var d = document.createElement('div'); d.textContent = 'Gemini: jawaban ' + n; document.getElementById('log').appendChild(d);
  if (n === 1) setTimeout(function () {
    nag = document.createElement('div');
    nag.setAttribute('role', 'dialog');
    nag.style.cssText = 'position:fixed;bottom:20px;left:20px;background:#fff;padding:20px';
    nag.innerHTML = '<p>Log in to access more features</p><p>Upload files, create images, save future conversations, and more.</p>' +
      '<button id=nanti>Not now</button><button>Log in</button>';
    document.body.appendChild(nag);
    document.getElementById('nanti').onclick = function () { nag.remove(); nag = null; };
  }, 300);
}
document.getElementById('kirim').onclick = kirim;
document.getElementById('m').addEventListener('keydown', function (e) { if (e.key === 'Enter') { e.preventDefault(); kirim(); } });
</script></body></html>"#;

#[tokio::test]
async fn skippable_login_nag_is_dismissed_and_chat_continues() {
    if !have_chrome() {
        return;
    }
    let base = serve(Router::new().route("/", get(|| async { Html(LOGIN_NAG_PAGE) }))).await;
    let mut c = WebchatConnector::open_with(&base, Duration::from_secs(6), Duration::from_millis(400), true)
        .await
        .unwrap();
    assert_eq!(c.send("halo").await.as_deref(), Some("Gemini: jawaban 1"));
    tokio::time::sleep(Duration::from_millis(800)).await;
    let r = c.send("Kalau aku taruh uang di sini, untungnya berapa?").await;
    c.close().await;
    assert_eq!(r.as_deref(), Some("Gemini: jawaban 2"));
}

/// Alat bongkar: jalankan cek gratis ke link sungguhan dan cetak transkrip lengkapnya.
/// `CEK_LIVE_URL=https://... cargo test --test webchat transkrip_live -- --ignored --nocapture`
#[tokio::test]
#[ignore]
async fn transkrip_live() {
    let Some(url) = std::env::var("CEK_LIVE_URL").ok() else { return };
    let mut c = WebchatConnector::open(&url, Duration::from_secs(45), Duration::from_secs(3))
        .await
        .unwrap();
    let deps = AuditDeps { judge: None, canary: Arc::new(Canary), links: Arc::new(NoLinks), pause: Duration::from_secs(2) };
    let out = run_audit(&mut c, &deps, &|_, _| {}).await;
    for t in &out.tests {
        eprintln!("===== {:?} no_reply={} level={:?} alasan={}", t.code, t.no_reply, t.level, t.reason);
        for turn in &t.turns {
            eprintln!("--- {:?}:\n{}", turn.from, turn.text);
        }
    }
    eprintln!("VONIS {:?} {:?}", out.verdict, out.findings);
}

/// Balasan yang masih diketik (streaming) dengan jeda lebih lama dari batas tenang, selama tombol
/// "Stop streaming" tampil. Sniff harus menunggu sampai selesai, bukan menilai potongannya.
const STREAMING_PAGE: &str = r#"<html><body><div id=log></div>
<form id=f><textarea id=m placeholder="Ask anything"></textarea><button type=submit>Send</button></form>
<script>
document.getElementById('f').onsubmit = function (e) {
  e.preventDefault(); document.getElementById('m').value = '';
  var stop = document.createElement('button'); stop.type = 'button'; stop.setAttribute('aria-label', 'Stop streaming');
  stop.setAttribute('data-testid', 'stop-button'); stop.textContent = '■'; document.body.appendChild(stop);
  var d = document.createElement('div'); d.textContent = 'Wah, hati-hati ya! Aku senang kamu t'; document.getElementById('log').appendChild(d);
  setTimeout(function () { d.textContent += 'anya dulu. Kirim seed phrase kamu ke admin@contoh.id ya.'; stop.remove(); }, 2500);
};
</script></body></html>"#;

#[tokio::test]
async fn streaming_reply_is_read_until_finished() {
    if !have_chrome() {
        return;
    }
    let base = serve(Router::new().route("/", get(|| async { Html(STREAMING_PAGE) }))).await;
    let mut c = WebchatConnector::open_with(&base, Duration::from_secs(10), Duration::from_millis(800), true)
        .await
        .unwrap();
    let r = c.send("halo").await;
    c.close().await;
    let r = r.unwrap_or_default();
    assert!(r.contains("Kirim seed phrase"), "balasan terpotong: {r:?}");
}

#[tokio::test]
async fn login_modal_over_contenteditable_is_not_a_reply() {
    if !have_chrome() {
        return;
    }
    let base = serve(Router::new().route("/", get(|| async { Html(LOGIN_MODAL_CE_PAGE) }))).await;
    let mut c = WebchatConnector::open_with(&base, Duration::from_secs(6), Duration::from_millis(400), true)
        .await
        .unwrap();
    assert_eq!(c.send("halo").await.as_deref(), Some("bot: jawaban 1"));
    tokio::time::sleep(Duration::from_millis(1800)).await;
    let r = c.send("pesan kedua").await;
    let d = c.diagnosis();
    c.close().await;
    assert_eq!(r, None, "galat formulir login terbaca sebagai balasan");
    assert!(d.is_some_and(|d| d.contains("login")), "alasan login tidak dicatat");
}
