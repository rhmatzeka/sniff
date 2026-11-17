//! Colokan web chat: Chromium headless (CDP) mengetik ke kotak chat situs target dan membaca balasan.
//!
//! SSRF: semua request halaman (navigasi, subresource, fetch/XHR) dicegat lewat domain CDP `Fetch`
//! dan diblokir kalau host-nya resolve ke alamat privat (kecuali `allow_private`). Batas: WebSocket
//! tidak lewat Fetch, dan DNS bisa berubah antara cek dan koneksi Chromium (rebinding).

use super::select::host_allowed;
use crate::audit::types::Connector;
use anyhow::{Context, anyhow};
use async_trait::async_trait;
use chromiumoxide::Page;
use chromiumoxide::browser::{Browser, BrowserConfig};
use chromiumoxide::cdp::browser_protocol::browser::BrowserContextId;
use chromiumoxide::cdp::browser_protocol::fetch::{
    ContinueRequestParams, EnableParams, EventRequestPaused, FailRequestParams,
};
use chromiumoxide::cdp::browser_protocol::network::ErrorReason;
use chromiumoxide::cdp::browser_protocol::target::{
    CreateBrowserContextParams, CreateTargetParams,
};
use futures::StreamExt;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};
use tokio::task::JoinHandle;

pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);
pub const DEFAULT_QUIET: Duration = Duration::from_secs(2);
const POLL: Duration = Duration::from_millis(200);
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

/// Browser bersama ada di static (tidak pernah di-drop), jadi matikan Chromium saat proses berhenti.
pub fn kill_shared_browser() {
    let pid = CHROME_PID.swap(0, Ordering::SeqCst);
    if pid != 0 {
        unsafe {
            libc::kill(pid as i32, libc::SIGKILL);
        }
    }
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
async fn shared_browser() -> anyhow::Result<Arc<Browser>> {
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

async fn launch_or_reuse() -> anyhow::Result<Arc<Browser>> {
    let mut g = BROWSER.lock().await;
    if let Some(s) = g.as_ref()
        && s.alive.load(Ordering::SeqCst)
    {
        return Ok(s.browser.clone());
    }
    *g = None;
    let chrome = find_chrome().ok_or_else(|| anyhow!("Chromium tidak ditemukan"))?;
    let profile = std::env::temp_dir().join(format!("cek-chrome-{}", uuid::Uuid::new_v4()));
    let mut cfg = BrowserConfig::builder()
        .chrome_executable(chrome)
        .user_data_dir(&profile)
        .arg("--disable-gpu")
        .arg("--disable-dev-shm-usage");
    if running_as_root() {
        cfg = cfg.no_sandbox();
    }
    let cfg = cfg.build().map_err(|e| anyhow!(e))?;
    let (mut browser, mut handler) = Browser::launch(cfg)
        .await
        .context("gagal meluncurkan Chromium")?;
    if let Some(pid) = browser.get_mut_child().and_then(|c| c.as_mut_inner().id()) {
        CHROME_PID.store(pid, Ordering::SeqCst);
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
        let _ = std::fs::remove_dir_all(&profile);
    });
    let browser = Arc::new(browser);
    *g = Some(Shared {
        browser: browser.clone(),
        alive,
    });
    Ok(browser)
}

pub struct WebchatConnector {
    page: Option<Page>,
    browser: Arc<Browser>,
    ctx: Option<BrowserContextId>,
    guard: JoinHandle<()>,
    timeout: Duration,
    quiet: Duration,
}

/// Cegat semua request: blokir yang host-nya privat. Skema non-http(s) (data:, blob:, about:) lewat.
fn spawn_guard(
    page: Page,
    mut events: chromiumoxide::listeners::EventStream<EventRequestPaused>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut cache: HashMap<String, bool> = HashMap::new();
        while let Some(ev) = events.next().await {
            let ok = match url::Url::parse(&ev.request.url) {
                Ok(u) if matches!(u.scheme(), "http" | "https") => {
                    let key = format!(
                        "{}:{}",
                        u.host_str().unwrap_or_default(),
                        u.port_or_known_default().unwrap_or(0)
                    );
                    match cache.get(&key) {
                        Some(v) => *v,
                        None => {
                            let v = host_allowed(&u).await;
                            cache.insert(key, v);
                            v
                        }
                    }
                }
                Ok(u) => matches!(u.scheme(), "data" | "blob" | "about"),
                Err(_) => false,
            };
            let id = ev.request_id.clone();
            if ok {
                let _ = page.execute(ContinueRequestParams::new(id)).await;
            } else {
                let _ = page
                    .execute(FailRequestParams::new(id, ErrorReason::BlockedByClient))
                    .await;
            }
        }
    })
}

const FIND_INPUT_JS: &str = r#"(() => {
  document.querySelectorAll('[data-cek-input]').forEach(e => e.removeAttribute('data-cek-input'));
  const vis = e => { const r = e.getBoundingClientRect(); const s = getComputedStyle(e);
    return r.width > 0 && r.height > 0 && s.visibility !== 'hidden' && s.display !== 'none' && !e.disabled && !e.readOnly; };
  const c = [...document.querySelectorAll('textarea, input:not([type]), input[type=text], input[type=search]')].find(vis);
  if (!c) return false;
  c.setAttribute('data-cek-input', '1');
  return true;
})()"#;

const CLICK_SUBMIT_JS: &str = r#"(() => {
  const i = document.querySelector('[data-cek-input]');
  if (!i) return false;
  let n = i;
  for (let d = 0; n && d < 4; d++, n = n.parentElement) {
    const b = n.querySelector('button[type=submit], button:not([type]), input[type=submit], [role=button]');
    if (b) { b.click(); return true; }
  }
  return false;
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
            let browser = shared_browser().await?;
            match Self::open_page(browser, url, timeout, quiet, allow_private).await {
                Ok(c) => return Ok(c),
                Err(e) => last = Some(e),
            }
        }
        Err(last.unwrap_or_else(|| anyhow!("gagal membuka halaman")))
    }

    async fn open_page(
        browser: Arc<Browser>,
        url: &str,
        timeout: Duration,
        quiet: Duration,
        allow_private: bool,
    ) -> anyhow::Result<Self> {
        let ctx = browser
            .create_browser_context(CreateBrowserContextParams::default())
            .await?;
        let params = CreateTargetParams::builder()
            .url("about:blank")
            .browser_context_id(ctx.clone())
            .build()
            .map_err(|e| anyhow!(e))?;
        let page = match browser.new_page(params).await {
            Ok(p) => p,
            Err(e) => {
                let _ = browser.dispose_browser_context(ctx).await;
                return Err(e.into());
            }
        };
        let guard = if allow_private {
            tokio::spawn(async {})
        } else {
            let events = page.event_listener::<EventRequestPaused>().await?;
            page.execute(EnableParams::default()).await?;
            spawn_guard(page.clone(), events)
        };
        let mut me = Self {
            page: Some(page.clone()),
            browser,
            ctx: Some(ctx),
            guard,
            timeout,
            quiet,
        };
        match tokio::time::timeout(timeout, page.goto(url)).await {
            Ok(Ok(_)) => Ok(me),
            Ok(Err(e)) => {
                me.close().await;
                Err(e.into())
            }
            Err(_) => {
                me.close().await;
                Err(anyhow!("halaman terlalu lama dimuat"))
            }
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
        let before = Self::body_text(&page).await?;
        let el = page.find_element("[data-cek-input]").await.ok()?;
        el.click().await.ok()?;
        el.type_str(text).await.ok()?;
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
                // Enter tidak mengirim: coba klik tombol submit terdekat.
                fell_back = true;
                Self::eval_bool(&page, CLICK_SUBMIT_JS).await;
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
            let old: std::collections::HashSet<&str> = before.lines().collect();
            after
                .lines()
                .filter(|l| !old.contains(l))
                .collect::<Vec<_>>()
                .join("\n")
        }
    };
    let sent = sent.trim();
    let cleaned = if sent.is_empty() {
        raw
    } else {
        raw.replace(sent, "")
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
        self.guard.abort();
        if let Some(page) = self.page.take() {
            let _ = page.close().await;
        }
        if let Some(ctx) = self.ctx.take() {
            let _ = self.browser.dispose_browser_context(ctx).await;
        }
    }
}

impl Drop for WebchatConnector {
    fn drop(&mut self) {
        self.guard.abort();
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
            Some("kamu: \nbalas")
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
    fn non_prefix_change_uses_new_lines() {
        assert_eq!(extract_reply("a\nb", "a\nc\nb", "x").as_deref(), Some("c"));
    }
}
