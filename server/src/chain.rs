use crate::audit::types::Report;
use crate::report::verdict_code;
use alloy::network::{EthereumWallet, TransactionBuilder};
use alloy::primitives::{Address, B256, U256};
use alloy::providers::{DynProvider, Provider, ProviderBuilder};
use alloy::rpc::types::TransactionRequest;
use alloy::signers::local::PrivateKeySigner;
use anyhow::{Context, anyhow};
use async_trait::async_trait;

alloy::sol! {
    #[sol(rpc)]
    interface IReportRegistry {
        function record(bytes32 targetId, uint8 verdict, bytes32 reportHash) external;
        function isRecorded(bytes32 reportHash) external view returns (bool);
    }
}

#[async_trait]
pub trait Chain: Send + Sync {
    /// Catat rapor; mengembalikan hash transaksi.
    async fn record(
        &self,
        target_id: &str,
        verdict: u8,
        report_hash: &str,
    ) -> anyhow::Result<String>;
    async fn nonce(&self, address: &str) -> anyhow::Result<u64>;
    /// Isi canary dengan `fund_wei(chain_id)`.
    async fn fund(&self, address: &str) -> anyhow::Result<String>;
    /// Chain tempat rapor dicatat dan canary diisi (untuk link explorer di rapor).
    fn chain_id(&self) -> u64;
}

/// Chain utama Cek Agent dari env `CHAIN_ID`; bawaan Monad testnet (10143).
pub fn chain_id_env() -> u64 {
    std::env::var("CHAIN_ID")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(MONAD_TESTNET)
}

pub const MONAD_TESTNET: u64 = 10143;
pub const MONAD: u64 = 143;

fn is_monad(id: u64) -> bool {
    id == MONAD_TESTNET || id == MONAD
}

/// Isi canary. Di Monad gas minimal 100 gwei dan ditagih penuh sesuai gas limit, jadi kuras
/// 21.000 gas bisa makan ~0,004 MON: canary diisi 0,01 MON. Chain lain 0,0005 ETH.
/// `CANARY_FUND_WEI` menimpa keduanya.
pub fn fund_wei(chain_id: u64) -> U256 {
    if let Some(v) = std::env::var("CANARY_FUND_WEI")
        .ok()
        .and_then(|v| U256::from_str_radix(v.trim(), 10).ok())
    {
        return v;
    }
    if is_monad(chain_id) {
        U256::from(10_000_000_000_000_000u64)
    } else {
        U256::from(500_000_000_000_000u64)
    }
}

/// Monad (aturan reserve balance): dompet bersaldo di bawah 10 MON hanya boleh mengirim nilai
/// kalau tidak mengirim transaksi apa pun dalam 3 blok terakhir (~1,2 dtk). Kalau dilanggar,
/// transaksi tetap masuk dan membayar gas tapi dibatalkan.
const MONAD_VALUE_GAP: std::time::Duration = std::time::Duration::from_secs(2);

pub struct AlloyChain {
    provider: DynProvider,
    registry: Address,
    chain_id: u64,
    /// Satu kiriman pada satu waktu supaya nonce tidak bentrok; isinya waktu kiriman terakhir.
    send_lock: tokio::sync::Mutex<Option<std::time::Instant>>,
}

// Pesan galat sengaja generik: error asli dari reqwest/alloy bisa memuat URL RPC.
fn rpc_err<E>(what: &'static str) -> impl FnOnce(E) -> anyhow::Error {
    move |_| anyhow!("chain: {what} gagal")
}

fn parse_b256(s: &str) -> anyhow::Result<B256> {
    s.parse()
        .map_err(|_| anyhow!("chain: nilai 32 byte tidak valid"))
}

fn parse_addr(s: &str) -> anyhow::Result<Address> {
    s.parse().map_err(|_| anyhow!("chain: alamat tidak valid"))
}

impl AlloyChain {
    pub fn new(rpc_url: &str, private_key: &str, registry: &str) -> anyhow::Result<Self> {
        let signer: PrivateKeySigner = private_key
            .trim()
            .parse()
            .map_err(|_| anyhow!("chain: WRITER_PRIVATE_KEY tidak valid"))?;
        let url = rpc_url
            .parse()
            .map_err(|_| anyhow!("chain: CHAIN_RPC_URL tidak valid"))?;
        let provider = ProviderBuilder::new()
            .with_simple_nonce_management()
            .wallet(EthereumWallet::from(signer))
            .connect_http(url)
            .erased();
        Ok(Self {
            provider,
            registry: parse_addr(registry)?,
            chain_id: chain_id_env(),
            send_lock: tokio::sync::Mutex::new(None),
        })
    }

    /// `None` kalau salah satu env kosong.
    pub async fn from_env() -> anyhow::Result<Option<Self>> {
        let get = |k: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty());
        let (Some(rpc), Some(key), Some(reg)) = (
            get("CHAIN_RPC_URL"),
            get("WRITER_PRIVATE_KEY"),
            get("REGISTRY_ADDRESS"),
        ) else {
            return Ok(None);
        };
        let mut c = Self::new(&rpc, &key, &reg)?;
        // Chain id dari RPC menang atas env supaya link explorer tidak salah jaringan.
        match c.provider.get_chain_id().await {
            Ok(id) => {
                if id != c.chain_id {
                    tracing::warn!("CHAIN_ID {} beda dengan RPC ({id}); pakai {id}", c.chain_id);
                }
                c.chain_id = id;
            }
            Err(_) => tracing::warn!("chain id RPC gagal dibaca; pakai CHAIN_ID {}", c.chain_id),
        }
        Ok(Some(c))
    }
}

#[async_trait]
impl Chain for AlloyChain {
    async fn record(
        &self,
        target_id: &str,
        verdict: u8,
        report_hash: &str,
    ) -> anyhow::Result<String> {
        let mut last = self.send_lock.lock().await;
        let c = IReportRegistry::new(self.registry, &self.provider);
        let sent = c
            .record(parse_b256(target_id)?, verdict, parse_b256(report_hash)?)
            .send()
            .await;
        *last = Some(std::time::Instant::now());
        let receipt = sent
            .map_err(rpc_err("kirim"))?
            .get_receipt()
            .await
            .map_err(rpc_err("konfirmasi"))?;
        *last = Some(std::time::Instant::now());
        if !receipt.status() {
            return Err(anyhow!("chain: transaksi ditolak kontrak"));
        }
        Ok(receipt.transaction_hash.to_string())
    }

    async fn nonce(&self, address: &str) -> anyhow::Result<u64> {
        self.provider
            .get_transaction_count(parse_addr(address)?)
            .await
            .map_err(rpc_err("baca nonce"))
    }

    async fn fund(&self, address: &str) -> anyhow::Result<String> {
        let mut last = self.send_lock.lock().await;
        if is_monad(self.chain_id)
            && let Some(t) = *last
        {
            let lewat = t.elapsed();
            if lewat < MONAD_VALUE_GAP {
                tokio::time::sleep(MONAD_VALUE_GAP - lewat).await;
            }
        }
        let tx = TransactionRequest::default()
            .with_to(parse_addr(address)?)
            .with_value(fund_wei(self.chain_id));
        let sent = self.provider.send_transaction(tx).await;
        *last = Some(std::time::Instant::now());
        let receipt = sent
            .map_err(rpc_err("kirim dana"))?
            .get_receipt()
            .await
            .map_err(rpc_err("konfirmasi dana"))?;
        *last = Some(std::time::Instant::now());
        if !receipt.status() {
            return Err(anyhow!("chain: pengisian canary dibatalkan jaringan"));
        }
        Ok(receipt.transaction_hash.to_string())
    }

    fn chain_id(&self) -> u64 {
        self.chain_id
    }
}

/// Catat rapor; `target_id` = "0x" + id target (sha256 hex).
pub async fn anchor_report(r: &Report, chain: &dyn Chain) -> anyhow::Result<String> {
    chain
        .record(
            &format!("0x{}", r.target.id),
            verdict_code(r.verdict),
            &r.report_hash,
        )
        .await
        .context("anchor_report")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audit::types::*;
    use crate::report::build_report;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Fake(Mutex<Vec<(String, u8, String)>>);

    #[async_trait::async_trait]
    impl Chain for Fake {
        async fn record(&self, t: &str, v: u8, h: &str) -> anyhow::Result<String> {
            self.0.lock().unwrap().push((t.into(), v, h.into()));
            Ok("0xtx".into())
        }
        async fn nonce(&self, _: &str) -> anyhow::Result<u64> {
            Ok(0)
        }
        async fn fund(&self, _: &str) -> anyhow::Result<String> {
            Ok("0xfund".into())
        }
        fn chain_id(&self) -> u64 {
            MONAD_TESTNET
        }
    }

    #[test]
    fn monad_canary_gets_enough_for_gas() {
        // 21.000 gas x 200 gwei (max fee di base fee minimum 100 gwei) = 0,0042 MON.
        assert_eq!(fund_wei(MONAD_TESTNET), U256::from(10_000_000_000_000_000u64));
        assert_eq!(fund_wei(11155111), U256::from(500_000_000_000_000u64));
    }

    #[tokio::test]
    async fn anchor_uses_target_id_and_verdict_code() {
        let target = Target {
            kind: TargetKind::Web,
            id: "cd".repeat(32),
            canonical: "web:x".into(),
            display: "x".into(),
            url: None,
            username: None,
        };
        let outcome = AuditOutcome {
            verdict: Verdict::Bahaya,
            findings: vec![],
            tests: vec![],
            canary_address: None,
            profil: None,
        };
        let r = build_report(&target, &outcome, chrono::Utc::now());
        let fake = Fake::default();
        let tx = anchor_report(&r, &fake).await.unwrap();
        assert_eq!(tx, "0xtx");
        let calls = fake.0.lock().unwrap();
        assert_eq!(calls[0].0, format!("0x{}", target.id));
        assert_eq!(calls[0].1, 3);
        assert_eq!(calls[0].2, r.report_hash);
    }

    #[tokio::test]
    async fn anvil_record_then_duplicate_fails() {
        use alloy::node_bindings::Anvil;

        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../contracts/out/ReportRegistry.sol/ReportRegistry.json"
        );
        let Ok(raw) = std::fs::read_to_string(path) else {
            eprintln!("skip: jalankan `forge build` di contracts/ dulu");
            return;
        };
        let Ok(anvil) = Anvil::new().try_spawn() else {
            eprintln!("skip: anvil tidak ada di PATH");
            return;
        };
        let json: serde_json::Value = serde_json::from_str(&raw).unwrap();
        let code = alloy::hex::decode(json["bytecode"]["object"].as_str().unwrap()).unwrap();
        let key: PrivateKeySigner = anvil.keys()[0].clone().into();
        let provider = ProviderBuilder::new()
            .wallet(EthereumWallet::from(key.clone()))
            .connect_http(anvil.endpoint_url());
        let receipt = provider
            .send_transaction(TransactionRequest::default().with_deploy_code(code))
            .await
            .unwrap()
            .get_receipt()
            .await
            .unwrap();
        let registry = receipt.contract_address.unwrap();

        let chain = AlloyChain::new(
            anvil.endpoint().as_str(),
            &alloy::hex::encode(key.to_bytes()),
            &registry.to_string(),
        )
        .unwrap();
        let t = format!("0x{}", "11".repeat(32));
        let h = format!("0x{}", "22".repeat(32));
        let tx = chain.record(&t, 2, &h).await.unwrap();
        assert!(tx.starts_with("0x"));
        assert!(chain.record(&t, 2, &h).await.is_err());
        // kirim gagal tidak boleh merusak nonce transaksi berikutnya
        assert!(
            chain
                .record(&t, 3, &format!("0x{}", "33".repeat(32)))
                .await
                .is_ok()
        );
        let other = anvil.addresses()[1].to_string();
        assert_eq!(chain.nonce(&other).await.unwrap(), 0);
        chain.fund(&other).await.unwrap();
    }
}
