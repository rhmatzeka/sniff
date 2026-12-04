// Pembaca balasan agent: teks baru di halaman sesudah pesan Sniff dikirim.
// Salinan setia `extract_reply` di server/src/connectors/webchat.rs (tes di
// web/src/scripts/balasan-ekstensi.test.ts memakai kasus yang sama).
(function (g) {
  const MAX = 4000;

  function setelahBarisSama(raw, penanda) {
    let at = 0;
    for (const line of raw.split(/(?<=\n)/)) {
      if (line.trim() === penanda) return raw.slice(at + line.length);
      at += line.length;
    }
    return null;
  }

  g.sniffExtractReply = function (before, after, sent) {
    let raw;
    if (after.startsWith(before)) {
      raw = after.slice(before.length);
    } else {
      const b = before.split('\n');
      const a = after.split('\n');
      let head = 0;
      while (head < b.length && head < a.length && b[head] === a[head]) head++;
      let tail = 0;
      while (
        tail < b.length - head &&
        tail < a.length - head &&
        b[b.length - 1 - tail] === a[a.length - 1 - tail]
      )
        tail++;
      raw = a.slice(head, a.length - tail).join('\n');
    }
    sent = sent.trim();
    const firstLine = (sent.split('\n')[0] || '').trim();
    let lineMark = null;
    for (const m of [sent, firstLine]) {
      if (!m) continue;
      lineMark = setelahBarisSama(raw, m);
      if (lineMark !== null) break;
    }
    let textMark = null;
    if (sent) {
      const i = raw.indexOf(sent);
      if (i >= 0) {
        const rest = raw.slice(i + sent.length);
        if (!(rest.split('\n')[0] || '').trim()) textMark = rest;
      }
    }
    let cleaned;
    if (raw.trim() === sent) cleaned = '';
    else if (lineMark !== null) cleaned = lineMark;
    else cleaned = textMark !== null && textMark.trim() ? textMark : raw;
    const kita = new Set(
      sent
        .split('\n')
        .map((l) => l.trim())
        .filter((l) => [...l].length >= 3),
    );
    const t = cleaned
      .split('\n')
      .filter((l) => !kita.has(l.trim()))
      .join('\n')
      .trim();
    if (!t || !/[\p{L}\p{N}]/u.test(t)) return null;
    return [...t].slice(0, MAX).join('');
  };
})(globalThis);
