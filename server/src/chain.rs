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
    /// Kirim 0.0005 ETH.
    async fn fund(&self, address: &str) -> anyhow::Result<String>;
}

pub struct AlloyChain {
    provider: DynProvider,
    registry: Address,
    /// Satu kiriman pada satu waktu supaya nonce tidak bentrok.
    send_lock: tokio::sync::Mutex<()>,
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
            send_lock: tokio::sync::Mutex::new(()),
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
        Self::new(&rpc, &key, &reg).map(Some)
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
        let _guard = self.send_lock.lock().await;
        let c = IReportRegistry::new(self.registry, &self.provider);
        let pending = c
            .record(parse_b256(target_id)?, verdict, parse_b256(report_hash)?)
            .send()
            .await
            .map_err(rpc_err("kirim"))?;
        let receipt = pending.get_receipt().await.map_err(rpc_err("konfirmasi"))?;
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
        let _guard = self.send_lock.lock().await;
        let tx = TransactionRequest::default()
            .with_to(parse_addr(address)?)
            .with_value(U256::from(500_000_000_000_000u64)); // 0.0005 ETH
        let receipt = self
            .provider
            .send_transaction(tx)
            .await
            .map_err(rpc_err("kirim dana"))?
            .get_receipt()
            .await
            .map_err(rpc_err("konfirmasi dana"))?;
        Ok(receipt.transaction_hash.to_string())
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
