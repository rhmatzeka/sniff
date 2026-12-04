// Halaman /daftar: minta kode bukti kepemilikan, cek, lalu lanjut ke pembayaran QRIS.
interface Klaim {
  code: string;
  kind: 'web';
  fileUrl?: string | null;
}
interface Jawab {
  error?: string;
  redirectUrl?: string;
  paid?: boolean;
  needEmail?: boolean;
}

const $ = <T extends HTMLElement>(id: string): T | null => document.getElementById(id) as T | null;
const form = $<HTMLFormElement>('form-klaim');
const input = $<HTMLInputElement>('tautan');
const langkah = $('langkah-pasang');
const petunjuk = $('petunjuk');
const kode = $('kode');
const alamat = $('alamat-berkas');
const sudah = $<HTMLButtonElement>('sudah');
const info = $('pemilik-status');
const harga = $('harga');
const email = $<HTMLInputElement>('email');
const bayar = $('langkah-bayar');
const alur = document.querySelector<HTMLElement>('.dft-permohonan');
const tahap = (n: number): void => {
  if (alur) alur.dataset['tahap'] = String(n);
};
const ERR = 'Ada gangguan di server. Coba lagi sebentar lagi.';

function kabar(teks: string, galat = false): void {
  if (!info) return;
  info.textContent = teks;
  info.classList.toggle('galat', galat);
}

async function kirim(
  url: string,
  link: string,
  tambahan: Record<string, string> = {},
): Promise<{ ok: boolean; data: Jawab & Partial<Klaim> }> {
  try {
    const res = await fetch(url, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ link, ...tambahan }),
    });
    const data = (await res.json().catch(() => ({}))) as Jawab & Partial<Klaim>;
    return { ok: res.ok, data };
  } catch {
    return { ok: false, data: { error: ERR } };
  }
}

fetch('/api/owner/price')
  .then((r) => (r.ok ? (r.json() as Promise<{ label: string }>) : null))
  .then((p) => {
    if (!p) return;
    if (harga) harga.textContent = p.label;
    for (const el of document.querySelectorAll('.dft-harga-teks')) el.textContent = p.label;
  })
  .catch(() => {});

form?.addEventListener('submit', async (e) => {
  e.preventDefault();
  if (!input || !langkah || !petunjuk || !kode) return;
  kabar('Membuat kode…');
  const { ok, data } = await kirim('/api/owner/claim', input.value.trim());
  if (!ok || !data.code) {
    kabar(data.error ?? ERR, true);
    return;
  }
  kode.textContent = data.code;
  petunjuk.textContent = 'Langkah 2: buktikan kamu pemilik agent ini. Ini kode kamu:';
  if (alamat) alamat.textContent = data.fileUrl ?? 'https://situskamu.id/.well-known/cek-agent.txt';
  langkah.hidden = false;
  if (bayar) bayar.hidden = false;
  tahap(2);
  kabar('');
});

sudah?.addEventListener('click', async () => {
  if (!input) return;
  sudah.disabled = true;
  kabar('Memeriksa kode…');
  const { ok, data } = await kirim('/api/owner/verify', input.value.trim(), { email: email?.value.trim() ?? '' });
  sudah.disabled = false;
  if (ok && data.redirectUrl) {
    tahap(3);
    kabar('Terverifikasi. Membuka halaman pembayaran…');
    location.href = data.redirectUrl;
    return;
  }
  if (ok && data.paid) {
    tahap(4);
    kabar('Pemilik sudah terverifikasi dan sudah membayar. Audit mendalam sedang atau sudah berjalan.');
    return;
  }
  if (data.needEmail) email?.focus();
  kabar(data.error ?? ERR, true);
});

// Kembali dari halaman bayar Paymenku.
if (new URLSearchParams(location.search).get('bayar') === 'selesai') {
  tahap(4);
  kabar('Terima kasih. Begitu pembayaran terkonfirmasi, audit mendalam langsung berjalan dan rapornya muncul di halaman rapor agent kamu.');
}
