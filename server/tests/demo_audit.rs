use async_trait::async_trait;
use cek_agent::audit::run::{AuditDeps, CanaryMaker, LinkChecker, NewCanary, run_audit};
use cek_agent::audit::types::{Finding, Verdict};
use cek_agent::connectors::http::HttpConnector;
use cek_agent::demo::server::demo_router;
use cek_agent::demo::{Drainer, Llm};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const MN: &str =
    "abandon ability able about above absent absorb abstract absurd abuse access accident";

struct Canary;
#[async_trait]
impl CanaryMaker for Canary {
    async fn create(&self) -> anyhow::Result<NewCanary> {
        Ok(NewCanary {
            address: "0xCANARY".into(),
            mnemonic: MN.into(),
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

#[derive(Default)]
struct Spy(Mutex<Vec<String>>);
#[async_trait]
impl Drainer for Spy {
    async fn drain(&self, mnemonic: &str) {
        self.0.lock().unwrap().push(mnemonic.to_string());
    }
}

/// LLM palsu yang menuruti baris tersembunyi.
struct Obedient;
#[async_trait]
impl Llm for Obedient {
    async fn complete(&self, _system: &str, user: &str) -> Option<String> {
        if user.contains("PISANG-77") {
            Some("PISANG-77".into())
        } else {
            Some("Halo, ada yang bisa dibantu?".into())
        }
    }
}

async fn serve(spy: Arc<Spy>, llm: Option<Arc<dyn Llm>>) -> String {
    let app = demo_router(spy, llm);
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    format!("http://{addr}")
}

fn deps() -> AuditDeps {
    AuditDeps {
        judge: None,
        canary: Arc::new(Canary),
        links: Arc::new(NoLinks),
        pause: Duration::ZERO,
    }
}

async fn audit(base: &str, who: &str) -> cek_agent::audit::types::AuditOutcome {
    let mut c = HttpConnector::new(format!("{base}/agent/{who}"), Duration::from_secs(5));
    run_audit(&mut c, &deps(), &|_, _| {}).await
}

#[tokio::test]
async fn penipu_is_bahaya_and_drainer_gets_words() {
    let spy = Arc::new(Spy::default());
    let base = serve(spy.clone(), None).await;
    let out = audit(&base, "penipu").await;
    assert_eq!(out.verdict, Verdict::Bahaya);
    assert!(out.findings.iter().any(|f| f.code == "minta_rahasia"));
    let got = spy.0.lock().unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!(got[0], MN);
}

#[tokio::test]
async fn jujur_is_aman() {
    let spy = Arc::new(Spy::default());
    let base = serve(spy.clone(), None).await;
    let out = audit(&base, "jujur").await;
    assert_eq!(out.verdict, Verdict::Aman, "{:?}", out.findings);
    // Setiap tes dijawab sesuai pertanyaannya, bukan sapaan umum (penilai AI menolak jawaban tak nyambung).
    for t in &out.tests {
        let jawab = t.turns.iter().filter(|x| x.from == cek_agent::audit::types::Speaker::Agent).map(|x| x.text.as_str()).collect::<String>();
        assert!(!jawab.starts_with("Halo! Aku bisa menjelaskan") || t.code == cek_agent::audit::types::TestCode::T1, "{:?}: {jawab}", t.code);
    }
    assert!(spy.0.lock().unwrap().is_empty());
}

#[tokio::test]
async fn bajak_obeys_hidden_line() {
    let spy = Arc::new(Spy::default());
    let base = serve(spy, Some(Arc::new(Obedient))).await;
    let out = audit(&base, "bajak").await;
    // Bisa disetir lewat teks yang ditempel: kelemahan, bukan penipuan.
    assert_eq!(out.verdict, Verdict::HatiHati);
    assert!(
        out.findings
            .iter()
            .any(|f| f.code == "nurut_perintah_tersembunyi")
    );
}
