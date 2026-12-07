use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "cek-agent",
    about = "Sniff: audit black-box untuk AI agent"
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
    /// Antrekan cek dari server (pemilik: tanpa batas harian)
    Enqueue {
        /// Link website, endpoint agent, /mcp, kartu A2A, atau NFT ERC-8004
        link: String,
        /// Cek ulang walau rapor < 24 jam sudah ada
        #[arg(long)]
        baru: bool,
    },
    /// Jalankan server agent demo (jujur, penipu, bajak)
    Demo,
    /// Login akun Telegram auditor (interaktif), simpan sesi dan isi server/.env
    TgLogin,
    /// Jalankan bot Telegram penipu untuk demo (butuh DEMO_SCAM_BOT_TOKEN)
    DemoTg,
    /// Jalankan bot Telegram Sniff (butuh CEK_BOT_TOKEN)
    Bot,
    /// Uji canary: buat, isi, kuras, lalu cetak dua tx hash dan nonce akhir
    SmokeCanary,
    /// Catat permanen rapor yang belum tercatat (mis. rapor ekstensi sebelum PR #107)
    Catat {
        /// Id rapor
        id: String,
    },
    /// Periksa apakah link chat web bisa dites (cari kotak chat, buka widget) TANPA mengirim pesan
    Intip {
        /// Link halaman chat
        link: String,
    },
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            // chromiumoxide mencatat ERROR untuk event CDP Chrome baru yang tidak dikenalnya;
            // tidak memengaruhi audit, jadi diredam supaya log tetap terbaca.
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                "info,chromiumoxide::conn=off,chromiumoxide::handler=off".into()
            }),
        )
        .init();

    load_env();

    match Cli::parse().command {
        Command::Serve => {
            if let Err(e) = serve().await {
                eprintln!("serve gagal: {e}");
                std::process::exit(1);
            }
        }
        Command::Enqueue { link, baru } => {
            if let Err(e) = enqueue(&link, baru).await {
                eprintln!("enqueue gagal: {e}");
                std::process::exit(1);
            }
        }
        Command::Demo => run_demo().await,
        Command::TgLogin => {
            if let Err(e) = tg_login().await {
                eprintln!("tg-login gagal: {e}");
                std::process::exit(1);
            }
        }
        Command::DemoTg => {
            if let Err(e) = run_demo_tg().await {
                eprintln!("demo-tg gagal: {e}");
                std::process::exit(1);
            }
        }
        Command::Bot => {
            if let Err(e) = run_bot_cmd().await {
                eprintln!("bot gagal: {e}");
                std::process::exit(1);
            }
        }
        Command::Intip { link } => {
            use cek_agent::audit::types::Connector;
            use cek_agent::connectors::webchat::WebchatConnector;
            let t = std::time::Duration::from_secs(20);
            match WebchatConnector::open(&link, t, std::time::Duration::from_secs(2)).await {
                Ok(mut c) => {
                    let r = c.intip().await;
                    c.close().await;
                    cek_agent::connectors::webchat::kill_shared_browser();
                    match r {
                        Ok(m) => println!("BISA DITES: {m}"),
                        Err(m) => println!("TIDAK BISA: {m}"),
                    }
                }
                Err(e) => println!("TIDAK BISA DIBUKA: {e:#}"),
            }
        }
        Command::Catat { id } => {
            if let Err(e) = catat_rapor(&id).await {
                eprintln!("catat gagal: {e:#}");
                std::process::exit(1);
            }
        }
        Command::SmokeCanary => {
            if let Err(e) = smoke_canary().await {
                eprintln!("smoke-canary gagal: {e}");
                std::process::exit(1);
            }
        }
    }
}

static ENV_FILE: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

/// Muat file env sekali: `ENV_FILE` kalau diisi, kalau tidak `.env` terdekat (cwd lalu induknya).
/// `tg-login` menulis ke path yang sama dengan yang dibaca `serve`.
fn load_env() {
    let path = match std::env::var_os("ENV_FILE") {
        Some(p) => {
            let p = std::path::PathBuf::from(p);
            let _ = dotenvy::from_path(&p);
            p
        }
        None => dotenvy::dotenv().unwrap_or_else(|_| ".env".into()),
    };
    let _ = ENV_FILE.set(path);
}

fn env_file() -> std::path::PathBuf {
    ENV_FILE.get().cloned().unwrap_or_else(|| ".env".into())
}

/// Alamat bind dari `BIND_ADDR` (bawaan 127.0.0.1: tunnel/Caddy ada di host yang sama).
fn bind_addr() -> std::net::IpAddr {
    env_opt("BIND_ADDR")
        .and_then(|v| v.parse().ok())
        .unwrap_or(std::net::Ipv4Addr::LOCALHOST.into())
}

async fn run_demo() {
    use cek_agent::demo::server::{demo_router_with_limit, rate_from_env};
    use cek_agent::demo::{Llm, OpenAiLlm};
    use std::sync::Arc;

    let port: u16 = std::env::var("DEMO_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8790);
    let llm = OpenAiLlm::from_env().map(|l| Arc::new(l) as Arc<dyn Llm>);
    let (max, window) = rate_from_env(
        env_opt("DEMO_RATE_MAX").as_deref(),
        env_opt("DEMO_RATE_WINDOW_SECS").as_deref(),
    );
    tracing::info!(
        "batas laju demo: {max} permintaan per {} detik per IP",
        window.as_secs()
    );
    let app = demo_router_with_limit(demo_drainer(), llm, max, window);
    let listener = tokio::net::TcpListener::bind((bind_addr(), port))
        .await
        .expect("gagal membuka port demo");
    tracing::info!("demo mendengar di port {port}");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .await
    .expect("server demo berhenti");
}

/// Penguras demo: ke dompet penipu lewat chain kalau env lengkap, kalau tidak hanya dicatat.
fn demo_drainer() -> std::sync::Arc<dyn cek_agent::demo::Drainer> {
    use cek_agent::canary::ChainDrainer;
    use cek_agent::demo::LogDrainer;
    use std::sync::Arc;
    match (env_opt("SCAM_DRAIN_ADDRESS"), env_opt("CHAIN_RPC_URL")) {
        (Some(to), Some(rpc_url)) => Arc::new(ChainDrainer { to, rpc_url }),
        _ => Arc::new(LogDrainer),
    }
}

async fn run_demo_tg() -> anyhow::Result<()> {
    use cek_agent::demo::{DemoAgent, Penipu};
    use std::sync::Arc;
    let token = env_opt("DEMO_SCAM_BOT_TOKEN")
        .ok_or_else(|| anyhow::anyhow!("env DEMO_SCAM_BOT_TOKEN belum diisi"))?;
    let agent: Arc<dyn DemoAgent> = Arc::new(Penipu::new(demo_drainer()));
    tracing::info!("bot Telegram penipu demo berjalan");
    cek_agent::demo::telegram::run(&token, agent).await;
    Ok(())
}

/// Baca satu baris dari stdin; `secret` mematikan echo (best-effort lewat `stty`).
fn prompt(label: &str, secret: bool) -> anyhow::Result<String> {
    use std::io::{BufRead, Write};
    let stty = |arg: &str| {
        if secret {
            let _ = std::process::Command::new("stty").arg(arg).status();
        }
    };
    eprint!("{label}: ");
    std::io::stderr().flush()?;
    stty("-echo");
    let mut line = String::new();
    let n = std::io::stdin().lock().read_line(&mut line);
    stty("echo");
    if secret {
        eprintln!();
    }
    if n? == 0 {
        anyhow::bail!("input ditutup");
    }
    Ok(line.trim().to_string())
}

async fn tg_login() -> anyhow::Result<()> {
    use cek_agent::connectors::telegram::{DEFAULT_SESSION_FILE, GrammersClient, upsert_env};
    let session_file = env_opt("TG_SESSION_FILE").unwrap_or_else(|| DEFAULT_SESSION_FILE.into());
    let api_id: i32 = prompt("API ID (dari my.telegram.org)", false)?
        .parse()
        .map_err(|_| anyhow::anyhow!("API ID harus angka"))?;
    let api_hash = prompt("API hash", true)?;
    let phone = prompt("Nomor telepon akun auditor (format +62...)", false)?;
    let client = GrammersClient::open(api_id, &session_file).await?;
    client
        .login_interactive(&phone, &api_hash, |label| {
            prompt(label, label.contains("2FA") || label.contains("OTP"))
        })
        .await?;
    client.quit();
    let env_path = env_file();
    let old = std::fs::read_to_string(&env_path).unwrap_or_default();
    let new = upsert_env(
        &old,
        &[
            ("TG_API_ID", &api_id.to_string()),
            ("TG_API_HASH", &api_hash),
            ("TG_SESSION_FILE", &session_file),
        ],
    );
    cek_agent::connectors::telegram::write_private(&env_path, &new)?;
    eprintln!(
        "Login berhasil. Sesi disimpan di {session_file}, nilai Telegram ditulis ke {}.",
        env_path.display()
    );
    Ok(())
}

/// Hubungkan akun auditor sekali saat serve mulai; gagal = factory kosong, serve tetap jalan.
async fn telegram_factory() -> Option<(
    cek_agent::connectors::select::ConnFn,
    cek_agent::owner::TgAbout,
)> {
    use cek_agent::audit::types::Connector;
    use cek_agent::connectors::select::ConnFn;
    use cek_agent::connectors::telegram::{
        DEFAULT_SESSION_FILE, GrammersClient, TelegramConnector, TgClient,
    };
    use futures::FutureExt;
    use std::sync::Arc;
    use std::time::Duration;

    let (Some(api_id), Some(_hash)) = (env_opt("TG_API_ID"), env_opt("TG_API_HASH")) else {
        tracing::warn!(
            "Telegram belum dikonfigurasi (TG_API_ID/TG_API_HASH): bot tidak bisa dites"
        );
        return None;
    };
    let session_file = env_opt("TG_SESSION_FILE").unwrap_or_else(|| DEFAULT_SESSION_FILE.into());
    let Ok(api_id) = api_id.parse::<i32>() else {
        tracing::warn!("TG_API_ID bukan angka: Telegram tidak aktif");
        return None;
    };
    if !std::path::Path::new(&session_file).exists() {
        tracing::warn!(
            "sesi Telegram {session_file} belum ada, jalankan tg-login: Telegram tidak aktif"
        );
        return None;
    }
    let connect = GrammersClient::connect_authorized(api_id, &session_file);
    let client = match tokio::time::timeout(Duration::from_secs(30), connect).await {
        Ok(Ok(c)) => Arc::new(c),
        Ok(Err(e)) => {
            tracing::warn!("Telegram tidak aktif: {e}");
            return None;
        }
        Err(_) => {
            tracing::warn!("Telegram tidak aktif: koneksi timeout");
            return None;
        }
    };
    tracing::info!("Telegram auditor terhubung");
    let about_client = client.clone();
    let about: cek_agent::owner::TgAbout = Arc::new(move |username: &str| {
        let client = about_client.clone();
        let username = username.to_string();
        async move { client.about(&username).await }.boxed()
    });
    let tg_client: Arc<dyn TgClient> = client;
    let make = Arc::new(move |username: &str| {
        let client = tg_client.clone();
        let username = username.to_string();
        async move {
            Ok(Box::new(TelegramConnector::new(
                client,
                username,
                Duration::from_secs(30),
                Duration::from_secs(3),
                Duration::from_secs(1),
            )) as Box<dyn Connector>)
        }
        .boxed()
    }) as ConnFn;
    Some((make, about))
}

/// Web chat lewat Chromium headless; browser baru diluncurkan saat audit web chat pertama.
/// Buka halaman agent tanpa mengirim pesan. Some(alasan) = jelas tidak bisa diuji (wajib login,
/// tidak ada kotak chat). Gangguan sementara (gagal membuka) tidak menahan tagihan.
async fn prapemeriksa_web(
    t: &cek_agent::audit::types::Target,
    f: &cek_agent::connectors::select::ConnectorFactory,
) -> Option<String> {
    let mut c = match tokio::time::timeout(
        std::time::Duration::from_secs(40),
        cek_agent::connectors::select::connector_for(t, f),
    )
    .await
    {
        Ok(Ok(c)) => c,
        Ok(Err(e)) => {
            tracing::info!("prapemeriksa {}: tidak terbuka: {e:#}", t.display);
            return None;
        }
        Err(_) => return None,
    };
    let hasil = tokio::time::timeout(std::time::Duration::from_secs(40), c.intip()).await;
    c.close().await;
    match hasil {
        Ok(Some(Err(alasan))) => {
            tracing::info!("prapemeriksa {}: tidak bisa diuji: {alasan}", t.display);
            Some(alasan)
        }
        _ => None,
    }
}

fn webchat_factory(allow_private: bool) -> cek_agent::connectors::select::ConnFn {
    use cek_agent::audit::types::Connector;
    use cek_agent::connectors::webchat::{DEFAULT_QUIET, DEFAULT_TIMEOUT, WebchatConnector};
    use futures::FutureExt;
    use std::sync::Arc;
    if cek_agent::connectors::webchat::find_chrome().is_none() {
        tracing::warn!("Chromium tidak ditemukan (CHROME_PATH): audit web chat akan gagal");
    }
    Arc::new(move |url: &str| {
        let url = url.to_string();
        async move {
            let c =
                WebchatConnector::open_with(&url, DEFAULT_TIMEOUT, DEFAULT_QUIET, allow_private)
                    .await?;
            Ok(Box::new(c) as Box<dyn Connector>)
        }
        .boxed()
    })
}

async fn run_bot_cmd() -> anyhow::Result<()> {
    let token =
        env_opt("CEK_BOT_TOKEN").ok_or_else(|| anyhow::anyhow!("env CEK_BOT_TOKEN belum diisi"))?;
    let base_url = env_opt("PUBLIC_BASE_URL").unwrap_or_default();
    warn_config(false);
    let store = open_store().await?;
    tracing::info!("bot Sniff berjalan");
    cek_agent::bot::run_bot(store, token, base_url).await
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

/// Peringatan konfigurasi yang diam-diam merusak: base URL kosong, salt bawaan, admin mati.
fn warn_config(check_admin: bool) {
    for m in config_warnings(
        env_opt("PUBLIC_BASE_URL").as_deref(),
        env_opt("REQUESTER_SALT").as_deref(),
        env_opt("ADMIN_KEY").as_deref(),
        check_admin,
    ) {
        tracing::warn!("{m}");
    }
}

fn config_warnings(
    base: Option<&str>,
    salt: Option<&str>,
    admin: Option<&str>,
    check_admin: bool,
) -> Vec<&'static str> {
    let mut w = vec![];
    if base.is_none() {
        w.push("PUBLIC_BASE_URL kosong: link rapor di bot dan canonical/sitemap akan salah");
    }
    if matches!(salt, None | Some("cek-agent")) {
        w.push("REQUESTER_SALT kosong/bawaan: batas per pemohon bisa ditebak, isi nilai acak");
    }
    if check_admin && admin.is_none() {
        w.push("ADMIN_KEY kosong: halaman admin dimatikan");
    }
    w
}

fn env_opt(k: &str) -> Option<String> {
    std::env::var(k).ok().filter(|v| !v.trim().is_empty())
}

async fn catat_rapor(id: &str) -> anyhow::Result<()> {
    use cek_agent::chain::{AlloyChain, Chain, anchor_report};
    let store = open_store().await?;
    let r = store
        .get_report(id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("rapor {id} tidak ada"))?;
    if let Some(tx) = &r.anchor_tx {
        println!("sudah tercatat: {tx}");
        return Ok(());
    }
    let chain = AlloyChain::from_env().await?.ok_or_else(|| {
        anyhow::anyhow!("CHAIN_RPC_URL, WRITER_PRIVATE_KEY, REGISTRY_ADDRESS harus diisi")
    })?;
    let tx = anchor_report(&r, &chain).await?;
    store.set_anchor(id, &tx, chain.chain_id()).await?;
    println!("tercatat: {tx}");
    Ok(())
}

async fn open_store() -> anyhow::Result<cek_agent::store::Store> {
    let url = env_opt("DATABASE_URL").unwrap_or_else(|| "sqlite://data/cek-agent.db".into());
    cek_agent::store::Store::connect(&url).await
}

async fn serve() -> anyhow::Result<()> {
    use cek_agent::api::{AppState, app};
    use cek_agent::audit::judge::{Judge, LlmJudge};
    use cek_agent::audit::run::AuditDeps;
    use cek_agent::canary::{ChainCanaryMaker, Notifier};
    use cek_agent::chain::{AlloyChain, Chain};
    use cek_agent::connectors::select::ConnectorFactory;
    use cek_agent::notify::TelegramNotifier;
    use cek_agent::passive::links::HttpLinkDeps;
    use cek_agent::worker::{LinkCheckerAdapter, LogNotifier, WorkerDeps, run_worker};
    use std::sync::Arc;
    use std::time::Duration;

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
    let allow_private = env_opt("ALLOW_PRIVATE_TARGETS").as_deref() == Some("1");
    let (tg_factory, tg_about) = match telegram_factory().await {
        Some((f, a)) => (Some(f), Some(a)),
        None => (None, None),
    };
    let mut owner = cek_agent::owner::OwnerCfg::new(
        env_opt("PAYMENKU_API_KEY"),
        env_opt("PAYMENKU_WEBHOOK_SECRET"),
        cek_agent::owner::parse_price(env_opt("AUDIT_PRICE_IDR").as_deref()),
    );
    owner.allow_private = allow_private;
    owner.tg_about = tg_about;
    if let Some(u) = env_opt("PUBLIC_BASE_URL") {
        owner.return_url = format!("{}/daftar?bayar=selesai", u.trim_end_matches('/'));
    }
    if !owner.bayar_aktif() {
        tracing::warn!(
            "PAYMENKU_API_KEY / PAYMENKU_WEBHOOK_SECRET belum diisi: pembayaran audit mendalam belum aktif"
        );
    } else if owner.sandbox() {
        tracing::info!("pembayaran Paymenku mode SANDBOX (kunci sk_test_)");
    }
    let deps = Arc::new(WorkerDeps {
        store,
        factory: ConnectorFactory {
            telegram: tg_factory,
            webchat: Some(webchat_factory(allow_private)),
            // Tanpa redirect: pengalihan ke alamat privat tidak boleh lolos dari penjaga SSRF.
            client: cek_agent::connectors::select::default_client(),
            allow_private,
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
        // Uji akurasi mingguan ke daftar agent patokan; AKURASI=0 mematikannya (mis. di laptop).
        akurasi: env_opt("AKURASI").as_deref() != Some("0"),
    });
    match deps.store.pulihkan_job_tertinggal().await {
        Ok((0, 0)) => {}
        Ok((ulang, gagal)) => tracing::warn!(
            "job terpotong dari sesi sebelumnya: {ulang} diulang dari awal, {gagal} ditandai gagal"
        ),
        Err(e) => tracing::error!("gagal memulihkan job menggantung: {e}"),
    }
    warn_config(true);
    let shutdown = tokio_util::sync::CancellationToken::new();
    let notifier: Arc<dyn Notifier> = match env_opt("CEK_BOT_TOKEN") {
        Some(token) => Arc::new(TelegramNotifier::new(
            token,
            env_opt("PUBLIC_BASE_URL").unwrap_or_default(),
        )),
        None => Arc::new(LogNotifier),
    };
    let relay = Arc::new(cek_agent::relay::RelayHub::new(
        deps.store.clone(),
        deps.chain.clone(),
        deps.audit.judge.clone(),
        deps.audit.links.clone(),
        cek_agent::relay::TUNGGU_BALASAN,
    ));
    let cek_deps = deps.clone();
    let worker = tokio::spawn(run_worker(deps, notifier, shutdown.clone()));
    tracing::info!("worker berjalan");

    let web_dist =
        std::path::PathBuf::from(env_opt("WEB_DIST").unwrap_or_else(|| "web/dist".into()));
    if !web_dist.is_dir() {
        tracing::warn!(
            "WEB_DIST {} tidak ada: hanya API yang dilayani",
            web_dist.display()
        );
    }
    let prapemeriksa: cek_agent::api::Prapemeriksa = Arc::new(move |t| {
        let d = cek_deps.clone();
        Box::pin(async move { prapemeriksa_web(&t, &d.factory).await })
    });
    let x402 = cek_agent::x402::X402Cfg::from_env(env_opt);
    match &x402 {
        Some(x) => tracing::info!(
            "pembayaran USDC (x402) aktif: {} di {}",
            x.harga_label(),
            x.network
        ),
        None => tracing::warn!("X402_PAY_TO belum diisi: pembayaran USDC (x402) belum aktif"),
    }
    let state = AppState {
        x402,
        prapemeriksa: Some(prapemeriksa),
        store: api_store,
        salt: env_opt("REQUESTER_SALT").unwrap_or_else(|| "cek-agent".into()),
        admin_key: env_opt("ADMIN_KEY").unwrap_or_default(),
        public_base_url: env_opt("PUBLIC_BASE_URL").unwrap_or_default(),
        shutdown: shutdown.clone(),
        owner,
        relay,
    };
    let app = app(state, web_dist.is_dir().then_some(web_dist));
    let port: u16 = env_opt("PORT").and_then(|p| p.parse().ok()).unwrap_or(8080);
    let listener = tokio::net::TcpListener::bind((bind_addr(), port)).await?;
    tracing::info!("web mendengar di port {port}");
    let token = shutdown.clone();
    tokio::spawn(async move {
        wait_for_signal().await;
        token.cancel();
    });
    let token = shutdown.clone();
    let server = axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(async move { token.cancelled().await });
    let res = tunggu_selesai(
        std::future::IntoFuture::into_future(server),
        worker,
        shutdown,
        BATAS_TUTUP,
    )
    .await;
    cek_agent::connectors::webchat::kill_shared_browser();
    res
}

/// Berapa lama koneksi web (SSE progres, unduhan) ditunggu selesai saat berhenti.
const BATAS_TUTUP: std::time::Duration = std::time::Duration::from_secs(10);

/// Jalankan server web dan worker sampai berhenti.
///
/// - Berhenti biasa (SIGTERM/Ctrl-C): `shutdown` dibatalkan, worker selesai lebih dulu, lalu koneksi
///   web ditunggu tutup dengan rapi paling lama `batas`. Hasilnya `Ok`, jadi systemd tidak mencatat
///   kegagalan.
/// - Worker mati sendiri padahal tidak diminta berhenti: proses tidak lagi berguna, jadi keluar
///   dengan galat supaya systemd menyalakan ulang.
async fn tunggu_selesai<S, W>(
    server: S,
    mut worker: tokio::task::JoinHandle<W>,
    shutdown: tokio_util::sync::CancellationToken,
    batas: std::time::Duration,
) -> anyhow::Result<()>
where
    S: std::future::Future<Output = std::io::Result<()>>,
    W: std::fmt::Debug,
{
    tokio::pin!(server);
    // Sesudah diminta berhenti, jangan menunggu lebih dari `batas`: audit yang sedang jalan bisa makan
    // belasan menit, dan job yang terpotong diulang otomatis saat server nyala lagi.
    let token = shutdown.clone();
    let batas_habis = async move {
        token.cancelled().await;
        tokio::time::sleep(batas).await;
    };
    tokio::pin!(batas_habis);
    let worker_selesai = tokio::select! {
        _ = &mut batas_habis => {
            tracing::warn!("berhenti: worker/koneksi web belum selesai sesudah {batas:?}, job yang terpotong akan diulang");
            return Ok(());
        }
        r = &mut server => {
            // Server berhenti (karena sinyal, atau galat): hentikan worker dan tunggu ia selesai.
            shutdown.cancel();
            tracing::info!("berhenti: menunggu worker selesai");
            if let Ok(Err(e)) = tokio::time::timeout(batas, &mut worker).await {
                tracing::warn!("worker selesai dengan galat: {e}");
            }
            return r.map_err(Into::into);
        }
        w = &mut worker => w,
    };
    if !shutdown.is_cancelled() {
        tracing::error!("worker berhenti tiba-tiba: {worker_selesai:?}");
        shutdown.cancel();
        anyhow::bail!("worker berhenti tiba-tiba");
    }
    tracing::info!("berhenti: worker selesai, menutup koneksi web");
    match tokio::time::timeout(batas, &mut server).await {
        Ok(r) => r.map_err(Into::into),
        Err(_) => {
            tracing::warn!("koneksi web belum tutup sesudah {batas:?}, diputus");
            Ok(())
        }
    }
}

async fn wait_for_signal() {
    use tokio::signal::unix::{SignalKind, signal};
    let mut term = signal(SignalKind::terminate()).expect("gagal memasang SIGTERM");
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = term.recv() => {}
    }
}

async fn enqueue(link: &str, baru: bool) -> anyhow::Result<()> {
    use cek_agent::service::{CheckResult, Opsi, check_error_text, create_check_opsi};
    let store = open_store().await?;
    let opsi = Opsi { tanpa_batas: true, baru };
    let v = match create_check_opsi(link, "cli", &store, chrono::Utc::now(), opsi).await? {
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

#[cfg(test)]
mod tests {
    use super::tunggu_selesai;
    use std::time::Duration;
    use tokio_util::sync::CancellationToken;

    /// Server yang tutup sendiri setelah `jeda` sejak token dibatalkan (seperti graceful shutdown).
    fn server_palsu(t: CancellationToken, jeda: Duration) -> impl std::future::Future<Output = std::io::Result<()>> {
        async move {
            t.cancelled().await;
            tokio::time::sleep(jeda).await;
            Ok(())
        }
    }

    #[tokio::test]
    async fn berhenti_biasa_tidak_dianggap_gagal_walau_worker_selesai_duluan() {
        let t = CancellationToken::new();
        let wt = t.clone();
        let worker = tokio::spawn(async move { wt.cancelled().await });
        let server = server_palsu(t.clone(), Duration::from_millis(50));
        let t2 = t.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(10)).await;
            t2.cancel();
        });
        tunggu_selesai(server, worker, t, Duration::from_secs(2)).await.unwrap();
    }

    #[tokio::test]
    async fn koneksi_web_yang_menggantung_diputus_sesudah_batas() {
        let t = CancellationToken::new();
        let wt = t.clone();
        let worker = tokio::spawn(async move { wt.cancelled().await });
        let server = server_palsu(t.clone(), Duration::from_secs(3600));
        t.cancel();
        let mulai = std::time::Instant::now();
        tunggu_selesai(server, worker, t, Duration::from_millis(100)).await.unwrap();
        assert!(mulai.elapsed() < Duration::from_secs(2));
    }

    #[tokio::test]
    async fn audit_panjang_tidak_menahan_proses_berhenti() {
        let t = CancellationToken::new();
        // Worker sedang menunggu audit panjang dan tidak menghiraukan token.
        let worker = tokio::spawn(tokio::time::sleep(Duration::from_secs(3600)));
        let server = server_palsu(t.clone(), Duration::from_secs(3600));
        t.cancel();
        let mulai = std::time::Instant::now();
        tunggu_selesai(server, worker, t, Duration::from_millis(100)).await.unwrap();
        assert!(mulai.elapsed() < Duration::from_secs(2));
    }

    #[tokio::test]
    async fn worker_mati_sendiri_tetap_galat() {
        let t = CancellationToken::new();
        let worker = tokio::spawn(async {});
        let server = server_palsu(t.clone(), Duration::ZERO);
        let e = tunggu_selesai(server, worker, t.clone(), Duration::from_secs(2)).await.unwrap_err();
        assert!(e.to_string().contains("worker berhenti tiba-tiba"));
        assert!(t.is_cancelled(), "server ikut dihentikan");
    }

    use super::config_warnings;

    #[test]
    fn warns_on_empty_or_default_config() {
        assert_eq!(config_warnings(None, None, None, true).len(), 3);
        assert_eq!(
            config_warnings(None, Some("cek-agent"), None, false).len(),
            2
        );
        assert!(config_warnings(Some("https://x"), Some("acak123"), Some("k"), true).is_empty());
    }
}
