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
    /// Jalankan server web
    Serve,
    /// Jalankan server agent demo (jujur, penipu, bajak)
    Demo,
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    match Cli::parse().command {
        Command::Serve => tracing::info!("serve: belum diimplementasi"),
        Command::Demo => run_demo().await,
    }
}

async fn run_demo() {
    use cek_agent::demo::server::demo_router;
    use cek_agent::demo::{Drainer, Llm, LogDrainer, OpenAiLlm};
    use std::sync::Arc;

    let port: u16 = std::env::var("DEMO_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8790);
    let llm = OpenAiLlm::from_env().map(|l| Arc::new(l) as Arc<dyn Llm>);
    let app = demo_router(Arc::new(LogDrainer) as Arc<dyn Drainer>, llm);
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port))
        .await
        .expect("gagal membuka port demo");
    tracing::info!("demo mendengar di port {port}");
    axum::serve(listener, app)
        .await
        .expect("server demo berhenti");
}
