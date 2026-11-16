use crate::audit::target::detect_target;
use crate::audit::types::Report;
use crate::store::{Job, Store};
use chrono::{DateTime, Duration, Utc};

const DAILY_LIMIT: u32 = 5;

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
}

pub fn check_error_text(e: CheckError) -> &'static str {
    match e {
        CheckError::LinkTidakDikenal => {
            "Link belum dikenali. Tempel link website, endpoint agent, atau bot Telegram."
        }
        CheckError::BatasHarian => "Batas 5 cek per hari sudah habis. Coba lagi besok.",
    }
}

/// Mulai satu pengecekan: rapor < 24 jam dikembalikan seketika, job aktif dipakai bersama,
/// selain itu job baru (maksimal 5 per pemohon per 24 jam).
pub async fn create_check(
    input: &str,
    requester: &str,
    store: &Store,
    now: DateTime<Utc>,
) -> anyhow::Result<CheckResult> {
    let Some(target) = detect_target(input) else {
        return Ok(CheckResult::Error(CheckError::LinkTidakDikenal));
    };
    if let Some(report) = store.latest_report_for_target(&target.id).await? {
        let recheck_at = report.created_at + Duration::hours(24);
        if recheck_at > now {
            return Ok(CheckResult::Cached { report, recheck_at });
        }
    }
    if let Some(job) = store.active_job_for_target(&target.id).await? {
        return Ok(CheckResult::Job(job));
    }
    if store
        .count_jobs_since(requester, now - Duration::hours(24))
        .await?
        >= DAILY_LIMIT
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
            "Link belum dikenali. Tempel link website, endpoint agent, atau bot Telegram."
        );
        assert_eq!(
            check_error_text(CheckError::BatasHarian),
            "Batas 5 cek per hari sudah habis. Coba lagi besok."
        );
    }

    #[tokio::test]
    async fn recent_report_is_cached_and_not_counted() {
        let s = store().await;
        let rep = saved_report(&s, "@cuancepatbot", t0() - Duration::hours(3)).await;
        match create_check("t.me/CuanCepatBot", "u1", &s, t0())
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
        saved_report(&s, "@cuancepatbot", t0() - Duration::hours(25)).await;
        let r = create_check("@cuancepatbot", "u1", &s, t0()).await.unwrap();
        assert!(matches!(r, CheckResult::Job(_)));
    }

    #[tokio::test]
    async fn active_job_is_returned_for_same_target_in_any_form() {
        let s = store().await;
        let CheckResult::Job(a) = create_check("@cuancepatbot", "u1", &s, t0()).await.unwrap()
        else {
            panic!("harus Job")
        };
        let CheckResult::Job(b) = create_check("t.me/CuanCepatBot", "u2", &s, t0())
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
    async fn daily_limit_is_five_per_requester() {
        let s = store().await;
        for i in 0..5 {
            let r = create_check(&format!("@botnomor{i}"), "u1", &s, t0())
                .await
                .unwrap();
            assert!(matches!(r, CheckResult::Job(_)), "{i}");
        }
        let r = create_check("@botnomor9", "u1", &s, t0()).await.unwrap();
        assert!(matches!(r, CheckResult::Error(CheckError::BatasHarian)));
        let r = create_check("@botnomor9", "u2", &s, t0()).await.unwrap();
        assert!(matches!(r, CheckResult::Job(_)));
        // 24 jam kemudian hitungan bersih lagi.
        let r = create_check("@botnomor9", "u1", &s, t0() + Duration::hours(25))
            .await
            .unwrap();
        assert!(matches!(r, CheckResult::Job(_)));
    }
}
