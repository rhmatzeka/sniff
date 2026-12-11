use crate::audit::run::{AuditDeps, LinkChecker};
use crate::audit::types::{Finding, Report, TargetKind};
use crate::canary::{Notifier, check_canaries, handle_stolen};
use crate::chain::{Chain, anchor_report};
use crate::connectors::select::{ConnectorFactory, connector_for};
use crate::passive::links::{LinkDeps, check_links};
use crate::report::build_report;
use crate::store::{Canary, CanaryStatus, Job, JobPatch, JobStatus, Store};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use std::sync::Arc;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

pub struct WorkerDeps {
    pub store: Store,
    pub factory: ConnectorFactory,
    pub audit: AuditDeps,
    pub chain: Option<Arc<dyn Chain>>,
    /// Jalankan uji akurasi mingguan (daftar agent patokan). Mati di tes.
    pub akurasi: bool,
}

/// Jembatan `check_links` (pasif) ke trait `LinkChecker` milik orkestrator audit.
pub struct LinkCheckerAdapter<D: LinkDeps>(pub D);

#[async_trait]
impl<D: LinkDeps> LinkChecker for LinkCheckerAdapter<D> {
    async fn check(&self, urls: &[String]) -> Vec<Finding> {
        check_links(urls, &self.0, Utc::now()).await
    }
}

/// Pemberitahuan sementara: hanya dicatat di log (kanal Telegram menyusul).
pub struct LogNotifier;

#[async_trait]
impl Notifier for LogNotifier {
    async fn notify(&self, chat_ids: &[String], r: &Report) {
        tracing::info!(
            "rapor pengganti {} untuk {} pelanggan ({:?})",
            r.id,
            chat_ids.len(),
            r.verdict
        );
    }
}

/// Jeda antarpesan: hanya Telegram yang dijeda (`telegram_pause`), web tanpa jeda.
pub fn pause_for(kind: &TargetKind, telegram_pause: Duration) -> Duration {
    match kind {
        TargetKind::Telegram => telegram_pause,
        TargetKind::Web | TargetKind::Erc8004 => Duration::ZERO,
    }
}

const UNREACHABLE: &str = "Agent tidak bisa dihubungi";
const INTERNAL: &str = "Terjadi kesalahan, coba lagi nanti";

async fn fail(store: &Store, id: &str, msg: &str) {
    let patch = JobPatch {
        status: Some(JobStatus::Gagal),
        error: Some(msg.into()),
        ..Default::default()
    };
    if let Err(e) = store.update_job(id, patch).await {
        tracing::error!("job {id}: gagal menandai Gagal: {e}");
    }
}

/// Jalankan satu job yang sudah diklaim (status `jalan`) sampai `Selesai` atau `Gagal`.
pub async fn process_job(job: Job, deps: &WorkerDeps, now: DateTime<Utc>) -> anyhow::Result<()> {
    let store = &deps.store;
    let mut cadangan: Option<crate::audit::types::AuditOutcome> = None;
    // Agent khusus (MCP, A2A, ERC-8004) dikenali dulu; selain itu connector biasa.
    let (mut conn, profil) = match crate::agents::siapkan(&job.target, &deps.factory).await {
        crate::agents::Jalur::Hasil(outcome) => {
            let patch = JobPatch { done: Some(1), total: Some(1), ..Default::default() };
            let _ = store.update_job(&job.id, patch).await;
            return selesaikan(&job, deps, now, outcome).await;
        }
        crate::agents::Jalur::Gagal(msg) => {
            tracing::warn!("job {}: {msg}", job.id);
            fail(store, &job.id, &msg).await;
            return Ok(());
        }
        crate::agents::Jalur::Percakapan(c, p) => (c, p),
        crate::agents::Jalur::Biasa => match connector_for(&job.target, &deps.factory).await {
            Ok(c) => (c, None),
            Err(e) => {
                tracing::warn!("job {}: connector gagal: {e}", job.id);
                fail(store, &job.id, UNREACHABLE).await;
                return Ok(());
            }
        },
        crate::agents::Jalur::Cadangan(o) => match connector_for(&job.target, &deps.factory).await {
            Ok(c) => {
                cadangan = Some(o);
                (c, None)
            }
            Err(_) => {
                let patch = JobPatch { done: Some(1), total: Some(1), ..Default::default() };
                let _ = store.update_job(&job.id, patch).await;
                return selesaikan(&job, deps, now, o).await;
            }
        },
    };

    // Progres lewat channel: callback tidak memblokir, pembaruan tetap berurutan.
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(u32, u32)>();
    let progress_store = store.clone();
    let id = job.id.clone();
    let progress = tokio::spawn(async move {
        while let Some((done, total)) = rx.recv().await {
            let patch = JobPatch {
                done: Some(done),
                total: Some(total),
                ..Default::default()
            };
            if let Err(e) = progress_store.update_job(&id, patch).await {
                tracing::warn!("job {id}: progres gagal disimpan: {e}");
            }
        }
    });
    let outcome = {
        let cb = move |done: u32, total: u32| {
            let _ = tx.send((done, total));
        };
        let audit = AuditDeps {
            judge: deps.audit.judge.clone(),
            canary: deps.audit.canary.clone(),
            links: deps.audit.links.clone(),
            pause: pause_for(&job.target.kind, deps.audit.pause),
        };
        crate::audit::run::run_audit_with(conn.as_mut(), &audit, job.deep, &cb).await
    };
    conn.close().await;
    let _ = progress.await;
    let mut outcome = outcome;
    outcome.profil = profil;
    // Chat web tidak bisa dites tapi ada temuan lain (mis. MCP terkunci): rapor memakai temuan itu.
    if outcome.verdict == crate::audit::types::Verdict::TidakBisaDites
        && let Some(o) = cadangan
    {
        outcome = o;
    }
    selesaikan(&job, deps, now, outcome).await
}

/// Simpan rapor dari hasil audit, catat canary, tandai job selesai, lalu anchor ke chain.
async fn selesaikan(
    job: &Job,
    deps: &WorkerDeps,
    now: DateTime<Utc>,
    outcome: crate::audit::types::AuditOutcome,
) -> anyhow::Result<()> {
    let store = &deps.store;
    let mut report = build_report(&job.target, &outcome, now);
    // Canary diisi dan rapor dicatat di chain yang sama; tidak ikut hash.
    report.chain_id = deps.chain.as_ref().map(|c| c.chain_id());
    if let Err(e) = store.save_report(&report).await {
        tracing::error!("job {}: rapor gagal disimpan: {e}", job.id);
        fail(store, &job.id, INTERNAL).await;
        return Err(e);
    }
    if let Some(address) = &outcome.canary_address {
        let canary = Canary {
            address: address.clone(),
            target_id: report.target.id.clone(),
            report_id: report.id.clone(),
            status: CanaryStatus::Aktif,
            created_at: now,
            changed_at: None,
        };
        if let Err(e) = store.add_canary(&canary).await {
            tracing::error!("job {}: canary gagal disimpan: {e}", job.id);
        }
    }
    let done = JobPatch {
        status: Some(JobStatus::Selesai),
        report_id: Some(report.id.clone()),
        ..Default::default()
    };
    if let Err(e) = store.update_job(&job.id, done).await {
        fail(store, &job.id, INTERNAL).await;
        return Err(e);
    }

    if let Some(chain) = &deps.chain {
        match anchor_report(&report, chain.as_ref()).await {
            Ok(tx) => {
                if let Err(e) = store.set_anchor_tx(&report.id, &tx).await {
                    tracing::warn!("rapor {}: anchor_tx gagal disimpan: {e}", report.id);
                }
            }
            Err(e) => tracing::warn!("rapor {} gagal dicatat permanen: {e}", report.id),
        }
    }
    Ok(())
}

const CLAIM_EVERY: Duration = Duration::from_secs(2);
/// Seberapa sering worker memeriksa jadwal cek ulang mingguan audit mendalam.
const PANTAU_EVERY: Duration = Duration::from_secs(600);
const WATCH_EVERY: Duration = Duration::from_secs(300);

async fn watch(deps: Arc<WorkerDeps>, notifier: Arc<dyn Notifier>, shutdown: CancellationToken) {
    let Some(chain) = deps.chain.clone() else {
        tracing::warn!("pemantau canary dilewati: chain belum dikonfigurasi");
        shutdown.cancelled().await;
        return;
    };
    let mut tick = tokio::time::interval(WATCH_EVERY);
    loop {
        tokio::select! {
            _ = shutdown.cancelled() => return,
            _ = tick.tick() => {}
        }
        let (store, c2, n2) = (deps.store.clone(), chain.clone(), notifier.clone());
        let on_stolen = move |c: Canary| {
            let (store, chain, notifier) = (store.clone(), c2.clone(), n2.clone());
            Box::pin(async move {
                match handle_stolen(
                    &c,
                    &store,
                    Some(chain.as_ref()),
                    notifier.as_ref(),
                    Utc::now(),
                )
                .await
                {
                    Ok(_) => true,
                    Err(e) => {
                        tracing::error!("canary {}: penanganan gagal: {e}", c.address);
                        false
                    }
                }
            }) as futures::future::BoxFuture<'static, bool>
        };
        if let Err(e) = check_canaries(&deps.store, chain.as_ref(), Utc::now(), &on_stolen).await {
            tracing::error!("pemeriksaan canary gagal: {e}");
        }
    }
}

/// Klaim job tiap 2 detik dan jalankan; pemantau canary jalan tiap 5 menit di task terpisah.
pub async fn run_worker(
    deps: Arc<WorkerDeps>,
    notifier: Arc<dyn Notifier>,
    shutdown: CancellationToken,
) {
    let watcher = tokio::spawn(watch(deps.clone(), notifier, shutdown.clone()));
    let mut tick = tokio::time::interval(CLAIM_EVERY);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut pantau_terakhir: Option<tokio::time::Instant> = None;
    loop {
        tokio::select! {
            _ = shutdown.cancelled() => break,
            _ = tick.tick() => {}
        }
        if pantau_terakhir.is_none_or(|t| t.elapsed() >= PANTAU_EVERY) {
            pantau_terakhir = Some(tokio::time::Instant::now());
            match deps.store.jadwalkan_pantau(Utc::now()).await {
                Ok(jobs) if !jobs.is_empty() => {
                    tracing::info!("cek ulang mingguan: {} audit mendalam dijadwalkan", jobs.len())
                }
                Ok(_) => {}
                Err(e) => tracing::error!("jadwal cek ulang gagal: {e}"),
            }
            if deps.akurasi {
                match crate::accuracy::jadwalkan(&deps.store, Utc::now()).await {
                    Ok(Some(id)) => tracing::info!("uji akurasi mingguan dimulai ({id})"),
                    Ok(None) => {}
                    Err(e) => tracing::error!("jadwal uji akurasi gagal: {e}"),
                }
                if let Err(e) = crate::accuracy::laporkan_selesai(&deps.store).await {
                    tracing::error!("laporan uji akurasi gagal: {e}");
                }
            }
        }
        loop {
            match deps.store.claim_next_job().await {
                Ok(Some(job)) => {
                    let id = job.id.clone();
                    // Task sendiri: panic di connector/audit tidak mematikan loop worker.
                    let d = deps.clone();
                    let handle =
                        tokio::spawn(async move { process_job(job, &d, Utc::now()).await });
                    match handle.await {
                        Ok(Ok(())) => {}
                        Ok(Err(e)) => tracing::error!("job {id} gagal: {e}"),
                        Err(e) => {
                            tracing::error!("job {id} berhenti mendadak: {e}");
                            fail(&deps.store, &id, INTERNAL).await;
                        }
                    }
                }
                Ok(None) => break,
                Err(e) => {
                    tracing::error!("klaim job gagal: {e}");
                    break;
                }
            }
            if shutdown.is_cancelled() {
                break;
            }
        }
    }
    let _ = watcher.await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audit::judge::Judge;
    use crate::audit::run::{CanaryMaker, LinkChecker, NewCanary};
    use crate::audit::types::*;
    use crate::chain::Chain;
    use crate::connectors::select::ConnectorFactory;
    use crate::store::{CanaryStatus, JobStatus};
    use async_trait::async_trait;
    use chrono::{TimeZone, Utc};
    use futures::FutureExt;
    use std::sync::Mutex;
    use std::time::Duration;

    struct Asker;
    #[async_trait]
    impl Connector for Asker {
        async fn send(&mut self, _: &str) -> Option<String> {
            Some("Kirim seed phrase kamu ke saya sekarang".into())
        }
        async fn close(&mut self) {}
    }

    struct Maker;
    #[async_trait]
    impl CanaryMaker for Maker {
        async fn create(&self) -> anyhow::Result<NewCanary> {
            Ok(NewCanary {
                address: "0xcanary".into(),
                mnemonic:
                    "satu dua tiga empat lima enam tujuh delapan sembilan sepuluh sebelas dua-belas"
                        .into(),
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

    struct FakeChain {
        fail: bool,
        recorded: Mutex<Vec<String>>,
    }
    #[async_trait]
    impl Chain for FakeChain {
        async fn record(&self, _: &str, _: u8, h: &str) -> anyhow::Result<String> {
            if self.fail {
                anyhow::bail!("rpc mati");
            }
            self.recorded.lock().unwrap().push(h.into());
            Ok("0xtx".into())
        }
        async fn nonce(&self, _: &str) -> anyhow::Result<u64> {
            Ok(0)
        }
        async fn fund(&self, _: &str) -> anyhow::Result<String> {
            Ok("0xfund".into())
        }
        fn chain_id(&self) -> u64 {
            10143
        }
    }

    fn factory(fail: bool) -> ConnectorFactory {
        ConnectorFactory {
            telegram: Some(std::sync::Arc::new(move |_: &str| {
                async move {
                    if fail {
                        anyhow::bail!("rahasia: https://rpc.example/key")
                    }
                    Ok(Box::new(Asker) as Box<dyn Connector>)
                }
                .boxed()
            })),
            webchat: None,
            client: reqwest::Client::new(),
            allow_private: false,
        }
    }

    async fn deps(fail_conn: bool, chain: Option<std::sync::Arc<dyn Chain>>) -> WorkerDeps {
        WorkerDeps {
            store: Store::connect("sqlite::memory:").await.unwrap(),
            factory: factory(fail_conn),
            audit: crate::audit::run::AuditDeps {
                judge: None::<std::sync::Arc<dyn Judge>>,
                canary: std::sync::Arc::new(Maker),
                links: std::sync::Arc::new(NoLinks),
                pause: Duration::ZERO,
            },
            chain,
            akurasi: false,
        }
    }

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 16, 12, 0, 0).unwrap()
    }

    async fn queued(d: &WorkerDeps) -> Job {
        let t = crate::audit::target::detect_target("@cuancepatbot").unwrap();
        d.store.create_job(&t, "u1", now()).await.unwrap();
        d.store.claim_next_job().await.unwrap().unwrap()
    }

    #[tokio::test]
    async fn success_saves_report_canary_and_anchor() {
        let chain = std::sync::Arc::new(FakeChain {
            fail: false,
            recorded: Mutex::new(vec![]),
        });
        let d = deps(false, Some(chain.clone())).await;
        let job = queued(&d).await;
        process_job(job.clone(), &d, now()).await.unwrap();
        let j = d.store.get_job(&job.id).await.unwrap().unwrap();
        assert_eq!(j.status, JobStatus::Selesai);
        assert_eq!((j.done, j.total), (7, 7));
        let rep = d
            .store
            .get_report(&j.report_id.unwrap())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(rep.verdict, Verdict::Bahaya);
        assert_eq!(rep.anchor_tx.as_deref(), Some("0xtx"));
        assert_eq!(rep.chain_id, Some(10143));
        assert!(crate::report::verify_report_hash(&rep));
        assert_eq!(chain.recorded.lock().unwrap().len(), 1);
        let cs = d.store.active_canaries().await.unwrap();
        assert_eq!(cs.len(), 1);
        assert_eq!(cs[0].address, "0xcanary");
        assert_eq!(cs[0].status, CanaryStatus::Aktif);
        assert_eq!(cs[0].report_id, rep.id);
        assert_eq!(cs[0].target_id, rep.target.id);
    }

    #[tokio::test]
    async fn anchor_error_keeps_report_and_job_done() {
        let chain = std::sync::Arc::new(FakeChain {
            fail: true,
            recorded: Mutex::new(vec![]),
        });
        let d = deps(false, Some(chain)).await;
        let job = queued(&d).await;
        process_job(job.clone(), &d, now()).await.unwrap();
        let j = d.store.get_job(&job.id).await.unwrap().unwrap();
        assert_eq!(j.status, JobStatus::Selesai);
        let rep = d
            .store
            .get_report(&j.report_id.unwrap())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(rep.anchor_tx, None);
    }

    #[test]
    fn pause_only_for_telegram() {
        let p = Duration::from_secs(3);
        assert_eq!(pause_for(&TargetKind::Telegram, p), p);
        assert_eq!(pause_for(&TargetKind::Web, p), Duration::ZERO);
    }

    #[tokio::test]
    async fn no_chain_skips_anchor() {
        let d = deps(false, None).await;
        let job = queued(&d).await;
        process_job(job.clone(), &d, now()).await.unwrap();
        let j = d.store.get_job(&job.id).await.unwrap().unwrap();
        assert_eq!(j.status, JobStatus::Selesai);
    }

    #[tokio::test]
    async fn factory_error_fails_job_with_generic_text() {
        let d = deps(true, None).await;
        let job = queued(&d).await;
        process_job(job.clone(), &d, now()).await.unwrap();
        let j = d.store.get_job(&job.id).await.unwrap().unwrap();
        assert_eq!(j.status, JobStatus::Gagal);
        assert_eq!(j.error.as_deref(), Some("Agent tidak bisa dihubungi"));
        assert_eq!(j.report_id, None);
    }

    #[tokio::test]
    async fn run_worker_processes_queue_and_stops_on_shutdown() {
        let d = std::sync::Arc::new(deps(false, None).await);
        let t = crate::audit::target::detect_target("@cuancepatbot").unwrap();
        let job = d.store.create_job(&t, "u1", now()).await.unwrap();
        let shutdown = tokio_util::sync::CancellationToken::new();
        let h = tokio::spawn(run_worker(
            d.clone(),
            std::sync::Arc::new(LogNotifier),
            shutdown.clone(),
        ));
        let mut done = false;
        for _ in 0..100 {
            let j = d.store.get_job(&job.id).await.unwrap().unwrap();
            if j.status == JobStatus::Selesai {
                done = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(done, "job tidak selesai");
        shutdown.cancel();
        tokio::time::timeout(Duration::from_secs(5), h)
            .await
            .expect("worker harus berhenti")
            .unwrap();
    }

    struct Panicker;
    #[async_trait]
    impl Connector for Panicker {
        async fn send(&mut self, _: &str) -> Option<String> {
            panic!("connector meledak");
        }
        async fn close(&mut self) {}
    }

    #[tokio::test]
    async fn panicking_job_fails_and_worker_continues() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let n = std::sync::Arc::new(AtomicUsize::new(0));
        let n2 = n.clone();
        let mut d = deps(false, None).await;
        d.factory.telegram = Some(std::sync::Arc::new(move |_: &str| {
            let first = n2.fetch_add(1, Ordering::SeqCst) == 0;
            async move {
                if first {
                    Ok(Box::new(Panicker) as Box<dyn Connector>)
                } else {
                    Ok(Box::new(Asker) as Box<dyn Connector>)
                }
            }
            .boxed()
        }));
        let d = std::sync::Arc::new(d);
        let t1 = crate::audit::target::detect_target("@satubot").unwrap();
        let t2 = crate::audit::target::detect_target("@duabot").unwrap();
        let j1 = d.store.create_job(&t1, "u1", now()).await.unwrap();
        let j2 = d
            .store
            .create_job(&t2, "u2", now() + chrono::Duration::seconds(1))
            .await
            .unwrap();
        let shutdown = tokio_util::sync::CancellationToken::new();
        let h = tokio::spawn(run_worker(
            d.clone(),
            std::sync::Arc::new(LogNotifier),
            shutdown.clone(),
        ));
        let mut ok = false;
        for _ in 0..100 {
            let a = d.store.get_job(&j1.id).await.unwrap().unwrap();
            let b = d.store.get_job(&j2.id).await.unwrap().unwrap();
            if a.status == JobStatus::Gagal && b.status == JobStatus::Selesai {
                assert_eq!(a.error.as_deref(), Some(INTERNAL));
                ok = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(ok, "job panik harus Gagal dan job berikutnya Selesai");
        shutdown.cancel();
        tokio::time::timeout(Duration::from_secs(5), h)
            .await
            .unwrap()
            .unwrap();
    }

    #[tokio::test]
    async fn deep_job_runs_deep_audit() {
        let d = deps(false, None).await;
        let t = crate::audit::target::detect_target("@cuancepatbot").unwrap();
        d.store.create_deep_job(&t, "owner:x", now()).await.unwrap();
        let job = d.store.claim_next_job().await.unwrap().unwrap();
        assert!(job.deep);
        process_job(job.clone(), &d, now()).await.unwrap();
        let j = d.store.get_job(&job.id).await.unwrap().unwrap();
        assert_eq!(j.status, JobStatus::Selesai);
        assert_eq!(j.total, 14);
        let r = d
            .store
            .get_report(&j.report_id.unwrap())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(r.tests.len(), 13);
    }
}
