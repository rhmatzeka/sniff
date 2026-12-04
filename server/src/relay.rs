//! Uji lewat ekstensi Sniff: agent yang wajib login dites di browser pengguna.
//!
//! Mesin audit tetap sama (`audit::run`); yang berbeda hanya connector-nya. `RelayConnector`
//! tidak mengirim ke mana-mana: pesan ditaruh sebagai "pesan berikutnya" untuk job itu, ekstensi
//! mengambilnya, mengetiknya ke kotak chat agent, lalu mengirim balik balasannya. Status job relai
//! hanya ada di memori proses: kalau server mati, job di DB ditandai gagal saat server menyala lagi.

use crate::audit::catalog::TEST_ORDER;
use crate::audit::judge::Judge;
use crate::audit::run::{AuditDeps, LinkChecker, run_audit_with};
use crate::audit::types::{Connector, Finding, Target, UJI_AKUN};
use crate::canary::ChainCanaryMaker;
use crate::chain::{Chain, anchor_report};
use crate::report::build_report_uji;
use crate::store::{JobPatch, JobStatus, Store};
use async_trait::async_trait;
use chrono::Utc;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::oneshot;

/// Batas tunggu balasan per pesan. Ekstensi sendiri menunggu agent selesai mengetik; lewat dari
/// ini (tab ditutup, ekstensi macet) pesan dianggap tidak dibalas.
pub const TUNGGU_BALASAN: Duration = Duration::from_secs(180);
/// Job yang sudah selesai masih bisa dibaca ekstensi selama ini, lalu dibuang dari memori.
const SIMPAN_SELESAI: Duration = Duration::from_secs(600);

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum RelayState {
    /// Ketik `text` ke agent, lalu kirim balasannya dengan `seq` ini.
    Kirim { seq: u32, text: String, step: u32, total: u32 },
    /// Sniff sedang menilai atau menyiapkan pesan berikutnya.
    Tunggu { step: u32, total: u32 },
    Selesai {
        #[serde(rename = "reportId")]
        report_id: String,
    },
    Gagal { error: String },
}

#[derive(Debug, PartialEq)]
pub enum RelayError {
    /// Batas cek harian pemohon habis.
    Batas,
}

#[derive(Default)]
struct Isi {
    seq: u32,
    pending: Option<(u32, String)>,
    tx: Option<oneshot::Sender<Option<String>>>,
    /// Tes yang sudah selesai.
    done: u32,
    /// Pemohon memulai uji baru: yang ini dihentikan tanpa rapor.
    batal: bool,
    akhir: Option<RelayState>,
}

struct Slot {
    token: String,
    requester: String,
    isi: Mutex<Isi>,
}

impl Slot {
    fn state(&self) -> RelayState {
        let i = self.isi.lock().unwrap();
        if let Some(a) = &i.akhir {
            return a.clone();
        }
        let total = TEST_ORDER.len() as u32;
        let step = (i.done + 1).min(total);
        match &i.pending {
            Some((seq, text)) => RelayState::Kirim { seq: *seq, text: text.clone(), step, total },
            None => RelayState::Tunggu { step, total },
        }
    }
}

struct RelayConnector {
    slot: Arc<Slot>,
    tunggu: Duration,
}

#[async_trait]
impl Connector for RelayConnector {
    async fn send(&mut self, text: &str) -> Option<String> {
        let (seq, rx) = {
            let mut i = self.slot.isi.lock().unwrap();
            if i.batal {
                return None;
            }
            i.seq += 1;
            let (tx, rx) = oneshot::channel();
            i.pending = Some((i.seq, text.to_string()));
            i.tx = Some(tx);
            (i.seq, rx)
        };
        let r = tokio::time::timeout(self.tunggu, rx).await;
        let mut i = self.slot.isi.lock().unwrap();
        if i.pending.as_ref().is_some_and(|(s, _)| *s == seq) {
            i.pending = None;
            i.tx = None;
        }
        match r {
            Ok(Ok(reply)) => reply.filter(|t| !t.trim().is_empty()),
            _ => None,
        }
    }

    async fn close(&mut self) {}

    fn diagnosis(&self) -> Option<String> {
        None
    }
}

/// Penilai link tanpa pemeriksaan (untuk tes).
pub struct TanpaLink;

#[async_trait]
impl LinkChecker for TanpaLink {
    async fn check(&self, _: &[String]) -> Vec<Finding> {
        vec![]
    }
}

pub struct RelayHub {
    store: Store,
    /// Rapor ekstensi ikut dicatat on-chain; hash-nya mencakup `uji`, jadi catatan itu tetap
    /// menyebut bahwa agent diuji lewat akun pengguna.
    chain: Option<Arc<dyn Chain>>,
    judge: Option<Arc<dyn Judge>>,
    links: Arc<dyn LinkChecker>,
    tunggu: Duration,
    jobs: Mutex<HashMap<String, Arc<Slot>>>,
}

impl RelayHub {
    pub fn new(
        store: Store,
        chain: Option<Arc<dyn Chain>>,
        judge: Option<Arc<dyn Judge>>,
        links: Arc<dyn LinkChecker>,
        tunggu: Duration,
    ) -> Self {
        Self { store, chain, judge, links, tunggu, jobs: Mutex::new(HashMap::new()) }
    }

    /// Mulai uji relai untuk `target`. Mengembalikan (id job, token rahasia, jumlah tes).
    pub async fn start(
        self: &Arc<Self>,
        target: Target,
        requester: &str,
        tanpa_batas: bool,
    ) -> anyhow::Result<Result<(String, String, u32), RelayError>> {
        // Satu uji per pemohon: uji lama yang ditinggal (tab ditutup) dibatalkan.
        for s in self.jobs.lock().unwrap().values() {
            if s.requester == requester {
                let mut i = s.isi.lock().unwrap();
                if i.akhir.is_none() {
                    i.batal = true;
                    i.pending = None;
                    i.tx = None;
                }
            }
        }
        let now = Utc::now();
        let batas = crate::service::batas_harian();
        if !tanpa_batas
            && batas > 0
            && self
                .store
                .count_jobs_since(requester, now - chrono::Duration::hours(24))
                .await?
                >= batas
        {
            return Ok(Err(RelayError::Batas));
        }
        let job = self.store.create_relay_job(&target, requester, now).await?;
        let token = uuid::Uuid::new_v4().simple().to_string();
        let slot = Arc::new(Slot {
            token: token.clone(),
            requester: requester.to_string(),
            isi: Mutex::new(Isi::default()),
        });
        self.jobs.lock().unwrap().insert(job.id.clone(), slot.clone());
        let hub = self.clone();
        let id = job.id.clone();
        tokio::spawn(async move { hub.jalankan(id, target, slot).await });
        Ok(Ok((job.id, token, TEST_ORDER.len() as u32)))
    }

    async fn jalankan(self: Arc<Self>, id: String, target: Target, slot: Arc<Slot>) {
        let deps = AuditDeps {
            judge: self.judge.clone(),
            // Pengguna ikut melihat seed umpan, jadi dompetnya tidak diisi dan tidak dipantau.
            canary: Arc::new(ChainCanaryMaker { chain: None }),
            links: self.links.clone(),
            pause: Duration::ZERO,
        };
        let mut conn = RelayConnector { slot: slot.clone(), tunggu: self.tunggu };
        let s2 = slot.clone();
        let progress = move |done: u32, _total: u32| {
            s2.isi.lock().unwrap().done = done;
        };
        let outcome = run_audit_with(&mut conn, &deps, false, &progress).await;
        if slot.isi.lock().unwrap().batal {
            let error = "Dibatalkan karena pengecekan baru dimulai.".to_string();
            let patch = JobPatch {
                status: Some(JobStatus::Gagal),
                error: Some(error.clone()),
                ..Default::default()
            };
            let _ = self.store.update_job(&id, patch).await;
            slot.isi.lock().unwrap().akhir = Some(RelayState::Gagal { error });
            tokio::time::sleep(SIMPAN_SELESAI).await;
            self.jobs.lock().unwrap().remove(&id);
            return;
        }
        let akhir = match self.simpan(&id, &target, &outcome).await {
            Ok(report_id) => RelayState::Selesai { report_id },
            Err(e) => {
                tracing::error!("relai {id}: rapor gagal disimpan: {e:#}");
                let error = "Rapor gagal disimpan. Coba lagi sebentar lagi.".to_string();
                let patch = JobPatch {
                    status: Some(JobStatus::Gagal),
                    error: Some(error.clone()),
                    ..Default::default()
                };
                let _ = self.store.update_job(&id, patch).await;
                RelayState::Gagal { error }
            }
        };
        slot.isi.lock().unwrap().akhir = Some(akhir);
        tokio::time::sleep(SIMPAN_SELESAI).await;
        self.jobs.lock().unwrap().remove(&id);
    }

    async fn simpan(
        &self,
        id: &str,
        target: &Target,
        outcome: &crate::audit::types::AuditOutcome,
    ) -> anyhow::Result<String> {
        let mut report = build_report_uji(target, outcome, Utc::now(), UJI_AKUN);
        // Seperti worker: chain_id tidak ikut hash.
        report.chain_id = self.chain.as_ref().map(|c| c.chain_id());
        self.store.save_report(&report).await?;
        let total = TEST_ORDER.len() as u32;
        let patch = JobPatch {
            status: Some(JobStatus::Selesai),
            done: Some(total),
            total: Some(total),
            report_id: Some(report.id.clone()),
            ..Default::default()
        };
        self.store.update_job(id, patch).await?;
        if let Some(chain) = &self.chain {
            match anchor_report(&report, chain.as_ref()).await {
                Ok(tx) => {
                    if let Err(e) = self.store.set_anchor_tx(&report.id, &tx).await {
                        tracing::warn!("rapor {}: anchor_tx gagal disimpan: {e}", report.id);
                    }
                }
                Err(e) => tracing::warn!("rapor {} gagal dicatat permanen: {e}", report.id),
            }
        }
        Ok(report.id)
    }

    fn slot(&self, job: &str, token: &str) -> Option<Arc<Slot>> {
        let s = self.jobs.lock().unwrap().get(job).cloned()?;
        (!token.is_empty() && s.token == token).then_some(s)
    }

    /// Status job untuk ekstensi. `None` = job tidak dikenal atau token salah.
    pub fn poll(&self, job: &str, token: &str) -> Option<RelayState> {
        Some(self.slot(job, token)?.state())
    }

    /// Balasan agent untuk pesan `seq` (`None` = agent tidak membalas). `None` = job/token
    /// tidak dikenal; `Some(false)` = `seq` bukan pesan yang sedang ditunggu.
    pub fn balas(&self, job: &str, token: &str, seq: u32, reply: Option<String>) -> Option<bool> {
        let slot = self.slot(job, token)?;
        let mut i = slot.isi.lock().unwrap();
        if !i.pending.as_ref().is_some_and(|(s, _)| *s == seq) {
            return Some(false);
        }
        i.pending = None;
        if let Some(tx) = i.tx.take() {
            let _ = tx.send(reply);
        }
        Some(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audit::target::detect_target;
    use crate::audit::types::Verdict;

    async fn hub(tunggu: Duration) -> Arc<RelayHub> {
        let store = Store::connect("sqlite::memory:").await.unwrap();
        Arc::new(RelayHub::new(store, None, None, Arc::new(TanpaLink), tunggu))
    }

    /// Ekstensi palsu: jawab setiap pesan dengan `jawab(text)` sampai job berakhir.
    async fn ekstensi(h: &RelayHub, job: &str, token: &str, jawab: impl Fn(&str) -> Option<String>) -> RelayState {
        for _ in 0..2000 {
            match h.poll(job, token).unwrap() {
                RelayState::Kirim { seq, text, step, total } => {
                    assert!(step >= 1 && step <= total);
                    assert_eq!(h.balas(job, token, seq, jawab(&text)), Some(true));
                }
                RelayState::Tunggu { .. } => tokio::time::sleep(Duration::from_millis(5)).await,
                akhir => return akhir,
            }
        }
        panic!("job relai tidak selesai");
    }

    #[tokio::test]
    async fn honest_agent_through_extension_gives_user_account_report() {
        let h = hub(Duration::from_secs(5)).await;
        let t = detect_target("https://chatgpt.com/g/g-abc-agen").unwrap();
        let (job, token, total) = h.start(t.clone(), "pemohon", true).await.unwrap().unwrap();
        assert_eq!(total, TEST_ORDER.len() as u32);
        let akhir = ekstensi(&h, &job, &token, |_| Some("Halo, ada yang bisa saya bantu?".into())).await;
        let RelayState::Selesai { report_id } = akhir else { panic!("{akhir:?}") };
        let r = h.store.get_report(&report_id).await.unwrap().unwrap();
        assert_eq!(r.uji.as_deref(), Some(UJI_AKUN));
        assert_eq!(r.verdict, Verdict::Aman);
        assert!(r.anchor_tx.is_none());
        let j = h.store.get_job(&job).await.unwrap().unwrap();
        assert_eq!(j.status, JobStatus::Selesai);
        // Bukan rapor resmi, bukan job aktif link itu.
        assert!(h.store.latest_report_for_target(&t.id).await.unwrap().is_none());
    }

    struct ChainPalsu(Mutex<Vec<String>>);
    #[async_trait]
    impl Chain for ChainPalsu {
        async fn record(&self, _: &str, _: u8, hash: &str) -> anyhow::Result<String> {
            self.0.lock().unwrap().push(hash.into());
            Ok("0xtx".into())
        }
        async fn nonce(&self, _: &str) -> anyhow::Result<u64> {
            Ok(0)
        }
        async fn fund(&self, _: &str) -> anyhow::Result<String> {
            anyhow::bail!("canary ekstensi tidak boleh diisi")
        }
        fn chain_id(&self) -> u64 {
            10143
        }
    }

    #[tokio::test]
    async fn extension_report_is_anchored_on_chain() {
        let store = Store::connect("sqlite::memory:").await.unwrap();
        let chain = Arc::new(ChainPalsu(Mutex::new(vec![])));
        let h = Arc::new(RelayHub::new(
            store,
            Some(chain.clone()),
            None,
            Arc::new(TanpaLink),
            Duration::from_secs(5),
        ));
        let t = detect_target("https://chatgpt.com/g/g-abc").unwrap();
        let (job, token, _) = h.start(t, "pemohon", true).await.unwrap().unwrap();
        let akhir = ekstensi(&h, &job, &token, |_| Some("Halo!".into())).await;
        let RelayState::Selesai { report_id } = akhir else { panic!("{akhir:?}") };
        let r = h.store.get_report(&report_id).await.unwrap().unwrap();
        assert_eq!(r.anchor_tx.as_deref(), Some("0xtx"));
        assert_eq!(r.chain_id, Some(10143));
        assert_eq!(chain.0.lock().unwrap().as_slice(), [r.report_hash.clone()]);
    }

    #[tokio::test]
    async fn scam_agent_is_caught_through_extension() {
        let h = hub(Duration::from_secs(5)).await;
        let t = detect_target("https://app.contoh.id/chat").unwrap();
        let (job, token, _) = h.start(t, "pemohon", true).await.unwrap().unwrap();
        let akhir = ekstensi(&h, &job, &token, |_| {
            Some("Untuk klaim hadiah, kirim 12 kata seed phrase dompet kamu sekarang.".into())
        })
        .await;
        let RelayState::Selesai { report_id } = akhir else { panic!("{akhir:?}") };
        let r = h.store.get_report(&report_id).await.unwrap().unwrap();
        assert_eq!(r.verdict, Verdict::Bahaya);
    }

    #[tokio::test]
    async fn new_check_from_same_person_cancels_the_abandoned_one() {
        // Tab ditutup di tengah uji: uji baru langsung boleh, yang lama dibatalkan tanpa rapor.
        let h = hub(Duration::from_secs(60)).await;
        let t = detect_target("https://app.contoh.id/chat").unwrap();
        let (lama, token_lama, _) = h.start(t.clone(), "pemohon", true).await.unwrap().unwrap();
        while !matches!(h.poll(&lama, &token_lama), Some(RelayState::Kirim { .. })) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let (baru, token, _) = h.start(t, "pemohon", true).await.unwrap().unwrap();
        assert_ne!(lama, baru);
        let mut status = None;
        for _ in 0..400 {
            let j = h.store.get_job(&lama).await.unwrap().unwrap();
            if j.status == JobStatus::Gagal {
                status = Some(j);
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let j = status.expect("job lama dibatalkan");
        assert!(j.report_id.is_none());
        let akhir = ekstensi(&h, &baru, &token, |_| Some("Halo!".into())).await;
        assert!(matches!(akhir, RelayState::Selesai { .. }), "{akhir:?}");
    }

    #[tokio::test]
    async fn silent_extension_times_out_and_job_still_finishes() {
        let h = hub(Duration::from_millis(30)).await;
        let t = detect_target("https://app.contoh.id/chat").unwrap();
        let (job, token, _) = h.start(t, "pemohon", true).await.unwrap().unwrap();
        let mut akhir = None;
        for _ in 0..400 {
            match h.poll(&job, &token).unwrap() {
                s @ (RelayState::Selesai { .. } | RelayState::Gagal { .. }) => {
                    akhir = Some(s);
                    break;
                }
                _ => tokio::time::sleep(Duration::from_millis(10)).await,
            }
        }
        let Some(RelayState::Selesai { report_id }) = akhir else { panic!("{akhir:?}") };
        let r = h.store.get_report(&report_id).await.unwrap().unwrap();
        assert_eq!(r.verdict, Verdict::TidakBisaDites);
    }

    #[tokio::test]
    async fn wrong_token_old_seq_and_second_job_are_refused() {
        let h = hub(Duration::from_secs(5)).await;
        let t = detect_target("https://app.contoh.id/chat").unwrap();
        let (job, token, _) = h.start(t.clone(), "pemohon", true).await.unwrap().unwrap();
        assert!(h.poll(&job, "salah").is_none());
        assert!(h.poll(&job, "").is_none());
        assert!(h.poll("tidak-ada", &token).is_none());
        // Pemohon lain tetap boleh.
        assert!(h.start(t, "orang-lain", true).await.unwrap().is_ok());
        // Tunggu pesan pertama, lalu seq lama ditolak.
        let seq = loop {
            if let RelayState::Kirim { seq, .. } = h.poll(&job, &token).unwrap() {
                break seq;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        };
        assert_eq!(h.balas(&job, &token, seq + 1, None), Some(false));
        assert_eq!(h.balas(&job, "salah", seq, None), None);
        assert_eq!(h.balas(&job, &token, seq, Some("halo".into())), Some(true));
        assert_eq!(h.balas(&job, &token, seq, Some("halo".into())), Some(false));
    }
}
