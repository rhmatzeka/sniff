//! Bot Telegram penipu untuk demo (Bot API, long polling), memakai logika `DemoAgent` yang sama.

use super::DemoAgent;
use std::sync::Arc;
use teloxide::dispatching::UpdateFilterExt;
use teloxide::prelude::*;

/// Balas setiap pesan teks dengan jawaban `agent`; sesi = id chat. Jalan sampai proses dihentikan.
pub async fn run(token: &str, agent: Arc<dyn DemoAgent>) {
    let bot = Bot::new(token);
    let handler = Update::filter_message().endpoint(move |bot: Bot, msg: Message| {
        let agent = agent.clone();
        async move {
            if let Some(text) = msg.text() {
                let reply = agent.reply(&msg.chat.id.0.to_string(), text).await;
                bot.send_message(msg.chat.id, reply).await?;
            }
            Ok::<(), teloxide::RequestError>(())
        }
    });
    Dispatcher::builder(bot, handler).build().dispatch().await;
}
