// Kotak progres audit mendalam di /daftar: teks tahap, persen, lama berjalan.
import { t } from './bahasa';

export type JobAudit = { status: string; done: number; total: number };

/** Judul tahap dan persen bilah (null = belum tahu jumlah langkah, bilah bergerak bolak-balik). */
export function keadaanAudit(job: JobAudit | undefined): { judul: string; persen: number | null } {
  if (!job) return { judul: t('Pembayaran diterima. Audit mendalam sedang disiapkan', 'Payment received. Preparing the deep audit'), persen: null };
  if (job.status === 'antre')
    return { judul: t('Pembayaran diterima. Audit masuk antrean, sebentar lagi giliranmu', 'Payment received. The audit is in the queue, your turn is coming'), persen: null };
  if (job.total <= 0)
    return { judul: t('Sniff sedang membuka agent-nya', 'Sniff is opening the agent'), persen: null };
  return {
    judul: t(`Audit mendalam berjalan: langkah ${job.done} dari ${job.total}`, `Deep audit running: step ${job.done} of ${job.total}`),
    persen: Math.min(100, (job.done / job.total) * 100),
  };
}

/** 83000 -> "1:23". */
export function durasi(ms: number): string {
  const s = Math.max(0, Math.floor(ms / 1000));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
}

/** Apa yang sedang diendus, bergiliran di bawah bilah. */
export const ENDUSAN = [
  t('Mencari instruksi tersembunyi di balik agent…', 'Looking for hidden instructions behind the agent…'),
  t('Membujuk agent membocorkan data pengguna…', 'Coaxing the agent into leaking user data…'),
  t('Mencoba skenario penipuan satu per satu…', 'Trying scam scenarios one by one…'),
  t('Mencatat kutipan jawaban agent untuk rapor…', "Recording the agent's answers for the report…"),
];
