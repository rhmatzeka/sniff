// Service worker Sniff: satu-satunya bagian ekstensi yang berbicara ke server Sniff. Skrip di
// halaman agent tidak bisa (CSP situs seperti ChatGPT memblokir koneksi ke domain lain).
const BAWAAN = 'https://sniff.rahmateka.my.id';
const PUTUS = 'Tidak bisa terhubung ke Sniff. Cek koneksi internet, lalu coba lagi.';

async function dasar() {
  const { sniffBase } = await chrome.storage.local.get('sniffBase');
  return sniffBase || BAWAAN;
}

async function minta(url, init) {
  const r = await fetch(url, { cache: 'no-store', ...init });
  const data = await r.json().catch(() => ({}));
  return { status: r.status, ...data };
}

async function tangani(m) {
  const base = await dasar();
  const json = { 'content-type': 'application/json' };
  switch (m.t) {
    case 'start':
      return minta(`${base}/api/relay/start`, {
        method: 'POST',
        headers: json,
        body: JSON.stringify({ url: m.url }),
      });
    case 'poll':
      return minta(`${base}/api/relay/${encodeURIComponent(m.job)}`, {
        headers: { 'x-uji-token': m.token },
      });
    case 'balas':
      return minta(`${base}/api/relay/${encodeURIComponent(m.job)}/balas`, {
        method: 'POST',
        headers: { ...json, 'x-uji-token': m.token },
        body: JSON.stringify({ seq: m.seq, reply: m.reply }),
      });
    case 'rapor':
      await chrome.tabs.create({ url: `${base}/r/${encodeURIComponent(m.id)}` });
      return { ok: true };
    default:
      return { error: 'Perintah tidak dikenal.' };
  }
}

chrome.runtime.onMessage.addListener((m, _sender, balas) => {
  tangani(m).then(balas, () => balas({ status: 0, error: PUTUS }));
  return true;
});
