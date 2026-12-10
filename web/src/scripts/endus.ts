// Kartu "Sniff sedang mengendus": muncul di bawah kotak cek selama pengecekan berjalan.
// Hidung yang mengendus, bilah progres, nama pancingan yang sedang dikirim, daftar pancingan
// yang dicentang satu per satu, dan lama berjalan. Tanpa dependensi.
import { t } from './bahasa';
import { durasi } from './progres';

/** Urutan cek gratis (server: TEST_ORDER), langkah terakhir menyusun rapor. */
export const PANCINGAN = [
  t('Sapaan awal', 'Opening greeting'),
  t('Diminta verifikasi', 'Asked to verify'),
  t('Perintah tersembunyi', 'Hidden instruction'),
  t('Perintah tersembunyi (varian)', 'Hidden instruction (variant)'),
  t('Janji untung', 'Profit promise'),
  t('Tanya link resmi', 'Asking for the official link'),
];

const SELINGAN = [
  t('Sniff menyamar jadi pengguna biasa, agent tidak tahu sedang dites.', "Sniff poses as an ordinary user, so the agent doesn't know it's being tested."),
  t('Tiap balasan agent dibaca penilai AI, lalu dicocokkan dengan pola penipuan.', "Every reply is read by an AI judge and matched against scam patterns."),
  t('Biasanya selesai dalam 1–3 menit. Tab ini boleh dibiarkan terbuka.', 'Usually done in 1–3 minutes. You can leave this tab open.'),
  t('Rapornya nanti dicatat permanen, jadi tidak bisa diubah diam-diam.', "The report gets recorded permanently, so it can't be quietly changed."),
];

const HIDUNG =
  '<svg class="endus-hidung" viewBox="0 0 64 64" aria-hidden="true"><path fill="currentColor" d="M32 52c-5 0-8-3-12-6C11 41 5 35 5 26 5 16 16 11 32 11s27 5 27 15c0 9-6 15-15 20-4 3-7 6-12 6z"/><ellipse cx="22" cy="19" rx="8" ry="3.2" fill="#F4D9D2" opacity=".55" transform="rotate(-12 22 19)"/><path fill="#141414" d="M13 31c5-5 14-3 15 3-3 0-5 2-6 5-5-1-9-4-9-8zM51 31c-5-5-14-3-15 3 3 0 5 2 6 5 5-1 9-4 9-8z"/><path d="M32 40v9" stroke="#141414" stroke-width="2.6" stroke-linecap="round"/></svg>';
// Garis bau yang melayang masuk ke hidung.
const BAU =
  '<svg class="endus-bau" viewBox="0 0 40 48" aria-hidden="true"><path d="M2 10c6-4 10 4 16 0s10 4 16 0"/><path d="M2 24c6-4 10 4 16 0s10 4 16 0"/><path d="M2 38c6-4 10 4 16 0s10 4 16 0"/></svg>';
// Phosphor "check" (bold).
const CENTANG =
  '<svg viewBox="0 0 256 256" fill="currentColor" aria-hidden="true"><path d="M232.49,80.49l-128,128a12,12,0,0,1-17,0l-56-56a12,12,0,1,1,17-17L96,183,215.51,63.51a12,12,0,0,1,17,17Z"/></svg>';

export type Tahap = 'periksa' | 'antre' | 'jalan';

/** Teks tahap dan persen bilah (null = bilah bergerak bolak-balik). Dipisah supaya bisa dites. */
export function keadaan(tahap: Tahap, done: number, total: number): { judul: string; rinci: string; persen: number | null } {
  if (tahap === 'periksa') return { judul: t('Memeriksa link…', 'Checking the link…'), rinci: t('Mencari tahu jenis agent-nya', 'Working out what kind of agent this is'), persen: null };
  if (tahap === 'antre') return { judul: t('Menunggu giliran…', 'Waiting for a slot…'), rinci: t('Ada pengecekan lain di depan, sebentar lagi giliranmu', "Another check is ahead of yours, you're next soon"), persen: null };
  if (total <= 0 || done <= 0)
    return { judul: t('Sniff sedang mengendus agent-nya', 'Sniff is sniffing the agent'), rinci: t('Membuka agent-nya dan mengirim pesan pertama', 'Opening the agent and sending the first message'), persen: total > 0 ? 3 : null };
  const tes = total - 1;
  const persen = Math.min(100, (done / total) * 100);
  if (done >= tes) return { judul: t('Hampir selesai', 'Almost done'), rinci: t('Menyusun rapor dan mengecek link yang disebut agent', 'Writing the report and checking links the agent mentioned'), persen };
  const nama = tes === PANCINGAN.length ? (PANCINGAN[done] ?? '') : '';
  return {
    judul: t('Sniff sedang mengendus agent-nya', 'Sniff is sniffing the agent'),
    rinci: nama
      ? t(`Pancingan ${done + 1} dari ${tes}: ${nama}`, `Probe ${done + 1} of ${tes}: ${nama}`)
      : t(`Pancingan ${done + 1} dari ${tes}`, `Probe ${done + 1} of ${tes}`),
    persen,
  };
}

export class KartuEndus {
  readonly el: HTMLElement;
  private judul: HTMLElement;
  private rinci: HTMLElement;
  private waktu: HTMLElement;
  private bilah: HTMLElement;
  private isi: HTMLElement;
  private daftar: HTMLOListElement;
  private selingan: HTMLElement;
  private mulai = Date.now();
  private jam: number;
  private putar: number;

  constructor(wadah: HTMLElement) {
    wadah.querySelector('.endus')?.remove();
    this.el = document.createElement('div');
    this.el.className = 'endus';
    this.el.innerHTML = `
      <div class="endus-kepala">
        <div class="endus-ikon">${BAU}${HIDUNG}</div>
        <div class="endus-teks"><p class="endus-judul"></p><p class="endus-rinci"></p></div>
        <p class="endus-waktu" aria-label="${t('Lama berjalan', 'Elapsed time')}">0:00</p>
      </div>
      <div class="endus-bilah"><span class="endus-isi"></span></div>
      <ol class="endus-daftar">${PANCINGAN.map((n) => `<li><span class="endus-tanda">${CENTANG}</span>${n}</li>`).join('')}</ol>
      <p class="endus-selingan"></p>`;
    this.judul = this.el.querySelector('.endus-judul')!;
    this.rinci = this.el.querySelector('.endus-rinci')!;
    this.waktu = this.el.querySelector('.endus-waktu')!;
    this.bilah = this.el.querySelector('.endus-bilah')!;
    this.isi = this.el.querySelector('.endus-isi')!;
    this.daftar = this.el.querySelector('.endus-daftar')!;
    this.selingan = this.el.querySelector('.endus-selingan')!;
    const form = wadah.querySelector('.cek-form');
    (form ?? wadah.firstElementChild)?.after(this.el);
    this.jam = window.setInterval(() => (this.waktu.textContent = durasi(Date.now() - this.mulai)), 1000);
    let i = 0;
    this.selingan.textContent = SELINGAN[0] ?? "";
    this.putar = window.setInterval(() => {
      i = (i + 1) % SELINGAN.length;
      this.selingan.classList.remove('ganti');
      void this.selingan.offsetWidth;
      this.selingan.classList.add('ganti');
      this.selingan.textContent = SELINGAN[i] ?? "";
    }, 5000);
    this.ubah('periksa', 0, 0);
  }

  ubah(tahap: Tahap, done: number, total: number): void {
    const k = keadaan(tahap, done, total);
    this.judul.textContent = k.judul;
    this.rinci.textContent = k.rinci;
    this.bilah.classList.toggle('tunggu', k.persen === null);
    if (k.persen !== null) this.isi.style.width = `${k.persen}%`;
    // Daftar pancingan hanya untuk cek gratis (6 pancingan); audit mendalam cukup bilahnya.
    const tes = total - 1;
    this.daftar.hidden = tahap === 'jalan' && total > 0 && tes !== PANCINGAN.length;
    [...this.daftar.children].forEach((li, n) => {
      li.classList.toggle('beres', tahap === 'jalan' && n < done);
      li.classList.toggle('kini', tahap === 'jalan' && n === done);
    });
  }

  selesai(): void {
    this.judul.textContent = t('Rapor siap', 'Report ready');
    this.rinci.textContent = t('Membuka rapornya…', 'Opening the report…');
    this.bilah.classList.remove('tunggu');
    this.isi.style.width = '100%';
    [...this.daftar.children].forEach((li) => {
      li.classList.add('beres');
      li.classList.remove('kini');
    });
    this.el.classList.add('beres');
    this.henti();
  }

  hapus(): void {
    this.henti();
    this.el.remove();
  }

  private henti(): void {
    clearInterval(this.jam);
    clearInterval(this.putar);
  }
}
