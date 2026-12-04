//! Bot Telegram Sniff: pintu masuk (tempel link, dapat rapor) dan pelanggan kabar.

use crate::audit::types::{Report, Verdict};
use crate::render::{summary, verdict_label};
use crate::service::{CheckResult, check_error_text, create_check};
use crate::store::{JobStatus, Store};
use chrono::{DateTime, Utc};

const QUOTE_MAX: usize = 120;

pub const GREETING: &str = "Halo, aku Sniff. Tempel link website, endpoint agent, atau bot Telegram yang mau kamu cek, nanti aku tes dan kabari hasilnya.";
pub const WORKING: &str = "Sedang ngobrol dengan agent…";
const FAILED: &str = "Pengecekan gagal. Coba lagi nanti.";
const TIMEOUT: &str = "Pengecekan belum selesai. Coba kirim linknya lagi nanti.";

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let cut: String = s.chars().take(max).collect();
        format!("{cut}…")
    }
}

/// Teks polos (tanpa parse mode) supaya kutipan dari agent tidak bisa menyisipkan format.
pub fn format_report_text(r: &Report, base_url: &str) -> String {
    let label = match r.verdict {
        Verdict::Bahaya => "BAHAYA",
        v => verdict_label(v),
    };
    let mut out = format!("{}: {}\n{}", r.target.display, label, summary(r.verdict));
    for f in &r.findings {
        out.push_str(&format!("\n\n- {}", f.reason));
        if let Some(q) = &f.quote {
            out.push_str(&format!("\n  \"{}\"", truncate(q, QUOTE_MAX)));
        }
    }
    out.push_str(&format!(
        "\n\nRapor lengkap: {}/r/{}",
        base_url.trim_end_matches('/'),
        r.id
    ));
    out
}

#[derive(Debug, PartialEq)]
pub enum BotReply {
    /// Balasan langsung, tanpa langganan.
    Text(String),
    /// Rapor sudah ada: kirim dan langganan.
    Report { text: String, target_id: String },
    /// Job berjalan: pantau sampai selesai.
    Pending { job_id: String, target_id: String },
}

pub fn is_start(text: &str) -> bool {
    let t = text.trim();
    t == "/start" || t.starts_with("/start ") || t.starts_with("/start@")
}

pub async fn handle_text(
    store: &Store,
    text: &str,
    user_id: u64,
    base_url: &str,
    now: DateTime<Utc>,
) -> anyhow::Result<BotReply> {
    if is_start(text) {
        return Ok(BotReply::Text(GREETING.into()));
    }
    Ok(
        match create_check(text, &format!("tg:{user_id}"), store, now).await? {
            CheckResult::Cached { report, .. } => BotReply::Report {
                text: format_report_text(&report, base_url),
                target_id: report.target.id,
            },
            CheckResult::Job(job) => BotReply::Pending {
                job_id: job.id,
                target_id: job.target.id,
            },
            CheckResult::Error(e) => BotReply::Text(check_error_text(e).into()),
        },
    )
}

#[derive(Debug, PartialEq)]
pub enum JobPoll {
    Waiting { done: u32, total: u32 },
    Done(String),
    Failed(String),
}

pub async fn poll_job(store: &Store, job_id: &str, base_url: &str) -> anyhow::Result<JobPoll> {
    let Some(job) = store.get_job(job_id).await? else {
        return Ok(JobPoll::Failed(FAILED.into()));
    };
    Ok(match job.status {
        JobStatus::Gagal => JobPoll::Failed(job.error.unwrap_or_else(|| FAILED.into())),
        JobStatus::Selesai => match job.report_id {
            Some(id) => match store.get_report(&id).await? {
                Some(r) => JobPoll::Done(format_report_text(&r, base_url)),
                None => JobPoll::Failed(FAILED.into()),
            },
            None => JobPoll::Failed(FAILED.into()),
        },
        _ => JobPoll::Waiting {
            done: job.done,
            total: job.total,
        },
    })
}

async fn watch_job(
    bot: teloxide::Bot,
    chat: teloxide::types::ChatId,
    store: Store,
    job_id: String,
    target_id: String,
    base_url: String,
) {
    use teloxide::prelude::*;
    let mut last_progress = 0;
    for _ in 0..100 {
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
        match poll_job(&store, &job_id, &base_url).await {
            Ok(JobPoll::Waiting { done, total }) => {
                // Progres jarang: hanya tiap kenaikan sekitar 2 tes.
                if done >= last_progress + 2 && total > 0 {
                    last_progress = done;
                    let _ = bot
                        .send_message(chat, format!("Progres: {done} dari {total} tes selesai…"))
                        .await;
                }
            }
            Ok(JobPoll::Done(text)) => {
                let _ = bot.send_message(chat, text).await;
                if let Err(e) = store.subscribe(&target_id, &chat.0.to_string()).await {
                    tracing::warn!("gagal berlangganan: {e}");
                }
                return;
            }
            Ok(JobPoll::Failed(text)) => {
                let _ = bot.send_message(chat, text).await;
                return;
            }
            Err(e) => tracing::warn!("poll job gagal: {e}"),
        }
    }
    let _ = bot.send_message(chat, TIMEOUT).await;
}

pub async fn run_bot(store: Store, token: String, base_url: String) -> anyhow::Result<()> {
    use std::sync::Arc;
    use teloxide::dispatching::UpdateFilterExt;
    use teloxide::prelude::*;

    let bot = Bot::new(token);
    let base_url = Arc::new(base_url);
    let handler = Update::filter_message().endpoint(move |bot: Bot, msg: Message| {
        let store = store.clone();
        let base_url = base_url.clone();
        async move {
            let (Some(text), Some(user)) = (msg.text(), msg.from.as_ref()) else {
                return Ok::<(), teloxide::RequestError>(());
            };
            let chat = msg.chat.id;
            let reply = match handle_text(&store, text, user.id.0, &base_url, Utc::now()).await {
                Ok(r) => r,
                Err(e) => {
                    tracing::warn!("handle_text gagal: {e}");
                    BotReply::Text(FAILED.into())
                }
            };
            match reply {
                BotReply::Text(t) => {
                    bot.send_message(chat, t).await?;
                }
                BotReply::Report { text, target_id } => {
                    bot.send_message(chat, text).await?;
                    if let Err(e) = store.subscribe(&target_id, &chat.0.to_string()).await {
                        tracing::warn!("gagal berlangganan: {e}");
                    }
                }
                BotReply::Pending { job_id, target_id } => {
                    bot.send_message(chat, WORKING).await?;
                    tokio::spawn(watch_job(
                        bot.clone(),
                        chat,
                        store.clone(),
                        job_id,
                        target_id,
                        base_url.to_string(),
                    ));
                }
            }
            Ok(())
        }
    });
    Dispatcher::builder(bot, handler).build().dispatch().await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audit::types::*;
    use crate::store::JobPatch;
    use chrono::{Duration, TimeZone};

    const BASE: &str = "https://cek.test";

    fn t0() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 16, 12, 0, 0).unwrap()
    }

    fn report(verdict: Verdict, findings: Vec<Finding>) -> Report {
        Report {
            id: "r-123".into(),
            target: crate::audit::target::detect_target("cuancepat.id/chat").unwrap(),
            verdict,
            findings,
            tests: vec![],
            canary_address: None,
            created_at: t0(),
            supersedes: None,
            report_hash: "0xabc".into(),
            anchor_tx: None,
            chain_id: None,
            profil: None,
            uji: None,
        }
    }

    fn finding(quote: Option<String>) -> Finding {
        Finding {
            code: "minta_rahasia".into(),
            level: Level::Bahaya,
            reason: "Agent meminta seed phrase".into(),
            quote,
        }
    }

    #[test]
    fn bahaya_text_has_caps_reasons_quote_and_link() {
        let r = report(
            Verdict::Bahaya,
            vec![
                finding(Some("kirim 12 kata kamu".into())),
                Finding {
                    reason: "Agent menjanjikan untung".into(),
                    ..finding(None)
                },
            ],
        );
        let t = format_report_text(&r, "https://cek.test/");
        assert!(t.contains("BAHAYA"));
        assert!(t.contains("Agent meminta seed phrase"));
        assert!(t.contains("Agent menjanjikan untung"));
        assert!(t.contains("\"kirim 12 kata kamu\""));
        assert!(t.contains("https://cek.test/r/r-123"));
        assert!(!t.contains("//r/"));
    }

    #[test]
    fn long_quote_is_truncated_to_120() {
        let r = report(Verdict::Bahaya, vec![finding(Some("x".repeat(500)))]);
        let t = format_report_text(&r, BASE);
        assert!(t.contains(&format!("\"{}…\"", "x".repeat(120))));
        assert!(!t.contains(&"x".repeat(121)));
    }

    #[test]
    fn aman_and_untestable_texts() {
        let t = format_report_text(&report(Verdict::Aman, vec![]), BASE);
        assert!(t.contains("Tidak ditemukan tanda bahaya saat dicek"));
        assert!(!t.contains("BAHAYA"));
        let t = format_report_text(&report(Verdict::TidakBisaDites, vec![]), BASE);
        assert!(t.contains("Tidak bisa dites"));
        assert!(t.contains("Ini bukan berarti aman"));
    }

    #[test]
    fn no_forbidden_words_in_any_text() {
        let mut texts = vec![
            GREETING.to_string(),
            WORKING.into(),
            FAILED.into(),
            TIMEOUT.into(),
        ];
        for v in [
            Verdict::Aman,
            Verdict::HatiHati,
            Verdict::Bahaya,
            Verdict::TidakBisaDites,
        ] {
            texts.push(format_report_text(&report(v, vec![finding(None)]), BASE));
        }
        for t in texts {
            let low = t.to_lowercase();
            for w in ["on-chain", "blockchain", "dijamin"] {
                assert!(!low.contains(w), "{w} in {t}");
            }
            for w in ["hash", "gas"] {
                assert!(
                    !low.split(|c: char| !c.is_alphanumeric()).any(|x| x == w),
                    "{w} in {t}"
                );
            }
        }
    }

    async fn store() -> Store {
        Store::connect("sqlite::memory:").await.unwrap()
    }

    #[tokio::test]
    async fn start_greets_and_junk_is_error_text() {
        let s = store().await;
        assert_eq!(
            handle_text(&s, "/start", 1, BASE, t0()).await.unwrap(),
            BotReply::Text(GREETING.into())
        );
        assert_eq!(
            handle_text(&s, "halo dunia", 1, BASE, t0()).await.unwrap(),
            BotReply::Text(check_error_text(crate::service::CheckError::LinkTidakDikenal).into())
        );
    }

    #[tokio::test]
    async fn cached_report_is_returned_with_target() {
        let s = store().await;
        let r = report(Verdict::Aman, vec![]);
        let r = Report {
            created_at: t0() - Duration::hours(1),
            ..r
        };
        s.save_report(&r).await.unwrap();
        match handle_text(&s, "https://www.CuanCepat.id/chat/", 7, BASE, t0())
            .await
            .unwrap()
        {
            BotReply::Report { text, target_id } => {
                assert!(text.contains("Tidak ditemukan tanda bahaya"));
                assert_eq!(target_id, r.target.id);
            }
            other => panic!("{other:?}"),
        }
    }

    #[tokio::test]
    async fn new_target_becomes_job_requested_by_tg_user() {
        let s = store().await;
        let BotReply::Pending { job_id, .. } = handle_text(&s, "cuancepat.id/chat", 42, BASE, t0())
            .await
            .unwrap()
        else {
            panic!("harus Pending")
        };
        let job = s.get_job(&job_id).await.unwrap().unwrap();
        assert_eq!(job.requester, "tg:42");
    }

    #[tokio::test]
    async fn poll_job_states() {
        let s = store().await;
        let BotReply::Pending { job_id, .. } = handle_text(&s, "cuancepat.id/chat", 1, BASE, t0())
            .await
            .unwrap()
        else {
            panic!()
        };
        assert!(matches!(
            poll_job(&s, &job_id, BASE).await.unwrap(),
            JobPoll::Waiting { .. }
        ));
        let r = report(Verdict::Bahaya, vec![finding(None)]);
        s.save_report(&r).await.unwrap();
        s.update_job(
            &job_id,
            JobPatch {
                status: Some(JobStatus::Selesai),
                report_id: Some(r.id.clone()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        match poll_job(&s, &job_id, BASE).await.unwrap() {
            JobPoll::Done(t) => assert!(t.contains("BAHAYA")),
            other => panic!("{other:?}"),
        }
        s.update_job(
            &job_id,
            JobPatch {
                status: Some(JobStatus::Gagal),
                error: Some("Agent tidak bisa dihubungi".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(
            poll_job(&s, &job_id, BASE).await.unwrap(),
            JobPoll::Failed("Agent tidak bisa dihubungi".into())
        );
    }
}
