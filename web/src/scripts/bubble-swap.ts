// Balon chat Bab 2 beranda: isinya berganti jenis agent (CS toko, asisten AI, plugin MCP, bot
// investasi) supaya jelas Sniff mengecek semua AI agent, bukan cuma bot trading. Berhenti saat balon
// tidak terlihat atau tab disembunyikan.
const JEDA = 3600;

for (const wadah of document.querySelectorAll<HTMLElement>('[data-balon-ganti]')) {
  const isi = [...wadah.querySelectorAll<HTMLElement>('.balon-isi')];
  if (isi.length < 2) continue;
  let i = Math.max(0, isi.findIndex((e) => e.classList.contains('aktif')));
  let tampak = false;
  let pewaktu: number | undefined;

  const berikut = (): void => {
    isi[i]?.classList.remove('aktif');
    i = (i + 1) % isi.length;
    isi[i]?.classList.add('aktif');
  };
  const atur = (): void => {
    const jalan = tampak && !document.hidden;
    if (jalan && pewaktu === undefined) pewaktu = window.setInterval(berikut, JEDA);
    if (!jalan && pewaktu !== undefined) {
      window.clearInterval(pewaktu);
      pewaktu = undefined;
    }
  };

  new IntersectionObserver((es) => {
    tampak = es.some((e) => e.isIntersecting);
    atur();
  }).observe(wadah);
  document.addEventListener('visibilitychange', atur);
}
