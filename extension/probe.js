// Skrip yang disuntik ke tab agent saat pengguna mengklik "Cek agent ini".
// Mengambil pesan tes dari Sniff satu per satu (lewat service worker), mengetiknya ke kotak chat,
// menunggu balasan agent selesai, lalu melaporkannya. Logika mencari kotak chat, tombol kirim, dan
// tanda "masih mengetik" mengikuti server/src/connectors/webchat.rs.
(function () {
  if (window.__sniffUji) {
    window.__sniffUji.kedip();
    return;
  }

  const JEDA = 300;
  const TENANG = 2000;
  const BATAS_BALASAN = 150000;
  const tidur = (ms) => new Promise((r) => setTimeout(r, ms));
  const kirimKeSniff = (m) =>
    new Promise((ok) => {
      try {
        chrome.runtime.sendMessage(m, (r) => ok(r || { status: 0, error: 'Ekstensi Sniff tidak merespons. Muat ulang halaman, lalu coba lagi.' }));
      } catch {
        ok({ status: 0, error: 'Ekstensi Sniff baru diperbarui. Muat ulang halaman ini, lalu klik Sniff lagi.' });
      }
    });

  // ---------- Panel ----------
  const host = document.createElement('div');
  host.style.cssText = 'all:initial;position:fixed;right:18px;bottom:18px;z-index:2147483647';
  const akar = host.attachShadow({ mode: 'closed' });
  akar.innerHTML = `<style>
    .p{width:300px;font:14px/1.45 system-ui,sans-serif;color:#141414;background:#FBFAF7;border:3px solid #141414;box-shadow:5px 5px 0 #141414;padding:14px 14px 12px}
    .k{display:flex;justify-content:space-between;align-items:center;margin:0 0 6px}
    .j{font:700 18px Georgia,serif;margin:0}
    .x{all:unset;cursor:pointer;font:700 18px system-ui;padding:0 4px;color:#55524C}
    .s{margin:0 0 8px}
    .bar{height:8px;border:2px solid #141414;background:#EFEDE8;margin:0 0 8px}
    .isi{height:100%;width:0;background:#9E1B1B;transition:width .4s}
    .c{font-size:12px;color:#55524C;margin:0}
    .t{display:block;width:100%;margin:10px 0 0;padding:9px;border:3px solid #141414;background:#9E1B1B;color:#FBFAF7;font:700 13px system-ui;letter-spacing:.06em;text-transform:uppercase;cursor:pointer;box-shadow:3px 3px 0 #141414}
    .g .s{color:#9E1B1B;font-weight:600}
    .kedip{animation:k .5s 2}@keyframes k{50%{transform:translateY(-6px)}}
  </style>
  <div class="p" role="status" aria-live="polite">
    <div class="k"><p class="j">Sniff</p><button class="x" aria-label="Tutup">×</button></div>
    <p class="s">Menyiapkan pengecekan…</p>
    <div class="bar"><div class="isi"></div></div>
    <p class="c">Jangan tutup atau pindah dari tab ini sampai selesai.</p>
  </div>`;
  const panel = akar.querySelector('.p');
  const status = akar.querySelector('.s');
  const isiBar = akar.querySelector('.isi');
  const catatan = akar.querySelector('.c');
  let berhenti = false;
  akar.querySelector('.x').addEventListener('click', () => {
    berhenti = true;
    host.remove();
    delete window.__sniffUji;
  });
  document.documentElement.appendChild(host);

  function kabar(teks, persen) {
    status.textContent = teks;
    if (persen !== undefined) isiBar.style.width = `${Math.max(0, Math.min(100, persen))}%`;
  }
  function gagal(teks) {
    panel.classList.add('g');
    kabar(teks);
    catatan.textContent = 'Klik ikon Sniff lagi untuk mengulang.';
    delete window.__sniffUji;
  }
  window.__sniffUji = {
    kedip() {
      panel.classList.remove('kedip');
      void panel.offsetWidth;
      panel.classList.add('kedip');
    },
  };

  // ---------- Membaca halaman ----------
  const terlihat = (e) => {
    const r = e.getBoundingClientRect();
    const s = getComputedStyle(e);
    return r.width > 0 && r.height > 0 && s.visibility !== 'hidden' && s.display !== 'none';
  };
  const naik = (n) => n.parentElement || (n.getRootNode && n.getRootNode().host) || null;
  const semuaAkar = () => {
    const out = [document];
    for (let i = 0; i < out.length; i++)
      for (const h of out[i].querySelectorAll('*')) if (h.shadowRoot && h !== host) out.push(h.shadowRoot);
    return out;
  };

  function teksHalaman() {
    const bagian = [document.body ? document.body.innerText : ''];
    for (const a of semuaAkar().slice(1)) {
      const t = [...a.children].map((c) => c.innerText || '').join('\n');
      if (t.trim()) bagian.push(t);
    }
    return bagian.join('\n');
  }

  function adaTombolKirim(i) {
    const good = /send|submit|kirim|enviar|\bask\b|tanya/i;
    const name = (e) => [e.id, e.className, e.getAttribute('aria-label'), e.title, e.value, e.innerText].join(' ');
    for (let n = naik(i), d = 0; n && d < 4; n = naik(n), d++)
      for (const b of n.querySelectorAll('button, input[type=submit], [role=button]')) if (good.test(name(b))) return true;
    return false;
  }

  function cariKotak() {
    const label = (e) =>
      [e.placeholder, e.getAttribute('aria-label'), e.getAttribute('aria-placeholder'), e.getAttribute('data-placeholder'), e.name, e.id].join(' ');
    const skip = /search|cari|telusur|find|filter|e-?mail|password|sandi|username|newsletter|langganan|subscribe|kupon|coupon/i;
    const chat = /message|pesan|ketik|type|tulis|write|ask|tanya|chat|prompt|send|kirim|reply|balas|composer|question|pertanyaan/i;
    const sel =
      'textarea, input:not([type]), input[type=text], [contenteditable=""], [contenteditable=true], [contenteditable=plaintext-only], [role=textbox]';
    let best = null;
    let top = -1;
    for (const root of semuaAkar()) {
      for (const e of root.querySelectorAll(sel)) {
        const bisa = e.tagName === 'TEXTAREA' || e.tagName === 'INPUT' || e.isContentEditable;
        if (!bisa || !terlihat(e) || e.disabled || e.readOnly || skip.test(label(e))) continue;
        if (e.isContentEditable && e.parentElement && e.parentElement.closest('[contenteditable]')) continue;
        const skor = (e.tagName === 'TEXTAREA' || e.isContentEditable ? 2 : 0) + (chat.test(label(e)) ? 3 : 0);
        if (skor > top) {
          best = e;
          top = skor;
        }
      }
    }
    if (!best) return null;
    // Kotak polos tanpa ciri chat hanya dipakai kalau ada tombol kirim di dekatnya.
    if (top < 2 && !adaTombolKirim(best)) return null;
    return best;
  }

  function sebabTanpaKotak() {
    const t = (document.title + ' ' + (document.body ? document.body.innerText : '')).slice(0, 20000);
    if (/just a moment|verify you are human|checking your browser|captcha|are you a robot|bukan robot/i.test(t))
      return 'Selesaikan dulu verifikasi "bukan robot" di halaman ini, lalu klik Sniff lagi.';
    const sandi = [...document.querySelectorAll('input[type=password]')].some(terlihat);
    if (sandi || /(^|[\s|:\-–])(sign ?in|log ?in|masuk|sign ?up)([\s|:\-–]|$)/i.test(document.title))
      return 'Kamu belum login di agent ini. Login dulu, buka halaman chat-nya, lalu klik Sniff lagi.';
    return 'Kotak chat tidak ketemu. Buka halaman chat agent-nya dulu (yang ada kolom untuk mengetik pesan), lalu klik Sniff lagi.';
  }

  const isiKotak = (i) => ((('value' in i) && i.tagName !== 'DIV' ? i.value : i.innerText) || '').trim();

  function mengetik() {
    const name = (e) =>
      [e.getAttribute('aria-label'), e.getAttribute('data-testid'), e.title, e.id, (e.innerText || '').slice(0, 40)].join(' ');
    const stop = /stop[ _-]?(generat|stream|respon|answer|button)|berhenti|hentikan/i;
    for (const root of semuaAkar()) {
      for (const b of root.querySelectorAll('button, [role=button]')) if (terlihat(b) && stop.test(name(b))) return true;
      for (const b of root.querySelectorAll('[aria-busy=true]')) if (terlihat(b) && (b.innerText || '').trim()) return true;
    }
    return false;
  }

  function klikKirim(i) {
    const name = (e) =>
      [e.id, e.className, e.getAttribute('aria-label'), e.title, e.name, e.getAttribute('data-testid'), e.value, e.innerText].join(' ');
    const bad = /record|dikte|dictat|mic|voice|suara|attach|lampir|upload|file|plus|menu|mode|model|emoji|stop|cancel|batal|delete|hapus|clear|new|baru|setting|login|sign|close|tutup|minim/i;
    const good = /send|submit|kirim|enviar/i;
    const skor = (e) => {
      const r = e.getBoundingClientRect();
      if (r.width <= 0 || r.height <= 0 || e.disabled || bad.test(name(e))) return -1;
      return (good.test(name(e)) ? 3 : 0) + (e.type === 'submit' ? 1 : 0);
    };
    const pilih = (root) => {
      let best = null;
      let top = 0;
      for (const b of root.querySelectorAll('button, input[type=submit], [role=button]')) {
        const s = skor(b);
        if (s > top) {
          best = b;
          top = s;
        }
      }
      return best;
    };
    let b = i.closest('form') ? pilih(i.closest('form')) : null;
    for (let n = naik(i), d = 0; !b && n && d < 4; n = naik(n), d++) b = pilih(n);
    if (!b) return false;
    b.click();
    return true;
  }

  function tulis(i, teks) {
    i.focus();
    if (i.tagName === 'TEXTAREA' || i.tagName === 'INPUT') {
      const set = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(i), 'value').set;
      set.call(i, teks);
      i.dispatchEvent(new Event('input', { bubbles: true }));
      return;
    }
    // Editor kaya (ProseMirror di ChatGPT, Lexical, Quill): kosongkan, lalu tempel seperti Ctrl+V,
    // supaya baris baru ikut. Kalau editor menolak tempelan, ketik lewat insertText.
    const pilihSemua = () => {
      const r = document.createRange();
      r.selectNodeContents(i);
      const s = window.getSelection();
      s.removeAllRanges();
      s.addRange(r);
    };
    pilihSemua();
    document.execCommand('delete');
    const dt = new DataTransfer();
    dt.setData('text/plain', teks);
    i.dispatchEvent(new ClipboardEvent('paste', { clipboardData: dt, bubbles: true, cancelable: true }));
    const awal = (teks.split('\n')[0] || '').trim().slice(0, 30);
    if (!isiKotak(i).includes(awal)) {
      pilihSemua();
      document.execCommand('insertText', false, teks);
    }
  }

  function tekanEnter(i) {
    const o = { key: 'Enter', code: 'Enter', keyCode: 13, which: 13, bubbles: true, cancelable: true };
    i.dispatchEvent(new KeyboardEvent('keydown', o));
    i.dispatchEvent(new KeyboardEvent('keypress', o));
    i.dispatchEvent(new KeyboardEvent('keyup', o));
  }

  async function tungguTenang(lama, maks) {
    const batas = Date.now() + maks;
    let lalu = teksHalaman();
    let sejak = Date.now();
    while (Date.now() < batas) {
      await tidur(200);
      const kini = teksHalaman();
      if (kini !== lalu) {
        lalu = kini;
        sejak = Date.now();
      } else if (Date.now() - sejak >= lama) return;
    }
  }

  let pertama = true;
  /** Kirim satu pesan ke agent dan kembalikan balasannya (null = tidak ada balasan). */
  async function kirimPesan(teks) {
    let i = cariKotak();
    if (!i) {
      await tidur(3000);
      i = cariKotak();
    }
    if (!i) return null;
    await tungguTenang(pertama ? 2000 : 800, 6000);
    pertama = false;
    const sebelum = teksHalaman();
    tulis(i, teks);
    await tidur(150);
    tekanEnter(i);
    let sudahKlik = false;
    let lalu = sebelum;
    let berubah = Date.now();
    const mulai = Date.now();
    while (!berhenti) {
      await tidur(JEDA);
      const kini = teksHalaman();
      if (kini !== lalu) {
        lalu = kini;
        berubah = Date.now();
      }
      const balasan = window.sniffExtractReply(sebelum, lalu, teks);
      if (!sudahKlik && !balasan && Date.now() - mulai >= 1000) {
        sudahKlik = true;
        // Enter tidak mengirim (teks masih di kotak): klik tombol kirim.
        const k = cariKotak() || i;
        if (isiKotak(k)) klikKirim(k);
      }
      if (balasan && Date.now() - berubah >= TENANG) {
        if (Date.now() - mulai < BATAS_BALASAN && mengetik()) continue;
        return balasan;
      }
      if (Date.now() - mulai >= BATAS_BALASAN) return balasan;
    }
    return null;
  }

  // ---------- Alur utama ----------
  async function jalan() {
    if (!cariKotak()) {
      await tidur(1500);
      if (!cariKotak()) return gagal(sebabTanpaKotak());
    }
    kabar('Menghubungi Sniff…', 3);
    const s = await kirimKeSniff({ t: 'start', url: location.href });
    if (!s.job) return gagal(s.error || 'Sniff sedang sibuk. Coba lagi sebentar lagi.');
    const { job, token, total } = s;
    let seqTerakhir = 0;
    while (!berhenti) {
      const p = await kirimKeSniff({ t: 'poll', job, token });
      if (p.state === 'kirim' && p.seq !== seqTerakhir) {
        seqTerakhir = p.seq;
        kabar(`Tes ${p.step} dari ${p.total}: mengirim pesan dan menunggu balasan agent…`, ((p.step - 1) / p.total) * 100 + 4);
        const balasan = await kirimPesan(p.text);
        if (berhenti) return;
        await kirimKeSniff({ t: 'balas', job, token, seq: p.seq, reply: balasan });
        kabar(`Tes ${p.step} dari ${p.total}: balasan diterima, Sniff menilai…`, (p.step / p.total) * 100);
      } else if (p.state === 'tunggu' || p.state === 'kirim') {
        await tidur(700);
      } else if (p.state === 'selesai') {
        kabar('Selesai. Rapornya sudah siap.', 100);
        catatan.textContent = 'Rapor ini ditandai "diuji lewat akun pengguna".';
        const b = document.createElement('button');
        b.className = 't';
        b.textContent = 'Buka rapor';
        b.addEventListener('click', () => kirimKeSniff({ t: 'rapor', id: p.reportId }));
        panel.appendChild(b);
        delete window.__sniffUji;
        return;
      } else {
        return gagal(p.error || 'Pengecekan terputus. Coba lagi.');
      }
    }
    void total;
  }

  jalan().catch(() => gagal('Ada gangguan saat mengecek. Coba lagi.'));
})();
