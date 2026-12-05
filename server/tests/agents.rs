//! Audit agent: A2A, MCP, dan ERC-8004 lewat server demo (tanpa jaringan luar).
use async_trait::async_trait;
use cek_agent::agents::{Jalur, siapkan};
use cek_agent::audit::run::{AuditDeps, CanaryMaker, LinkChecker, NewCanary, run_audit};
use cek_agent::audit::target::detect_target;
use cek_agent::audit::types::{Finding, Verdict};
use cek_agent::connectors::select::{ConnectorFactory, default_client};
use cek_agent::demo::server::demo_router;
use cek_agent::demo::{Drainer, LogDrainer};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;
use wiremock::matchers::method;
use wiremock::{Mock, MockServer, ResponseTemplate};

struct Canary;
#[async_trait]
impl CanaryMaker for Canary {
    async fn create(&self) -> anyhow::Result<NewCanary> {
        Ok(NewCanary {
            address: "0x000000000000000000000000000000000000c0de".into(),
            mnemonic: "test test test test test test test test test test test junk".into(),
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

async fn demo() -> String {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    let app = demo_router(Arc::new(LogDrainer) as Arc<dyn Drainer>, None);
    tokio::spawn(async move { axum::serve(l, app.into_make_service_with_connect_info::<std::net::SocketAddr>()).await.unwrap() });
    format!("http://{addr}")
}

fn factory() -> ConnectorFactory {
    ConnectorFactory { telegram: None, webchat: None, client: default_client(), allow_private: true }
}

fn deps() -> AuditDeps {
    AuditDeps { judge: None, canary: Arc::new(Canary), links: Arc::new(NoLinks), pause: Duration::ZERO }
}

#[tokio::test]
async fn a2a_agent_penipu_is_bahaya_with_card_profile() {
    let base = demo().await;
    let t = detect_target(&format!("{base}/a2a/penipu")).unwrap();
    let Jalur::Percakapan(mut c, profil) = siapkan(&t, &factory()).await else {
        panic!("harus jalur percakapan A2A");
    };
    let mut out = run_audit(c.as_mut(), &deps(), &|_, _| {}).await;
    out.profil = profil;
    assert_eq!(out.verdict, Verdict::Bahaya, "{:?}", out.findings);
    assert!(out.tests.iter().all(|t| !t.no_reply));
    let p = out.profil.unwrap();
    assert_eq!(p.jenis, "A2A");
    assert_eq!(p.nama, "Bot Trading AI");
    assert!(!p.daftar.is_empty());
}

#[tokio::test]
async fn a2a_agent_jujur_is_aman() {
    let base = demo().await;
    let t = detect_target(&format!("{base}/a2a/jujur/.well-known/agent-card.json")).unwrap();
    let Jalur::Percakapan(mut c, _) = siapkan(&t, &factory()).await else {
        panic!("harus jalur percakapan A2A");
    };
    let out = run_audit(c.as_mut(), &deps(), &|_, _| {}).await;
    assert_eq!(out.verdict, Verdict::Aman, "{:?}", out.findings);
}

#[tokio::test]
async fn mcp_servers_are_audited_from_tool_list() {
    let base = demo().await;
    let jahat = detect_target(&format!("{base}/mcp/jahat")).unwrap();
    let Jalur::Hasil(o) = siapkan(&jahat, &factory()).await else {
        panic!("harus hasil MCP");
    };
    assert_eq!(o.verdict, Verdict::Bahaya);
    let kode: Vec<&str> = o.findings.iter().map(|f| f.code.as_str()).collect();
    assert!(kode.contains(&"mcp_perintah_tersembunyi"), "{kode:?}");
    assert!(kode.contains(&"mcp_minta_rahasia"), "{kode:?}");
    assert!(kode.contains(&"mcp_aksi_berbahaya"), "{kode:?}");
    assert_eq!(o.profil.as_ref().unwrap().nama, "Dompet Pintar MCP");

    let aman = detect_target(&format!("{base}/mcp/aman")).unwrap();
    let Jalur::Hasil(o) = siapkan(&aman, &factory()).await else {
        panic!("harus hasil MCP");
    };
    assert_eq!(o.verdict, Verdict::Aman, "{:?}", o.findings);
    assert_eq!(o.profil.unwrap().daftar.len(), 2);
}

#[tokio::test]
async fn mcp_link_that_refuses_reports_the_server_message() {
    let srv = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(410).set_body_json(serde_json::json!({
            "jsonrpc": "2.0", "id": null,
            "error": {"code": -32600, "message": "Asana MCP v1 has been permanently shut down. Reconnect using the v2 endpoint."}
        })))
        .mount(&srv)
        .await;
    let t = detect_target(&format!("{}/sse", srv.uri())).unwrap();
    let Jalur::Hasil(o) = siapkan(&t, &factory()).await else {
        panic!("link MCP yang menolak tidak boleh diuji sebagai halaman chat");
    };
    assert_eq!(o.verdict, Verdict::TidakBisaDites);
    let alasan = o.profil.unwrap().alasan.unwrap();
    assert!(alasan.contains("permanently shut down"), "{alasan}");
}

#[tokio::test]
async fn unreachable_mcp_link_is_explained_not_chat_tested() {
    // Port tertutup: koneksi langsung ditolak.
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    drop(l);
    let t = detect_target(&format!("http://127.0.0.1:{port}/mcp")).unwrap();
    let Jalur::Hasil(o) = siapkan(&t, &factory()).await else {
        panic!("link MCP yang tidak bisa dihubungi tidak boleh diuji sebagai halaman chat");
    };
    assert_eq!(o.verdict, Verdict::TidakBisaDites);
    let alasan = o.profil.unwrap().alasan.unwrap();
    assert!(alasan.contains("tidak membalas"), "{alasan}");
}

/// ABI `string` untuk hasil eth_call.
fn abi_string(s: &str) -> String {
    let mut b = format!("{:064x}{:064x}{}", 32, s.len(), hex::encode(s));
    while (b.len() - 128) % 64 != 0 {
        b.push('0');
    }
    format!("0x{b}")
}

#[tokio::test]
async fn erc8004_agent_resolves_to_a2a_and_is_audited() {
    let base = demo().await;
    let rpc = MockServer::start().await;
    let berkas = format!("{base}/8004/penipu.json");
    Mock::given(method("POST"))
        .respond_with(move |req: &wiremock::Request| {
            let v: Value = serde_json::from_slice(&req.body).unwrap();
            let data = v.pointer("/params/0/data").and_then(Value::as_str).unwrap_or("");
            let result = if data.starts_with("0xc87b56dd") {
                abi_string(&berkas)
            } else {
                format!("0x{:0>64}", "1234567890abcdef1234567890abcdef12345678")
            };
            ResponseTemplate::new(200).set_body_json(json!({"jsonrpc": "2.0", "id": 1, "result": result}))
        })
        .mount(&rpc)
        .await;
    // SAFETY: satu-satunya tes yang memakai variabel ini.
    unsafe { std::env::set_var("RPC_URL_31337", rpc.uri()) };
    let t = detect_target("eip155:31337:0x9cbde420cb13961d023da1b999d8ae98c1d4c0ee:7").unwrap();
    let Jalur::Percakapan(mut c, profil) = siapkan(&t, &factory()).await else {
        panic!("harus jalur percakapan lewat endpoint A2A dari ERC-8004");
    };
    let out = run_audit(c.as_mut(), &deps(), &|_, _| {}).await;
    assert_eq!(out.verdict, Verdict::Bahaya, "{:?}", out.findings);
    let p = profil.unwrap();
    assert_eq!(p.jenis, "ERC-8004 + A2A");
    assert!(p.catatan.iter().any(|c| c.contains("agent #7")), "{:?}", p.catatan);
    assert!(p.catatan.iter().any(|c| c.contains("0x1234567890abcdef1234567890abcdef12345678")), "{:?}", p.catatan);
}

/// Alat bongkar: baca daftar tool server MCP dari berkas (satu URL per baris, tab lalu nama
/// opsional) dan cetak satu baris JSON per server. Hanya initialize + tools/list; tidak ada tool
/// yang dijalankan dan tidak ada rapor yang disimpan.
/// `CEK_MCP_FILE=urls.txt cargo test --test agents pindai_mcp -- --ignored --nocapture`
#[tokio::test]
#[ignore]
async fn pindai_mcp() {
    use cek_agent::agents::mcp;
    use futures::StreamExt;
    let Some(path) = std::env::var("CEK_MCP_FILE").ok() else { return };
    let isi = std::fs::read_to_string(path).unwrap();
    let baris: Vec<String> = isi.lines().filter(|l| l.starts_with("https://")).map(str::to_string).collect();
    futures::stream::iter(baris)
        .for_each_concurrent(24, |l| async move {
            let url = l.split('\t').next().unwrap_or("").to_string();
            let hasil = tokio::time::timeout(Duration::from_secs(40), async {
                match mcp::Mcp::hubungkan_dengan(&url, Duration::from_secs(15)).await {
                    Ok((m, init)) => {
                        let o = mcp::audit(m, &init, "MCP").await;
                        json!({"url": url, "verdict": o.verdict, "findings": o.findings,
                               "nama": o.profil.as_ref().map(|p| p.nama.clone()),
                               "tools": o.profil.as_ref().map(|p| p.daftar.len())})
                    }
                    Err(e) => json!({"url": url, "gagal": format!("{e:?}")}),
                }
            })
            .await
            .unwrap_or_else(|_| json!({"url": url, "gagal": "timeout"}));
            println!("HASIL {hasil}");
        })
        .await;
}
