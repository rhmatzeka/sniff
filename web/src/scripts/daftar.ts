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
    const data = (await res.json().catch(() => ({}))) as { redirectUrl?: string; error?: string; needEmail?: boolean };
    if (res.ok && data.redirectUrl) {
      try {
        sessionStorage.setItem(KUNCI, l);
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

// Kembali dari halaman bayar Paymenku.
if (new URLSearchParams(location.search).get('bayar') === 'selesai' && info) {
  tahap(3);
  let l = '';
  try {
    l = sessionStorage.getItem(KUNCI) ?? '';
  } catch {
    /* abaikan */
  }
  info.replaceChildren(
    'Terima kasih. Begitu pembayaran terkonfirmasi, audit mendalam langsung berjalan. Dalam beberapa menit, tempel lagi link agent-nya di beranda untuk membuka rapornya.',
  );
  if (l) {
    const p = document.createElement('p');
    p.className = 'dft-link-dipesan';
    p.textContent = l;
    info.append(p);
  }
}
