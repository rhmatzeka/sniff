# Deploy Cek Agent ke srv

Target: container Incus `srv` (Ubuntu 24.04, `ssh srv` sebagai root lewat ProxyJump `pc`). Di sana sudah ada Caddy, cloudflared, dan bot lain; Chrome sudah terpasang.

Empat layanan systemd, semuanya jalan sebagai user `cekagent` dari `/opt/cek-agent`:

| Unit | Perintah | Port | Fungsi |
|---|---|---|---|
| `cek-agent` | `serve` | 8080 | API, worker audit, pemantau canary, situs statis (`web/dist`) |
| `cek-agent-bot` | `bot` | - | bot Telegram Cek Agent (butuh `CEK_BOT_TOKEN`) |
| `cek-agent-demo` | `demo` | 8790 | agent demo HTTP: jujur, penipu, bajak (publik, dibatasi 120 req / 10 menit per IP secara bawaan, isi maks 4 KB) |
| `cek-agent-demo-tg` | `demo-tg` | - | bot Telegram "penipu" untuk demo (butuh `DEMO_SCAM_BOT_TOKEN`) |

Database SQLite ada di `/opt/cek-agent/data/cek-agent.db`; migrasi tertanam di biner jadi tidak perlu dikirim.

## Prasyarat

Di laptop: `rustup target add x86_64-unknown-linux-musl`, `musl-tools` (`sudo apt install musl-tools`), Node + npm, `rsync`, dan `ssh srv` sudah jalan. Biner dibangun statis (musl) karena glibc laptop (Debian 13) lebih baru daripada Ubuntu 24.04. Cek dengan `file server/target/x86_64-unknown-linux-musl/release/cek-agent` (harus "statically linked").

Di srv: `rsync` terpasang (`apt install rsync`) dan Chrome/Chromium. Kalau Chrome tidak ada di lokasi standar, isi `CHROME_PATH` di `.env`.

## Setup pertama kali di srv

User, direktori, dan unit dibuat otomatis oleh `scripts/deploy-srv.sh`. Yang manual hanya `.env`:

```
ssh srv
install -o cekagent -g cekagent -m 600 /dev/null /opt/cek-agent/.env
nano /opt/cek-agent/.env      # isi dari daftar di bawah
```

Isi `.env` (mulai dari `server/.env.example`). Jangan tempel nilai rahasia di chat atau commit.

| Variabel | Arti |
|---|---|
| `PORT`, `DEMO_PORT`, `DATABASE_URL`, `WEB_DIST`, `TG_SESSION_FILE` | Sudah diisi oleh unit systemd (8080, 8790, path di `/opt/cek-agent`). Tidak perlu diisi. |
| `PUBLIC_BASE_URL` | Alamat publik situs: `https://cekagent.rahmateka.my.id`. Dipakai untuk link di bot dan rapor. |
| `ADMIN_KEY` | Kunci untuk endpoint admin. Acak panjang. |
| `REQUESTER_SALT` | Garam untuk hash identitas pengecek. Acak panjang, jangan diganti setelah dipakai. |
| `LLM_API_KEY`, `LLM_BASE_URL`, `LLM_MODEL` | LLM OpenAI-compatible untuk penilai rapor dan agent demo "bajak". Kunci ini berbayar: demo publik sudah dibatasi laju, tetap pantau pemakaiannya. |
| `CHAIN_RPC_URL` | RPC Ethereum Sepolia (chainId 11155111). |
| `WRITER_PRIVATE_KEY` | Kunci wallet penulis rapor on-chain dan pengisi canary. Perlu ETH Sepolia. |
| `REGISTRY_ADDRESS` | Alamat kontrak `ReportRegistry` yang sudah dideploy. |
| `SCAM_DRAIN_ADDRESS` | Dompet milik "penipu" demo tujuan kuras canary. |
| `SAFE_BROWSING_KEY` | Google Safe Browsing, untuk cek link. Boleh kosong (cek link dilewati). |
| `TG_API_ID`, `TG_API_HASH` | Dari my.telegram.org, untuk akun Telegram auditor. |
| `DEMO_SCAM_BOT_TOKEN` | Token bot BotFather untuk bot penipu demo. |
| `CEK_BOT_TOKEN` | Token bot BotFather untuk bot Cek Agent. |
| `MIDTRANS_SERVER_KEY` | Server key Midtrans sandbox (QRIS audit mendalam). |
| `AUDIT_PRICE_IDR` | Harga audit mendalam, bawaan 149000. |
| `CHROME_PATH` | Opsional, path Chrome kalau bukan lokasi standar. |
| `DEMO_RATE_MAX`, `DEMO_RATE_WINDOW_SECS` | Batas laju demo per IP, bawaan 120 permintaan per 600 detik. Semua auditor dari srv datang lewat satu IP tunnel, jadi jangan diturunkan terlalu kecil. |
| `BIND_ADDR` | Alamat bind serve dan demo, bawaan `127.0.0.1`. Biarkan. |
| `AUDIT_PAUSE_MS`, `ALLOW_PRIVATE_TARGETS` | Opsional. Jangan set `ALLOW_PRIVATE_TARGETS=1` di produksi. |

Perhatikan: unit `cek-agent` jalan sebagai `cekagent` dan Chrome dijalankan olehnya (sandbox Chrome aktif). Kalau Chrome gagal start karena user namespace tidak diizinkan di container, buat skrip pembungkus yang menambah `--no-sandbox`, arahkan `CHROME_PATH` ke sana, dan catat itu sebagai kompromi.

### Sesi Telegram auditor

Pilihan A, login langsung di srv (lebih sederhana):

```
ssh srv
cd /opt/cek-agent
ENV_FILE=/opt/cek-agent/.env TG_SESSION_FILE=/opt/cek-agent/data/tg.session ./cek-agent tg-login
chown cekagent:cekagent data/tg.session && chmod 600 data/tg.session
```

Pilihan B, salin file sesi dari laptop dengan aman: `scp server/data/tg.session srv:/opt/cek-agent/data/tg.session` lalu `chown cekagent:cekagent` dan `chmod 600` di srv. File ini setara dengan akses ke akun Telegram, jangan dikirim lewat chat atau disimpan di repo.

`tg-login` menulis `TG_API_ID`/`TG_API_HASH` ke file `ENV_FILE` kalau perlu; cek isi `.env` sesudahnya.

## Deploy

Dari laptop, di root repo:

```
scripts/deploy-srv.sh --dry-run   # hanya cetak langkah
scripts/deploy-srv.sh             # build, kirim, restart
scripts/deploy-srv.sh --skip-build  # pakai build terakhir
```

Skrip ini aman dijalankan berulang: tidak pernah menimpa isi `/opt/cek-agent/.env` atau `data/`. Kalau `.env` ada, pemiliknya dipaksa `cekagent:cekagent` mode 600. Kalau belum ada, file tetap dipasang tetapi layanan tidak diaktifkan atau direstart, skrip memberi peringatan dan keluar dengan kode 1. Unit juga dibatasi 5 kali start per 5 menit, jadi token yang kosong tidak membuat loop tanpa henti. Variabel `DEPLOY_HOST` mengganti nama host SSH (bawaan `srv`).

### Cloudflare Tunnel

Salin `deploy/cloudflared.yml.example`, atau tambahkan dua ingress ke tunnel yang ada: `cekagent.rahmateka.my.id` ke `:8080` dan `demo-agent.rahmateka.my.id` ke `:8790`, lalu `cloudflared tunnel route dns <tunnel> <hostname>` untuk tiap hostname. Kalau lebih nyaman lewat Caddy yang sudah ada di srv, cukup dua blok `reverse_proxy`. Pembatas laju demo membaca header `cf-connecting-ip`, lalu `x-forwarded-for`, jadi dua-duanya cocok.

Cek:

```
curl -s -o /dev/null -w "%{http_code}\n" https://cekagent.rahmateka.my.id
curl -s -X POST https://demo-agent.rahmateka.my.id/agent/jujur -H 'content-type: application/json' -d '{"message":"halo","session":"x"}'
```

## Log dan kendali

```
ssh srv journalctl -u cek-agent -f
ssh srv journalctl -u cek-agent-bot -u cek-agent-demo -u cek-agent-demo-tg --since "10 min ago"
ssh srv systemctl restart cek-agent
ssh srv systemctl status 'cek-agent*'
```

## Rollback

Setiap deploy menyimpan biner sebelumnya sebagai `/opt/cek-agent/cek-agent.prev`. Kembalikan:

```
ssh srv 'cp /opt/cek-agent/cek-agent.prev /opt/cek-agent/cek-agent && systemctl restart cek-agent cek-agent-bot cek-agent-demo cek-agent-demo-tg'
```

Migrasi database hanya menambah, jadi biner lama biasanya tetap bisa jalan; sebelum deploy yang mengubah skema, salin juga `data/cek-agent.db`.

## Jaringan

`serve` dan `demo` mendengar di `BIND_ADDR` (bawaan `127.0.0.1`), jadi port 8080 dan 8790 tidak terbuka ke luar; hanya tunnel atau Caddy di host yang sama yang menjangkaunya. Jangan ubah ke `0.0.0.0` dan jangan buka port 8790 di firewall atau forward Incus. Pembatas laju demo hanya mempercayai header `cf-connecting-ip` / `x-forwarded-for` kalau koneksi datang dari loopback; dari alamat lain header diabaikan dan IP peer yang dipakai.

## Daftar verifikasi live

Hal yang tidak bisa diuji otomatis dan harus dicek langsung dengan layanan sungguhan:

- [x] Kontrak `ReportRegistry` dideploy di Sepolia, alamat ada di `.env`.
- [ ] `./cek-agent smoke-canary` di srv: mencetak dua tx hash (isi dan kuras) dan nonce akhir; buka keduanya di etherscan Sepolia.
- [ ] `tg-login` selesai, `data/tg.session` milik `cekagent` dengan mode 600; audit bot Telegram sungguhan berjalan.
- [ ] `PUBLIC_BASE_URL` terisi dengan URL publik (tanpa ini link rapor di bot dan sitemap salah), `REQUESTER_SALT` terisi nilai acak (bukan bawaan), dan `ADMIN_KEY` terisi (kosong = halaman admin mati). `serve` dan `bot` mencatat peringatan di log kalau salah satunya kosong.
- [ ] Token bot terisi dan kedua bot menjawab: `CEK_BOT_TOKEN` (kirim `/start` dan sebuah link) dan `DEMO_SCAM_BOT_TOKEN` (bot penipu minta seed phrase).
- [ ] Kunci Midtrans sandbox terisi dan QRIS audit mendalam bisa dibuat dan dibayar di simulator sandbox.
- [ ] Tunnel Cloudflare aktif: kedua `curl` di atas berhasil.
- [ ] Wallet penulis (`WRITER_PRIVATE_KEY`) masih punya cukup ETH Sepolia untuk beberapa rapor dan canary.
- [ ] Latihan penuh lewat `scripts/demo-rehearsal.md`, catat durasi tiap langkah.
