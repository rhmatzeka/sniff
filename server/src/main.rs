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
    }
}
