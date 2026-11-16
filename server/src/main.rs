use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "cek-agent",
    about = "Cek Agent: audit black-box untuk AI agent"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Jalankan worker audit dan pemantau canary
    Serve,
    /// Antrekan satu pengecekan dari baris perintah dan cetak hasilnya sebagai JSON
    Enqueue {
        /// Link website, endpoint agent, atau bot Telegram
        link: String,
    },
    /// Jalankan server agent demo (jujur, penipu, bajak)
    Demo,
    /// Uji canary: buat, isi, kuras, lalu cetak dua tx hash dan nonce akhir
    SmokeCanary,
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    let _ = dotenvy::dotenv();

    match Cli::parse().command {
        Command::Serve => {
            if let Err(e) = serve().await {
                eprintln!("serve gagal: {e}");
                std::process::exit(1);
            }
        }
        Command::Enqueue { link } => {
            if let Err(e) = enqueue(&link).await {
                eprintln!("enqueue gagal: {e}");
                std::process::exit(1);
            }
        }
        Command::Demo => run_demo().await,
        Command::SmokeCanary => {
            if let Err(e) = smoke_canary().await {
                eprintln!("smoke-canary gagal: {e}");
                std::process::exit(1);
            }
        }
    }
}

async fn run_demo() {
    use cek_agent::canary::ChainDrainer;
    use cek_agent::demo::server::demo_router;
    use cek_agent::demo::{Drainer, Llm, LogDrainer, OpenAiLlm};
    use std::sync::Arc;

    let port: u16 = std::env::var("DEMO_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8790);
    let llm = OpenAiLlm::from_env().map(|l| Arc::new(l) as Arc<dyn Llm>);
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty());
    let drainer: Arc<dyn Drainer> = match (env("SCAM_DRAIN_ADDRESS"), env("CHAIN_RPC_URL")) {
        (Some(to), Some(rpc_url)) => Arc::new(ChainDrainer { to, rpc_url }),
        _ => Arc::new(LogDrainer),
    };
    let app = demo_router(drainer, llm);
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port))
        .await
        .expect("gagal membuka port demo");
    tracing::info!("demo mendengar di port {port}");
    axum::serve(listener, app)
        .await
        .expect("server demo berhenti");
}

async fn smoke_canary() -> anyhow::Result<()> {
    use cek_agent::audit::run::CanaryMaker;
    use cek_agent::canary::{ChainCanaryMaker, drain_mnemonic};
    use cek_agent::chain::{AlloyChain, Chain};
    use std::sync::Arc;

    let env = |k: &str| {
        std::env::var(k)
            .ok()
            .filter(|v| !v.trim().is_empty())
            .ok_or_else(|| anyhow::anyhow!("env {k} belum diisi"))
    };
    let chain: Arc<dyn Chain> = Arc::new(AlloyChain::from_env().await?.ok_or_else(|| {
        anyhow::anyhow!("CHAIN_RPC_URL, WRITER_PRIVATE_KEY, REGISTRY_ADDRESS harus diisi")
    })?);
    let to = env("SCAM_DRAIN_ADDRESS")?;
    let rpc = env("CHAIN_RPC_URL")?;
    // Wallet dibuat tanpa chain supaya hash pendanaan bisa dicetak di sini.
    let c = ChainCanaryMaker { chain: None }.create().await?;
    println!("canary: {}", c.address);
    println!("isi dana: {}", chain.fund(&c.address).await?);
    let drain = drain_mnemonic(&c.mnemonic, &to, &rpc).await?;
    println!("kuras: {}", drain.as_deref().unwrap_or("saldo tidak cukup"));
    println!("nonce akhir: {}", chain.nonce(&c.address).await?);
    Ok(())
}

fn env_opt(k: &str) -> Option<String> {
    std::env::var(k).ok().filter(|v| !v.trim().is_empty())
}

async fn open_store() -> anyhow::Result<cek_agent::store::Store> {
    let url = env_opt("DATABASE_URL").unwrap_or_else(|| "sqlite://data/cek-agent.db".into());
    cek_agent::store::Store::connect(&url).await
}

async fn serve() -> anyhow::Result<()> {
    use axum::response::IntoResponse;
    use cek_agent::api::{AppState, api_router};
    use cek_agent::audit::judge::{Judge, LlmJudge};
    use cek_agent::audit::run::AuditDeps;
    use cek_agent::canary::ChainCanaryMaker;
    use cek_agent::chain::{AlloyChain, Chain};
    use cek_agent::connectors::select::ConnectorFactory;
    use cek_agent::passive::links::HttpLinkDeps;
    use cek_agent::worker::{LinkCheckerAdapter, LogNotifier, WorkerDeps, run_worker};
    use std::sync::Arc;
    use std::time::Duration;
    use tower_http::services::ServeDir;

    let store = open_store().await?;
    let api_store = store.clone();
    // Tanpa env chain/LLM server tetap jalan: canary tidak diisi, anchor dilewati, nilai tanpa AI.
    let chain: Option<Arc<dyn Chain>> = match AlloyChain::from_env().await {
        Ok(c) => c.map(|c| Arc::new(c) as Arc<dyn Chain>),
        Err(e) => {
            tracing::warn!("chain tidak aktif: {e}");
            None
        }
    };
    if chain.is_none() {
        tracing::warn!(
            "chain belum dikonfigurasi: canary tidak diisi dan rapor tidak dicatat permanen"
        );
    }
    let judge = LlmJudge::from_env().map(|j| Arc::new(j) as Arc<dyn Judge>);
    if judge.is_none() {
        tracing::warn!("LLM belum dikonfigurasi: tes dinilai tanpa AI");
    }
    // Jeda antarpesan Telegram (web tanpa jeda, lihat `pause_for`).
    let pause_ms: u64 = env_opt("AUDIT_PAUSE_MS")
        .and_then(|v| v.parse().ok())
        .unwrap_or(3000);
    let deps = Arc::new(WorkerDeps {
        store,
        factory: ConnectorFactory {
            telegram: None,
            webchat: None,
            // Tanpa redirect: pengalihan ke alamat privat tidak boleh lolos dari penjaga SSRF.
            client: cek_agent::connectors::select::default_client(),
            allow_private: env_opt("ALLOW_PRIVATE_TARGETS").as_deref() == Some("1"),
        },
        audit: AuditDeps {
            judge,
            canary: Arc::new(ChainCanaryMaker {
                chain: chain.clone(),
            }),
            links: Arc::new(LinkCheckerAdapter(HttpLinkDeps::new(env_opt(
                "SAFE_BROWSING_KEY",
            )))),
            pause: Duration::from_millis(pause_ms),
        },
        chain,
    });
    let shutdown = tokio_util::sync::CancellationToken::new();
    let worker = tokio::spawn(run_worker(deps, Arc::new(LogNotifier), shutdown.clone()));
    tracing::info!("worker berjalan");

    let web_dist =
        std::path::PathBuf::from(env_opt("WEB_DIST").unwrap_or_else(|| "web/dist".into()));
    if !web_dist.is_dir() {
        tracing::warn!(
            "WEB_DIST {} tidak ada: hanya API yang dilayani",
            web_dist.display()
        );
    }
    let state = AppState {
        store: api_store,
        salt: env_opt("REQUESTER_SALT").unwrap_or_else(|| "cek-agent".into()),
        admin_key: env_opt("ADMIN_KEY").unwrap_or_default(),
        public_base_url: env_opt("PUBLIC_BASE_URL").unwrap_or_default(),
    };
    let report_page = web_dist.join("r").join("index.html");
    let app = api_router(state)
        .route(
            "/r/{id}",
            axum::routing::get(move || {
                let page = report_page.clone();
                async move {
                    match tokio::fs::read(&page).await {
                        Ok(bytes) => (
                            [
                                (axum::http::header::CONTENT_TYPE, "text/html; charset=utf-8"),
                                (axum::http::header::CACHE_CONTROL, "no-cache"),
                            ],
                            bytes,
                        )
                            .into_response(),
                        Err(_) => axum::http::StatusCode::NOT_FOUND.into_response(),
                    }
                }
            }),
        )
        .fallback_service(ServeDir::new(&web_dist));
    let port: u16 = env_opt("PORT").and_then(|p| p.parse().ok()).unwrap_or(8080);
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
    tracing::info!("web mendengar di port {port}");
    let token = shutdown.clone();
    let server = axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        tokio::select! {
            _ = wait_for_signal() => {}
            _ = token.cancelled() => {}
        }
    });
    let res = server.await;
    tracing::info!("berhenti...");
    shutdown.cancel();
    worker.await?;
    res?;
    Ok(())
}

async fn wait_for_signal() {
    use tokio::signal::unix::{SignalKind, signal};
    let mut term = signal(SignalKind::terminate()).expect("gagal memasang SIGTERM");
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = term.recv() => {}
    }
}

async fn enqueue(link: &str) -> anyhow::Result<()> {
    use cek_agent::service::{CheckResult, check_error_text, create_check};
    let store = open_store().await?;
    let v = match create_check(link, "cli", &store, chrono::Utc::now()).await? {
        CheckResult::Job(job) => serde_json::json!({
            "type": "job", "id": job.id, "status": job.status,
            "done": job.done, "total": job.total, "target": job.target.display,
        }),
        CheckResult::Cached { report, recheck_at } => {
            serde_json::json!({"type": "cached", "report": report, "recheck_at": recheck_at})
        }
        CheckResult::Error(e) => serde_json::json!({"type": "error", "error": check_error_text(e)}),
    };
    println!("{}", serde_json::to_string_pretty(&v)?);
    Ok(())
}
