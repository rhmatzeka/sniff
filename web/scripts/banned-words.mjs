// Gagal (exit 1) kalau HTML hasil build memuat kata yang tidak boleh tampil ke pengguna.
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';

const FORBIDDEN = ['on-chain', 'onchain', 'hash', 'gas', 'blockchain'];
// Cek bot Telegram tidak tersedia: situs tidak boleh menawarkannya.
const NO_TELEGRAM = /telegram|t\.me\/|@namabot/gi;
const dist = new URL('../dist', import.meta.url).pathname;

function* htmlFiles(dir) {
  for (const name of readdirSync(dir)) {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) yield* htmlFiles(p);
    else if (name.endsWith('.html')) yield p;
  }
}

const re = new RegExp(`(?<![\\p{L}\\p{N}])(${FORBIDDEN.join('|')})(?![\\p{L}\\p{N}])`, 'giu');
let bad = 0;
for (const f of htmlFiles(dist)) {
  const text = readFileSync(f, 'utf8');
  for (const m of text.matchAll(re)) {
    bad += 1;
    const at = Math.max(0, m.index - 30);
    console.error(`${f}: "${m[0]}" ...${text.slice(at, m.index + 40).replace(/\s+/g, ' ')}...`);
  }
  for (const m of text.matchAll(NO_TELEGRAM)) {
    bad += 1;
    const at = Math.max(0, m.index - 30);
    console.error(`${f}: Telegram "${m[0]}" ...${text.slice(at, m.index + 40).replace(/\s+/g, ' ')}...`);
  }
}
if (bad) {
  console.error(`cek-kata: ${bad} kata terlarang`);
  process.exit(1);
}
console.log('cek-kata: bersih');
