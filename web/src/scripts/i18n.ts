// Bahasa halaman: versi Inggris dibuat dari halaman Indonesia (scripts/translate.mjs) dengan <html lang="en">.
export const EN = typeof document !== 'undefined' && document.documentElement.lang === 'en';

/** Pilih teks sesuai bahasa halaman. */
export const t = (id: string, en: string): string => (EN ? en : id);

/** Rute internal sesuai bahasa: "/r/x" -> "/en/r/x" di halaman Inggris. */
export const rute = (p: string): string => (EN ? (p === '/' ? '/en' : `/en${p}`) : p);

/** Header permintaan API: server menerjemahkan pesan galatnya kalau diminta bahasa Inggris. */
export const kepala = (h: Record<string, string> = {}): Record<string, string> =>
  EN ? { ...h, 'x-bahasa': 'en' } : h;
