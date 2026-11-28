// Halaman admin: daftar laporan yang ditandai dan tombol Turunkan rapor.
interface Flag {
  reportId: string;
  reason: string;
  createdAt: string;
}

const form = document.getElementById('admin-form') as HTMLFormElement | null;
const daftar = document.getElementById('admin-daftar');
const info = document.getElementById('admin-status');

async function muat(key: string): Promise<void> {
  if (!daftar || !info) return;
  const res = await fetch(`/api/admin/flags?key=${encodeURIComponent(key)}`);
  if (!res.ok) {
    info.textContent = 'Kunci salah atau admin belum aktif.';
    daftar.replaceChildren();
    return;
  }
  const flags = (await res.json()) as Flag[];
  info.textContent = flags.length ? `${flags.length} laporan.` : 'Belum ada laporan.';
  daftar.replaceChildren(
    ...flags.map((f) => {
      const li = document.createElement('li');
      const a = document.createElement('a');
      a.href = `/r/${encodeURIComponent(f.reportId)}`;
      a.textContent = f.reportId;
      const t = document.createElement('p');
      t.textContent = `${f.createdAt}: ${f.reason}`;
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'tombol tombol-pelan';
      b.textContent = 'Turunkan rapor';
      b.addEventListener('click', async () => {
        const r = await fetch(`/api/admin/reports/${encodeURIComponent(f.reportId)}/hide?key=${encodeURIComponent(key)}`, {
          method: 'POST',
        });
        b.textContent = r.ok ? 'Sudah diturunkan' : 'Gagal';
        b.disabled = r.ok;
      });
      li.append(a, t, b);
      return li;
    }),
  );
}

const KUNCI_PEMILIK = 'cek-pemilik';
const pemilik = document.getElementById('admin-pemilik');
const pTombol = document.getElementById('pemilik-tombol') as HTMLButtonElement | null;
const pStatus = document.getElementById('pemilik-status');

function tampilPemilik(): void {
  if (!pTombol || !pStatus) return;
  const aktif = localStorage.getItem(KUNCI_PEMILIK) !== null;
  pTombol.textContent = aktif ? 'Matikan di browser ini' : 'Aktifkan di browser ini';
  pStatus.textContent = aktif ? 'Mode pemilik AKTIF di browser ini.' : 'Mode pemilik mati.';
}

async function kunciPemilikBenar(key: string): Promise<boolean> {
  const r = await fetch('/api/admin/pemilik', { headers: { 'x-cek-pratinjau': key } });
  return r.ok;
}

form?.addEventListener('submit', (e) => {
  e.preventDefault();
  const key = form.querySelector<HTMLInputElement>('input')?.value ?? '';
  void muat(key);
  void kunciPemilikBenar(key).then((ok) => {
    if (!pemilik || !pTombol) return;
    pemilik.hidden = !ok;
    tampilPemilik();
    pTombol.onclick = () => {
      if (localStorage.getItem(KUNCI_PEMILIK) !== null) localStorage.removeItem(KUNCI_PEMILIK);
      else localStorage.setItem(KUNCI_PEMILIK, key);
      tampilPemilik();
    };
  });
});
