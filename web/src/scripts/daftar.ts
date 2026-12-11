// Halaman /daftar: pesan audit mendalam untuk agent apa saja, lalu bayar QRIS di Paymenku atau
// USDC lewat x402 dari dompet browser.
import { EN, t, rute, kepala } from './bahasa';
import { ENDUSAN, durasi, keadaanAudit, type JobAudit } from './progres';
import { FAUCET, GalatServer, SaldoKurang, alasanBayar, ambilTokenUji, bayarUsdc, formatUsdc, type InfoUsdc } from './usdc';

const form = document.getElementById('form-audit') as HTMLFormElement | null;
const alur = document.querySelector<HTMLElement>('.dft-permohonan');
const link = document.getElementById('tautan') as HTMLInputElement | null;
const email = document.getElementById('email') as HTMLInputElement | null;
const tombol = document.getElementById('bayar') as HTMLButtonElement | null;
const info = document.getElementById('dft-status');
const ERR = t('Ada gangguan di server. Coba lagi sebentar lagi.', 'Something went wrong on our server. Please try again shortly.');
const KUNCI = 'sniff-audit-link';
const KUNCI_PESANAN = 'sniff-audit-pesanan';
const tombolUsdc = document.getElementById('bayar-usdc') as HTMLButtonElement | null;
const harga = document.getElementById('harga');
const TAB = { qris: document.getElementById('tab-qris'), usdc: document.getElementById('tab-usdc') };
const PANEL = { qris: document.getElementById('panel-qris'), usdc: document.getElementById('panel-usdc') };
type Cara = keyof typeof TAB;
let cara: Cara = 'qris';
let usdc: InfoUsdc | null = null;
let hargaIdr = harga?.textContent ?? '';
const q = new URLSearchParams(location.search);
// Dari tombol "Perpanjang langganan" di rapor: kotak link langsung terisi.
const linkAwal = q.get('link');
if (linkAwal && link && !link.value) link.value = linkAwal;

// Tanggal di kepala tiket pesanan.
const tanggal = document.getElementById('tk-tanggal');
if (tanggal)
  tanggal.textContent = new Date().toLocaleDateString(EN ? 'en-GB' : 'id-ID', { day: '2-digit', month: 'short', year: 'numeric' });

/** Sesudah bayar: tiket audit kedua digantung di rel yang sama, di samping tiket pesanan yang dicap
 *  LUNAS, dan memuat progres audit. */
function tiketAudit(isi: HTMLElement): void {
  const tiket = document.createElement('section');
  tiket.className = 'tiket tk-audit';
  tiket.setAttribute('aria-labelledby', 'h-tiket-audit');
  const paku = document.createElement('span');
  paku.className = 'tk-paku';
  paku.setAttribute('aria-hidden', 'true');
  const kop = document.createElement('h2');
  kop.className = 'tk-audit-kop';
  kop.id = 'h-tiket-audit';
  kop.textContent = t('Tiket audit', 'Audit ticket');
  tiket.append(paku, kop, isi);
  document.getElementById('untuk-agent')?.setAttribute('hidden', '');
  document.querySelector('.tk-papan')?.append(tiket);
  if (matchMedia('(max-width: 900px)').matches) tiket.scrollIntoView({ block: 'start', behavior: GERAK_PELAN ? 'auto' : 'smooth' });
}

function tahap(n: number): void {
  if (alur) alur.dataset['tahap'] = String(n);
}

function pilih(c: Cara, fokus = false): void {
  cara = c;
  for (const k of Object.keys(TAB) as Cara[]) {
    const aktif = k === c;
    TAB[k]?.setAttribute('aria-selected', String(aktif));
    TAB[k]?.setAttribute('tabindex', aktif ? '0' : '-1');
    PANEL[k]?.toggleAttribute('hidden', !aktif);
  }
  if (email) email.required = c === 'qris';
  if (harga) harga.textContent = c === 'usdc' && usdc ? `${formatUsdc(BigInt(usdc.amount))} USDC` : hargaIdr;
  if (fokus) TAB[c]?.focus();
  kabar('');
}

for (const k of Object.keys(TAB) as Cara[]) {
  TAB[k]?.addEventListener('click', () => pilih(k));
  TAB[k]?.addEventListener('keydown', (e) => {
    if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
    if (TAB.usdc?.hidden) return;
    e.preventDefault();
    pilih(cara === 'qris' ? 'usdc' : 'qris', true);
  });
}

let lunasUsdc = false;

fetch('/api/owner/price')
  .then((r) => (r.ok ? (r.json() as Promise<{ label: string; usdc?: InfoUsdc | null }>) : null))
  .then((p) => {
    if (!p) return;
    hargaIdr = t(p.label, p.label.replace(/\./g, ','));
    for (const el of document.querySelectorAll('.dft-harga-teks')) el.textContent = hargaIdr;
    if (harga && cara === 'qris') harga.textContent = hargaIdr;
    if (p.usdc?.enabled && TAB.usdc) {
      usdc = p.usdc;
      const n = formatUsdc(BigInt(p.usdc.amount));
      for (const el of document.querySelectorAll('.dft-usdc-teks')) el.textContent = n;
      TAB.usdc.hidden = false;
      if (p.usdc.mintTerbuka) {
        document.getElementById('catatan-uji')?.removeAttribute('hidden');
        document.getElementById('catatan-circle')?.setAttribute('hidden', '');
      }
      if (lunasUsdc) {
        const teks = `${n} USDC`;
        if (harga) harga.textContent = teks;
        const item = document.querySelector('.tk-item .dft-harga-teks');
        if (item) item.textContent = teks;
      }
      if (!q.has('bayar')) document.getElementById('untuk-agent')?.removeAttribute('hidden');
      // Pengunjung halaman Inggris kebanyakan dari luar negeri: USDC jadi pilihan pertama.
      if (EN && !q.has('bayar')) pilih('usdc');
    }
  })
  .catch(() => {});

function saldoKurang(saldo: bigint): void {
  if (!info || !usdc) return;
  const p = document.createElement('p');
  const kurang = t(
    `Saldo di dompetmu ${formatUsdc(saldo)}, kurang dari ${formatUsdc(BigInt(usdc.amount))} USDC.`,
    `Your wallet has ${formatUsdc(saldo)}, less than ${formatUsdc(BigInt(usdc.amount))} USDC.`,
  );
  if (usdc.mintTerbuka) {
    p.textContent = `${kurang} ${t('Ambil 100 tUSDC uji gratis dulu, lalu bayar lagi.', 'Claim 100 free test tUSDC first, then pay again.')}`;
    const b = document.createElement('button');
    b.type = 'button';
    b.className = 'tombol dft-tombol';
    b.textContent = t('Ambil 100 tUSDC gratis', 'Claim 100 free tUSDC');
    b.addEventListener('click', () => void ambilUji(b));
    info.classList.add('galat');
    info.replaceChildren(p, b);
    return;
  }
  p.textContent = `${kurang} ${t(
    'Ambil USDC testnet gratis: buka faucet Circle, pilih jaringan Monad Testnet, tempel alamat dompetmu, lalu kembali ke sini dan bayar lagi.',
    'Get free testnet USDC: open the Circle faucet, choose Monad Testnet, paste your wallet address, then come back and pay again.',
  )}`;
  const a = document.createElement('a');
  a.className = 'tombol dft-tombol';
  a.href = FAUCET;
  a.target = '_blank';
  a.rel = 'noopener';
  a.textContent = t('Buka faucet Circle', 'Open the Circle faucet');
  info.classList.add('galat');
  info.replaceChildren(p, a);
}

async function ambilUji(b: HTMLButtonElement): Promise<void> {
  if (!usdc) return;
  b.disabled = true;
  try {
    await ambilTokenUji(usdc, (s) => kabar(s));
    kabar(t('100 tUSDC masuk ke dompetmu. Sekarang klik bayar.', '100 tUSDC landed in your wallet. Now click pay.'));
  } catch (e) {
    console.warn('sniff tusdc:', e);
    kabar(alasanBayar(e), true);
  }
  b.disabled = false;
}

const tombolUji = document.getElementById('ambil-uji') as HTMLButtonElement | null;
tombolUji?.addEventListener('click', () => void ambilUji(tombolUji));

async function bayarDenganUsdc(): Promise<void> {
  if (!link || !tombolUsdc || !usdc) return;
  const l = link.value.trim();
  if (!l) {
    kabar(t('Tempel dulu link agent yang mau diaudit.', 'Paste the link of the agent to audit first.'), true);
    link.focus();
    return;
  }
  tombolUsdc.disabled = true;
  try {
    const hasil = await bayarUsdc(l, usdc, (s) => kabar(s));
    try {
      sessionStorage.setItem(KUNCI, l);
      sessionStorage.setItem(KUNCI_PESANAN, hasil.orderId);
    } catch {
      /* mode privat: abaikan */
    }
    history.replaceState(null, '', `${location.pathname}?bayar=selesai&order=${encodeURIComponent(hasil.orderId)}`);
    tahap(3);
    sesudahBayar(hasil.orderId);
    void pantau(hasil.orderId, hasil.display || l);
    return;
  } catch (e) {
    if (e instanceof SaldoKurang) saldoKurang(e.saldo);
    else if (e instanceof GalatServer && e.needExtension && info) {
      const a = document.createElement('a');
      a.className = 'tombol dft-tombol';
      a.href = rute('/ekstensi');
      a.textContent = t('Pasang ekstensi Sniff', 'Install the Sniff extension');
      const p = document.createElement('p');
      p.textContent = e.message;
      info.classList.add('galat');
      info.replaceChildren(p, a);
    } else {
      if (!(e instanceof GalatServer)) console.warn('sniff usdc:', e);
      kabar(alasanBayar(e), true);
    }
  }
  tombolUsdc.disabled = false;
}

tombolUsdc?.addEventListener('click', () => void bayarDenganUsdc());

link?.addEventListener('input', () => tahap(link.value.trim() ? 2 : 1));

form?.addEventListener('submit', async (e) => {
  e.preventDefault();
  if (cara === 'usdc') {
    void bayarDenganUsdc();
    return;
  }
  if (!link || !email || !tombol) return;
  const l = link.value.trim();
  if (!l) {
    kabar(t('Tempel dulu link agent yang mau diaudit.', 'Paste the link of the agent to audit first.'), true);
    link.focus();
    return;
  }
  if (!email.value.trim()) {
    kabar(t('Isi email untuk bukti pembayaran.', 'Enter an email for the payment receipt.'), true);
    email.focus();
    return;
  }
  tombol.disabled = true;
  kabar(t('Memeriksa apakah agent ini bisa diuji, lalu membuat tagihan QRIS. Tunggu sebentar…', 'Checking whether this agent can be tested, then creating the QRIS bill. One moment…'));
  try {
    const res = await fetch('/api/audit/order', {
      method: 'POST',
      headers: kepala({ 'content-type': 'application/json' }),
      body: JSON.stringify({ link: l, email: email.value.trim() }),
    });
    const data = (await res.json().catch(() => ({}))) as {
      redirectUrl?: string;
      orderId?: string;
      error?: string;
      needEmail?: boolean;
      needExtension?: boolean;
    };
    if (res.ok && data.redirectUrl) {
      try {
        sessionStorage.setItem(KUNCI, l);
        if (data.orderId) sessionStorage.setItem(KUNCI_PESANAN, data.orderId);
      } catch {
        /* mode privat: abaikan */
      }
      kabar(t('Membuka halaman pembayaran…', 'Opening the payment page…'));
      location.href = data.redirectUrl;
      return;
    }
    if (data.needExtension && info) {
      const a = document.createElement('a');
      a.className = 'tombol dft-tombol';
      a.href = rute('/ekstensi');
      a.textContent = t('Pasang ekstensi Sniff', 'Install the Sniff extension');
      const p = document.createElement('p');
      p.textContent = data.error ?? ERR;
      info.classList.add('galat');
      info.replaceChildren(p, a);
      tombol.disabled = false;
      return;
    }
    if (data.needEmail) email.focus();
    else link.focus();
    kabar(data.error ?? ERR, true);
  } catch {
    kabar(ERR, true);
  }
  tombol.disabled = false;
});

// Kembali dari halaman bayar Paymenku: pantau pembayaran, progres audit, lalu tampilkan rapornya.
type StatusPesanan = {
  paid: boolean;
  display: string;
  verdict?: string;
  aktifSampai?: string;
  job?: { status: string; done: number; total: number; reportId?: string; error?: string };
};

const JEDA = 3000;
const BATAS_TUNGGU_BAYAR = 10 * 60 * 1000;

function baca(kunci: string): string {
  try {
    return sessionStorage.getItem(kunci) ?? '';
  } catch {
    return '';
  }
}

function tampil(judul: string, nama: string, ...tambahan: HTMLElement[]): void {
  if (!info) return;
  info.classList.remove('galat');
  const kalimat = document.createElement('p');
  kalimat.className = 'dft-kabar';
  kalimat.textContent = judul;
  info.replaceChildren(kalimat);
  if (nama) {
    const p = document.createElement('p');
    p.className = 'dft-link-dipesan';
    p.textContent = `Agent: ${nama}`;
    info.append(p);
  }
  info.append(...tambahan);
}

// Kotak progres dibuat sekali lalu diperbarui di tempat, supaya animasinya tidak mulai ulang tiap polling.
type KotakProgres = { akar: HTMLElement; judul: HTMLElement; jalur: HTMLElement; isi: HTMLElement; endus: HTMLElement; waktu: HTMLElement };
let kotak: KotakProgres | null = null;
const GERAK_PELAN = typeof matchMedia !== 'undefined' && matchMedia('(prefers-reduced-motion: reduce)').matches;

function buatKotak(): KotakProgres {
  const el = <K extends keyof HTMLElementTagNameMap>(tag: K, kelas: string) => {
    const e = document.createElement(tag);
    e.className = kelas;
    return e;
  };
  const akar = el('div', 'dft-progres');
  const kepalaP = el('p', 'dft-kabar');
  const judul = el('span', '');
  const titik = el('span', 'dft-titik');
  titik.setAttribute('aria-hidden', 'true');
  titik.textContent = '...';
  kepalaP.append(judul, titik);
  const jalur = el('div', 'dft-jalur');
  jalur.setAttribute('role', 'progressbar');
  jalur.setAttribute('aria-valuemin', '0');
  jalur.setAttribute('aria-valuemax', '100');
  const isi = el('div', 'dft-isi');
  jalur.append(isi);
  const kaki = el('div', 'dft-progres-kaki');
  const endus = el('span', 'dft-endus');
  endus.setAttribute('aria-live', 'off');
  const waktu = el('span', 'dft-waktu');
  kaki.append(endus, waktu);
  akar.append(kepalaP, jalur, kaki);
  return { akar, judul, jalur, isi, endus, waktu };
}

function progres(nama: string, job: JobAudit | undefined): void {
  if (!info) return;
  if (!kotak || !info.contains(kotak.akar)) {
    const k = buatKotak();
    kotak = k;
    info.classList.remove('galat');
    const p = document.createElement('p');
    p.className = 'dft-link-dipesan';
    info.replaceChildren(k.akar, p);
    const mulai = Date.now();
    let giliran = 0;
    k.endus.textContent = ENDUSAN[0] ?? '';
    k.waktu.textContent = `${t('Berjalan', 'Elapsed')} 0:00`;
    const jam = window.setInterval(() => {
      if (!info?.contains(k.akar)) {
        window.clearInterval(jam);
        return;
      }
      const lewat = Date.now() - mulai;
      k.waktu.textContent = `${t('Berjalan', 'Elapsed')} ${durasi(lewat)}`;
      const g = Math.floor(lewat / 4500) % ENDUSAN.length;
      if (g !== giliran) {
        giliran = g;
        k.endus.textContent = ENDUSAN[g] ?? '';
        if (!GERAK_PELAN)
          k.endus.animate([{ opacity: 0, transform: 'translateY(.35em)' }, { opacity: 1, transform: 'none' }], { duration: 380, easing: 'ease-out' });
      }
    }, 1000);
  }
  const k = kotak;
  const { judul, persen } = keadaanAudit(job);
  k.judul.textContent = judul;
  const nm = info.querySelector('.dft-link-dipesan');
  if (nm) nm.textContent = nama ? `Agent: ${nama}` : '';
  k.jalur.classList.toggle('tak-tentu', persen === null);
  if (persen === null) {
    k.jalur.removeAttribute('aria-valuenow');
    k.isi.style.removeProperty('width');
  } else {
    k.jalur.setAttribute('aria-valuenow', String(Math.round(persen)));
    // Minimal sedikit terisi supaya terlihat sudah mulai.
    k.isi.style.width = `${Math.max(persen, 4)}%`;
  }
}

const VONIS: Record<string, string> = {
  aman: t('Hasilnya Aman: tidak ditemukan tanda bahaya.', 'Result: Safe. No warning signs found.'),
  'hati-hati': t('Hasilnya Hati-hati: ada tanda mencurigakan, baca rapornya.', 'Result: Caution. Something looks suspicious, read the report.'),
  bahaya: t('Hasilnya Bahaya: jangan percayai agent ini.', 'Result: Danger. Do not trust this agent.'),
  'tidak-bisa-dites': t(
    'Hasilnya Tidak bisa dites: agent berhenti membalas di tengah audit, biasanya karena minta login. Kalau kamu punya akunnya, cek lewat ekstensi Sniff.',
    "Result: Can't be tested. The agent stopped replying mid-audit, usually because it asked for a login. If you have an account, check it with the Sniff extension.",
  ),
};

function sesudahBayar(pesanan: string | null): void {
  // Isian tetap terlihat (link yang dipesan), tapi tidak bisa memicu tagihan baru.
  const l = baca(KUNCI);
  if (link && l) link.value = l;
  link?.setAttribute('readonly', '');
  const lewatUsdc = pesanan?.startsWith('usdc-') ?? false;
  lunasUsdc = lewatUsdc;
  document.querySelector('.dft-permohonan')?.classList.add('lunas');
  for (const el of [email?.closest<HTMLElement>('.dft-isian'), tombol, document.querySelector<HTMLElement>('.dft-cara'), PANEL.usdc])
    if (el) el.style.display = 'none';
  PANEL.qris?.removeAttribute('hidden');
  const p2 = PANEL.qris?.querySelector('p');
  if (p2)
    p2.textContent = lewatUsdc
      ? t('Pembayaran USDC diterima.', 'USDC payment received.')
      : t('Pembayaran diterima. Bukti pembayaran dikirim ke emailmu.', 'Payment received. The receipt was sent to your email.');
  if (info) {
    info.classList.add('dft-pantau');
    tiketAudit(info);
  }
}

async function pantau(pesanan: string, nama: string): Promise<void> {
  const mulai = Date.now();
  for (;;) {
    let s: StatusPesanan | null = null;
    try {
      const r = await fetch(`/api/audit/order/${encodeURIComponent(pesanan)}`, { cache: 'no-store', headers: kepala() });
      if (r.status === 404) {
        kabar(t('Pesanan ini tidak ditemukan. Kalau sudah membayar, hubungi kami dengan bukti pembayarannya.', "This order wasn't found. If you already paid, contact us with your payment receipt."), true);
        return;
      }
      if (r.ok) s = (await r.json()) as StatusPesanan;
    } catch {
      /* jaringan putus sebentar: coba lagi */
    }
    if (s) {
      nama = s.display || nama;
      const job = s.job;
      if (!s.paid) {
        if (Date.now() - mulai > BATAS_TUNGGU_BAYAR) {
          tampil(
            t('Pembayaran belum kami terima. Kalau sudah membayar, muat ulang halaman ini beberapa saat lagi.', "We haven't received the payment yet. If you already paid, reload this page in a moment."),
            nama,
          );
          return;
        }
        tampil(t('Menunggu konfirmasi pembayaran dari Paymenku…', 'Waiting for payment confirmation from Paymenku…'), nama);
      } else if (!job) {
        progres(nama, undefined);
      } else if (job.status === 'selesai' && job.reportId) {
        const a = document.createElement('a');
        a.className = 'tombol dft-tombol';
        a.href = rute(`/r/${encodeURIComponent(job.reportId)}`);
        a.textContent = t('Buka rapor', 'Open report');
        const extra: HTMLElement[] = [];
        const v = s.verdict ? VONIS[s.verdict] : undefined;
        if (v) {
          const p = document.createElement('p');
          p.textContent = v;
          extra.push(p);
        }
        extra.push(a);
        if (s.aktifSampai) {
          const tgl = new Date(s.aktifSampai).toLocaleDateString(EN ? 'en-GB' : 'id-ID', { day: 'numeric', month: 'long', year: 'numeric' });
          const p = document.createElement('p');
          p.textContent = t(
            `Langganan aktif sampai ${tgl}. Perpanjang dari halaman rapor sebelum tanggal itu supaya lencananya tidak kedaluwarsa.`,
            `Subscription active until ${tgl}. Renew from the report page before then so the badge doesn't expire.`,
          );
          extra.push(p);
        }
        if (s.verdict === 'tidak-bisa-dites') {
          const e = document.createElement('a');
          e.className = 'tombol tombol-pelan dft-tombol';
          e.href = rute('/ekstensi');
          e.textContent = t('Pasang ekstensi Sniff', 'Install the Sniff extension');
          extra.push(e);
        }
        tampil(t('Audit mendalam selesai.', 'Deep audit finished.'), nama, ...extra);
        try {
          sessionStorage.removeItem(KUNCI_PESANAN);
        } catch {
          /* abaikan */
        }
        return;
      } else if (job.status === 'gagal') {
        kabar(job.error ?? t('Audit gagal dijalankan. Hubungi kami dengan bukti pembayarannya.', "The audit couldn't run. Contact us with your payment receipt."), true);
        return;
      } else {
        progres(nama, job);
      }
    }
    await new Promise((r) => setTimeout(r, JEDA));
  }
}

if (q.get('bayar') === 'selesai' && info) {
  tahap(3);
  const pesanan = q.get('order') ?? baca(KUNCI_PESANAN);
  sesudahBayar(pesanan);
  const nama = baca(KUNCI);
  if (pesanan) {
    void pantau(pesanan, nama);
  } else {
    tampil(
      t(
        'Terima kasih. Begitu pembayaran terkonfirmasi, audit mendalam langsung berjalan. Dalam 10–15 menit, tempel lagi link agent-nya di beranda untuk membuka rapornya.',
        "Thanks. Once the payment is confirmed, the deep audit starts right away. In 10–15 minutes, paste the agent link on the home page again to open its report.",
      ),
      nama,
    );
  }
}
