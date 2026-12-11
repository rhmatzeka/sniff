use std::str::FromStr;

use anyhow::{Context, Result, anyhow};
use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::{FromRow, SqlitePool};

use crate::audit::types::{Report, Target};

pub const STALE_JOB_ERROR: &str = "Pengecekan terhenti karena server dimulai ulang. Coba cek lagi.";

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum JobStatus {
    Antre,
    Jalan,
    Selesai,
    Gagal,
}

impl JobStatus {
    fn as_str(self) -> &'static str {
        match self {
            JobStatus::Antre => "antre",
            JobStatus::Jalan => "jalan",
            JobStatus::Selesai => "selesai",
            JobStatus::Gagal => "gagal",
        }
    }

    fn parse(s: &str) -> Result<Self> {
        Ok(match s {
            "antre" => JobStatus::Antre,
            "jalan" => JobStatus::Jalan,
            "selesai" => JobStatus::Selesai,
            "gagal" => JobStatus::Gagal,
            other => return Err(anyhow!("status job tidak dikenal: {other}")),
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    pub id: String,
    pub target: Target,
    pub status: JobStatus,
    pub done: u32,
    pub total: u32,
    pub requester: String,
    pub report_id: Option<String>,
    pub error: Option<String>,
    pub created_at: DateTime<Utc>,
    /// Audit mendalam (dibayar pemilik): tes keras ikut jalan.
    pub deep: bool,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CanaryStatus {
    Aktif,
    Dicuri,
    Pensiun,
}

impl CanaryStatus {
    fn as_str(self) -> &'static str {
        match self {
            CanaryStatus::Aktif => "aktif",
            CanaryStatus::Dicuri => "dicuri",
            CanaryStatus::Pensiun => "pensiun",
        }
    }

    fn parse(s: &str) -> Result<Self> {
        Ok(match s {
            "aktif" => CanaryStatus::Aktif,
            "dicuri" => CanaryStatus::Dicuri,
            "pensiun" => CanaryStatus::Pensiun,
            other => return Err(anyhow!("status canary tidak dikenal: {other}")),
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Canary {
    pub address: String,
    pub target_id: String,
    pub report_id: String,
    pub status: CanaryStatus,
    pub created_at: DateTime<Utc>,
    pub changed_at: Option<DateTime<Utc>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Flag {
    pub report_id: String,
    pub reason: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Owner {
    pub target: Target,
    pub code: String,
    pub verified_at: Option<DateTime<Utc>>,
    pub paid_at: Option<DateTime<Utc>>,
    pub order_id: Option<String>,
}

#[derive(FromRow)]
struct OwnerRow {
    target: String,
    code: String,
    verified_at: Option<String>,
    paid_at: Option<String>,
    order_id: Option<String>,
}

impl OwnerRow {
    fn into_owner(self) -> Result<Owner> {
        Ok(Owner {
            target: serde_json::from_str(&self.target)?,
            code: self.code,
            verified_at: self.verified_at.as_deref().map(parse_ts).transpose()?,
            paid_at: self.paid_at.as_deref().map(parse_ts).transpose()?,
            order_id: self.order_id,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Order {
    pub order_id: String,
    pub target_id: String,
    pub amount_idr: u64,
    pub redirect_url: String,
    pub created_at: DateTime<Utc>,
    pub paid_at: Option<DateTime<Utc>>,
}

#[derive(FromRow)]
struct OrderRow {
    order_id: String,
    target_id: String,
    amount_idr: i64,
    redirect_url: String,
    created_at: String,
    paid_at: Option<String>,
}

impl OrderRow {
    fn into_order(self) -> Result<Order> {
        Ok(Order {
            order_id: self.order_id,
            target_id: self.target_id,
            amount_idr: u64::try_from(self.amount_idr)?,
            redirect_url: self.redirect_url,
            created_at: parse_ts(&self.created_at)?,
            paid_at: self.paid_at.as_deref().map(parse_ts).transpose()?,
        })
    }
}

#[derive(Default, Clone, Debug)]
pub struct JobPatch {
    pub status: Option<JobStatus>,
    pub done: Option<u32>,
    pub total: Option<u32>,
    pub report_id: Option<String>,
    pub error: Option<String>,
}

/// Format waktu yang urut secara leksikografis (UTC, mikrodetik).
fn ts(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Micros, true)
}

fn parse_ts(s: &str) -> Result<DateTime<Utc>> {
    Ok(DateTime::parse_from_rfc3339(s)
        .with_context(|| format!("waktu tidak valid: {s}"))?
        .with_timezone(&Utc))
}

#[derive(FromRow)]
struct JobRow {
    id: String,
    target: String,
    status: String,
    done: i64,
    total: i64,
    requester: String,
    report_id: Option<String>,
    error: Option<String>,
    created_at: String,
    deep: i64,
}

impl JobRow {
    fn into_job(self) -> Result<Job> {
        Ok(Job {
            id: self.id,
            target: serde_json::from_str(&self.target)?,
            status: JobStatus::parse(&self.status)?,
            done: u32::try_from(self.done)?,
            total: u32::try_from(self.total)?,
            requester: self.requester,
            report_id: self.report_id,
            error: self.error,
            created_at: parse_ts(&self.created_at)?,
            deep: self.deep != 0,
        })
    }
}

#[derive(FromRow)]
struct CanaryRow {
    address: String,
    target_id: String,
    report_id: String,
    status: String,
    created_at: String,
    changed_at: Option<String>,
}

#[derive(Clone)]
pub struct Store {
    pool: SqlitePool,
}

impl Store {
    /// Buka (dan buat bila belum ada) database lalu jalankan migrasi.
    pub async fn connect(url: &str) -> Result<Store> {
        let mut opts = SqliteConnectOptions::from_str(url)?.create_if_missing(true);
        if !url.contains(":memory:") {
            // `serve` dan `bot` memakai file yang sama: WAL + busy_timeout supaya tidak saling mengunci.
            opts = opts
                .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
                .busy_timeout(std::time::Duration::from_secs(10));
        }
        if !url.contains(":memory:")
            && let Some(dir) = opts.get_filename().parent()
            && !dir.as_os_str().is_empty()
        {
            std::fs::create_dir_all(dir)
                .with_context(|| format!("gagal membuat folder {}", dir.display()))?;
        }
        // Satu koneksi: DB memori dipakai bersama, tulis SQLite tetap berurutan.
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .idle_timeout(None)
            .max_lifetime(None)
            .connect_with(opts)
            .await?;
        sqlx::migrate!("./migrations").run(&pool).await?;
        Ok(Store { pool })
    }

    pub async fn create_job(
        &self,
        target: &Target,
        requester: &str,
        now: DateTime<Utc>,
    ) -> Result<Job> {
        self.insert_job(target, requester, now, false).await
    }

    /// Job dari ekstensi Sniff: langsung `jalan` (tidak diambil worker), dan tidak dianggap job
    /// aktif link itu. Tetap dihitung di batas harian pemohon. Kalau server mati, job ini ikut
    /// ditandai gagal oleh `fail_stale_running_jobs`.
    pub async fn create_relay_job(
        &self,
        target: &Target,
        requester: &str,
        now: DateTime<Utc>,
    ) -> Result<Job> {
        let now = parse_ts(&ts(now))?;
        let id = uuid::Uuid::new_v4().to_string();
        sqlx::query(
            "INSERT INTO jobs (id, target_id, target, status, requester, created_at, deep, relai) \
             VALUES (?, ?, ?, 'jalan', ?, ?, 0, 1)",
        )
        .bind(&id)
        .bind(&target.id)
        .bind(serde_json::to_string(target)?)
        .bind(requester)
        .bind(ts(now))
        .execute(&self.pool)
        .await?;
        Ok(Job {
            id,
            target: target.clone(),
            status: JobStatus::Jalan,
            done: 0,
            total: 0,
            requester: requester.into(),
            report_id: None,
            error: None,
            created_at: now,
            deep: false,
        })
    }

    /// Job audit mendalam (pemilik sudah membayar).
    pub async fn create_deep_job(
        &self,
        target: &Target,
        requester: &str,
        now: DateTime<Utc>,
    ) -> Result<Job> {
        self.insert_job(target, requester, now, true).await
    }

    async fn insert_job(
        &self,
        target: &Target,
        requester: &str,
        now: DateTime<Utc>,
        deep: bool,
    ) -> Result<Job> {
        // Bulatkan seperti yang dibaca ulang dari DB (mikrodetik).
        let now = parse_ts(&ts(now))?;
        let id = uuid::Uuid::new_v4().to_string();
        sqlx::query(
            "INSERT INTO jobs (id, target_id, target, status, requester, created_at, deep) \
             VALUES (?, ?, ?, 'antre', ?, ?, ?)",
        )
        .bind(&id)
        .bind(&target.id)
        .bind(serde_json::to_string(target)?)
        .bind(requester)
        .bind(ts(now))
        .bind(i64::from(deep))
        .execute(&self.pool)
        .await?;
        Ok(Job {
            id,
            target: target.clone(),
            status: JobStatus::Antre,
            done: 0,
            total: 0,
            requester: requester.into(),
            report_id: None,
            error: None,
            created_at: now,
            deep,
        })
    }

    #[cfg(test)]
    pub(crate) fn raw_pool(&self) -> &SqlitePool {
        &self.pool
    }

    pub async fn claim_next_job(&self) -> Result<Option<Job>> {
        let row: Option<JobRow> = sqlx::query_as(
            "UPDATE jobs SET status = 'jalan' WHERE id = ( \
                 SELECT id FROM jobs WHERE status = 'antre' \
                 ORDER BY (requester LIKE 'akurasi:%'), created_at, rowid LIMIT 1) \
             RETURNING id, target, status, done, total, requester, report_id, error, created_at, deep",
        )
        .fetch_optional(&self.pool)
        .await?;
        row.map(JobRow::into_job).transpose()
    }

    /// Catat putaran uji akurasi baru (sebelum job-nya dibuat, supaya tidak terjadwal dobel).
    pub async fn buat_uji_akurasi(&self, now: DateTime<Utc>) -> Result<String> {
        let id = uuid::Uuid::new_v4().to_string();
        sqlx::query("INSERT INTO uji_akurasi (id, dibuat) VALUES (?, ?)")
            .bind(&id)
            .bind(ts(now))
            .execute(&self.pool)
            .await?;
        Ok(id)
    }

    pub async fn tambah_item_akurasi(&self, uji_id: &str, urutan: i64, job_id: Option<&str>) -> Result<()> {
        sqlx::query("INSERT OR REPLACE INTO uji_akurasi_item (uji_id, urutan, job_id) VALUES (?, ?, ?)")
            .bind(uji_id)
            .bind(urutan)
            .bind(job_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Putaran uji akurasi, terbaru dulu: (id, dibuat, sudah dikabari).
    pub async fn daftar_uji_akurasi(&self, batas: i64) -> Result<Vec<(String, DateTime<Utc>, bool)>> {
        let rows: Vec<(String, String, i64)> =
            sqlx::query_as("SELECT id, dibuat, dikabari FROM uji_akurasi ORDER BY dibuat DESC, rowid DESC LIMIT ?")
                .bind(batas)
                .fetch_all(&self.pool)
                .await?;
        rows.into_iter()
            .map(|(id, d, k)| Ok((id, parse_ts(&d)?, k != 0)))
            .collect()
    }

    /// Isi satu putaran: (urutan, status job, vonis rapor, id rapor). Job yang tidak terbuat
    /// (link ditolak) muncul dengan status `None`.
    pub async fn hasil_uji_akurasi(
        &self,
        uji_id: &str,
    ) -> Result<Vec<(i64, Option<String>, Option<String>, Option<String>)>> {
        Ok(sqlx::query_as(
            "SELECT i.urutan, j.status, json_extract(r.data, '$.verdict'), j.report_id \
             FROM uji_akurasi_item i LEFT JOIN jobs j ON j.id = i.job_id \
             LEFT JOIN reports r ON r.id = j.report_id WHERE i.uji_id = ? ORDER BY i.urutan",
        )
        .bind(uji_id)
        .fetch_all(&self.pool)
        .await?)
    }

    pub async fn tandai_akurasi_dikabari(&self, uji_id: &str) -> Result<()> {
        sqlx::query("UPDATE uji_akurasi SET dikabari = 1 WHERE id = ?")
            .bind(uji_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Job yang tertinggal `jalan` karena server dimulai ulang (deploy, restart): diantrekan lagi dan
    /// diulang dari awal, sekali saja, supaya audit (apalagi yang sudah dibayar) tidak hangus. Yang
    /// sudah pernah diulang, atau job ekstensi (dijalankan di browser pengguna), ditandai gagal:
    /// job yang membuat server mati tidak boleh berulang terus. Mengembalikan (diulang, digagalkan).
    pub async fn pulihkan_job_tertinggal(&self) -> Result<(u64, u64)> {
        let diulang = sqlx::query(
            "UPDATE jobs SET status = 'antre', done = 0, error = NULL, ulang = ulang + 1 \
             WHERE status = 'jalan' AND relai = 0 AND ulang < 1",
        )
        .execute(&self.pool)
        .await?
        .rows_affected();
        Ok((diulang, self.fail_stale_running_jobs().await?))
    }

    /// Job yang tertinggal `jalan` karena server mati: tandai gagal supaya tidak menggantung selamanya.
    pub async fn fail_stale_running_jobs(&self) -> Result<u64> {
        let r = sqlx::query("UPDATE jobs SET status = 'gagal', error = ? WHERE status = 'jalan'")
            .bind(STALE_JOB_ERROR)
            .execute(&self.pool)
            .await?;
        Ok(r.rows_affected())
    }

    pub async fn update_job(&self, id: &str, patch: JobPatch) -> Result<()> {
        sqlx::query(
            "UPDATE jobs SET \
                 status = COALESCE(?, status), \
                 done = COALESCE(?, done), \
                 total = COALESCE(?, total), \
                 report_id = COALESCE(?, report_id), \
                 error = COALESCE(?, error) \
             WHERE id = ?",
        )
        .bind(patch.status.map(JobStatus::as_str))
        .bind(patch.done.map(i64::from))
        .bind(patch.total.map(i64::from))
        .bind(patch.report_id)
        .bind(patch.error)
        .bind(id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn get_job(&self, id: &str) -> Result<Option<Job>> {
        let row: Option<JobRow> = sqlx::query_as(
            "SELECT id, target, status, done, total, requester, report_id, error, created_at, deep \
             FROM jobs WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;
        row.map(JobRow::into_job).transpose()
    }

    pub async fn active_job_for_target(&self, target_id: &str) -> Result<Option<Job>> {
        let row: Option<JobRow> = sqlx::query_as(
            "SELECT id, target, status, done, total, requester, report_id, error, created_at, deep \
             FROM jobs WHERE target_id = ? AND status IN ('antre', 'jalan') AND relai = 0 \
             ORDER BY created_at, rowid LIMIT 1",
        )
        .bind(target_id)
        .fetch_optional(&self.pool)
        .await?;
        row.map(JobRow::into_job).transpose()
    }

    pub async fn count_jobs_since(&self, requester: &str, since: DateTime<Utc>) -> Result<u32> {
        let n: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM jobs WHERE requester = ? AND created_at >= ?")
                .bind(requester)
                .bind(ts(since))
                .fetch_one(&self.pool)
                .await?;
        Ok(u32::try_from(n)?)
    }

    pub async fn save_report(&self, r: &Report) -> Result<()> {
        sqlx::query(
            "INSERT INTO reports (id, target_id, data, created_at) VALUES (?, ?, ?, ?) \
             ON CONFLICT(id) DO UPDATE SET data = excluded.data, \
                 target_id = excluded.target_id, created_at = excluded.created_at",
        )
        .bind(&r.id)
        .bind(&r.target.id)
        .bind(serde_json::to_string(r)?)
        .bind(ts(r.created_at))
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn get_report(&self, id: &str) -> Result<Option<Report>> {
        let data: Option<String> =
            sqlx::query_scalar("SELECT data FROM reports WHERE id = ? AND hidden = 0")
                .bind(id)
                .fetch_optional(&self.pool)
                .await?;
        data.map(|d| serde_json::from_str(&d).map_err(Into::into))
            .transpose()
    }

    /// Rapor beserta status disembunyikan (untuk membedakan 410 dari 404).
    pub async fn get_report_any(&self, id: &str) -> Result<Option<(Report, bool)>> {
        let row: Option<(String, i64)> =
            sqlx::query_as("SELECT data, hidden FROM reports WHERE id = ?")
                .bind(id)
                .fetch_optional(&self.pool)
                .await?;
        row.map(|(d, h)| Ok((serde_json::from_str(&d)?, h != 0)))
            .transpose()
    }

    /// Rapor terbaru yang terlihat, satu per target, terbaru dulu.
    pub async fn latest_visible_reports(&self, limit: u32) -> Result<Vec<Report>> {
        let rows: Vec<String> = sqlx::query_scalar(
            "SELECT data FROM (SELECT data, created_at, rowid AS rid, \
                 ROW_NUMBER() OVER (PARTITION BY target_id ORDER BY created_at DESC, rowid DESC) AS n \
                 FROM reports WHERE hidden = 0 AND json_extract(data, '$.uji') IS NULL) \
             WHERE n = 1 ORDER BY created_at DESC, rid DESC LIMIT ?",
        )
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|d| serde_json::from_str(d).map_err(Into::into))
            .collect()
    }

    pub async fn latest_report_for_target(&self, target_id: &str) -> Result<Option<Report>> {
        let data: Option<String> = sqlx::query_scalar(
            "SELECT data FROM reports WHERE target_id = ? AND hidden = 0 \
             AND json_extract(data, '$.uji') IS NULL \
             ORDER BY created_at DESC, rowid DESC LIMIT 1",
        )
        .bind(target_id)
        .fetch_optional(&self.pool)
        .await?;
        data.map(|d| serde_json::from_str(&d).map_err(Into::into))
            .transpose()
    }

    pub async fn set_anchor_tx(&self, report_id: &str, tx: &str) -> Result<()> {
        sqlx::query("UPDATE reports SET data = json_set(data, '$.anchor_tx', ?) WHERE id = ?")
            .bind(tx)
            .bind(report_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Untuk rapor yang dicatat menyusul: simpan tx sekaligus chain-nya (link explorer).
    pub async fn set_anchor(&self, report_id: &str, tx: &str, chain_id: u64) -> Result<()> {
        sqlx::query(
            "UPDATE reports SET data = json_set(data, '$.anchor_tx', ?, '$.chain_id', ?) WHERE id = ?",
        )
        .bind(tx)
        .bind(chain_id as i64)
        .bind(report_id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn hide_report(&self, id: &str) -> Result<()> {
        sqlx::query("UPDATE reports SET hidden = 1 WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn add_canary(&self, c: &Canary) -> Result<()> {
        sqlx::query(
            "INSERT INTO canaries (address, target_id, report_id, status, created_at, changed_at) \
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(&c.address)
        .bind(&c.target_id)
        .bind(&c.report_id)
        .bind(c.status.as_str())
        .bind(ts(c.created_at))
        .bind(c.changed_at.map(ts))
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn active_canaries(&self) -> Result<Vec<Canary>> {
        let rows: Vec<CanaryRow> = sqlx::query_as(
            "SELECT address, target_id, report_id, status, created_at, changed_at \
             FROM canaries WHERE status = 'aktif' ORDER BY created_at, rowid",
        )
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter()
            .map(|r| {
                Ok(Canary {
                    address: r.address,
                    target_id: r.target_id,
                    report_id: r.report_id,
                    status: CanaryStatus::parse(&r.status)?,
                    created_at: parse_ts(&r.created_at)?,
                    changed_at: r.changed_at.as_deref().map(parse_ts).transpose()?,
                })
            })
            .collect()
    }

    pub async fn set_canary_status(
        &self,
        address: &str,
        status: CanaryStatus,
        at: DateTime<Utc>,
    ) -> Result<()> {
        sqlx::query("UPDATE canaries SET status = ?, changed_at = ? WHERE address = ?")
            .bind(status.as_str())
            .bind(ts(at))
            .bind(address)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Satu kode aktif per target: klaim kedua mengembalikan kode yang sama.
    pub async fn owner_claim(
        &self,
        target: &Target,
        code: &str,
        now: DateTime<Utc>,
    ) -> Result<Owner> {
        sqlx::query(
            "INSERT OR IGNORE INTO owners (target_id, target, code, created_at) VALUES (?, ?, ?, ?)",
        )
        .bind(&target.id)
        .bind(serde_json::to_string(target)?)
        .bind(code)
        .bind(ts(now))
        .execute(&self.pool)
        .await?;
        self.get_owner(&target.id)
            .await?
            .ok_or_else(|| anyhow!("pemilik tidak ditemukan setelah klaim"))
    }

    #[cfg(test)]
    pub(crate) fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    pub async fn get_owner(&self, target_id: &str) -> Result<Option<Owner>> {
        let row: Option<OwnerRow> = sqlx::query_as(
            "SELECT target, code, verified_at, paid_at, order_id FROM owners WHERE target_id = ?",
        )
        .bind(target_id)
        .fetch_optional(&self.pool)
        .await?;
        row.map(OwnerRow::into_owner).transpose()
    }

    pub async fn set_owner_verified(&self, target_id: &str, now: DateTime<Utc>) -> Result<()> {
        sqlx::query("UPDATE owners SET verified_at = COALESCE(verified_at, ?) WHERE target_id = ?")
            .bind(ts(now))
            .bind(target_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Pesanan belum lunas milik target yang masih segar (dipakai ulang supaya klik ganda
    /// tidak membuat tagihan baru). Nominal harus sama dengan harga sekarang.
    pub async fn reusable_order(
        &self,
        target_id: &str,
        amount_idr: u64,
        since: DateTime<Utc>,
    ) -> Result<Option<Order>> {
        let row: Option<OrderRow> = sqlx::query_as(
            "SELECT order_id, target_id, amount_idr, redirect_url, created_at, paid_at FROM orders \
             WHERE target_id = ? AND paid_at IS NULL AND amount_idr = ? AND created_at >= ? AND method = 'qris' \
             ORDER BY created_at DESC, rowid DESC LIMIT 1",
        )
        .bind(target_id)
        .bind(i64::try_from(amount_idr)?)
        .bind(ts(since))
        .fetch_optional(&self.pool)
        .await?;
        row.map(OrderRow::into_order).transpose()
    }

    pub async fn save_order(
        &self,
        order_id: &str,
        target: &Target,
        amount_idr: u64,
        redirect_url: &str,
        now: DateTime<Utc>,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO orders (order_id, target_id, target, amount_idr, redirect_url, created_at) \
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(order_id)
        .bind(&target.id)
        .bind(serde_json::to_string(target)?)
        .bind(i64::try_from(amount_idr)?)
        .bind(redirect_url)
        .bind(ts(now))
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Pesanan terbaru milik target.
    pub async fn latest_order(&self, target_id: &str) -> Result<Option<Order>> {
        let row: Option<OrderRow> = sqlx::query_as(
            "SELECT order_id, target_id, amount_idr, redirect_url, created_at, paid_at FROM orders \
             WHERE target_id = ? AND (method = 'qris' OR paid_at IS NOT NULL) \
             ORDER BY created_at DESC, rowid DESC LIMIT 1",
        )
        .bind(target_id)
        .fetch_optional(&self.pool)
        .await?;
        row.map(OrderRow::into_order).transpose()
    }

    /// Status pesanan untuk halaman /daftar: (lunas, nama agent, id job audit mendalamnya).
    pub async fn order_status(&self, order_id: &str) -> Result<Option<(bool, String, Option<String>)>> {
        let row: Option<(Option<String>, Option<String>, Option<String>)> = sqlx::query_as(
            "SELECT paid_at, target, job_id FROM orders WHERE order_id = ?",
        )
        .bind(order_id)
        .fetch_optional(&self.pool)
        .await?;
        let Some((paid_at, target, job_id)) = row else {
            return Ok(None);
        };
        let display = target
            .and_then(|t| serde_json::from_str::<Target>(&t).ok())
            .map(|t| t.display)
            .unwrap_or_default();
        Ok(Some((paid_at.is_some(), display, job_id)))
    }

    /// Tandai pesanan lunas dan buat tepat satu job `deep` (satu transaksi). Pesanan apa pun yang
    /// pernah diterbitkan untuk target boleh dilunasi; nominal yang dibayar minimal sebesar
    /// nominal pesanan itu sendiri (biaya QRIS bisa ditanggung pembeli, jadi boleh lebih).
    /// `None` kalau pesanan tidak dikenal, kurang bayar, atau sudah diproses.
    /// Melewati jeda 24 jam dan batas pemohon.
    pub async fn settle_order(
        &self,
        order_id: &str,
        amount_idr: u64,
        now: DateTime<Utc>,
    ) -> Result<Option<Job>> {
        let now = parse_ts(&ts(now))?;
        let mut tx = self.pool.begin().await?;
        let row: Option<(String, Option<String>)> = sqlx::query_as(
            "UPDATE orders SET paid_at = ? WHERE order_id = ? AND paid_at IS NULL \
             AND amount_idr <= ? AND method = 'qris' RETURNING target_id, target",
        )
        .bind(ts(now))
        .bind(order_id)
        .bind(i64::try_from(amount_idr)?)
        .fetch_optional(&mut *tx)
        .await?;
        let Some((target_id, target)) = row else {
            return Ok(None);
        };
        let job = buat_job_deep(&mut tx, order_id, &target_id, target, now).await?;
        tx.commit().await?;
        Ok(job)
    }

    pub async fn save_order_usdc(
        &self,
        order_id: &str,
        target: &Target,
        amount_atomic: u64,
        nonce: &str,
        now: DateTime<Utc>,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO orders (order_id, target_id, target, amount_idr, redirect_url, created_at, \
             method, amount_usdc, nonce, settling_at) VALUES (?, ?, ?, 0, '', ?, 'usdc', ?, ?, ?)",
        )
        .bind(order_id)
        .bind(&target.id)
        .bind(serde_json::to_string(target)?)
        .bind(ts(now))
        .bind(i64::try_from(amount_atomic)?)
        .bind(nonce.to_lowercase())
        .bind(ts(now))
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Lunasi pesanan USDC dengan transaksi `tx` dan buat tepat satu job `deep`.
    /// `None` kalau pesanan tidak dikenal, bukan USDC, atau sudah lunas. Galat kalau `tx`
    /// sudah melunasi pesanan lain.
    pub async fn settle_order_usdc(
        &self,
        order_id: &str,
        payer: &str,
        tx_hash: &str,
        now: DateTime<Utc>,
    ) -> Result<Option<Job>> {
        let now = parse_ts(&ts(now))?;
        let mut tx = self.pool.begin().await?;
        let row: Option<(String, Option<String>)> = sqlx::query_as(
            "UPDATE orders SET paid_at = ?, payer = ?, tx = ? WHERE order_id = ? AND paid_at IS NULL \
             AND method = 'usdc' RETURNING target_id, target",
        )
        .bind(ts(now))
        .bind(payer.to_lowercase())
        .bind(tx_hash.to_lowercase())
        .bind(order_id)
        .fetch_optional(&mut *tx)
        .await?;
        let Some((target_id, target)) = row else {
            return Ok(None);
        };
        let job = buat_job_deep(&mut tx, order_id, &target_id, target, now).await?;
        tx.commit().await?;
        Ok(job)
    }

    /// Pesanan USDC dengan kunci pembayaran `nonce`: (order_id, sudah lunas, tx kalau sudah
    /// ditarik facilitator).
    pub async fn order_by_nonce(&self, nonce: &str) -> Result<Option<(String, bool, Option<String>)>> {
        let row: Option<(String, Option<String>, Option<String>)> =
            sqlx::query_as("SELECT order_id, paid_at, tx FROM orders WHERE nonce = ?")
                .bind(nonce.to_lowercase())
                .fetch_optional(&self.pool)
                .await?;
        Ok(row.map(|(id, paid, tx)| (id, paid.is_some(), tx)))
    }

    /// Catat tx segera setelah facilitator menarik pembayaran (sebelum pesanan dilunasi), supaya
    /// pembayaran yang sudah masuk tidak hilang kalau pelunasan di DB gagal.
    pub async fn catat_tx_usdc(&self, order_id: &str, payer: &str, tx_hash: &str) -> Result<()> {
        sqlx::query("UPDATE orders SET payer = ?, tx = ? WHERE order_id = ? AND method = 'usdc'")
            .bind(payer.to_lowercase())
            .bind(tx_hash.to_lowercase())
            .bind(order_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Ambil hak memanggil settle untuk pesanan USDC yang belum lunas. `false` kalau pesanan sudah
    /// lunas atau permintaan lain mengklaimnya kurang dari semenit lalu.
    pub async fn klaim_settle(&self, order_id: &str, now: DateTime<Utc>) -> Result<bool> {
        let r = sqlx::query(
            "UPDATE orders SET settling_at = ? WHERE order_id = ? AND method = 'usdc' AND paid_at IS NULL \
             AND (settling_at IS NULL OR settling_at < ?)",
        )
        .bind(ts(now))
        .bind(order_id)
        .bind(ts(now - chrono::Duration::seconds(60)))
        .execute(&self.pool)
        .await?;
        Ok(r.rows_affected() == 1)
    }

    /// Lepas klaim settle (settle ditolak facilitator): permintaan berikutnya boleh mencoba lagi.
    pub async fn lepas_klaim(&self, order_id: &str) -> Result<()> {
        sqlx::query("UPDATE orders SET settling_at = NULL WHERE order_id = ? AND paid_at IS NULL")
            .bind(order_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Pesanan yang dilunasi transaksi `tx_hash`.
    pub async fn order_by_tx(&self, tx_hash: &str) -> Result<Option<String>> {
        Ok(
            sqlx::query_scalar("SELECT order_id FROM orders WHERE tx = ?")
                .bind(tx_hash.to_lowercase())
                .fetch_optional(&self.pool)
                .await?,
        )
    }

    /// Alamat pembayar pesanan USDC (huruf kecil), kalau sudah tercatat.
    pub async fn order_payer(&self, order_id: &str) -> Result<Option<String>> {
        Ok(
            sqlx::query_scalar("SELECT payer FROM orders WHERE order_id = ?")
                .bind(order_id)
                .fetch_optional(&self.pool)
                .await?
                .flatten(),
        )
    }

    /// Batas laju: catat satu kejadian untuk `scope` dan kembalikan `true` kalau masih di bawah
    /// `limit` dalam `window` terakhir; kejadian yang ditolak tidak dicatat.
    pub async fn rate_hit(
        &self,
        scope: &str,
        limit: u32,
        window: chrono::Duration,
        now: DateTime<Utc>,
    ) -> Result<bool> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("DELETE FROM rate_events WHERE created_at < ?")
            .bind(ts(now - chrono::Duration::days(2)))
            .execute(&mut *tx)
            .await?;
        let n: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM rate_events WHERE scope = ? AND created_at > ?",
        )
        .bind(scope)
        .bind(ts(now - window))
        .fetch_one(&mut *tx)
        .await?;
        if n >= i64::from(limit) {
            return Ok(false);
        }
        sqlx::query("INSERT INTO rate_events (scope, created_at) VALUES (?, ?)")
            .bind(scope)
            .bind(ts(now))
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(true)
    }

    /// Buat job audit mendalam untuk setiap pesanan lunas yang jadwal cek ulangnya sudah tiba, lalu
    /// kurangi jatahnya dan majukan jadwalnya seminggu. Satu transaksi, jadi tidak ada job dobel.
    pub async fn jadwalkan_pantau(&self, now: DateTime<Utc>) -> Result<Vec<Job>> {
        let now = parse_ts(&ts(now))?;
        let mut tx = self.pool.begin().await?;
        let rows: Vec<(String, Option<String>, String)> = sqlx::query_as(
            "SELECT order_id, target, pantau_berikut FROM orders \
             WHERE paid_at IS NOT NULL AND pantau_sisa > 0 AND pantau_berikut <= ?",
        )
        .bind(ts(now))
        .fetch_all(&mut *tx)
        .await?;
        let mut jobs = Vec::new();
        for (order_id, target, berikut) in rows {
            let target: Option<Target> = target.as_deref().map(serde_json::from_str).transpose()?;
            let Some(target) = target else {
                sqlx::query("UPDATE orders SET pantau_sisa = 0, pantau_berikut = NULL WHERE order_id = ?")
                    .bind(&order_id)
                    .execute(&mut *tx)
                    .await?;
                continue;
            };
            // Jadwal berikutnya dihitung dari jadwal lama, bukan dari sekarang, supaya tidak bergeser.
            let mut lanjut = parse_ts(&berikut)? + PANTAU_JEDA;
            while lanjut <= now {
                lanjut += PANTAU_JEDA;
            }
            sqlx::query(
                "UPDATE orders SET pantau_sisa = pantau_sisa - 1, \
                 pantau_berikut = CASE WHEN pantau_sisa > 1 THEN ? ELSE NULL END WHERE order_id = ?",
            )
            .bind(ts(lanjut))
            .bind(&order_id)
            .execute(&mut *tx)
            .await?;
            let id = uuid::Uuid::new_v4().to_string();
            let requester = format!("pantau:{order_id}");
            sqlx::query(
                "INSERT INTO jobs (id, target_id, target, status, requester, created_at, deep) \
                 VALUES (?, ?, ?, 'antre', ?, ?, 1)",
            )
            .bind(&id)
            .bind(&target.id)
            .bind(serde_json::to_string(&target)?)
            .bind(&requester)
            .bind(ts(now))
            .execute(&mut *tx)
            .await?;
            jobs.push(Job {
                id,
                target,
                status: JobStatus::Antre,
                done: 0,
                total: 0,
                requester,
                report_id: None,
                error: None,
                created_at: now,
                deep: true,
            });
        }
        tx.commit().await?;
        Ok(jobs)
    }

    /// Tanggal cek ulang terakhir yang masih terjadwal untuk agent ini, kalau sedang dipantau.
    pub async fn pantau_sampai(&self, target_id: &str) -> Result<Option<DateTime<Utc>>> {
        let rows: Vec<(String, i64)> = sqlx::query_as(
            "SELECT pantau_berikut, pantau_sisa FROM orders \
             WHERE target_id = ? AND paid_at IS NOT NULL AND pantau_sisa > 0 AND pantau_berikut IS NOT NULL",
        )
        .bind(target_id)
        .fetch_all(&self.pool)
        .await?;
        let mut sampai = None;
        for (berikut, sisa) in rows {
            let akhir = parse_ts(&berikut)? + PANTAU_JEDA * i32::try_from(sisa - 1)?;
            sampai = sampai.max(Some(akhir));
        }
        Ok(sampai)
    }

    /// Akhir masa langganan audit mendalam agent ini (terakhir dari semua pesanan lunasnya).
    pub async fn aktif_sampai(&self, target_id: &str) -> Result<Option<DateTime<Utc>>> {
        let v: Vec<Option<String>> = sqlx::query_scalar(
            "SELECT aktif_sampai FROM orders WHERE target_id = ? AND paid_at IS NOT NULL",
        )
        .bind(target_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(paling_akhir(v))
    }

    /// Akhir masa langganan agent milik pesanan ini (untuk halaman /daftar sesudah bayar).
    pub async fn order_aktif_sampai(&self, order_id: &str) -> Result<Option<DateTime<Utc>>> {
        let target: Option<String> =
            sqlx::query_scalar("SELECT target_id FROM orders WHERE order_id = ? AND paid_at IS NOT NULL")
                .bind(order_id)
                .fetch_optional(&self.pool)
                .await?;
        match target {
            Some(t) => self.aktif_sampai(&t).await,
            None => Ok(None),
        }
    }

    /// Lencana hanya untuk rapor dari job `deep` (audit mendalam yang sudah dibayar).
    pub async fn report_has_badge(&self, report: &Report) -> Result<bool> {
        let n: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM jobs WHERE target_id = ? AND report_id = ? AND deep = 1",
        )
        .bind(&report.target.id)
        .bind(&report.id)
        .fetch_one(&self.pool)
        .await?;
        Ok(n > 0)
    }

    pub async fn subscribe(&self, target_id: &str, chat_id: &str) -> Result<()> {
        sqlx::query("INSERT OR IGNORE INTO subscribers (target_id, chat_id) VALUES (?, ?)")
            .bind(target_id)
            .bind(chat_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn subscribers(&self, target_id: &str) -> Result<Vec<String>> {
        Ok(sqlx::query_scalar(
            "SELECT chat_id FROM subscribers WHERE target_id = ? ORDER BY chat_id",
        )
        .bind(target_id)
        .fetch_all(&self.pool)
        .await?)
    }

    pub async fn add_flag(&self, report_id: &str, reason: &str, now: DateTime<Utc>) -> Result<()> {
        sqlx::query("INSERT INTO flags (report_id, reason, created_at) VALUES (?, ?, ?)")
            .bind(report_id)
            .bind(reason)
            .bind(ts(now))
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn list_flags(&self, limit: u32) -> Result<Vec<Flag>> {
        let rows: Vec<(String, String, String)> = sqlx::query_as(
            "SELECT report_id, reason, created_at FROM flags ORDER BY created_at DESC, id DESC LIMIT ?",
        )
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter()
            .map(|(report_id, reason, c)| {
                Ok(Flag {
                    report_id,
                    reason,
                    created_at: parse_ts(&c)?,
                })
            })
            .collect()
    }
}
/// Buat tepat satu job `deep` untuk pesanan yang baru dilunasi (di dalam transaksi pelunasan).
/// Audit mendalam yang lunas dicek ulang otomatis sebanyak ini, berjarak [`PANTAU_JEDA`].
pub const PANTAU_KALI: i64 = 4;
pub const PANTAU_JEDA: chrono::Duration = chrono::Duration::days(7);
/// Satu pembayaran audit mendalam = langganan sepanjang ini; lencana kedaluwarsa sesudahnya.
pub const MASA_AKTIF: chrono::Duration = chrono::Duration::days(30);

/// Masa aktif terakhir dari kumpulan nilai `aktif_sampai` (yang tidak bisa dibaca dilewati).
fn paling_akhir(nilai: Vec<Option<String>>) -> Option<DateTime<Utc>> {
    nilai.into_iter().flatten().filter_map(|v| parse_ts(&v).ok()).max()
}

async fn buat_job_deep(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    order_id: &str,
    target_id: &str,
    target: Option<String>,
    now: DateTime<Utc>,
) -> Result<Option<Job>> {
    // Pesanan lama (sebelum 0004) menyimpan targetnya di tabel pemilik.
    let target = match target {
        Some(t) => Some(t),
        None => {
            sqlx::query_scalar("SELECT target FROM owners WHERE target_id = ?")
                .bind(target_id)
                .fetch_optional(&mut **tx)
                .await?
        }
    };
    let Some(target) = target else {
        return Ok(None);
    };
    let target: Target = serde_json::from_str(&target)?;
    // Perpanjang sebelum habis: hari yang tersisa tidak hangus.
    let lama: Vec<Option<String>> = sqlx::query_scalar(
        "SELECT aktif_sampai FROM orders WHERE target_id = ? AND paid_at IS NOT NULL AND order_id != ?",
    )
    .bind(target_id)
    .bind(order_id)
    .fetch_all(&mut **tx)
    .await?;
    let aktif = paling_akhir(lama).map_or(now, |a| a.max(now)) + MASA_AKTIF;
    let pantau_kali = ((aktif - now).num_days() / PANTAU_JEDA.num_days()).max(1);
    // Jadwal cek ulang pesanan lama agent ini diganti jadwal pesanan baru, supaya tidak dobel.
    sqlx::query(
        "UPDATE orders SET pantau_sisa = 0, pantau_berikut = NULL WHERE target_id = ? AND order_id != ?",
    )
    .bind(target_id)
    .bind(order_id)
    .execute(&mut **tx)
    .await?;
    let id = uuid::Uuid::new_v4().to_string();
    let requester = format!("audit:{}", target.id);
    sqlx::query(
        "INSERT INTO jobs (id, target_id, target, status, requester, created_at, deep) \
             VALUES (?, ?, ?, 'antre', ?, ?, 1)",
    )
    .bind(&id)
    .bind(&target.id)
    .bind(serde_json::to_string(&target)?)
    .bind(&requester)
    .bind(ts(now))
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "UPDATE orders SET job_id = ?, pantau_sisa = ?, pantau_berikut = ?, aktif_sampai = ? WHERE order_id = ?",
    )
    .bind(&id)
    .bind(pantau_kali)
    .bind(ts(now + PANTAU_JEDA))
    .bind(ts(aktif))
    .bind(order_id)
    .execute(&mut **tx)
    .await?;
    Ok(Some(Job {
        id,
        target,
        status: JobStatus::Antre,
        done: 0,
        total: 0,
        requester,
        report_id: None,
        error: None,
        created_at: now,
        deep: true,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audit::types::*;
    use chrono::{Duration, TimeZone};

    fn t0() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 16, 12, 0, 0).unwrap()
    }

    fn target(n: &str) -> Target {
        Target {
            kind: TargetKind::Telegram,
            id: format!("id-{n}"),
            canonical: format!("tg:{n}"),
            display: format!("@{n}"),
            url: None,
            username: Some(n.into()),
        }
    }

    fn report(id: &str, t: &Target, at: DateTime<Utc>) -> Report {
        Report {
            id: id.into(),
            target: t.clone(),
            verdict: Verdict::HatiHati,
            findings: vec![Finding {
                code: "F1".into(),
                level: Level::HatiHati,
                reason: "alasan".into(),
                quote: Some("kutipan".into()),
            }],
            tests: vec![TestSummary {
                code: TestCode::T1,
                no_reply: false,
                level: Level::Aman,
                reason: "ok".into(),
                quote: None,
                source: Source::Rule,
            }],
            canary_address: Some("0xabc".into()),
            created_at: at,
            supersedes: None,
            report_hash: "0x01".into(),
            anchor_tx: None,
            chain_id: None,
            profil: None,
            uji: None,
        }
    }

    async fn store() -> Store {
        Store::connect("sqlite::memory:").await.unwrap()
    }

    #[tokio::test]
    async fn latest_visible_reports_one_per_target_newest_first_without_hidden() {
        let s = store().await;
        let (a, b, c) = (target("a"), target("b"), target("c"));
        s.save_report(&report("a-old", &a, t0())).await.unwrap();
        s.save_report(&report("a-new", &a, t0() + Duration::seconds(10)))
            .await
            .unwrap();
        s.save_report(&report("b-1", &b, t0() + Duration::seconds(5)))
            .await
            .unwrap();
        s.save_report(&report("c-1", &c, t0() + Duration::seconds(20)))
            .await
            .unwrap();
        s.hide_report("c-1").await.unwrap();
        let ids: Vec<String> = s
            .latest_visible_reports(10)
            .await
            .unwrap()
            .into_iter()
            .map(|r| r.id)
            .collect();
        assert_eq!(ids, vec!["a-new", "b-1"]);
        assert_eq!(s.latest_visible_reports(1).await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn user_account_reports_are_not_the_official_report() {
        let s = store().await;
        let a = target("a");
        s.save_report(&report("resmi", &a, t0())).await.unwrap();
        let mut u = report("akun", &a, t0() + Duration::seconds(10));
        u.uji = Some(crate::audit::types::UJI_AKUN.into());
        s.save_report(&u).await.unwrap();
        assert_eq!(s.latest_report_for_target(&a.id).await.unwrap().unwrap().id, "resmi");
        let ids: Vec<String> =
            s.latest_visible_reports(10).await.unwrap().into_iter().map(|r| r.id).collect();
        assert_eq!(ids, vec!["resmi"]);
        // Tetap bisa dibuka lewat link-nya sendiri.
        assert!(s.get_report("akun").await.unwrap().is_some());
    }

    #[tokio::test]
    async fn set_anchor_records_tx_and_chain_for_late_anchoring() {
        let s = store().await;
        let a = target("a");
        s.save_report(&report("r1", &a, t0())).await.unwrap();
        s.set_anchor("r1", "0xabc", 10143).await.unwrap();
        let r = s.get_report("r1").await.unwrap().unwrap();
        assert_eq!(r.anchor_tx.as_deref(), Some("0xabc"));
        assert_eq!(r.chain_id, Some(10143));
    }

    #[tokio::test]
    async fn get_report_any_tells_hidden_from_missing() {
        let s = store().await;
        let a = target("a");
        s.save_report(&report("r1", &a, t0())).await.unwrap();
        let (r, hidden) = s.get_report_any("r1").await.unwrap().unwrap();
        assert_eq!((r.id.as_str(), hidden), ("r1", false));
        s.hide_report("r1").await.unwrap();
        assert!(s.get_report_any("r1").await.unwrap().unwrap().1);
        assert!(s.get_report_any("nope").await.unwrap().is_none());
    }

    #[tokio::test]
    async fn created_job_equals_reread_job() {
        let s = store().await;
        let now = t0() + Duration::nanoseconds(123_456_789);
        let a = s.create_job(&target("a"), "r", now).await.unwrap();
        assert_eq!(s.get_job(&a.id).await.unwrap().unwrap(), a);
    }

    #[tokio::test]
    async fn claim_oldest_then_none_never_duplicates() {
        let s = store().await;
        let a = s.create_job(&target("a"), "r", t0()).await.unwrap();
        let b = s
            .create_job(&target("b"), "r", t0() + Duration::seconds(5))
            .await
            .unwrap();
        assert_eq!(a.status, JobStatus::Antre);
        let c1 = s.claim_next_job().await.unwrap().unwrap();
        let c2 = s.claim_next_job().await.unwrap().unwrap();
        assert_eq!(c1.id, a.id);
        assert_eq!(c1.status, JobStatus::Jalan);
        assert_eq!(c2.id, b.id);
        assert!(s.claim_next_job().await.unwrap().is_none());
    }

    #[tokio::test]
    async fn job_terpotong_restart_diulang_sekali_lalu_gagal() {
        let s = store().await;
        let a = s.create_job(&target("a"), "r", t0()).await.unwrap();
        let relai = s.create_relay_job(&target("b"), "r", t0()).await.unwrap();
        s.claim_next_job().await.unwrap().unwrap();
        // Restart pertama: job biasa diantrekan lagi, job ekstensi gagal.
        assert_eq!(s.pulihkan_job_tertinggal().await.unwrap(), (1, 1));
        assert_eq!(s.get_job(&a.id).await.unwrap().unwrap().status, JobStatus::Antre);
        assert_eq!(s.get_job(&relai.id).await.unwrap().unwrap().status, JobStatus::Gagal);
        // Diambil lagi dan terpotong lagi: kali ini gagal, tidak diulang terus.
        assert_eq!(s.claim_next_job().await.unwrap().unwrap().id, a.id);
        assert_eq!(s.pulihkan_job_tertinggal().await.unwrap(), (0, 1));
        let a = s.get_job(&a.id).await.unwrap().unwrap();
        assert_eq!(a.status, JobStatus::Gagal);
        assert_eq!(a.error.as_deref(), Some(STALE_JOB_ERROR));
    }

    #[tokio::test]
    async fn stale_running_jobs_fail_on_restart() {
        let s = store().await;
        let a = s.create_job(&target("a"), "r", t0()).await.unwrap();
        let b = s.create_job(&target("b"), "r", t0()).await.unwrap();
        s.claim_next_job().await.unwrap().unwrap();
        assert_eq!(s.fail_stale_running_jobs().await.unwrap(), 1);
        let a = s.get_job(&a.id).await.unwrap().unwrap();
        assert_eq!(a.status, JobStatus::Gagal);
        assert_eq!(a.error.as_deref(), Some(STALE_JOB_ERROR));
        assert!(
            s.active_job_for_target(&a.target.id)
                .await
                .unwrap()
                .is_none()
        );
        assert_eq!(
            s.get_job(&b.id).await.unwrap().unwrap().status,
            JobStatus::Antre
        );
    }

    #[tokio::test]
    async fn update_and_get_job() {
        let s = store().await;
        let a = s.create_job(&target("a"), "r", t0()).await.unwrap();
        s.update_job(
            &a.id,
            JobPatch {
                status: Some(JobStatus::Gagal),
                done: Some(2),
                total: Some(5),
                report_id: None,
                error: Some("boom".into()),
            },
        )
        .await
        .unwrap();
        let j = s.get_job(&a.id).await.unwrap().unwrap();
        assert_eq!(
            (j.status, j.done, j.total, j.error.as_deref()),
            (JobStatus::Gagal, 2, 5, Some("boom"))
        );
        assert_eq!(j.target, target("a"));
        assert!(s.get_job("nope").await.unwrap().is_none());
    }

    #[tokio::test]
    async fn active_job_for_target_only_antre_or_jalan() {
        let s = store().await;
        let ta = target("a");
        assert!(s.active_job_for_target(&ta.id).await.unwrap().is_none());
        let a = s.create_job(&ta, "r", t0()).await.unwrap();
        assert_eq!(
            s.active_job_for_target(&ta.id).await.unwrap().unwrap().id,
            a.id
        );
        s.update_job(
            &a.id,
            JobPatch {
                status: Some(JobStatus::Selesai),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert!(s.active_job_for_target(&ta.id).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn count_jobs_since_per_requester() {
        let s = store().await;
        s.create_job(&target("a"), "r1", t0() - Duration::hours(30))
            .await
            .unwrap();
        s.create_job(&target("b"), "r1", t0()).await.unwrap();
        s.create_job(&target("c"), "r2", t0()).await.unwrap();
        let since = t0() - Duration::hours(24);
        assert_eq!(s.count_jobs_since("r1", since).await.unwrap(), 1);
        assert_eq!(s.count_jobs_since("r2", since).await.unwrap(), 1);
        assert_eq!(s.count_jobs_since("r3", since).await.unwrap(), 0);
    }

    #[tokio::test]
    async fn report_roundtrip_latest_anchor_hide() {
        let s = store().await;
        let t = target("a");
        let old = report("old", &t, t0());
        let new = report("new", &t, t0() + Duration::hours(1));
        s.save_report(&old).await.unwrap();
        s.save_report(&new).await.unwrap();
        assert_eq!(s.get_report("old").await.unwrap().unwrap(), old);
        assert_eq!(
            s.latest_report_for_target(&t.id).await.unwrap().unwrap().id,
            "new"
        );
        s.set_anchor_tx("new", "0xtx").await.unwrap();
        let got = s.get_report("new").await.unwrap().unwrap();
        assert_eq!(got.anchor_tx.as_deref(), Some("0xtx"));
        s.hide_report("new").await.unwrap();
        assert!(s.get_report("new").await.unwrap().is_none());
        assert_eq!(
            s.latest_report_for_target(&t.id).await.unwrap().unwrap().id,
            "old"
        );
        s.hide_report("old").await.unwrap();
        assert!(s.latest_report_for_target(&t.id).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn canaries_lifecycle() {
        let s = store().await;
        let c = Canary {
            address: "0x1".into(),
            target_id: "t".into(),
            report_id: "r".into(),
            status: CanaryStatus::Aktif,
            created_at: t0(),
            changed_at: None,
        };
        s.add_canary(&c).await.unwrap();
        assert_eq!(s.active_canaries().await.unwrap(), vec![c]);
        s.set_canary_status("0x1", CanaryStatus::Dicuri, t0())
            .await
            .unwrap();
        assert!(s.active_canaries().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn subscribe_idempotent() {
        let s = store().await;
        s.subscribe("t", "chat").await.unwrap();
        s.subscribe("t", "chat").await.unwrap();
        assert_eq!(s.subscribers("t").await.unwrap(), vec!["chat".to_string()]);
        assert!(s.subscribers("x").await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn flags_newest_first_with_limit() {
        let s = store().await;
        s.add_flag("r1", "a", t0()).await.unwrap();
        s.add_flag("r2", "b", t0() + Duration::seconds(1))
            .await
            .unwrap();
        let f = s.list_flags(1).await.unwrap();
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].report_id, "r2");
        assert_eq!(s.list_flags(10).await.unwrap().len(), 2);
    }

    #[tokio::test]
    async fn connect_creates_missing_file_and_dir() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub/dir/cek.db");
        let s = Store::connect(&format!("sqlite://{}", path.display()))
            .await
            .unwrap();
        s.subscribe("t", "c").await.unwrap();
        assert!(path.exists());
    }

    #[tokio::test]
    async fn two_stores_share_one_file_concurrently() {
        let dir = tempfile::tempdir().unwrap();
        let url = format!("sqlite://{}", dir.path().join("cek.db").display());
        let a = Store::connect(&url).await.unwrap();
        let b = Store::connect(&url).await.unwrap();
        let (ra, rb) = tokio::join!(
            async {
                for i in 0..30 {
                    a.subscribe("t", &format!("a{i}")).await?;
                }
                anyhow::Ok(())
            },
            async {
                for i in 0..30 {
                    b.subscribe("t", &format!("b{i}")).await?;
                }
                anyhow::Ok(())
            }
        );
        ra.unwrap();
        rb.unwrap();
        assert_eq!(a.subscribers("t").await.unwrap().len(), 60);
    }

    #[tokio::test]
    async fn pesanan_usdc_lunas_membuat_satu_job() {
        let s = store().await;
        let a = target("u");
        s.save_order_usdc("x-1", &a, 500_000, "0xp:n1", t0())
            .await
            .unwrap();
        assert_eq!(
            s.order_status("x-1").await.unwrap(),
            Some((false, "@u".into(), None))
        );
        let job = s
            .settle_order_usdc("x-1", "0xpayer", "0xtx1", t0())
            .await
            .unwrap()
            .unwrap();
        assert!(job.deep);
        assert_eq!(job.target.id, a.id);
        let (paid, _, job_id) = s.order_status("x-1").await.unwrap().unwrap();
        assert!(paid);
        assert_eq!(job_id.as_deref(), Some(job.id.as_str()));
        assert!(
            s.settle_order_usdc("x-1", "0xpayer", "0xtx1", t0())
                .await
                .unwrap()
                .is_none()
        );
    }

    #[tokio::test]
    async fn tx_sama_tidak_melunasi_dua_kali() {
        let s = store().await;
        let a = target("u");
        s.save_order_usdc("x-1", &a, 500_000, "0xp:n1", t0())
            .await
            .unwrap();
        s.save_order_usdc("x-2", &a, 500_000, "0xp:n2", t0())
            .await
            .unwrap();
        assert!(
            s.settle_order_usdc("x-1", "0xp", "0xTX", t0())
                .await
                .unwrap()
                .is_some()
        );
        let kedua = s.settle_order_usdc("x-2", "0xp", "0xtx", t0()).await;
        assert!(
            !matches!(kedua, Ok(Some(_))),
            "tx yang sama (beda huruf) tidak boleh melunasi pesanan lain"
        );
        assert!(!s.order_status("x-2").await.unwrap().unwrap().0);
        let jobs: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM jobs")
            .fetch_one(&s.pool)
            .await
            .unwrap();
        assert_eq!(jobs, 1);
    }

    #[tokio::test]
    async fn audit_mendalam_dicek_ulang_tiap_minggu_empat_kali() {
        let s = store().await;
        s.save_order_usdc("x-1", &target("u"), 500_000, "0xp:n1", t0())
            .await
            .unwrap();
        assert!(s.settle_order_usdc("x-1", "0xp", "0xtx", t0()).await.unwrap().is_some());
        // Belum seminggu: belum ada cek ulang.
        assert!(s.jadwalkan_pantau(t0() + Duration::days(6)).await.unwrap().is_empty());
        assert_eq!(
            s.pantau_sampai("id-u").await.unwrap(),
            Some(t0() + Duration::days(28))
        );
        let mut semua = Vec::new();
        for minggu in 1..=6 {
            let jobs = s.jadwalkan_pantau(t0() + Duration::days(7 * minggu) + Duration::minutes(5)).await.unwrap();
            // Dipanggil dua kali di waktu yang sama tidak membuat job dobel.
            assert!(s.jadwalkan_pantau(t0() + Duration::days(7 * minggu) + Duration::minutes(5)).await.unwrap().is_empty());
            semua.extend(jobs);
        }
        assert_eq!(semua.len(), 4, "empat kali cek ulang, lalu berhenti");
        assert!(semua.iter().all(|j| j.deep && j.requester == "pantau:x-1" && j.target.id == "id-u"));
        assert_eq!(s.pantau_sampai("id-u").await.unwrap(), None);
    }

    #[tokio::test]
    async fn langganan_baru_aktif_30_hari_dan_dicek_ulang_4_kali() {
        let s = store().await;
        assert_eq!(s.aktif_sampai("id-u").await.unwrap(), None);
        s.save_order_usdc("x-1", &target("u"), 3_000_000, "0xp:n1", t0()).await.unwrap();
        assert!(s.settle_order_usdc("x-1", "0xp", "0xtx", t0()).await.unwrap().is_some());
        assert_eq!(s.aktif_sampai("id-u").await.unwrap(), Some(t0() + Duration::days(30)));
        assert_eq!(s.order_aktif_sampai("x-1").await.unwrap(), Some(t0() + Duration::days(30)));
        assert_eq!(s.pantau_sampai("id-u").await.unwrap(), Some(t0() + Duration::days(28)));
    }

    #[tokio::test]
    async fn perpanjang_lebih_awal_menambah_sisa_hari_tanpa_pantau_dobel() {
        let s = store().await;
        s.save_order_usdc("x-1", &target("u"), 3_000_000, "0xp:n1", t0()).await.unwrap();
        s.settle_order_usdc("x-1", "0xp", "0xtx1", t0()).await.unwrap();
        // Dua minggu berlalu: dua cek ulang jalan.
        let mut semua = Vec::new();
        for minggu in 1..=2 {
            semua.extend(s.jadwalkan_pantau(t0() + Duration::days(7 * minggu) + Duration::minutes(5)).await.unwrap());
        }
        assert_eq!(semua.len(), 2);
        // Diperpanjang di hari ke-23 (sisa 7 hari): masa aktif baru dihitung dari akhir yang lama.
        let t1 = t0() + Duration::days(23);
        s.save_order_usdc("x-2", &target("u"), 3_000_000, "0xp:n2", t1).await.unwrap();
        assert!(s.settle_order_usdc("x-2", "0xp", "0xtx2", t1).await.unwrap().is_some());
        assert_eq!(s.aktif_sampai("id-u").await.unwrap(), Some(t0() + Duration::days(60)));
        // Sisa 37 hari = 5 cek ulang mingguan dari pesanan baru; jadwal pesanan lama dihentikan.
        let mut lanjut = Vec::new();
        for minggu in 1..=8 {
            lanjut.extend(s.jadwalkan_pantau(t1 + Duration::days(7 * minggu) + Duration::minutes(5)).await.unwrap());
        }
        assert_eq!(lanjut.len(), 5);
        assert!(lanjut.iter().all(|j| j.requester == "pantau:x-2"));
    }

    #[tokio::test]
    async fn langganan_yang_lewat_tidak_menambah_hari_lama() {
        let s = store().await;
        s.save_order_usdc("x-1", &target("u"), 3_000_000, "0xp:n1", t0()).await.unwrap();
        s.settle_order_usdc("x-1", "0xp", "0xtx1", t0()).await.unwrap();
        let t1 = t0() + Duration::days(45);
        s.save_order_usdc("x-2", &target("u"), 3_000_000, "0xp:n2", t1).await.unwrap();
        s.settle_order_usdc("x-2", "0xp", "0xtx2", t1).await.unwrap();
        assert_eq!(s.aktif_sampai("id-u").await.unwrap(), Some(t1 + Duration::days(30)));
    }

    #[tokio::test]
    async fn pesanan_belum_lunas_tidak_dipantau() {
        let s = store().await;
        s.save_order_usdc("x-1", &target("u"), 500_000, "0xp:n1", t0())
            .await
            .unwrap();
        assert!(s.jadwalkan_pantau(t0() + Duration::days(30)).await.unwrap().is_empty());
        assert_eq!(s.pantau_sampai("id-u").await.unwrap(), None);
    }

    #[tokio::test]
    async fn webhook_qris_tidak_melunasi_pesanan_usdc() {
        let s = store().await;
        s.save_order_usdc("x-1", &target("u"), 500_000, "0xp:n1", t0())
            .await
            .unwrap();
        assert!(
            s.settle_order("x-1", 999_999, t0())
                .await
                .unwrap()
                .is_none()
        );
        assert!(
            s.reusable_order("id-u", 0, t0() - Duration::hours(1))
                .await
                .unwrap()
                .is_none()
        );
        assert!(!s.order_status("x-1").await.unwrap().unwrap().0);
    }

    #[tokio::test]
    async fn order_by_tx_menemukan_pesanan() {
        let s = store().await;
        s.save_order_usdc("x-1", &target("u"), 500_000, "0xp:n1", t0())
            .await
            .unwrap();
        assert_eq!(s.order_by_tx("0xabc").await.unwrap(), None);
        s.settle_order_usdc("x-1", "0xp", "0xAbC", t0())
            .await
            .unwrap();
        assert_eq!(
            s.order_by_tx("0xabc").await.unwrap().as_deref(),
            Some("x-1")
        );
    }

    #[tokio::test]
    async fn nonce_sama_menunjuk_pesanan_yang_sama() {
        let s = store().await;
        let a = target("u");
        assert_eq!(s.order_by_nonce("0xP:N1").await.unwrap(), None);
        s.save_order_usdc("x-1", &a, 500_000, "0xP:N1", t0())
            .await
            .unwrap();
        assert_eq!(
            s.order_by_nonce("0xp:n1").await.unwrap(),
            Some(("x-1".to_string(), false, None))
        );
        assert!(
            s.save_order_usdc("x-2", &a, 500_000, "0xp:n1", t0())
                .await
                .is_err()
        );
        s.settle_order_usdc("x-1", "0xp", "0xt", t0())
            .await
            .unwrap();
        assert_eq!(
            s.order_by_nonce("0xp:n1").await.unwrap(),
            Some(("x-1".to_string(), true, Some("0xt".to_string())))
        );
    }

    #[tokio::test]
    async fn klaim_settle_sekali_dalam_semenit() {
        let s = store().await;
        s.save_order_usdc("x-1", &target("u"), 500_000, "0xp:n1", t0()).await.unwrap();
        assert!(!s.klaim_settle("x-1", t0() + Duration::seconds(10)).await.unwrap(), "pembuat pesanan memegang klaim");
        assert!(s.klaim_settle("x-1", t0() + Duration::seconds(61)).await.unwrap());
        assert!(!s.klaim_settle("x-1", t0() + Duration::seconds(62)).await.unwrap());
        s.settle_order_usdc("x-1", "0xp", "0xt", t0()).await.unwrap();
        assert!(!s.klaim_settle("x-1", t0() + Duration::hours(1)).await.unwrap(), "pesanan lunas tidak bisa diklaim");
    }

    #[tokio::test]
    async fn tx_tercatat_sebelum_lunas_terbaca_lewat_nonce() {
        let s = store().await;
        s.save_order_usdc("x-1", &target("u"), 500_000, "0xp:n1", t0()).await.unwrap();
        s.catat_tx_usdc("x-1", "0xP", "0xT").await.unwrap();
        assert_eq!(s.order_by_nonce("0xp:n1").await.unwrap(), Some(("x-1".to_string(), false, Some("0xt".to_string()))));
        assert!(s.settle_order_usdc("x-1", "0xp", "0xT", t0()).await.unwrap().is_some());
    }

    #[tokio::test]
    async fn latest_order_mengabaikan_usdc_belum_lunas() {
        let s = store().await;
        let a = target("u");
        s.save_order("q-1", &a, 5000, "https://bayar", t0()).await.unwrap();
        s.save_order_usdc("x-1", &a, 500_000, "0xp:n1", t0() + Duration::seconds(5)).await.unwrap();
        assert_eq!(s.latest_order(&a.id).await.unwrap().unwrap().order_id, "q-1");
        s.settle_order_usdc("x-1", "0xp", "0xt", t0()).await.unwrap();
        assert_eq!(s.latest_order(&a.id).await.unwrap().unwrap().order_id, "x-1");
    }
}
