// Beranda: kirim link ke /api/check lalu ikuti progres lewat SSE.
// Halaman rapor: tombol Bagikan dan form Laporkan. Tanpa dependensi.

interface Progress {
  status: 'antre' | 'jalan' | 'selesai' | 'gagal';
  done: number;
  total: number;
  reportId?: string;
  error?: string;
}

import { t, rute, kepala } from './bahasa';
import { KartuEndus } from './endus';

const ERR_UMUM = t('Ada gangguan di server. Coba lagi sebentar lagi.', 'Something went wrong on our server. Please try again shortly.');
const go = (id: string): void => {
  location.href = rute(`/r/${encodeURIComponent(id)}`);
};

function lacak(jobId: string, status: HTMLElement, kartu: KartuEndus, selesai: () => void): void {
  const es = new EventSource(`/api/jobs/${encodeURIComponent(jobId)}/events${kepala()['x-bahasa'] ? '?bahasa=en' : ''}`);
  let tampil = 0;
  es.addEventListener('progress', (ev) => {
    const p = JSON.parse((ev as MessageEvent<string>).data) as Progress;
    if (p.status === 'gagal') {
      es.close();
      kartu.hapus();
      status.textContent = p.error ?? ERR_UMUM;
      status.classList.add('galat');
      selesai();
      return;
    }
    if (p.status === 'selesai' && p.reportId) {
      es.close();
      kartu.selesai();
      status.textContent = t('Rapor siap. Membuka…', 'Report ready. Opening…');
      const id = p.reportId;
      // Sebentar saja, supaya centang terakhir dan bilah penuh sempat terlihat.
      setTimeout(() => go(id), 700);
      return;
    }
    kartu.ubah(p.status === 'antre' ? 'antre' : 'jalan', p.done, p.total);
    // Pembaca layar cukup diberi tahu sekali per langkah, bukan tiap detik.
    if (p.done !== tampil) {
      tampil = p.done;
      status.textContent = t(`Pengecekan berjalan, langkah ${p.done} dari ${p.total || 7}.`, `Check running, step ${p.done} of ${p.total || 7}.`);
    }
  });
  es.onerror = () => {
    // EventSource menyambung ulang sendiri; hanya beri tahu kalau koneksi benar-benar putus.
    if (es.readyState === EventSource.CLOSED) {
      kartu.hapus();
      status.textContent = ERR_UMUM;
      status.classList.add('galat');
      selesai();
    }
  };
}

async function kirim(form: HTMLFormElement): Promise<void> {
  const input = form.querySelector<HTMLInputElement>('input[name=link]');
  const tombol = form.querySelector<HTMLButtonElement>('button[type=submit]');
  const wadah = form.parentElement;
  const status = wadah?.querySelector<HTMLElement>('.status');
  if (!input || !tombol || !status || !wadah) return;
  const link = input.value.trim();
  if (!link) {
    status.textContent = t('Tempel dulu link yang mau dicek.', 'Paste the link you want to check first.');
    status.classList.add('galat');
    input.focus();
    return;
  }
  tombol.disabled = true;
  tombol.classList.add('sibuk');
  status.classList.remove('galat');
  status.textContent = t('Memeriksa link…', 'Checking the link…');
  const kartu = new KartuEndus(wadah);
  const buka = (): void => {
    tombol.disabled = false;
    tombol.classList.remove('sibuk');
  };
  try {
    const kunci = localStorage.getItem(KUNCI_PEMILIK);
    const headers: Record<string, string> = kepala({ 'content-type': 'application/json' });
    if (kunci) headers['x-cek-pratinjau'] = kunci;
    const baru = wadah?.querySelector<HTMLInputElement>('.pemilik-ulang input')?.checked ?? false;
    const res = await fetch('/api/check', {
      method: 'POST',
      headers,
      body: JSON.stringify({ link, baru }),
    });
    const data = (await res.json()) as { reportId?: string; jobId?: string; error?: string };
    if (!res.ok) {
      kartu.hapus();
      status.textContent = data.error ?? ERR_UMUM;
      status.classList.add('galat');
      buka();
    } else if (data.reportId) {
      // Rapor < 24 jam sudah ada: langsung dibuka.
      kartu.selesai();
      go(data.reportId);
    } else if (data.jobId) {
      status.textContent = t('Sedang ngobrol dengan agent…', 'Chatting with the agent…');
      lacak(data.jobId, status, kartu, buka);
    }
  } catch {
    kartu.hapus();
    status.textContent = ERR_UMUM;
    status.classList.add('galat');
    buka();
  }
}

// Tombol contoh: isi kotak cek terdekat dengan link contoh.
for (const b of document.querySelectorAll<HTMLButtonElement>('[data-contoh]')) {
  b.addEventListener('click', () => {
    const wadah = b.closest('.pmb-judul, .ak-putih, section, main');
    const input = wadah?.querySelector<HTMLInputElement>('.cek-form input[name=link]');
    if (!input) return;
    input.value = b.dataset['contoh'] ?? '';
    input.focus();
  });
}

// Mode pemilik (diaktifkan di /admin): tanpa batas harian + pilihan cek ulang.
const KUNCI_PEMILIK = 'cek-pemilik';
const modePemilik = ((): boolean => {
  try {
    return localStorage.getItem(KUNCI_PEMILIK) !== null;
  } catch {
    return false;
  }
})();

for (const form of document.querySelectorAll<HTMLFormElement>('.cek-form')) {
  if (modePemilik) {
    const label = document.createElement('label');
    label.className = 'pemilik-ulang';
    const cb = document.createElement('input');
    cb.type = 'checkbox';
    label.append(cb, t(' Mode pemilik: cek ulang walau sudah ada rapor < 24 jam', ' Owner mode: recheck even if a report < 24 hours old exists'));
    form.after(label);
  }
  form.addEventListener('submit', (e) => {
    e.preventDefault();
    void kirim(form);
  });
}

const bagikan = document.getElementById('bagikan');
bagikan?.addEventListener('click', async () => {
  const label = bagikan.querySelector('span');
  const data = { title: bagikan.dataset['judul'] ?? document.title, url: location.href };
  try {
    if (navigator.share) {
      await navigator.share(data);
    } else {
      await navigator.clipboard.writeText(data.url);
      if (label) label.textContent = t('Link disalin', 'Link copied');
    }
  } catch {
    /* dibatalkan pengguna */
  }
});

const lapor = document.getElementById('form-lapor') as HTMLFormElement | null;
lapor?.addEventListener('submit', async (e) => {
  e.preventDefault();
  const id = document.querySelector<HTMLElement>('.rapor')?.dataset['id'];
  const alasan = lapor.querySelector<HTMLTextAreaElement>('textarea');
  const info = document.getElementById('lapor-status');
  if (!id || !alasan || !info) return;
  try {
    const res = await fetch(`/api/reports/${encodeURIComponent(id)}/flag`, {
      method: 'POST',
      headers: kepala({ 'content-type': 'application/json' }),
      body: JSON.stringify({ reason: alasan.value }),
    });
    if (res.ok) {
      info.textContent = t('Terima kasih, laporanmu sudah masuk.', 'Thanks, your report has been received.');
      alasan.value = '';
    } else {
      const d = (await res.json()) as { error?: string };
      info.textContent = d.error ?? ERR_UMUM;
    }
  } catch {
    info.textContent = ERR_UMUM;
  }
});
