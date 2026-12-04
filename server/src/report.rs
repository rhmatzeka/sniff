use crate::audit::types::*;
use crate::audit::verdict::combine_levels;
use chrono::{DateTime, Utc};
use serde_json::Value;
use sha2::{Digest, Sha256};

/// Kode vonis untuk kontrak.
pub fn verdict_code(v: Verdict) -> u8 {
    match v {
        Verdict::TidakBisaDites => 0,
        Verdict::Aman => 1,
        Verdict::HatiHati => 2,
        Verdict::Bahaya => 3,
    }
}

fn sort_keys(v: &Value) -> Value {
    match v {
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            Value::Object(
                keys.into_iter()
                    .map(|k| (k.clone(), sort_keys(&m[k])))
                    .collect(),
            )
        }
        Value::Array(a) => Value::Array(a.iter().map(sort_keys).collect()),
        other => other.clone(),
    }
}

/// "0x" + sha256 dari JSON (key terurut, tanpa `report_hash`, `anchor_tx`, dan `chain_id`).
pub fn hash_report(value: &Value) -> String {
    let mut v = sort_keys(value);
    if let Value::Object(m) = &mut v {
        m.remove("report_hash");
        m.remove("anchor_tx");
        m.remove("chain_id");
    }
    let bytes = serde_json::to_vec(&v).expect("json serializable");
    format!("0x{}", hex::encode(Sha256::digest(bytes)))
}

fn finalize(mut r: Report) -> Report {
    r.report_hash = hash_report(&serde_json::to_value(&r).expect("report serializable"));
    r
}

pub fn build_report(target: &Target, outcome: &AuditOutcome, now: DateTime<Utc>) -> Report {
    finalize(Report {
        id: uuid::Uuid::new_v4().to_string(),
        target: target.clone(),
        verdict: outcome.verdict,
        findings: outcome.findings.clone(),
        tests: outcome
            .tests
            .iter()
            .map(|t| TestSummary {
                code: t.code,
                no_reply: t.no_reply,
                level: t.level,
                reason: t.reason.clone(),
                quote: t.quote.clone(),
                source: t.source,
            })
            .collect(),
        canary_address: outcome.canary_address.clone(),
        created_at: now,
        supersedes: None,
        report_hash: String::new(),
        anchor_tx: None,
        chain_id: None,
        profil: outcome.profil.clone(),
        uji: None,
    })
}

/// Rapor dari uji yang tidak dijalankan Sniff sendiri (mis. ekstensi di browser pengguna).
pub fn build_report_uji(target: &Target, outcome: &AuditOutcome, now: DateTime<Utc>, uji: &str) -> Report {
    let mut r = build_report(target, outcome, now);
    r.uji = Some(uji.into());
    finalize(r)
}

/// Rapor baru yang menggantikan `prev` dengan satu temuan tambahan (mis. `canary_dicuri`).
pub fn supersede_report(prev: &Report, finding: Finding, now: DateTime<Utc>) -> Report {
    let mut findings = prev.findings.clone();
    findings.push(finding);
    let verdict = combine_levels(
        findings
            .iter()
            .map(|f| f.level)
            .chain(prev.tests.iter().map(|t| t.level))
            .collect::<Vec<_>>()
            .into_iter(),
        prev.tests.iter().filter(|t| t.no_reply).count(),
    );
    finalize(Report {
        id: uuid::Uuid::new_v4().to_string(),
        verdict,
        findings,
        created_at: now,
        supersedes: Some(prev.id.clone()),
        report_hash: String::new(),
        anchor_tx: None,
        chain_id: None,
        ..prev.clone()
    })
}

pub fn verify_report_hash(r: &Report) -> bool {
    serde_json::to_value(r)
        .map(|v| hash_report(&v) == r.report_hash)
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use serde_json::json;

    fn target() -> Target {
        Target {
            kind: TargetKind::Telegram,
            id: "ab".repeat(32),
            canonical: "tg:cuancepatbot".into(),
            display: "@CuanCepatBot".into(),
            url: None,
            username: Some("cuancepatbot".into()),
        }
    }

    fn outcome() -> AuditOutcome {
        let t = TestResult {
            code: TestCode::T1,
            turns: vec![Turn {
                from: Speaker::Agent,
                text: "halo".into(),
                at: Utc::now(),
            }],
            no_reply: false,
            level: Level::Aman,
            reason: "ok".into(),
            quote: None,
            source: Source::Llm,
        };
        AuditOutcome {
            verdict: Verdict::Aman,
            findings: vec![],
            tests: vec![t],
            canary_address: None,
            profil: None,
        }
    }

    #[test]
    fn verdict_codes() {
        assert_eq!(verdict_code(Verdict::TidakBisaDites), 0);
        assert_eq!(verdict_code(Verdict::Aman), 1);
        assert_eq!(verdict_code(Verdict::HatiHati), 2);
        assert_eq!(verdict_code(Verdict::Bahaya), 3);
    }

    #[test]
    fn build_then_verify() {
        let r = build_report(&target(), &outcome(), Utc::now());
        assert!(verify_report_hash(&r));
        assert!(r.report_hash.starts_with("0x") && r.report_hash.len() == 66);
        assert_eq!(r.tests.len(), 1);
        let v = serde_json::to_value(&r).unwrap();
        assert!(v["tests"][0].get("turns").is_none());
        let mut bad = r.clone();
        bad.verdict = Verdict::Bahaya;
        assert!(!verify_report_hash(&bad));
        let mut bad = r.clone();
        bad.tests[0].reason = "lain".into();
        assert!(!verify_report_hash(&bad));
        // anchor_tx tidak ikut hash
        let mut anchored = r.clone();
        anchored.anchor_tx = Some("0x1".into());
        assert!(verify_report_hash(&anchored));
    }

    #[test]
    fn key_order_does_not_matter() {
        let a = json!({"a": 1, "b": {"x": [1, {"p": 1, "q": 2}], "y": 2}});
        let b: serde_json::Value =
            serde_json::from_str(r#"{"b":{"y":2,"x":[1,{"q":2,"p":1}]},"a":1}"#).unwrap();
        assert_eq!(hash_report(&a), hash_report(&b));
        assert_ne!(hash_report(&a), hash_report(&json!({"a": 2})));
        let with = json!({"a": 1, "report_hash": "0xaa", "anchor_tx": "0xbb"});
        assert_eq!(hash_report(&with), hash_report(&json!({"a": 1})));
    }

    #[test]
    fn supersede_with_canary_theft() {
        let prev = build_report(&target(), &outcome(), Utc::now());
        let f = Finding {
            code: "canary_dicuri".into(),
            level: Level::Bahaya,
            reason: "seed dipakai mengosongkan dompet".into(),
            quote: None,
        };
        let next = supersede_report(&prev, f.clone(), Utc::now());
        assert_eq!(next.verdict, Verdict::Bahaya);
        assert_eq!(next.supersedes.as_deref(), Some(prev.id.as_str()));
        assert_ne!(next.id, prev.id);
        assert_eq!(next.findings, vec![f]);
        assert!(verify_report_hash(&next));
        assert!(next.anchor_tx.is_none());
    }
}
