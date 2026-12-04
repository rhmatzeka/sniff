// Halaman /daftar: pesan audit mendalam untuk agent apa saja, lalu bayar QRIS di Paymenku.
export {};

const form = document.getElementById('form-audit') as HTMLFormElement | null;
const alur = document.querySelector<HTMLElement>('.dft-permohonan');
const link = document.getElementById('tautan') as HTMLInputElement | null;
const email = document.getElementById('email') as HTMLInputElement | null;
const tombol = document.getElementById('bayar') as HTMLButtonElement | null;
const info = document.getElementById('dft-status');
const ERR = 'Ada gangguan di server. Coba lagi sebentar lagi.';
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
    for (const el of document.querySelectorAll('#harga, .dft-harga-teks')) el.textContent = p.label;
  })
  .catch(() => {});

link?.addEventListener('input', () => tahap(link.value.trim() ? 2 : 1));

form?.addEventListener('submit', async (e) => {
  e.preventDefault();
  if (!link || !email || !tombol) return;
  const l = link.value.trim();
  if (!l) {
    kabar('Tempel dulu link agent yang mau diaudit.', true);
    link.focus();
    return;
  }
  if (!email.value.trim()) {
    kabar('Isi email untuk bukti pembayaran.', true);
    email.focus();
    return;
  }
  tombol.disabled = true;
  kabar('Membuat tagihan QRIS…');
  try {
    const res = await fetch('/api/audit/order', {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ link: l, email: email.value.trim() }),
    });
    const data = (await res.json().catch(() => ({}))) as {
      redirectUrl?: string;
      orderId?: string;
      error?: string;
      needEmail?: boolean;
    };
    if (res.ok && data.redirectUrl) {
      try {
        sessionStorage.setItem(KUNCI, l);
        if (data.orderId) sessionStorage.setItem(KUNCI_PESANAN, data.orderId);
      } catch {
        /* mode privat: abaikan */
      }
      kabar('Membuka halaman pembayaran…');
      location.href = data.redirectUrl;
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

function tampil(judul: string, nama: string, tambahan?: HTMLElement): void {
  if (!info) return;
  info.classList.remove('galat');
  const kalimat = document.createElement('p');
  kalimat.textContent = judul;
  info.replaceChildren(kalimat);
  if (nama) {
    const p = document.createElement('p');
    p.className = 'dft-link-dipesan';
    p.textContent = nama;
    info.append(p);
  }
  if (tambahan) info.append(tambahan);
}

async function pantau(pesanan: string, nama: string): Promise<void> {
  const mulai = Date.now();
  for (;;) {
    let s: StatusPesanan | null = null;
    try {
      const r = await fetch(`/api/audit/order/${encodeURIComponent(pesanan)}`, { cache: 'no-store' });
      if (r.status === 404) {
        kabar('Pesanan ini tidak ditemukan. Kalau sudah membayar, hubungi kami dengan bukti pembayarannya.', true);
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
            'Pembayaran belum kami terima. Kalau sudah membayar, muat ulang halaman ini beberapa saat lagi.',
            nama,
          );
          return;
        }
        tampil('Menunggu konfirmasi pembayaran dari Paymenku…', nama);
      } else if (!job) {
        tampil('Pembayaran diterima. Audit mendalam sedang disiapkan…', nama);
      } else if (job.status === 'selesai' && job.reportId) {
        const a = document.createElement('a');
        a.className = 'tombol dft-tombol';
        a.href = `/r/${encodeURIComponent(job.reportId)}`;
        a.textContent = 'Buka rapor';
        tampil('Audit mendalam selesai.', nama, a);
        try {
          sessionStorage.removeItem(KUNCI_PESANAN);
        } catch {
          /* abaikan */
        }
        return;
      } else if (job.status === 'gagal') {
        kabar(job.error ?? 'Audit gagal dijalankan. Hubungi kami dengan bukti pembayarannya.', true);
        return;
      } else if (job.total > 0) {
        tampil(`Audit mendalam berjalan: tes ${job.done} dari ${job.total}.`, nama);
      } else {
        tampil('Pembayaran diterima. Audit mendalam masuk antrean…', nama);
      }
    }
    await new Promise((r) => setTimeout(r, JEDA));
  }
}

const q = new URLSearchParams(location.search);
if (q.get('bayar') === 'selesai' && info) {
  tahap(3);
  const pesanan = q.get('order') ?? baca(KUNCI_PESANAN);
  const nama = baca(KUNCI);
  if (pesanan) {
    void pantau(pesanan, nama);
  } else {
    tampil(
      'Terima kasih. Begitu pembayaran terkonfirmasi, audit mendalam langsung berjalan. Dalam beberapa menit, tempel lagi link agent-nya di beranda untuk membuka rapornya.',
      nama,
    );
  }
}
