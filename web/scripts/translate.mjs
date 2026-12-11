// Buat halaman Inggris /en/* dari hasil build Indonesia memakai kamus src/i18n/en.json.
// Teks yang belum ada di kamus = build gagal (supaya tidak ada teks Indonesia tertinggal).
//   node scripts/translate.mjs          -> tulis dist/en/...
//   node scripts/translate.mjs --kurang -> cetak teks yang belum diterjemahkan (JSON)
import { parse, serialize } from 'parse5';
import { readFileSync, writeFileSync, mkdirSync, existsSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const akar = join(dirname(fileURLToPath(import.meta.url)), '..');
const dist = join(akar, 'dist');
const kamusPath = join(akar, 'src/i18n/en.json');
const kamus = existsSync(kamusPath) ? JSON.parse(readFileSync(kamusPath, 'utf8')) : {};
const HALAMAN = ['index.html', 'daftar/index.html', 'ekstensi/index.html', 'akurasi/index.html', 'r/index.html'];
const ATRIBUT = ['alt', 'aria-label', 'placeholder', 'title', 'data-judul'];
const META = new Set(['description', 'og:title', 'og:description', 'twitter:title', 'twitter:description', 'copyright']);
const LEWATI = new Set(['script', 'style', 'svg', 'code']);
const RUTE = ['/', '/daftar', '/ekstensi', '/akurasi'];
// kunci JSON-LD yang nilainya kode/angka/URL, bukan kalimat
const TETAP = new Set(['@type', '@context', '@id', 'logo', 'image', 'applicationCategory', 'operatingSystem', 'price', 'priceCurrency', 'areaServed', 'position', 'availability'])

const rapat = (s) => s.replace(/\s+/g, ' ').trim();
const perlu = (s) => /\p{L}{2,}/u.test(s) && !/^(https?:|\/|[\w.-]+\.(com|id|ai|io)\b)/.test(s);
const kurang = new Set();

function ganti(teks) {
  const k = rapat(teks);
  if (!k || !perlu(k)) return teks;
  if (!(k in kamus)) {
    kurang.add(k);
    return teks;
  }
  const awal = teks.match(/^\s*/)[0];
  const akhir = teks.match(/\s*$/)[0];
  return awal + kamus[k] + akhir;
}

function attr(n, nama) {
  return n.attrs?.find((a) => a.name === nama);
}

function jsonLd(v) {
  if (typeof v === 'string') return perlu(v) && !/^https?:/.test(v) ? ganti(v) : v;
  if (Array.isArray(v)) return v.map(jsonLd);
  if (v && typeof v === 'object') {
    const o = {};
    for (const [k, x] of Object.entries(v)) {
      if (k === 'inLanguage') o[k] = x === 'id' ? 'en' : x;
      // tautan ke halaman yang punya versi Inggris ikut diarahkan ke /en
      else if ((k === 'url' || k === 'item') && typeof x === 'string') o[k] = x.replace(/^(https?:\/\/[^/]+)(\/[^?#]*)?$/, (m, d, p = '/') => (RUTE.includes(p) ? d + (p === '/' ? '/en' : '/en' + p) : m));
      else o[k] = TETAP.has(k) || (k === 'name' && x === 'Sniff') ? x : jsonLd(x);
    }
    return o;
  }
  return v;
}

function jalan(n) {
  if (n.nodeName === '#text') {
    n.value = ganti(n.value);
    return;
  }
  if (n.nodeName === 'html') {
    const l = attr(n, 'lang');
    if (l) l.value = 'en';
  }
  // Data vonis bagian akhir beranda (outro.ts): terjemahkan kata dan keterangannya.
  if (n.nodeName === 'script' && attr(n, 'type')?.value === 'application/json') {
    const t = n.childNodes?.[0];
    if (t) {
      const d = JSON.parse(t.value);
      const isi = (o) => {
        if (Array.isArray(o)) return o.map(isi);
        if (o && typeof o === 'object')
          return Object.fromEntries(Object.entries(o).map(([k, v]) => [k, (k === 'kata' || k === 'ket') && typeof v === 'string' ? ganti(v) : isi(v)]));
        return o;
      };
      t.value = JSON.stringify(isi(d));
    }
    return;
  }
  if (n.nodeName === 'script' && attr(n, 'type')?.value === 'application/ld+json') {
    const t = n.childNodes?.[0];
    if (t) {
      const d = jsonLd(JSON.parse(t.value));
      if (d.inLanguage) d.inLanguage = 'en';
      t.value = JSON.stringify(d);
    }
    return;
  }
  for (const a of ATRIBUT) {
    const x = attr(n, a);
    if (x) x.value = ganti(x.value);
  }
  if (n.nodeName === 'meta') {
    const nama = attr(n, 'name')?.value ?? attr(n, 'property')?.value;
    const isi = attr(n, 'content');
    if (nama === 'og:locale' && isi) isi.value = 'en_US';
    else if (nama === 'og:locale:alternate' && isi) isi.value = 'id_ID';
    else if (nama && META.has(nama) && isi) isi.value = ganti(isi.value);
  }
  if (n.nodeName === 'a' && !attr(n, 'data-bhs')) {
    const h = attr(n, 'href');
    if (h && RUTE.includes(h.value.split(/[?#]/)[0])) h.value = h.value === '/' ? '/en' : '/en' + h.value;
  }
  if (n.nodeName === 'link' && attr(n, 'rel')?.value === 'canonical') {
    const h = attr(n, 'href');
    if (h) h.value = h.value.replace(/(https?:\/\/[^/]+)(\/.*)?$/, (_, d, p = '/') => d + (p === '/' ? '/en' : '/en' + p));
  }
  if (n.nodeName === 'title') {
    for (const c of n.childNodes ?? []) if (c.nodeName === '#text') c.value = ganti(c.value);
    return;
  }
  if (LEWATI.has(n.nodeName)) return;
  for (const c of n.childNodes ?? []) jalan(c);
  if (n.content) jalan(n.content);
}

for (const h of HALAMAN) {
  const asal = join(dist, h);
  if (!existsSync(asal)) continue;
  const doc = parse(readFileSync(asal, 'utf8'));
  jalan(doc);
  const tujuan = join(dist, 'en', h);
  mkdirSync(dirname(tujuan), { recursive: true });
  writeFileSync(tujuan, serialize(doc));
}

if (process.argv.includes('--kurang')) {
  console.log(JSON.stringify(Object.fromEntries([...kurang].map((k) => [k, ''])), null, 1));
} else if (kurang.size) {
  console.error(`Teks belum diterjemahkan (${kurang.size}) di src/i18n/en.json:`);
  for (const k of kurang) console.error('  ' + k);
  process.exit(1);
} else {
  console.log(`terjemah: ${HALAMAN.length} halaman Inggris ditulis ke dist/en`);
}
