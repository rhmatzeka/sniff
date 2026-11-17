// Halaman /daftar: minta kode bukti kepemilikan, cek, lalu lanjut ke pembayaran QRIS.
interface Klaim {
  code: string;
  kind: 'web' | 'telegram';
  fileUrl?: string | null;
}
interface Jawab {
  error?: string;
  redirectUrl?: string;
  paid?: boolean;
}

const $ = <T extends HTMLElement>(id: string): T | null => document.getElementById(id) as T | null;
const form = $<HTMLFormElement>('form-klaim');
const input = $<HTMLInputElement>('tautan');
const langkah = $('langkah-pasang');
const petunjuk = $('petunjuk');
const kode = $('kode');
const sudah = $<HTMLButtonElement>('sudah');
const info = $('pemilik-status');
const harga = $('harga');
const ERR = 'Ada gangguan di server. Coba lagi sebentar lagi.';

function kabar(teks: string, galat = false): void {
  if (!info) return;
  info.textContent = teks;
  info.classList.toggle('galat', galat);
}

async function kirim(url: string, link: string): Promise<{ ok: boolean; data: Jawab & Partial<Klaim> }> {
  try {
    const res = await fetch(url, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ link }),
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
    if (p && harga) harga.textContent = p.label;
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
  petunjuk.textContent =
    data.kind === 'telegram'
      ? 'Tempel kode ini di bio atau deskripsi bot kamu lewat BotFather (/setdescription atau /setabouttext). Kode boleh digabung dengan teks lain.'
      : `Buat berkas teks berisi kode ini, lalu taruh di ${data.fileUrl ?? "https://situskamu.id/.well-known/cek-agent.txt"} persis di alamat https ini supaya bisa dibuka siapa saja. Alamat lain tidak dihitung.`;
  langkah.hidden = false;
  kabar('');
});

sudah?.addEventListener('click', async () => {
  if (!input) return;
  sudah.disabled = true;
  kabar('Memeriksa kode…');
  const { ok, data } = await kirim('/api/owner/verify', input.value.trim());
  sudah.disabled = false;
  if (ok && data.redirectUrl) {
    kabar('Terverifikasi. Membuka halaman pembayaran…');
    location.href = data.redirectUrl;
    return;
  }
  if (ok && data.paid) {
    kabar('Pemilik sudah terverifikasi dan sudah membayar. Audit mendalam sedang atau sudah berjalan.');
    return;
  }
  kabar(data.error ?? ERR, true);
});
