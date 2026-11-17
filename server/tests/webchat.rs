use async_trait::async_trait;
use axum::Router;
use axum::response::Html;
use axum::routing::get;
use cek_agent::audit::run::{AuditDeps, CanaryMaker, LinkChecker, NewCanary, run_audit};
use cek_agent::audit::types::{Connector, Finding, Verdict};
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
