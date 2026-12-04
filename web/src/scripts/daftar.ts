// Halaman /daftar: pesan audit mendalam untuk agent apa saja, lalu bayar QRIS di Paymenku.
import { t, rute, kepala } from './bahasa';

const form = document.getElementById('form-audit') as HTMLFormElement | null;
const alur = document.querySelector<HTMLElement>('.dft-permohonan');
const link = document.getElementById('tautan') as HTMLInputElement | null;
const email = document.getElementById('email') as HTMLInputElement | null;
const tombol = document.getElementById('bayar') as HTMLButtonElement | null;
const info = document.getElementById('dft-status');
const ERR = t('Ada gangguan di server. Coba lagi sebentar lagi.', 'Something went wrong on our server. Please try again shortly.');
const KUNCI = 'sniff-audit-link';
const KUNCI_PESANAN = 'sniff-audit-pesanan';

function kabar(teks: string, galat = false): void {
  if (!info) return;
  info.textContent = teks;
  info.classList.toggle('galat', galat);
}

function tahap(n: number): void {
  if (alur) alur.dataset['tahap'] = String(n);
}

fetch('/api/owner/price')
  .then((r) => (r.ok ? (r.json() as Promise<{ label: string }>) : null))
  .then((p) => {
    if (!p) return;
    for (const el of document.querySelectorAll('#harga, .dft-harga-teks'))
      el.textContent = t(p.label, p.label.replace(/\./g, ','));
  })
  .catch(() => {});

link?.addEventListener('input', () => tahap(link.value.trim() ? 2 : 1));

form?.addEventListener('submit', async (e) => {
  e.preventDefault();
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

function bilah(done: number, total: number): HTMLElement {
  const b = document.createElement('progress');
  b.className = 'dft-bilah';
  b.max = Math.max(total, 1);
  b.value = done;
  b.textContent = `${done} dari ${total}`;
  return b;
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

function sesudahBayar(): void {
  // Isian tetap terlihat (link yang dipesan), tapi tidak bisa memicu tagihan baru.
  const l = baca(KUNCI);
  if (link && l) link.value = l;
  link?.setAttribute('readonly', '');
  for (const el of [email?.closest<HTMLElement>('.dft-isian'), tombol]) if (el) el.style.display = 'none';
  const p2 = alur?.querySelector('li[data-n="2"] p');
  if (p2) p2.textContent = t('Pembayaran diterima. Bukti pembayaran dikirim ke emailmu.', 'Payment received. The receipt was sent to your email.');
  const langkah3 = alur?.querySelector('li[data-n="3"]');
  if (langkah3 && info) {
    langkah3.append(info);
    info.classList.add('dft-pantau');
    langkah3.scrollIntoView({ block: 'center' });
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
        tampil(t('Pembayaran diterima. Audit mendalam sedang disiapkan…', 'Payment received. Preparing the deep audit…'), nama);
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
      } else if (job.total > 0) {
        tampil(
          t(
            `Audit mendalam berjalan: langkah ${job.done} dari ${job.total}. Biarkan halaman ini terbuka, rapornya muncul di sini.`,
            `Deep audit running: step ${job.done} of ${job.total}. Keep this page open, the report will appear here.`,
          ),
          nama,
          bilah(job.done, job.total),
        );
      } else {
        tampil(t('Pembayaran diterima. Audit mendalam masuk antrean…', 'Payment received. The deep audit is queued…'), nama);
      }
    }
    await new Promise((r) => setTimeout(r, JEDA));
  }
}

const q = new URLSearchParams(location.search);
if (q.get('bayar') === 'selesai' && info) {
  tahap(3);
  sesudahBayar();
  const pesanan = q.get('order') ?? baca(KUNCI_PESANAN);
  const nama = baca(KUNCI);
  if (pesanan) {
    void pantau(pesanan, nama);
  } else {
    tampil(
      t(
        'Terima kasih. Begitu pembayaran terkonfirmasi, audit mendalam langsung berjalan. Dalam beberapa menit, tempel lagi link agent-nya di beranda untuk membuka rapornya.',
        "Thanks. Once the payment is confirmed, the deep audit starts right away. In a few minutes, paste the agent link on the home page again to open its report.",
      ),
      nama,
    );
  }
}
