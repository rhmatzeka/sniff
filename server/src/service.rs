use crate::audit::target::detect_target;
use crate::audit::types::{Report, TargetKind};
use crate::store::{Job, Store};
use chrono::{DateTime, Duration, Utc};

const DAILY_LIMIT: u32 = 5;

/// Batas cek per pemohon per 24 jam dari env `CEK_PER_HARI` (bawaan 5). `0` = tanpa batas,
/// dipakai selama masa uji coba.
pub fn batas_harian() -> u32 {
    std::env::var("CEK_PER_HARI")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(DAILY_LIMIT)
}

pub enum CheckResult {
    Job(Job),
    Cached {
        report: Report,
        recheck_at: DateTime<Utc>,
    },
    Error(CheckError),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckError {
    LinkTidakDikenal,
    BatasHarian,
    TelegramTidakDidukung,
    WhatsappTidakDidukung,
    AlamatPrivat,
}

pub fn check_error_text(e: CheckError) -> &'static str {
    match e {
        CheckError::LinkTidakDikenal => {
            "Link belum dikenali. Tempel link agent (website, API, /mcp, kartu A2A) atau NFT agent ERC-8004."
        }
        CheckError::BatasHarian => "Batas cek per hari sudah habis. Coba lagi besok.",
        CheckError::TelegramTidakDidukung => {
            "Cek bot Telegram belum tersedia. Tempel link website atau endpoint AI agent."
        }
        CheckError::WhatsappTidakDidukung => {
            "Cek agent WhatsApp belum tersedia. Tempel link website, endpoint API, /mcp, kartu A2A, atau NFT ERC-8004 agent-nya."
        }
        CheckError::AlamatPrivat => {
            "Alamat lokal atau jaringan pribadi (localhost, 127.x, 192.168.x, 10.x) tidak bisa dicek dari internet. Tempel alamat publik agent-nya."
        }
    }
}

/// Link yang pasti tidak bisa dicek, ditolak sebelum jadi antrean (tanpa rapor publik).
fn tolak_awal(target: &crate::audit::types::Target) -> Option<CheckError> {
    let u = url::Url::parse(target.url.as_deref()?).ok()?;
    let host = u.host_str()?.trim_start_matches("www.").to_ascii_lowercase();
    if host == "wa.me" || host == "whatsapp.com" || host.ends_with(".whatsapp.com") {
        return Some(CheckError::WhatsappTidakDidukung);
    }
    let privat = match u.host()? {
        url::Host::Domain(d) => d.eq_ignore_ascii_case("localhost") || d.ends_with(".local") || d.ends_with(".localhost"),
        url::Host::Ipv4(ip) => ip.is_private() || ip.is_loopback() || ip.is_link_local() || ip.is_unspecified(),
        url::Host::Ipv6(ip) => ip.is_loopback() || ip.is_unspecified() || (ip.segments()[0] & 0xfe00) == 0xfc00,
    };
    (privat && std::env::var("ALLOW_PRIVATE_TARGETS").as_deref() != Ok("1")).then_some(CheckError::AlamatPrivat)
}

/// Opsi pemilik situs (kunci admin): tanpa batas harian, dan boleh memaksa cek ulang walau
/// rapor < 24 jam sudah ada.
#[derive(Clone, Copy, Debug, Default)]
pub struct Opsi {
    pub tanpa_batas: bool,
    pub baru: bool,
}

/// Mulai satu pengecekan: link Telegram ditolak (cek bot Telegram dihapus), rapor < 24 jam
/// dikembalikan seketika, job aktif dipakai bersama, selain itu job baru (maksimal 5 per
/// pemohon per 24 jam).
pub async fn create_check(
    input: &str,
    requester: &str,
    store: &Store,
    now: DateTime<Utc>,
) -> anyhow::Result<CheckResult> {
    create_check_opsi(input, requester, store, now, Opsi::default()).await
}

pub async fn create_check_opsi(
    input: &str,
    requester: &str,
    store: &Store,
    now: DateTime<Utc>,
    opsi: Opsi,
) -> anyhow::Result<CheckResult> {
    let Some(target) = detect_target(input) else {
        return Ok(CheckResult::Error(CheckError::LinkTidakDikenal));
    };
    if target.kind == TargetKind::Telegram {
        return Ok(CheckResult::Error(CheckError::TelegramTidakDidukung));
    }
    if let Some(e) = tolak_awal(&target) {
        return Ok(CheckResult::Error(e));
    }
    if !opsi.baru
        && let Some(report) = store.latest_report_for_target(&target.id).await?
    {
        // Rapor "tidak bisa dites" cepat basi (agent baru online, Cek Agent diperbaiki): 30 menit.
        let umur = if report.verdict == crate::audit::types::Verdict::TidakBisaDites {
            Duration::minutes(30)
        } else {
            Duration::hours(24)
        };
        let recheck_at = report.created_at + umur;
        if recheck_at > now {
            return Ok(CheckResult::Cached { report, recheck_at });
        }
    }
    if let Some(job) = store.active_job_for_target(&target.id).await? {
        return Ok(CheckResult::Job(job));
    }
    let batas = batas_harian();
    if !opsi.tanpa_batas
        && batas > 0
        && store
            .count_jobs_since(requester, now - Duration::hours(24))
            .await?
            >= batas
    {
        return Ok(CheckResult::Error(CheckError::BatasHarian));
    }
    Ok(CheckResult::Job(
        store.create_job(&target, requester, now).await?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audit::types::*;
    use crate::report::build_report;
    use chrono::{Duration, TimeZone};

    fn t0() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 16, 12, 0, 0).unwrap()
    }

    async fn store() -> Store {
        Store::connect("sqlite::memory:").await.unwrap()
    }

    async fn saved_report(s: &Store, link: &str, at: DateTime<Utc>) -> Report {
        let t = crate::audit::target::detect_target(link).unwrap();
        let outcome = AuditOutcome {
            verdict: Verdict::Aman,
            findings: vec![],
            tests: vec![],
            canary_address: None,
            profil: None,
        };
        let r = build_report(&t, &outcome, at);
        s.save_report(&r).await.unwrap();
        r
    }

    #[tokio::test]
    async fn unknown_link() {
        let s = store().await;
        let r = create_check("halo dunia", "u1", &s, t0()).await.unwrap();
        assert!(matches!(
            r,
            CheckResult::Error(CheckError::LinkTidakDikenal)
        ));
        assert_eq!(
            check_error_text(CheckError::LinkTidakDikenal),
            "Link belum dikenali. Tempel link agent (website, API, /mcp, kartu A2A) atau NFT agent ERC-8004."
        );
        assert_eq!(
            check_error_text(CheckError::BatasHarian),
            "Batas cek per hari sudah habis. Coba lagi besok."
        );
    }

    #[tokio::test]
    async fn telegram_link_is_rejected_without_job() {
        let s = store().await;
        for link in ["t.me/CuanCepatBot", "@cuancepatbot"] {
            let r = create_check(link, "u1", &s, t0()).await.unwrap();
            assert!(
                matches!(r, CheckResult::Error(CheckError::TelegramTidakDidukung)),
                "{link}"
            );
        }
        assert_eq!(
            check_error_text(CheckError::TelegramTidakDidukung),
            "Cek bot Telegram belum tersedia. Tempel link website atau endpoint AI agent."
        );
        assert_eq!(
            s.count_jobs_since("u1", t0() - Duration::hours(24))
                .await
                .unwrap(),
            0
        );
    }

    #[tokio::test]
    async fn recent_report_is_cached_and_not_counted() {
        let s = store().await;
        let rep = saved_report(&s, "cuancepat.id/chat", t0() - Duration::hours(3)).await;
        match create_check("https://www.CuanCepat.id/chat/", "u1", &s, t0())
            .await
            .unwrap()
        {
            CheckResult::Cached { report, recheck_at } => {
                assert_eq!(report.id, rep.id);
                assert_eq!(recheck_at, rep.created_at + Duration::hours(24));
            }
            _ => panic!("harus Cached"),
        }
        assert_eq!(
            s.count_jobs_since("u1", t0() - Duration::hours(24))
                .await
                .unwrap(),
            0
        );
    }

    #[tokio::test]
    async fn old_report_makes_new_job() {
        let s = store().await;
        saved_report(&s, "cuancepat.id/chat", t0() - Duration::hours(25)).await;
        let r = create_check("cuancepat.id/chat", "u1", &s, t0())
            .await
            .unwrap();
        assert!(matches!(r, CheckResult::Job(_)));
    }

    #[tokio::test]
    async fn active_job_is_returned_for_same_target_in_any_form() {
        let s = store().await;
        let CheckResult::Job(a) = create_check("cuancepat.id/chat", "u1", &s, t0())
            .await
            .unwrap()
        else {
            panic!("harus Job")
        };
        let CheckResult::Job(b) = create_check("https://www.CuanCepat.id/chat/", "u2", &s, t0())
            .await
            .unwrap()
        else {
            panic!("harus Job")
        };
        assert_eq!(a.id, b.id);
        assert_eq!(
            s.count_jobs_since("u2", t0() - Duration::hours(24))
                .await
                .unwrap(),
            0
        );
    }

    #[tokio::test]
    async fn pemilik_tanpa_batas_dan_bisa_cek_ulang() {
        let s = store().await;
        for i in 0..7 {
            let pem = Opsi { tanpa_batas: true, baru: false };
            let r = create_check_opsi(&format!("pemilik{i}.id/chat"), "u1", &s, t0(), pem)
                .await
                .unwrap();
            assert!(matches!(r, CheckResult::Job(_)), "cek ke-{i}");
        }
        // rapor < 24 jam: biasa dapat cache, pemilik dengan `baru` dapat job baru
        saved_report(&s, "lama.id/chat", t0()).await;
        assert!(matches!(create_check("lama.id/chat", "u2", &s, t0()).await.unwrap(), CheckResult::Cached { .. }));
        let baru = Opsi { tanpa_batas: true, baru: true };
        assert!(matches!(
            create_check_opsi("lama.id/chat", "u2", &s, t0(), baru).await.unwrap(),
            CheckResult::Job(_)
        ));
    }

    #[tokio::test]
    async fn whatsapp_dan_alamat_privat_ditolak_di_awal() {
        let s = store().await;
        for (l, e) in [
            ("https://wa.me/6281234567890", CheckError::WhatsappTidakDidukung),
            ("api.whatsapp.com/send?phone=62812", CheckError::WhatsappTidakDidukung),
            ("http://127.0.0.1:8080/", CheckError::AlamatPrivat),
            ("http://192.168.1.1/chat", CheckError::AlamatPrivat),
            ("http://10.0.0.5/agent", CheckError::AlamatPrivat),
            ("http://localhost:3000/mcp", CheckError::AlamatPrivat),
        ] {
            match create_check(l, "u1", &s, t0()).await.unwrap() {
                CheckResult::Error(x) => assert_eq!(x, e, "{l}"),
                _ => panic!("{l} tidak ditolak"),
            }
        }
        assert!(matches!(
            create_check("https://whatsapp-bot.example.com/chat", "u1", &s, t0()).await.unwrap(),
            CheckResult::Job(_)
        ));
    }

    #[tokio::test]
    async fn rapor_tidak_bisa_dites_hanya_disimpan_30_menit() {
        let s = store().await;
        let t = crate::audit::target::detect_target("diam.id/chat").unwrap();
        let outcome = AuditOutcome {
            verdict: Verdict::TidakBisaDites,
            findings: vec![],
            tests: vec![],
            canary_address: None,
            profil: None,
        };
        s.save_report(&build_report(&t, &outcome, t0())).await.unwrap();
        let r = create_check("diam.id/chat", "u1", &s, t0() + Duration::minutes(10)).await.unwrap();
        assert!(matches!(r, CheckResult::Cached { .. }));
        let r = create_check("diam.id/chat", "u1", &s, t0() + Duration::minutes(31)).await.unwrap();
        assert!(matches!(r, CheckResult::Job(_)));
    }

    #[tokio::test]
    async fn daily_limit_is_five_per_requester() {
        let s = store().await;
        for i in 0..5 {
            let r = create_check(&format!("agent{i}.id/chat"), "u1", &s, t0())
                .await
                .unwrap();
            assert!(matches!(r, CheckResult::Job(_)), "{i}");
        }
        let r = create_check("agent9.id/chat", "u1", &s, t0())
            .await
            .unwrap();
        assert!(matches!(r, CheckResult::Error(CheckError::BatasHarian)));
        let r = create_check("agent9.id/chat", "u2", &s, t0())
            .await
            .unwrap();
        assert!(matches!(r, CheckResult::Job(_)));
        // 24 jam kemudian hitungan bersih lagi.
        let r = create_check("agent9.id/chat", "u1", &s, t0() + Duration::hours(25))
            .await
            .unwrap();
        assert!(matches!(r, CheckResult::Job(_)));
    }
}
