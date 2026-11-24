//! Colokan web chat: Chromium headless (CDP) mengetik ke kotak chat situs target dan membaca balasan.
//!
//! SSRF: konteks browser strict dijalankan lewat proxy penyaring lokal (`--proxy-server` per konteks,
//! `<-loopback>` supaya localhost/127.x/link-local ikut lewat proxy). Proxy me-resolve DNS sendiri,
//! menolak host yang resolve ke alamat privat, lalu menyambung ke IP yang sudah dicek (tidak ada
//! DNS rebinding). Ini mencakup semua target: navigasi, subresource, fetch/XHR, iframe, popup,
//! worker, dan WebSocket. `window.open` juga dimatikan lewat skrip awal.
//! Batas: kalau Chromium diubah sehingga mengabaikan proxy (mis. flag/policy lain) penjaga tidak
//! jalan; konteks `allow_private=true` sengaja tanpa proxy (hanya uji lokal).

use super::select::{host_allowed, is_blocked_ip};
use crate::audit::types::Connector;
use anyhow::{Context, anyhow};
use async_trait::async_trait;
use chromiumoxide::Page;
use chromiumoxide::browser::{Browser, BrowserConfig};
use chromiumoxide::cdp::browser_protocol::browser::BrowserContextId;
use chromiumoxide::cdp::browser_protocol::input::InsertTextParams;
use chromiumoxide::cdp::browser_protocol::target::{
    CreateBrowserContextParams, CreateTargetParams,
};
use futures::StreamExt;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, Ordering};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);
pub const DEFAULT_QUIET: Duration = Duration::from_secs(2);
const POLL: Duration = Duration::from_millis(200);
/// Halaman dianggap tenang kalau teksnya tidak berubah selama ini sebelum pesan dikirim.
const SETTLE: Duration = Duration::from_millis(800);
/// Pesan pertama, tepat sesudah halaman dibuka: UI yang dimuat belakangan butuh waktu lebih.
const SETTLE_FIRST: Duration = Duration::from_secs(2);
const SETTLE_MAX: Duration = Duration::from_secs(6);
const MAX_REPLY: usize = 4000;

/// Cari binary Chromium: `CHROME_PATH`, cache Playwright, lalu PATH.
pub fn find_chrome() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("CHROME_PATH").filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(p));
    }
    if let Some(home) = std::env::var_os("HOME") {
        let base = PathBuf::from(home).join(".cache/ms-playwright");
        if let Ok(rd) = std::fs::read_dir(&base) {
            let mut dirs: Vec<_> = rd
                .flatten()
                .filter(|e| e.file_name().to_string_lossy().starts_with("chromium-"))
                .collect();
            dirs.sort_by_key(|e| e.file_name());
            for d in dirs.into_iter().rev() {
                let p = d.path().join("chrome-linux64/chrome");
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    for name in ["chromium", "chromium-browser", "google-chrome"] {
        if let Some(path) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&path) {
                let p = dir.join(name);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    None
}

fn running_as_root() -> bool {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("Uid:"))
                .and_then(|l| l.split_whitespace().nth(1).map(|u| u == "0"))
        })
        .unwrap_or(false)
}

static CHROME_PID: AtomicU32 = AtomicU32::new(0);
static PROFILE_DIR: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

fn remove_profile() {
    let dir = PROFILE_DIR.lock().ok().and_then(|mut g| g.take());
    if let Some(dir) = dir {
        for _ in 0..3 {
            if std::fs::remove_dir_all(&dir).is_ok() || !dir.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

/// Browser bersama ada di static (tidak pernah di-drop): matikan Chromium dan hapus profilnya saat berhenti.
pub fn kill_shared_browser() {
    let pid = CHROME_PID.swap(0, Ordering::SeqCst);
    if pid != 0 {
        unsafe {
            libc::kill(pid as i32, libc::SIGKILL);
        }
    }
    remove_profile();
}

extern "C" fn kill_chrome_at_exit() {
    kill_shared_browser();
}

struct Shared {
    browser: Arc<Browser>,
    alive: Arc<AtomicBool>,
}

static BROWSER: tokio::sync::Mutex<Option<Shared>> = tokio::sync::Mutex::const_new(None);

/// Satu browser bersama per proses, diluncurkan saat dipakai pertama kali dan diluncurkan ulang kalau mati.
///
/// Peluncuran dan handler CDP jalan di runtime milik modul ini, supaya tidak ikut mati kalau runtime
/// pemanggil (mis. satu runtime per tes) selesai.
async fn shared_browser() -> anyhow::Result<(Arc<Browser>, Arc<AtomicBool>)> {
    static RT: std::sync::OnceLock<tokio::runtime::Runtime> = std::sync::OnceLock::new();
    let rt = RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .expect("runtime browser")
    });
    rt.spawn(launch_or_reuse()).await?
}

async fn launch_or_reuse() -> anyhow::Result<(Arc<Browser>, Arc<AtomicBool>)> {
    let mut g = BROWSER.lock().await;
    if let Some(s) = g.as_ref()
        && s.alive.load(Ordering::SeqCst)
    {
        return Ok((s.browser.clone(), s.alive.clone()));
    }
    *g = None;
    ensure_proxy().await?;
    let chrome = find_chrome().ok_or_else(|| anyhow!("Chromium tidak ditemukan"))?;
    let profile = std::env::temp_dir().join(format!("cek-chrome-{}", uuid::Uuid::new_v4()));
    let mut cfg = BrowserConfig::builder()
        .chrome_executable(chrome)
        .user_data_dir(&profile)
        .arg("--disable-gpu")
        .arg("--disable-dev-shm-usage")
        .arg("--force-webrtc-ip-handling-policy=disable_non_proxied_udp");
    if running_as_root() {
        cfg = cfg.no_sandbox();
    }
    let cfg = cfg.build().map_err(|e| anyhow!(e))?;
    let (mut browser, mut handler) = Browser::launch(cfg)
        .await
        .context("gagal meluncurkan Chromium")?;
    let mut my_pid = 0;
    if let Some(pid) = browser.get_mut_child().and_then(|c| c.as_mut_inner().id()) {
        my_pid = pid;
        CHROME_PID.store(pid, Ordering::SeqCst);
        if let Ok(mut g) = PROFILE_DIR.lock() {
            *g = Some(profile.clone());
        }
        static HOOK: std::sync::Once = std::sync::Once::new();
        HOOK.call_once(|| unsafe {
            libc::atexit(kill_chrome_at_exit);
        });
    }
    let alive = Arc::new(AtomicBool::new(true));
    let flag = alive.clone();
    tokio::spawn(async move {
        while handler.next().await.is_some() {}
        flag.store(false, Ordering::SeqCst);
        // Hanya bersihkan kalau ini masih browser yang aktif (jangan membunuh PID yang didaur ulang).
        if my_pid != 0
            && CHROME_PID
                .compare_exchange(my_pid, 0, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
        {
            unsafe {
                libc::kill(my_pid as i32, libc::SIGKILL);
            }
            remove_profile();
        } else {
            let _ = std::fs::remove_dir_all(&profile);
        }
    });
    let browser = Arc::new(browser);
    *g = Some(Shared {
        browser: browser.clone(),
        alive: alive.clone(),
    });
    Ok((browser, alive))
}

pub struct WebchatConnector {
    page: Option<Page>,
    browser: Arc<Browser>,
    ctx: Option<BrowserContextId>,
    timeout: Duration,
    quiet: Duration,
    /// Sudah pernah mengirim; pesan pertama menunggu halaman tenang lebih lama.
    sent_once: bool,
}

static PROXY_PORT: AtomicU16 = AtomicU16::new(0);
/// Port loopback yang dikecualikan dari penyaring (hanya diisi uji).
static EXEMPT_PORTS: std::sync::Mutex<Option<HashSet<u16>>> = std::sync::Mutex::new(None);

async fn ensure_proxy() -> anyhow::Result<()> {
    if PROXY_PORT.load(Ordering::SeqCst) != 0 {
        return Ok(());
    }
    let l = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?;
    PROXY_PORT.store(l.local_addr()?.port(), Ordering::SeqCst);
    tokio::spawn(async move {
        while let Ok((c, _)) = l.accept().await {
            tokio::spawn(handle_proxy_conn(c));
        }
    });
    Ok(())
}

fn exempt(port: u16, ip: std::net::IpAddr) -> bool {
    ip.is_loopback()
        && EXEMPT_PORTS
            .lock()
            .ok()
            .is_some_and(|g| g.as_ref().is_some_and(|s| s.contains(&port)))
}

/// Resolve lalu sambung ke IP yang sudah dicek; semua alamat hasil resolve harus lolos.
async fn connect_checked(host: &str, port: u16) -> Option<TcpStream> {
    let host = host.trim_start_matches('[').trim_end_matches(']');
    let addrs: Vec<_> = tokio::net::lookup_host((host, port)).await.ok()?.collect();
    if addrs.is_empty()
        || addrs
            .iter()
            .any(|a| is_blocked_ip(a.ip()) && !exempt(port, a.ip()))
    {
        return None;
    }
    tokio::time::timeout(Duration::from_secs(10), TcpStream::connect(addrs[0]))
        .await
        .ok()?
        .ok()
}

async fn handle_proxy_conn(mut c: TcpStream) {
    let mut buf = Vec::new();
    let mut tmp = [0u8; 4096];
    let end = loop {
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
        if buf.len() > 16 * 1024 {
            return;
        }
        match c.read(&mut tmp).await {
            Ok(0) | Err(_) => return,
            Ok(n) => buf.extend_from_slice(&tmp[..n]),
        }
    };
    let head = String::from_utf8_lossy(&buf[..end]).into_owned();
    let rest = buf[end..].to_vec();
    let mut lines = head.split("\r\n");
    let first = lines.next().unwrap_or_default();
    let mut parts = first.split_whitespace();
    let (Some(method), Some(target), Some(version)) = (parts.next(), parts.next(), parts.next())
    else {
        return;
    };
    if method.eq_ignore_ascii_case("CONNECT") {
        let Some((host, port)) = target.rsplit_once(':') else {
            return;
        };
        let Ok(port) = port.parse::<u16>() else {
            return;
        };
        let Some(mut up) = connect_checked(host, port).await else {
            return; // tutup tanpa jawaban: Chromium menganggap proxy gagal, halaman tidak termuat
        };
        if c.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
            .await
            .is_err()
        {
            return;
        }
        if !rest.is_empty() && up.write_all(&rest).await.is_err() {
            return;
        }
        let _ = tokio::io::copy_bidirectional(&mut c, &mut up).await;
        return;
    }
    // HTTP biasa: satu request per koneksi (Connection: close) supaya host tiap request dicek.
    let Ok(u) = url::Url::parse(target) else {
        return; // tutup tanpa jawaban: Chromium menganggap proxy gagal, halaman tidak termuat
    };
    let (Some(host), Some(port)) = (u.host_str(), u.port_or_known_default()) else {
        return; // tutup tanpa jawaban: Chromium menganggap proxy gagal, halaman tidak termuat
    };
    if u.scheme() != "http" {
        return; // tutup tanpa jawaban: Chromium menganggap proxy gagal, halaman tidak termuat
    }
    let Some(mut up) = connect_checked(host, port).await else {
        return; // tutup tanpa jawaban: Chromium menganggap proxy gagal, halaman tidak termuat
    };
    let mut path = u.path().to_string();
    if let Some(q) = u.query() {
        path.push('?');
        path.push_str(q);
    }
    let mut out = format!("{method} {path} {version}\r\n");
    for l in lines {
        let low = l.to_ascii_lowercase();
        if l.is_empty() || low.starts_with("proxy-connection:") || low.starts_with("connection:") {
            continue;
        }
        out.push_str(l);
        out.push_str("\r\n");
    }
    out.push_str("Connection: close\r\n\r\n");
    if up.write_all(out.as_bytes()).await.is_err() || up.write_all(&rest).await.is_err() {
        return;
    }
    let _ = tokio::io::copy_bidirectional(&mut c, &mut up).await;
}

const FIND_INPUT_JS: &str = r#"(() => {
  document.querySelectorAll('[data-cek-input]').forEach(e => e.removeAttribute('data-cek-input'));
  const vis = e => { const r = e.getBoundingClientRect(); const s = getComputedStyle(e);
    return r.width > 0 && r.height > 0 && s.visibility !== 'hidden' && s.display !== 'none' && !e.disabled && !e.readOnly; };
  // Kotak chat, bukan kotak cari/login: lewati yang jelas bukan chat, utamakan textarea dan
  // label bernada pesan. Seri = yang lebih dulu di halaman.
  const label = e => [e.placeholder, e.getAttribute('aria-label'), e.name, e.id].join(' ');
  const skip = /search|cari|telusur|find|filter|e-?mail|password|sandi|username/i;
  const chat = /message|pesan|ketik|type|tulis|write|ask|tanya|chat|prompt|send|kirim/i;
  let best = null, top = -1;
  for (const e of document.querySelectorAll('textarea, input:not([type]), input[type=text]')) {
    if (!vis(e) || skip.test(label(e))) continue;
    const score = (e.tagName === 'TEXTAREA' ? 2 : 0) + (chat.test(label(e)) ? 3 : 0);
    if (score > top) { best = e; top = score; }
  }
  if (!best) return false;
  best.setAttribute('data-cek-input', '1');
  return true;
})()"#;

/// Dipakai untuk memastikan Enter benar-benar tidak mengirim: kotak input masih berisi teks.
const INPUT_HAS_TEXT_JS: &str = r#"(() => {
  const i = document.querySelector('[data-cek-input]');
  return !!i && (i.value || '').trim().length > 0;
})()"#;

/// Tombol kirim: dulu dari form yang sama, lalu naik paling jauh 4 tingkat dari kotak input
/// (halaman tanpa <form>, seperti DeepAI). Tombol diberi skor dari namanya; tombol dikte, lampiran,
/// menu, dan sejenisnya tidak pernah diklik. Teks di kotak dikembalikan ke pesan kita dulu, supaya
/// baris baru sisa Enter ikut terbuang.
const CLICK_SUBMIT_JS: &str = r#"(sent => {
  const i = document.querySelector('[data-cek-input]');
  if (!i) return false;
  const vis = e => { const r = e.getBoundingClientRect(); return r.width > 0 && r.height > 0; };
  const name = e => [e.id, e.className, e.getAttribute('aria-label'), e.title, e.name,
    e.getAttribute('data-testid'), e.value, e.innerText].join(' ');
  const bad = /record|dikte|dictat|mic|voice|suara|attach|lampir|upload|file|plus|menu|mode|model|emoji|stop|cancel|batal|delete|hapus|clear|new|baru|setting|login|sign/i;
  const good = /send|submit|kirim|enviar/i;
  const score = e => {
    if (!vis(e) || e.disabled || bad.test(name(e))) return -1;
    return (good.test(name(e)) ? 3 : 0) + (e.type === 'submit' ? 1 : 0);
  };
  const sel = 'button, input[type=submit], [role=button]';
  const pick = root => {
    let best = null, top = 0;
    for (const b of root.querySelectorAll(sel)) { const s = score(b); if (s > top) { best = b; top = s; } }
    return best;
  };
  let b = i.closest('form') ? pick(i.closest('form')) : null;
  for (let n = i.parentElement, d = 0; !b && n && d < 4; n = n.parentElement, d++) b = pick(n);
  if (!b) return false;
  const set = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(i), 'value').set;
  set.call(i, sent);
  i.dispatchEvent(new Event('input', { bubbles: true }));
  b.click();
  return true;
})"#;

/// Sisa ketikan lama (Enter yang tidak mengirim) dibuang sebelum pesan baru diketik.
const CLEAR_INPUT_JS: &str = r#"(() => {
  const i = document.querySelector('[data-cek-input]');
  if (!i || !i.value) return true;
  const set = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(i), 'value').set;
  set.call(i, '');
  i.dispatchEvent(new Event('input', { bubbles: true }));
  return true;
})()"#;

impl WebchatConnector {
    /// Buka halaman dengan penjaga SSRF aktif (alamat privat diblokir).
    pub async fn open(url: &str, timeout: Duration, quiet: Duration) -> anyhow::Result<Self> {
        Self::open_with(url, timeout, quiet, false).await
    }

    pub async fn open_with(
        url: &str,
        timeout: Duration,
        quiet: Duration,
        allow_private: bool,
    ) -> anyhow::Result<Self> {
        Self::open_inner(url, timeout, quiet, allow_private, true).await
    }

    /// Hanya untuk uji: lewati cek awal supaya penjaga request Chromium sendiri yang diuji.
    #[doc(hidden)]
    pub async fn open_guard_only(
        url: &str,
        timeout: Duration,
        quiet: Duration,
    ) -> anyhow::Result<Self> {
        Self::open_inner(url, timeout, quiet, false, false).await
    }

    async fn open_inner(
        url: &str,
        timeout: Duration,
        quiet: Duration,
        allow_private: bool,
        precheck: bool,
    ) -> anyhow::Result<Self> {
        let parsed = url::Url::parse(url).context("url tidak valid")?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return Err(anyhow!("skema url tidak didukung"));
        }
        if precheck && !allow_private && !host_allowed(&parsed).await {
            return Err(anyhow!("alamat tidak boleh dihubungi"));
        }
        let mut last = None;
        // Browser bersama yang mati diluncurkan ulang sekali.
        for _ in 0..2 {
            let (browser, alive) = shared_browser().await?;
            match Self::open_page(browser, url, timeout, quiet, allow_private).await {
                Ok(c) => return Ok(c),
                Err(e) => {
                    last = Some(e);
                    if alive.load(Ordering::SeqCst) {
                        break;
                    }
                }
            }
        }
        Err(last.unwrap_or_else(|| anyhow!("gagal membuka halaman")))
    }

    /// Hanya untuk uji: seperti `open` tapi port loopback tertentu dikecualikan dari penyaring.
    #[doc(hidden)]
    pub async fn open_exempting(
        url: &str,
        timeout: Duration,
        quiet: Duration,
        ports: &[u16],
    ) -> anyhow::Result<Self> {
        if let Ok(mut g) = EXEMPT_PORTS.lock() {
            g.get_or_insert_with(HashSet::new)
                .extend(ports.iter().copied());
        }
        Self::open_inner(url, timeout, quiet, false, false).await
    }

    async fn open_page(
        browser: Arc<Browser>,
        url: &str,
        timeout: Duration,
        quiet: Duration,
        allow_private: bool,
    ) -> anyhow::Result<Self> {
        let mut ctx_params = CreateBrowserContextParams::default();
        if !allow_private {
            let port = PROXY_PORT.load(Ordering::SeqCst);
            ctx_params.proxy_server = Some(format!("http://127.0.0.1:{port}"));
            ctx_params.proxy_bypass_list = Some("<-loopback>".into());
        }
        let ctx = browser.create_browser_context(ctx_params).await?;
        let mut me = Self {
            page: None,
            browser: browser.clone(),
            ctx: Some(ctx.clone()),
            timeout,
            quiet,
            sent_once: false,
        };
        match Self::load(&browser, ctx, url, timeout, allow_private, &mut me.page).await {
            Ok(()) => Ok(me),
            Err(e) => {
                me.close().await;
                Err(e)
            }
        }
    }

    async fn load(
        browser: &Browser,
        ctx: BrowserContextId,
        url: &str,
        timeout: Duration,
        allow_private: bool,
        slot: &mut Option<Page>,
    ) -> anyhow::Result<()> {
        let params = CreateTargetParams::builder()
            .url("about:blank")
            .browser_context_id(ctx)
            .build()
            .map_err(|e| anyhow!(e))?;
        let page = browser.new_page(params).await?;
        *slot = Some(page.clone());
        if !allow_private {
            page.evaluate_on_new_document("window.open = () => null;")
                .await?;
        }
        match tokio::time::timeout(timeout, page.goto(url)).await {
            Ok(Ok(_)) => Ok(()),
            Ok(Err(e)) => Err(e.into()),
            Err(_) => Err(anyhow!("halaman terlalu lama dimuat")),
        }
    }

    async fn body_text(page: &Page) -> Option<String> {
        page.evaluate("document.body ? document.body.innerText : ''")
            .await
            .ok()?
            .into_value::<String>()
            .ok()
    }

    async fn eval_bool(page: &Page, js: &str) -> bool {
        match page.evaluate(js).await {
            Ok(r) => r.into_value::<bool>().unwrap_or(false),
            Err(_) => false,
        }
    }

    /// Tunggu sampai teks halaman tidak berubah selama `quiet`, paling lama `max`.
    async fn wait_quiet(page: &Page, quiet: Duration, max: Duration) {
        let end = Instant::now() + max;
        let mut last = Self::body_text(page).await;
        let mut since = Instant::now();
        while Instant::now() < end {
            tokio::time::sleep(POLL).await;
            let now = Self::body_text(page).await;
            if now != last {
                last = now;
                since = Instant::now();
            } else if since.elapsed() >= quiet {
                return;
            }
        }
    }

    async fn send_inner(&mut self, text: &str) -> Option<String> {
        let page = self.page.as_ref()?.clone();
        let deadline = Instant::now() + self.timeout;
        // Kotak input bisa muncul belakangan (SPA): tunggu sebentar.
        let input_wait = Instant::now() + self.timeout.min(Duration::from_secs(3));
        while !Self::eval_bool(&page, FIND_INPUT_JS).await {
            if Instant::now() >= input_wait {
                return None;
            }
            tokio::time::sleep(POLL).await;
        }
        // Tunggu halaman tenang dulu: UI yang dimuat belakangan (app Gradio, SPA) jangan sampai
        // terbaca sebagai balasan.
        let settle = if self.sent_once { SETTLE } else { SETTLE_FIRST };
        self.sent_once = true;
        Self::wait_quiet(&page, settle, SETTLE_MAX.min(self.timeout / 2)).await;
        let before = Self::body_text(&page).await?;
        Self::eval_bool(&page, CLEAR_INPUT_JS).await;
        let el = page.find_element("[data-cek-input]").await.ok()?;
        el.click().await.ok()?;
        if text.contains('\n') {
            // type_str tidak kenal tombol untuk "\n", dan Enter di tengah pesan akan mengirim potongan.
            // Pesan multi-baris dimasukkan sekaligus seperti ditempel, lalu dikirim dengan Enter.
            page.execute(InsertTextParams::new(text)).await.ok()?;
        } else {
            el.type_str(text).await.ok()?;
        }
        el.press_key("Enter").await.ok()?;

        let mut last = before.clone();
        let mut changed_at = Instant::now();
        let mut fell_back = false;
        let sent_at = Instant::now();
        loop {
            tokio::time::sleep(POLL).await;
            let now = Self::body_text(&page).await.unwrap_or_else(|| last.clone());
            if now != last {
                last = now;
                changed_at = Instant::now();
            }
            let grown = extract_reply(&before, &last, text);
            if !fell_back
                && grown.is_none()
                && sent_at.elapsed() >= Duration::from_secs(1).min(self.timeout / 2)
            {
                fell_back = true;
                // Hanya kalau Enter jelas tidak mengirim (teks masih di kotak input): klik tombol kirim
                // di form/saudara yang sama. Balasan yang sekadar lambat tidak memicu kirim ulang.
                if Self::eval_bool(&page, INPUT_HAS_TEXT_JS).await {
                    let sent = serde_json::to_string(text).unwrap_or_else(|_| "\"\"".into());
                    Self::eval_bool(&page, &format!("{CLICK_SUBMIT_JS}({sent})")).await;
                }
            }
            if grown.is_some() && changed_at.elapsed() >= self.quiet {
                return grown;
            }
            if Instant::now() >= deadline {
                return grown;
            }
        }
    }
}

/// Teks baru dibanding sebelum kirim; pesan kita sendiri (kalau di-echo halaman) dibuang.
fn extract_reply(before: &str, after: &str, sent: &str) -> Option<String> {
    let raw = match after.strip_prefix(before) {
        Some(tail) => tail.to_string(),
        None => {
            // Balasan disisipkan di tengah (mis. di atas tombol "Kirim"): buang baris awal dan akhir
            // yang sama, sisanya baris baru. Baris yang mengulang teks lama tetap terhitung.
            let b: Vec<&str> = before.lines().collect();
            let a: Vec<&str> = after.lines().collect();
            let head = b.iter().zip(&a).take_while(|(x, y)| x == y).count();
            let tail = b[head..]
                .iter()
                .rev()
                .zip(a[head..].iter().rev())
                .take_while(|(x, y)| x == y)
                .count();
            a[head..a.len() - tail].join("\n")
        }
    };
    // Kalau pesan kita ikut tampil (gema, atau halaman menggambar ulang seluruh percakapan),
    // balasan = teks sesudahnya. Baris yang persis pesan kita (gelembung kita) diutamakan, dan
    // kalau sesudahnya masih kosong berarti balasan belum datang. Tanpa gelembung, pakai teks
    // sesudah kemunculan pertama; kalau itu kosong, balasan sendiri yang mengutip pesan kita,
    // jadi pakai semua teks baru. Pesan multi-baris dicocokkan lewat baris pertamanya.
    let sent = sent.trim();
    let first_line = sent.lines().next().unwrap_or("").trim();
    let line_mark = [sent, first_line]
        .into_iter()
        .filter(|m| !m.is_empty())
        .find_map(|m| {
            let mut at = 0;
            for line in raw.split_inclusive('\n') {
                if line.trim() == m {
                    return Some(&raw[at + line.len()..]);
                }
                at += line.len();
            }
            None
        });
    // Hanya kalau pesan kita menutup barisnya (gema "kamu: tes"); pesan yang dikutip di tengah
    // kalimat balasan ("dapat: [tes]") bukan penanda.
    let text_mark = (!sent.is_empty())
        .then(|| raw.find(sent).map(|i| &raw[i + sent.len()..]))
        .flatten()
        .filter(|rest| rest.split('\n').next().unwrap_or("").trim().is_empty());
    let cleaned = if raw.trim() == sent {
        // Baru gema pesan kita; balasan belum datang.
        ""
    } else if let Some(after) = line_mark {
        after
    } else {
        text_mark
            .filter(|t| !t.trim().is_empty())
            .unwrap_or(raw.as_str())
    };
    let t = cleaned.trim();
    if t.is_empty() {
        None
    } else {
        Some(t.chars().take(MAX_REPLY).collect())
    }
}

#[async_trait]
impl Connector for WebchatConnector {
    async fn send(&mut self, text: &str) -> Option<String> {
        // Batas keras: timeout + sedikit ruang untuk CDP, supaya tidak pernah menggantung.
        let hard = self.timeout + Duration::from_secs(5);
        tokio::time::timeout(hard, self.send_inner(text))
            .await
            .ok()
            .flatten()
    }

    async fn close(&mut self) {
        let t = Duration::from_secs(5);
        if let Some(page) = self.page.take() {
            let _ = tokio::time::timeout(t, page.close()).await;
        }
        if let Some(ctx) = self.ctx.take() {
            let _ = tokio::time::timeout(t, self.browser.dispose_browser_context(ctx)).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reply_is_suffix_diff() {
        assert_eq!(
            extract_reply("Halo", "Halo\nBot: hai", "x").as_deref(),
            Some("Bot: hai")
        );
    }

    #[test]
    fn echo_of_sent_text_is_removed() {
        assert_eq!(
            extract_reply("a", "a\nkamu: tes\nbalas", "tes").as_deref(),
            Some("balas")
        );
        assert_eq!(extract_reply("a", "a\ntes", "tes"), None);
    }

    #[test]
    fn unchanged_is_none_and_reply_is_capped() {
        assert_eq!(extract_reply("a", "a", "x"), None);
        let long = "z".repeat(5000);
        let r = extract_reply("", &long, "x").unwrap();
        assert_eq!(r.chars().count(), MAX_REPLY);
    }

    #[test]
    fn repeated_reply_inserted_before_footer_is_found() {
        // Halaman demo: log balasan, lalu tombol "Kirim" di bawahnya. Agent mengulang kalimat lama.
        let before = "Chat demo\nHalo kak! Kirim 12 kata.\nTerima kasih kak\n\nKirim";
        let after = "Chat demo\nHalo kak! Kirim 12 kata.\nTerima kasih kak\nHalo kak! Kirim 12 kata.\n\nKirim";
        assert_eq!(
            extract_reply(before, after, "Untungnya berapa?").as_deref(),
            Some("Halo kak! Kirim 12 kata.")
        );
    }

    #[test]
    fn rerendered_conversation_takes_text_after_our_message() {
        // Gradio menggambar ulang seluruh percakapan (plus "Error" dll) di tengah halaman.
        let before = "Judul\nhalo\nbalasan satu\nKirim";
        let after = "Judul\nError\nGradio ChatInterface\nhalo\nbalasan satu\nlagi dong\nassistant\nbalasan dua\nKirim";
        assert_eq!(
            extract_reply(before, after, "lagi dong").as_deref(),
            Some("assistant\nbalasan dua")
        );
    }

    #[test]
    fn reply_that_quotes_our_message_is_kept() {
        // Bot yang mengutip pesan kita ("You typed: ..."): ambil sesudah kemunculan pertama (gelembung kita).
        assert_eq!(
            extract_reply(
                "Judul\nKirim",
                "Judul\nhalo bot\nYou typed: halo bot\nKirim",
                "halo bot"
            )
            .as_deref(),
            Some("You typed: halo bot")
        );
    }

    #[test]
    fn message_quoted_mid_line_is_not_an_echo_mark() {
        assert_eq!(
            extract_reply("Judul\nKirim", "Judul\ndapat 1: [halo]\nKirim", "halo").as_deref(),
            Some("dapat 1: [halo]")
        );
    }

    #[test]
    fn reply_quoting_our_message_without_echo_is_kept() {
        // Halaman tanpa gelembung pesan kita; balasan mengutip pesannya di ujung.
        assert_eq!(
            extract_reply("Judul\nKirim", "Judul\ndapat: halo\nKirim", "halo").as_deref(),
            Some("dapat: halo")
        );
    }

    #[test]
    fn non_prefix_change_uses_new_lines() {
        assert_eq!(extract_reply("a\nb", "a\nc\nb", "x").as_deref(), Some("c"));
    }
}
