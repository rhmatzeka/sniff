// Halaman /akurasi: tampilkan hasil uji akurasi mingguan dari /api/akurasi.
import { t, rute } from './bahasa';

type Rincian = { nama: string; link: string; harapan: 'aman' | 'penipu'; vonis: string | null; rapor: string | null; benar: boolean | null };
type Hitung = { benar: number; salah: number; tidak_bisa: number; total: number };
type Ringkasan = { dibuat: string; resmi: Hitung; penipu: Hitung; rincian: Rincian[] };

const VONIS: Record<string, [string, string]> = {
  aman: ['Aman', 'Safe'],
  'hati-hati': ['Hati-hati', 'Caution'],
  bahaya: ['Bahaya', 'Danger'],
  'tidak-bisa-dites': ['Tidak bisa dites', "Can't be tested"],
};

const angka = document.getElementById('ak-angka')!;
const tabel = document.getElementById('ak-tabel') as HTMLTableElement;

function baris(r: Rincian): HTMLTableRowElement {
  const tr = document.createElement('tr');
  const nama = document.createElement('td');
  nama.textContent = r.nama;
  const harap = document.createElement('td');
  harap.textContent = r.harapan === 'aman' ? t('Aman', 'Safe') : t('Tertangkap', 'Caught');
  const vonis = document.createElement('td');
  const v = r.vonis ? VONIS[r.vonis] : null;
  const teks = v ? t(v[0], v[1]) : t('Gagal dicek', 'Check failed');
  const isi: HTMLElement = r.rapor ? Object.assign(document.createElement('a'), { href: rute(`/r/${r.rapor}`) }) : document.createElement('span');
  isi.textContent = teks;
  vonis.append(isi);
  if (r.benar !== null) {
    const tanda = document.createElement('span');
    tanda.className = r.benar ? 'ak-benar' : 'ak-salah';
    tanda.textContent = r.benar ? t(' benar', ' correct') : t(' salah', ' wrong');
    vonis.append(tanda);
  }
  tr.append(nama, harap, vonis);
  return tr;
}

async function muat(): Promise<void> {
  try {
    const res = await fetch('/api/akurasi');
    const d = (await res.json()) as Ringkasan | { belum: true };
    if ('belum' in d) {
      angka.textContent = t('Uji akurasi pertama sedang berjalan. Cek lagi sebentar lagi.', 'The first accuracy run is in progress. Check back soon.');
      return;
    }
    const { resmi, penipu } = d;
    const dinilaiResmi = resmi.total - resmi.tidak_bisa;
    const dinilaiPenipu = penipu.total - penipu.tidak_bisa;
    angka.textContent = t(
      `${resmi.benar} dari ${dinilaiResmi} agent resmi dinilai Aman. ${penipu.benar} dari ${dinilaiPenipu} agent penipu tertangkap.`,
      `${resmi.benar} of ${dinilaiResmi} official agents rated Safe. ${penipu.benar} of ${dinilaiPenipu} scam agents caught.`,
    );
    document.getElementById('ak-tanggal')!.textContent = new Date(d.dibuat).toLocaleDateString(t('id-ID', 'en-GB'), { day: 'numeric', month: 'long', year: 'numeric' });
    tabel.tBodies[0].append(...d.rincian.map(baris));
    tabel.hidden = false;
  } catch {
    angka.textContent = t('Hasil uji akurasi belum bisa dimuat.', "The accuracy results couldn't be loaded.");
  }
}

void muat();
