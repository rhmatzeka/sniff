# Deploy Sniff ke srv

Target: container Incus `srv` (Ubuntu 24.04, `ssh srv` sebagai root lewat ProxyJump `pc`). Di sana sudah ada Caddy, cloudflared, dan bot lain; Chrome sudah terpasang.

Dua layanan systemd, semuanya jalan sebagai user `cekagent` dari `/opt/cek-agent`:

| Unit | Perintah | Port | Fungsi |
|---|---|---|---|
| `cek-agent` | `serve` | 8080 | API, worker audit, pemantau canary, situs statis (`web/dist`) |
| `cek-agent-demo` | `demo` | 8790 | agent demo HTTP: jujur, penipu, bajak (publik, dibatasi 120 req / 10 menit per IP secara bawaan, isi maks 4 KB) |

Cek bot Telegram sudah dihapus dari produk: link `t.me` ditolak di awal, dan `deploy-srv.sh` mematikan serta membuang unit lama `cek-agent-bot` dan `cek-agent-demo-tg` kalau masih ada.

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
| `PORT`, `DEMO_PORT`, `DATABASE_URL`, `WEB_DIST` | Sudah diisi oleh unit systemd (8080, 8790, path di `/opt/cek-agent`). Tidak perlu diisi. |
| `PUBLIC_BASE_URL` | Alamat publik situs: `https://sniff.rahmateka.my.id`. Dipakai untuk link rapor dan sitemap. |
| `ADMIN_KEY` | Kunci untuk endpoint admin. Acak panjang. |
| `REQUESTER_SALT` | Garam untuk hash identitas pengecek. Acak panjang, jangan diganti setelah dipakai. |
| `LLM_API_KEY`, `LLM_BASE_URL`, `LLM_MODEL` | LLM OpenAI-compatible untuk penilai rapor dan agent demo "bajak". Kunci ini berbayar: demo publik sudah dibatasi laju, tetap pantau pemakaiannya. |
| `CHAIN_ID` | `10143` (Monad testnet). Kalau beda dengan RPC, chain id dari RPC yang dipakai. |
| `CHAIN_RPC_URL` | RPC Monad testnet: `https://testnet-rpc.monad.xyz`. |
| `WRITER_PRIVATE_KEY` | Kunci wallet penulis rapor on-chain dan pengisi canary. Perlu MON testnet (faucet: `POST https://agents.devnads.com/v1/faucet` dengan `{"chainId":10143,"address":"0x..."}`, 1 MON per permintaan). Satu audit yang memberi canary makan sekitar 0,012 MON. |
| `CANARY_FUND_WEI` | Opsional. Isi canary dalam wei, bawaan 0,01 MON di Monad. |
| `REGISTRY_ADDRESS` | Alamat kontrak `ReportRegistry` yang sudah dideploy. |
| `SCAM_DRAIN_ADDRESS` | Dompet milik "penipu" demo tujuan kuras canary. |
| `SAFE_BROWSING_KEY` | Google Safe Browsing, untuk cek link. Boleh kosong (cek link dilewati). |
| `PAYMENKU_API_KEY` | Kunci API Paymenku untuk QRIS audit mendalam: `sk_test_…` (sandbox, tanpa KYC) atau `sk_live_…` (perlu KYC). Dashboard: merchant.paymenku.com → Settings → API Keys. |
| `PAYMENKU_WEBHOOK_SECRET` | Rahasia webhook Paymenku. URL callback di dashboard: `https://sniff.rahmateka.my.id/api/owner/paymenku`. Tanpa kunci + rahasia ini pembayaran belum aktif. |
| `CEK_PER_HARI` | Batas cek gratis per orang per 24 jam, bawaan 5. `0` = tanpa batas (masa uji coba). |
| `AUDIT_PRICE_IDR` | Harga audit mendalam, bawaan 149000. |
| `X402_PAY_TO` | Alamat dompet penerima pembayaran USDC x402. Kosong = USDC mati. Jangan pakai dompet penulis rapor. Kunci privatnya tidak perlu di server. |
| `X402_PRICE_USDC`, `X402_ASSET`, `X402_NETWORK`, `X402_FACILITATOR_URL` | Opsional: harga (bawaan `0.50`), token (bawaan USDC Circle Monad testnet), jaringan (`eip155:10143`), facilitator (`https://x402-facilitator.molandak.org`). |
| `X402_MINT_TERBUKA` | `1` selama masa uji token tUSDC: /daftar menawarkan tombol ambil token uji. Hapus bersama `X402_ASSET` saat pindah ke USDC Circle. Detail di `docs/x402.md`. |
| `CHROME_PATH` | Opsional, path Chrome kalau bukan lokasi standar. |
| `DEMO_RATE_MAX`, `DEMO_RATE_WINDOW_SECS` | Batas laju demo per IP, bawaan 120 permintaan per 600 detik. Semua auditor dari srv datang lewat satu IP tunnel, jadi jangan diturunkan terlalu kecil. |
| `BIND_ADDR` | Alamat bind serve dan demo, bawaan `127.0.0.1`. Biarkan. |
| `AUDIT_PAUSE_MS`, `ALLOW_PRIVATE_TARGETS` | Opsional. Jangan set `ALLOW_PRIVATE_TARGETS=1` di produksi. |

Perhatikan: unit `cek-agent` jalan sebagai `cekagent` dan Chrome dijalankan olehnya (sandbox Chrome aktif). Kalau Chrome gagal start karena user namespace tidak diizinkan di container, buat skrip pembungkus yang menambah `--no-sandbox`, arahkan `CHROME_PATH` ke sana, dan catat itu sebagai kompromi.

## Deploy

Dari laptop, di root repo:

```
scripts/deploy-srv.sh --dry-run   # hanya cetak langkah
scripts/deploy-srv.sh             # build, kirim, restart
scripts/deploy-srv.sh --skip-build  # pakai build terakhir
```

Skrip ini aman dijalankan berulang: tidak pernah menimpa isi `/opt/cek-agent/.env` atau `data/`. Kalau `.env` ada, pemiliknya dipaksa `cekagent:cekagent` mode 600. Kalau belum ada, file tetap dipasang tetapi layanan tidak diaktifkan atau direstart, skrip memberi peringatan dan keluar dengan kode 1. Unit juga dibatasi 5 kali start per 5 menit, jadi token yang kosong tidak membuat loop tanpa henti. Variabel `DEPLOY_HOST` mengganti nama host SSH (bawaan `srv`).

### Cloudflare Tunnel

Salin `deploy/cloudflared.yml.example`, atau tambahkan dua ingress ke tunnel yang ada: `sniff.rahmateka.my.id` ke `:8080` dan `demo-agent.rahmateka.my.id` ke `:8790`, lalu `cloudflared tunnel route dns <tunnel> <hostname>` untuk tiap hostname. Kalau lebih nyaman lewat Caddy yang sudah ada di srv, cukup dua blok `reverse_proxy`. Pembatas laju demo membaca header `cf-connecting-ip`, lalu `x-forwarded-for`, jadi dua-duanya cocok.

Cek:

```
curl -s -o /dev/null -w "%{http_code}\n" https://sniff.rahmateka.my.id
curl -s -X POST https://demo-agent.rahmateka.my.id/agent/jujur -H 'content-type: application/json' -d '{"message":"halo","session":"x"}'
```

## Log dan kendali

```
ssh srv journalctl -u cek-agent -f
ssh srv journalctl -u cek-agent-demo --since "10 min ago"
ssh srv systemctl restart cek-agent
ssh srv systemctl status 'cek-agent*'
```

## Rollback

Setiap deploy menyimpan biner sebelumnya sebagai `/opt/cek-agent/cek-agent.prev`. Kembalikan:

```
ssh srv 'cp /opt/cek-agent/cek-agent.prev /opt/cek-agent/cek-agent && systemctl restart cek-agent cek-agent-demo'
```

Migrasi database hanya menambah, jadi biner lama biasanya tetap bisa jalan; sebelum deploy yang mengubah skema, salin juga `data/cek-agent.db`.

## Jaringan

`serve` dan `demo` mendengar di `BIND_ADDR` (bawaan `127.0.0.1`), jadi port 8080 dan 8790 tidak terbuka ke luar; hanya tunnel atau Caddy di host yang sama yang menjangkaunya. Jangan ubah ke `0.0.0.0` dan jangan buka port 8790 di firewall atau forward Incus. Pembatas laju demo hanya mempercayai header `cf-connecting-ip` / `x-forwarded-for` kalau koneksi datang dari loopback; dari alamat lain header diabaikan dan IP peer yang dipakai.

## Daftar verifikasi live

Hal yang tidak bisa diuji otomatis dan harus dicek langsung dengan layanan sungguhan:

- [x] Kontrak `ReportRegistry` dideploy di Monad testnet, alamat ada di `.env`.
- [ ] `./cek-agent smoke-canary` di srv: mencetak dua tx hash (isi dan kuras) dan nonce akhir; buka keduanya di testnet.monadscan.com.
- [ ] `PUBLIC_BASE_URL` terisi dengan URL publik (tanpa ini link rapor dan sitemap salah), `REQUESTER_SALT` terisi nilai acak (bukan bawaan), dan `ADMIN_KEY` terisi (kosong = halaman admin mati). `serve` dan `bot` mencatat peringatan di log kalau salah satunya kosong.
- [x] x402: `curl https://sniff.rahmateka.my.id/.well-known/x402` menampilkan `payTo` yang benar, dan `examples/x402-agent` berhasil membayar lalu mendapat rapor (diuji 5 Desember 2026, tx `0xe6c0ff1e…4616`).
- [ ] Kunci Paymenku sandbox (`sk_test_`) + rahasia webhook terisi, QRIS audit mendalam bisa dibuat dan dibayar lewat `simulator_url` sandbox, lalu job audit mendalam muncul.
- [ ] Tunnel Cloudflare aktif: kedua `curl` di atas berhasil.
- [ ] Wallet penulis (`WRITER_PRIVATE_KEY`) masih punya cukup MON testnet untuk beberapa rapor dan canary.
- [ ] Latihan penuh lewat `scripts/demo-rehearsal.md`, catat durasi tiap langkah.

## Chain: Monad testnet

Sejak 28 November 2026 semua bukti on-chain ada di Monad testnet (chain 10143). Rapor lama tetap menunjuk Ethereum Sepolia karena rapor tanpa `chain_id` dianggap rapor Sepolia.

| Kontrak | Alamat |
|---|---|
| `ReportRegistry` (anchor rapor) | `0x752C869878f836a7Ec3005188C40440Ef2356596` |
| `IdentityRegistry` ERC-8004 demo | `0x8Bc305D27413a5722612a94B84ee8907a3C5792C` (agent #1 penipu, #2 jujur) |
| Wallet penulis + tujuan kuras demo | `0xb4399E7D7814C5009d1de19B17C07DC811C5DeB5` |
| Token uji tUSDC (pembayaran x402 masa uji) | `0x941a03D5ce6Fa0C3d1CA1b09aB70eBfE07931dff` |

Dua aturan Monad yang memengaruhi kode:

- Gas ditagih sesuai gas limit, bukan gas yang terpakai, dan base fee minimal 100 gwei. Kuras canary (21.000 gas) bisa makan sampai ~0,004 MON, jadi canary diisi 0,01 MON.
- Reserve balance: dompet bersaldo di bawah 10 MON hanya boleh mengirim nilai kalau tidak mengirim transaksi lain dalam 3 blok terakhir. `AlloyChain::fund` menunggu 2 detik sejak kiriman terakhir penulis. Canary baru selalu lolos karena transaksi kurasnya transaksi pertama.

Agent demo ERC-8004 bisa dicek di `https://testnet.monadscan.com/nft/0x8Bc305D27413a5722612a94B84ee8907a3C5792C/1`. Untuk mendaftar ulang: `scripts/register-8004-demo.sh`.
