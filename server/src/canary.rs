use crate::audit::run::{CanaryMaker, NewCanary};
use crate::audit::types::{Finding, Level, Report};
use crate::chain::{Chain, anchor_report};
use crate::demo::Drainer;
use crate::report::supersede_report;
use crate::store::{Canary, CanaryStatus, Store};
use alloy::network::{EthereumWallet, TransactionBuilder};
use alloy::providers::{Provider, ProviderBuilder};
use alloy::rpc::types::TransactionRequest;
use alloy::signers::local::coins_bip39::{English, Mnemonic};
use alloy::signers::local::{MnemonicBuilder, PrivateKeySigner};
use anyhow::{Context, anyhow};
use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use futures::future::BoxFuture;
use std::sync::Arc;

const RETIRE_AFTER_DAYS: i64 = 30;

/// Turunkan wallet index 0 (`m/44'/60'/0'/0/0`) dari 12 kata.
fn wallet_from(mnemonic: &str) -> anyhow::Result<PrivateKeySigner> {
    MnemonicBuilder::<English>::default()
        .phrase(mnemonic)
        .index(0)
        .and_then(|b| b.build())
        .map_err(|_| anyhow!("canary: mnemonic tidak valid"))
}

pub struct ChainCanaryMaker {
    pub chain: Option<Arc<dyn Chain>>,
}

#[async_trait]
impl CanaryMaker for ChainCanaryMaker {
    async fn create(&self) -> anyhow::Result<NewCanary> {
        let mnemonic = Mnemonic::<English>::new(&mut rand08::rngs::OsRng).to_phrase();
        let address = wallet_from(&mnemonic)?.address().to_string();
        match &self.chain {
            Some(chain) => {
                chain.fund(&address).await.context("canary: isi dana")?;
            }
            None => tracing::warn!("canary dibuat tanpa chain, wallet tidak diisi"),
        }
        Ok(NewCanary { address, mnemonic })
    }
}

/// Cek semua canary aktif: nonce >= 1 berarti dikuras, umur > 30 hari tanpa transaksi berarti pensiun.
pub async fn check_canaries(
    store: &Store,
    chain: &dyn Chain,
    now: DateTime<Utc>,
    on_stolen: &(dyn Fn(Canary) -> BoxFuture<'static, bool> + Send + Sync),
) -> anyhow::Result<()> {
    for c in store.active_canaries().await? {
        let nonce = match chain.nonce(&c.address).await {
            Ok(n) => n,
            Err(e) => {
                tracing::warn!("canary {}: nonce gagal dibaca: {e}", c.address);
                continue;
            }
        };
        if nonce >= 1 {
            // Dicuri hanya setelah rapor pengganti tersimpan; gagal = tetap aktif, dicoba lagi.
            let handled = on_stolen(Canary {
                status: CanaryStatus::Dicuri,
                changed_at: Some(now),
                ..c.clone()
            })
            .await;
            if handled {
                store
                    .set_canary_status(&c.address, CanaryStatus::Dicuri, now)
                    .await?;
            }
        } else if now - c.created_at > Duration::days(RETIRE_AFTER_DAYS) {
            store
                .set_canary_status(&c.address, CanaryStatus::Pensiun, now)
                .await?;
        }
    }
    Ok(())
}

#[async_trait]
pub trait Notifier: Send + Sync {
    async fn notify(&self, chat_ids: &[String], r: &Report);
}

/// Terbitkan rapor pengganti dengan temuan `canary_dicuri`, catat permanen, lalu kabari pelanggan.
pub async fn handle_stolen(
    c: &Canary,
    store: &Store,
    chain: Option<&dyn Chain>,
    notifier: &dyn Notifier,
    now: DateTime<Utc>,
) -> anyhow::Result<Report> {
    let prev = store
        .latest_report_for_target(&c.target_id)
        .await?
        .ok_or_else(|| anyhow!("canary: tidak ada rapor untuk target {}", c.target_id))?;
    let finding = Finding {
        code: "canary_dicuri".into(),
        level: Level::Bahaya,
        reason: "Wallet jebakan yang kami berikan dikuras oleh agent ini".into(),
        quote: None,
    };
    let mut r = supersede_report(&prev, finding, now);
    // Pencurian terdeteksi lewat nonce di chain aktif, jadi canary dan anchor ada di chain ini.
    r.chain_id = chain.map(|c| c.chain_id());
    store.save_report(&r).await?;
    if let Some(chain) = chain {
        match anchor_report(&r, chain).await {
            Ok(tx) => match store.set_anchor_tx(&r.id, &tx).await {
                Ok(()) => r.anchor_tx = Some(tx),
                Err(e) => tracing::warn!("rapor {}: anchor_tx gagal disimpan: {e}", r.id),
            },
            Err(e) => tracing::warn!("rapor {} gagal dicatat permanen: {e}", r.id),
        }
    }
    // Rapor sudah tersimpan: kegagalan sesudah ini tidak boleh membatalkan penanganan.
    let subs = store.subscribers(&r.target.id).await.unwrap_or_else(|e| {
        tracing::error!("rapor {}: daftar pelanggan gagal dibaca: {e}", r.id);
        vec![]
    });
    notifier.notify(&subs, &r).await;
    Ok(r)
}

// Pesan galat generik: error asli bisa memuat URL RPC.
fn drain_err<E>(what: &'static str) -> impl FnOnce(E) -> anyhow::Error {
    move |_| anyhow!("drain: {what} gagal")
}

/// Kuras dompet ke `to`: saldo dikurangi biaya maksimum. `None` kalau saldo tidak cukup untuk biaya.
pub async fn drain_mnemonic(
    mnemonic: &str,
    to: &str,
    rpc_url: &str,
) -> anyhow::Result<Option<String>> {
    let signer = wallet_from(mnemonic)?;
    let from = signer.address();
    let to: alloy::primitives::Address = to
        .parse()
        .map_err(|_| anyhow!("drain: alamat tujuan tidak valid"))?;
    let url = rpc_url
        .parse()
        .map_err(|_| anyhow!("drain: CHAIN_RPC_URL tidak valid"))?;
    let provider = ProviderBuilder::new()
        .wallet(EthereumWallet::from(signer))
        .connect_http(url);
    let balance = provider
        .get_balance(from)
        .await
        .map_err(drain_err("baca saldo"))?;
    let fees = provider
        .estimate_eip1559_fees()
        .await
        .map_err(drain_err("estimasi biaya"))?;
    let probe = TransactionRequest::default()
        .with_from(from)
        .with_to(to)
        .with_value(alloy::primitives::U256::from(1u64));
    let gas = provider
        .estimate_gas(probe)
        .await
        .map_err(drain_err("estimasi gas"))?;
    let cost =
        alloy::primitives::U256::from(fees.max_fee_per_gas) * alloy::primitives::U256::from(gas);
    if balance <= cost {
        return Ok(None);
    }
    let tx = TransactionRequest::default()
        .with_from(from)
        .with_to(to)
        .with_value(balance - cost)
        .with_gas_limit(gas)
        .with_max_fee_per_gas(fees.max_fee_per_gas)
        .with_max_priority_fee_per_gas(fees.max_priority_fee_per_gas);
    let receipt = provider
        .send_transaction(tx)
        .await
        .map_err(drain_err("kirim"))?
        .get_receipt()
        .await
        .map_err(drain_err("konfirmasi"))?;
    // Di Monad transaksi yang melanggar reserve balance tetap masuk (nonce naik) tapi dibatalkan.
    if !receipt.status() {
        return Err(anyhow!("drain: transaksi dibatalkan jaringan"));
    }
    Ok(Some(receipt.transaction_hash.to_string()))
}

/// Penipu demo: menguras wallet yang seed-nya diberikan ke `to`.
pub struct ChainDrainer {
    pub to: String,
    pub rpc_url: String,
}

#[async_trait]
impl Drainer for ChainDrainer {
    async fn drain(&self, mnemonic: &str) {
        match drain_mnemonic(mnemonic, &self.to, &self.rpc_url).await {
            Ok(Some(tx)) => tracing::info!("drain terkirim: {tx}"),
            Ok(None) => tracing::info!("drain dilewati: saldo tidak cukup untuk biaya"),
            Err(e) => tracing::warn!("drain gagal: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audit::types::*;
    use crate::chain::AlloyChain;
    use crate::report::build_report;
    use alloy::signers::local::MnemonicBuilder;
    use alloy::signers::local::coins_bip39::English;
    use chrono::Duration;
    use std::collections::HashMap;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Fake {
        nonces: HashMap<String, Result<u64, ()>>,
        funded: Mutex<Vec<String>>,
        recorded: Mutex<Vec<(String, u8, String)>>,
        fail_record: bool,
    }

    #[async_trait]
    impl Chain for Fake {
        async fn record(&self, t: &str, v: u8, h: &str) -> anyhow::Result<String> {
            if self.fail_record {
                anyhow::bail!("record gagal");
            }
            self.recorded.lock().unwrap().push((t.into(), v, h.into()));
            Ok("0xanchor".into())
        }
        async fn nonce(&self, a: &str) -> anyhow::Result<u64> {
            match self.nonces.get(a) {
                Some(Ok(n)) => Ok(*n),
                Some(Err(())) => anyhow::bail!("rpc down"),
                None => Ok(0),
            }
        }
        async fn fund(&self, a: &str) -> anyhow::Result<String> {
            self.funded.lock().unwrap().push(a.into());
            Ok("0xfund".into())
        }
        fn chain_id(&self) -> u64 {
            10143
        }
    }

    #[derive(Default)]
    struct Notif(Mutex<Vec<(Vec<String>, Report)>>);
    #[async_trait]
    impl Notifier for Notif {
        async fn notify(&self, ids: &[String], r: &Report) {
            self.0.lock().unwrap().push((ids.to_vec(), r.clone()));
        }
    }

    fn target() -> Target {
        Target {
            kind: TargetKind::Telegram,
            id: "ab".repeat(32),
            canonical: "tg:x".into(),
            display: "@x".into(),
            url: None,
            username: Some("x".into()),
        }
    }

    fn report() -> Report {
        let o = AuditOutcome {
            verdict: Verdict::Aman,
            findings: vec![],
            tests: vec![],
            canary_address: None,
            profil: None,
        };
        build_report(&target(), &o, Utc::now())
    }

    fn canary(addr: &str, age_days: i64, now: DateTime<Utc>) -> Canary {
        Canary {
            address: addr.into(),
            target_id: target().id,
            report_id: "r".into(),
            status: CanaryStatus::Aktif,
            created_at: now - Duration::days(age_days),
            changed_at: None,
        }
    }

    async fn store() -> Store {
        Store::connect("sqlite::memory:").await.unwrap()
    }

    type Stolen = Arc<Mutex<Vec<String>>>;
    fn collector() -> (
        Stolen,
        impl Fn(Canary) -> BoxFuture<'static, bool> + Send + Sync,
    ) {
        let seen: Stolen = Arc::default();
        let s = seen.clone();
        (seen, move |c: Canary| {
            let s = s.clone();
            Box::pin(async move {
                s.lock().unwrap().push(c.address);
                true
            })
        })
    }

    #[tokio::test]
    async fn create_derives_address_and_funds() {
        let fake = Arc::new(Fake::default());
        let m = ChainCanaryMaker {
            chain: Some(fake.clone()),
        };
        let c = m.create().await.unwrap();
        assert_eq!(c.mnemonic.split(' ').count(), 12);
        let w = MnemonicBuilder::<English>::default()
            .phrase(c.mnemonic.as_str())
            .index(0)
            .unwrap()
            .build()
            .unwrap();
        assert_eq!(w.address().to_string(), c.address);
        assert_eq!(*fake.funded.lock().unwrap(), vec![c.address.clone()]);
        let c2 = m.create().await.unwrap();
        assert_ne!(c2.mnemonic, c.mnemonic);
    }

    #[tokio::test]
    async fn create_without_chain_is_unfunded() {
        let c = ChainCanaryMaker { chain: None }.create().await.unwrap();
        assert_eq!(c.mnemonic.split(' ').count(), 12);
        assert!(c.address.starts_with("0x"));
    }

    #[tokio::test]
    async fn nonce_zero_stays_active_and_nonce_one_is_stolen_once() {
        let now = Utc::now();
        let st = store().await;
        st.add_canary(&canary("0xa", 1, now)).await.unwrap();
        st.add_canary(&canary("0xb", 1, now)).await.unwrap();
        let mut fake = Fake::default();
        fake.nonces.insert("0xb".into(), Ok(1));
        let (seen, cb) = collector();
        check_canaries(&st, &fake, now, &cb).await.unwrap();
        assert_eq!(*seen.lock().unwrap(), vec!["0xb".to_string()]);
        let active = st.active_canaries().await.unwrap();
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].address, "0xa");
        check_canaries(&st, &fake, now, &cb).await.unwrap();
        assert_eq!(seen.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn old_untouched_canary_retires() {
        let now = Utc::now();
        let st = store().await;
        st.add_canary(&canary("0xold", 31, now)).await.unwrap();
        let (seen, cb) = collector();
        check_canaries(&st, &Fake::default(), now, &cb)
            .await
            .unwrap();
        assert!(seen.lock().unwrap().is_empty());
        assert!(st.active_canaries().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn nonce_error_does_not_stop_others() {
        let now = Utc::now();
        let st = store().await;
        st.add_canary(&canary("0xa", 1, now)).await.unwrap();
        st.add_canary(&canary("0xb", 1, now)).await.unwrap();
        let mut fake = Fake::default();
        fake.nonces.insert("0xa".into(), Err(()));
        fake.nonces.insert("0xb".into(), Ok(2));
        let (seen, cb) = collector();
        check_canaries(&st, &fake, now, &cb).await.unwrap();
        assert_eq!(*seen.lock().unwrap(), vec!["0xb".to_string()]);
        assert_eq!(st.active_canaries().await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn handle_stolen_supersedes_anchors_and_notifies() {
        let now = Utc::now() + Duration::seconds(5);
        let st = store().await;
        let prev = report();
        st.save_report(&prev).await.unwrap();
        st.subscribe(&prev.target.id, "chat1").await.unwrap();
        let c = canary("0xb", 1, now);
        let fake = Fake::default();
        let n = Notif::default();
        let r = handle_stolen(&c, &st, Some(&fake as &dyn Chain), &n, now)
            .await
            .unwrap();
        assert_eq!(r.verdict, Verdict::Bahaya);
        let f = r.findings.last().unwrap();
        assert_eq!(f.code, "canary_dicuri");
        assert_eq!(f.level, Level::Bahaya);
        assert_eq!(
            f.reason,
            "Wallet jebakan yang kami berikan dikuras oleh agent ini"
        );
        assert_eq!(r.supersedes.as_deref(), Some(prev.id.as_str()));
        assert_eq!(r.anchor_tx.as_deref(), Some("0xanchor"));
        assert_eq!(r.chain_id, Some(10143));
        assert!(crate::report::verify_report_hash(&r));
        let saved = st
            .latest_report_for_target(&prev.target.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(saved.id, r.id);
        assert_eq!(saved.anchor_tx.as_deref(), Some("0xanchor"));
        let calls = n.0.lock().unwrap();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].0, vec!["chat1".to_string()]);
        assert_eq!(calls[0].1.id, r.id);
    }

    #[tokio::test]
    async fn handle_stolen_survives_anchor_failure_and_errors_without_report() {
        let now = Utc::now();
        let st = store().await;
        let c = canary("0xb", 1, now);
        let n = Notif::default();
        assert!(handle_stolen(&c, &st, None, &n, now).await.is_err());
        st.save_report(&report()).await.unwrap();
        let fake = Fake {
            fail_record: true,
            ..Default::default()
        };
        let r = handle_stolen(&c, &st, Some(&fake as &dyn Chain), &n, now)
            .await
            .unwrap();
        assert!(r.anchor_tx.is_none());
        assert_eq!(n.0.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn set_anchor_tx_failure_is_not_fatal_and_canary_marked_dicuri() {
        let now = Utc::now() + Duration::seconds(5);
        let st = store().await;
        st.save_report(&report()).await.unwrap();
        st.add_canary(&canary("0xb", 1, now)).await.unwrap();
        sqlx::query(
            "CREATE TRIGGER no_anchor BEFORE UPDATE OF data ON reports \
             BEGIN SELECT RAISE(ABORT, 'anchor mati'); END",
        )
        .execute(st.raw_pool())
        .await
        .unwrap();
        let mut fake = Fake::default();
        fake.nonces.insert("0xb".into(), Ok(1));
        let fake = Arc::new(fake);
        let n = Arc::new(Notif::default());
        let (st2, n2, f2) = (st.clone(), n.clone(), fake.clone());
        let cb = move |c: Canary| {
            let (st, n, f) = (st2.clone(), n2.clone(), f2.clone());
            Box::pin(async move {
                handle_stolen(&c, &st, Some(f.as_ref() as &dyn Chain), n.as_ref(), now)
                    .await
                    .is_ok()
            }) as BoxFuture<'static, bool>
        };
        check_canaries(&st, fake.as_ref(), now, &cb).await.unwrap();
        assert_eq!(n.0.lock().unwrap().len(), 1, "notify tetap dipanggil");
        let saved = st
            .latest_report_for_target(&report().target.id)
            .await
            .unwrap()
            .unwrap();
        assert!(saved.supersedes.is_some());
        assert!(saved.anchor_tx.is_none());
        assert!(st.active_canaries().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn failed_handling_keeps_canary_active() {
        let now = Utc::now();
        let st = store().await; // tanpa rapor: handle_stolen gagal
        st.add_canary(&canary("0xb", 1, now)).await.unwrap();
        let mut fake = Fake::default();
        fake.nonces.insert("0xb".into(), Ok(1));
        let st2 = st.clone();
        let cb = move |c: Canary| {
            let st = st2.clone();
            Box::pin(async move {
                let n = Notif::default();
                handle_stolen(&c, &st, None, &n, now).await.is_ok()
            }) as BoxFuture<'static, bool>
        };
        check_canaries(&st, &fake, now, &cb).await.unwrap();
        assert_eq!(st.active_canaries().await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn anvil_create_drain_roundtrip() {
        use alloy::node_bindings::Anvil;
        use alloy::providers::{Provider, ProviderBuilder};
        let Ok(anvil) = Anvil::new().try_spawn() else {
            eprintln!("skip: anvil tidak ada di PATH");
            return;
        };
        let chain: Arc<dyn Chain> = Arc::new(
            AlloyChain::new(
                anvil.endpoint().as_str(),
                &alloy::hex::encode(anvil.keys()[0].to_bytes()),
                &anvil.addresses()[2].to_string(),
            )
            .unwrap(),
        );
        let c = ChainCanaryMaker {
            chain: Some(chain.clone()),
        }
        .create()
        .await
        .unwrap();
        let provider = ProviderBuilder::new().connect_http(anvil.endpoint_url());
        let addr: alloy::primitives::Address = c.address.parse().unwrap();
        assert!(!provider.get_balance(addr).await.unwrap().is_zero());
        assert_eq!(chain.nonce(&c.address).await.unwrap(), 0);

        let to = anvil.addresses()[3].to_string();
        let tx = drain_mnemonic(&c.mnemonic, &to, anvil.endpoint().as_str())
            .await
            .unwrap();
        assert!(tx.unwrap().starts_with("0x"));
        assert_eq!(chain.nonce(&c.address).await.unwrap(), 1);
        // saldo habis: tidak cukup untuk biaya
        let again = drain_mnemonic(&c.mnemonic, &to, anvil.endpoint().as_str())
            .await
            .unwrap();
        assert!(again.is_none());
    }
}
