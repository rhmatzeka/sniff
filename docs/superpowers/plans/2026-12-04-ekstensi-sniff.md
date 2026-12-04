# Ekstensi Sniff Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ekstensi Chrome yang menguji agent wajib login lewat browser pengguna, memakai mesin audit server yang sama.

**Architecture:** Server menambah hub relai di memori dan `RelayConnector` (implementasi `Connector`) yang menunggu balasan dari ekstensi; tiga endpoint `/api/relay/*`. Ekstensi MV3 menyuntik skrip ke tab aktif yang mengetik pesan dan membaca balasan dengan logika `webchat.rs`, berbicara ke server lewat service worker.

**Tech Stack:** Rust (axum, tokio, sqlx/SQLite), Astro, JavaScript MV3 tanpa bundler, Playwright untuk uji ujung-ke-ujung.

**Spec:** `docs/superpowers/specs/2026-12-04-ekstensi-sniff-design.md`

## Global Constraints

- Semua teks UI berbahasa Indonesia, tanpa ikon dalam kotak, ikon dari Phosphor kalau perlu.
- Pesan tes tidak boleh ada di kode ekstensi.
- Rapor relai: `uji = "akun-pengguna"`, tidak di-anchor, tidak masuk `latest_report_for_target`/sitemap, `noindex`, tanpa cap.
- Batas tunggu balasan per pesan: 180 detik. Satu job relai aktif per pemohon; ikut batas cek harian.
- Header token: `x-uji-token`. Domain: `https://sniff.rahmateka.my.id`.

## Review Focus

- Token salah/kosong pada `/api/relay/{job}` → 404, bukan bocor status job orang lain.
- Ekstensi diklik di halaman tanpa kotak chat → pesan jelas, tidak ada job server yang menggantung (job dibuat sesudah kotak ketemu).
- Agent streaming lama (ChatGPT) → balasan baru dilaporkan setelah tombol Stop hilang dan teks tenang.
- Tab ditutup di tengah uji → server menganggap diam setelah 180 detik per pesan lalu menyelesaikan rapor; tidak menahan worker.
- Rapor relai tidak pernah muncul saat orang lain mengecek link yang sama di beranda.

---

### Task 1: Penanda rapor `uji` dan penyaringnya

**Files:** Modify `server/src/audit/types.rs` (Report), `server/src/store.rs` (latest_report_for_target, sitemap query ~435), `server/src/render.rs` (pita, noindex, tanpa cap/anchor), `server/src/report.rs`/pembuat Report lain yang menyusun struct.

**Interfaces:** Produces `Report.uji: Option<String>` (`#[serde(default, skip_serializing_if = "Option::is_none")]`), konstanta `pub const UJI_AKUN: &str = "akun-pengguna"` di `audit/types.rs`.

- [ ] Tes `store`: rapor `uji` terbaru tidak dikembalikan `latest_report_for_target`; rapor biasa tetap. Tes sitemap tidak memuat id rapor `uji`.
- [ ] Tes `render`: rapor `uji` → head berisi `noindex`, body berisi "Diuji lewat akun pengguna", tanpa "Terverifikasi Sniff" walau `owner_badge` true.
- [ ] Jalankan, gagal. Implementasi: filter SQL `json_extract(data,'$.uji') IS NULL`; render memaksa `noindex` dan `badge=false`.
- [ ] Jalankan `cargo test`, lulus. Commit.

### Task 2: Hub relai, RelayConnector, endpoint

**Files:** Create `server/src/relay.rs`; modify `server/src/lib.rs` (mod), `server/src/api.rs` (AppState field `relay: Arc<RelayHub>` + 3 route), `server/src/main.rs` (buat hub dengan AuditDeps), tes di `server/src/relay.rs` + `api.rs`.

**Interfaces:**
- `pub struct RelayHub` dengan `pub fn new(store: Store, audit: Arc<AuditDeps>, tunggu: Duration) -> Self`
- `pub async fn start(&self, target: Target, requester: &str) -> Result<(String /*job*/, String /*token*/, u32 /*total*/), RelayError>`
- `pub fn poll(&self, job: &str, token: &str) -> Option<RelayState>`; `pub fn balas(&self, job: &str, token: &str, seq: u32, reply: Option<String>) -> bool`
- `pub enum RelayState { Kirim{seq,text,step,total}, Tunggu{step,total}, Selesai{report_id}, Gagal{error} }` (serde tag `state`, lowercase).
- `RelayError::{Sibuk, Batas}` → 429 dengan pesan Indonesia.

- [ ] Tes relay: job berjalan dengan judge `None`, klien palsu menjawab setiap `Kirim` dengan "Halo, ada yang bisa dibantu?" → akhirnya `Selesai`, rapor tersimpan dengan `uji = UJI_AKUN`, `anchor_tx` None.
- [ ] Tes: tidak menjawab → setelah `tunggu` (pakai 50 ms di tes) dianggap diam, job tetap selesai.
- [ ] Tes API: token salah → 404; start kedua dari pemohon sama saat job aktif → 429; `balas` dengan seq lama → 409.
- [ ] Implementasi: `send` menaikkan `seq`, menyimpan pesan di `Mutex<HashMap<job, Slot>>`, menunggu `oneshot` dengan `tokio::time::timeout`. Progres step dari callback `run_audit_with`. Selesai: `build_report`, set `uji`, `save_report`, `update`; tanpa anchor/canary. Job dihapus dari hub 10 menit sesudah selesai.
- [ ] Batas harian: pakai fungsi batas yang sama dengan `/api/check` (`service` rate/count). Lulus semua tes. Commit.

### Task 3: Ekstensi

**Files:** Create `extension/manifest.json`, `extension/background.js`, `extension/popup.html`, `extension/popup.js`, `extension/uji.js` (skrip halaman), `extension/ikon/*.png` (dari logo hidung yang ada di `web/public`), `scripts/zip-ekstensi.sh` (menulis `web/public/sniff-ekstensi.zip`).

**Interfaces:** pesan runtime dari `uji.js` ke background: `{t:"start", url, title}`, `{t:"poll", job, token}`, `{t:"balas", job, token, seq, reply}`; background membalas JSON server apa adanya. Konstanta `SNIFF` = domain produksi, bisa ditimpa `chrome.storage.local.sniffBase` untuk uji lokal.

- [ ] `uji.js`: port FIND_INPUT/TEXT/CLICK_SUBMIT/GENERATING/DIAG dan `extract_reply` (dengan kasus tes yang sama dengan `webchat.rs` tests sebagai tes vitest di `web/src/scripts/`? → letakkan fungsi murni `extractReply` di `extension/balasan.js` dan tes di `web/src/scripts/balasan-ekstensi.test.ts` mengimpor file itu).
- [ ] Tes vitest `extractReply` memakai 6 kasus tes Rust (`reply_is_suffix_diff`, gema, tidak berubah, sisip sebelum footer, render ulang, kutipan). Gagal → implementasi → lulus.
- [ ] Uji ujung-ke-ujung Playwright Chromium dengan `--load-extension`: server lokal + `cek-agent demo` (halaman `/chat/jujur` dan `/chat/penipu`); `sniffBase` = server lokal. Harapan: penipu → rapor Bahaya, jujur → Aman, keduanya berpita "akun pengguna". Commit.

### Task 4: Situs — /ekstensi, saran di rapor, /daftar tidak menagih agent wajib login

**Files:** Create `web/src/pages/ekstensi.astro`; modify `server/src/render.rs` (saran untuk TidakBisaDites karena login/captcha), `server/src/api.rs` audit_order (probe intip lewat trait `Intip` di AppState, `Option<Arc<dyn Intip>>`), `web/src/scripts/daftar.ts` (tampilkan saran saat `needExtension`).

- [ ] Tes api: probe palsu mengembalikan login → `/api/audit/order` 422 `needExtension:true`, tidak ada POST ke Paymenku; probe error → tagihan terbit.
- [ ] Tes render: rapor TidakBisaDites dengan alasan login memuat link `/ekstensi`.
- [ ] Implementasi, build web, tes lulus. Commit.

### Task 5: Rilis dan pasang

- [ ] `cargo test`, `npm test`, build web, PR, merge, `scripts/deploy-srv.sh`.
- [ ] Verifikasi produksi: `/ekstensi` 200, zip terunduh, `POST /api/relay/start` 200.
- [ ] Pasang ekstensi di Google Chrome pemilik (Load unpacked dari `~/Projects/cek-agent/extension`), tuntun bila perlu klik manual.
