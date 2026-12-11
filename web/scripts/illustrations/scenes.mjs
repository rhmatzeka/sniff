import { svg, svgv, P, ink, shape, cloudPts, speed, INK, OCHRE, RED, CHAR, seed, rnd, clip, rr, box, solid, cr, lin } from './lib.mjs';
import { bust } from './bust.mjs';

// Awan gaya tinta: siluet putih rata bertepi bercak, tetes terlepas, percikan, dan goresan kontur hitam.
const WHITE = '#fbfaf7';
function splash(cx, cy, rx, ry, sd, k = 9, flat = 0.55) {
  seed(sd * 97 + 5);
  const n = k * 14, pts = [];
  for (let i = 0; i < n; i++) {
    const a = (i / n) * Math.PI * 2;
    const bump = Math.pow(Math.abs(Math.sin((k * a) / 2 + sd * 1.3)), 0.7);
    let r = 0.82 + 0.3 * bump + 0.07 * Math.sin(a * 5 + sd) + (rnd() - 0.5) * 0.1;
    if (rnd() < 0.05) r *= 0.84;
    let y = Math.sin(a) * ry * r;
    if (y > 0) y *= flat;
    pts.push([cx + Math.cos(a) * rx * r, cy + y]);
  }
  let o = P(shape(pts, { sharp: true, step: 6 }), WHITE);
  const drops = 5 + Math.floor(rnd() * 6);
  for (let i = 0; i < drops; i++) {
    const a = -Math.PI * (0.12 + rnd() * 0.76), d = 1.12 + rnd() * 0.55, r = 4 + rnd() * rnd() * 20;
    o += P(shape(cloudPts(cx + Math.cos(a) * rx * d, cy + Math.sin(a) * ry * d, r, r * 0.85, sd + i, 5, 0.9), { sharp: true, step: 6 }), WHITE);
  }
  for (let i = 0; i < 12; i++) { const x = cx + (rnd() - 0.5) * rx * 2.6, y = cy - rnd() * ry * 1.7; o += `<circle cx="${x.toFixed(0)}" cy="${y.toFixed(0)}" r="${(1.5 + rnd() * 2.5).toFixed(1)}" fill="${WHITE}"/>`; }
  for (let i = 0; i < 3; i++) {
    const x0 = cx - rx * (0.7 - i * 0.35), y0 = cy + ry * (0.05 + rnd() * 0.25);
    o += P(ink([[x0, y0], [x0 + rx * 0.25, y0 - ry * 0.12], [x0 + rx * 0.55, y0 + ry * 0.02]], { w: 3.5, taper: 1, sd: sd + i, wob: 0.3 }));
  }
  return o;
}
const clouds = (list) => list.map(([x, y, rx, ry, sd, k, fl]) => splash(x, y, rx, ry, sd ?? 1, k ?? 9, fl ?? 0.55)).join('');

export function p0() {
  seed(3);
  let o = '';
  const L = [[160, 575, 190, 90, 1, 8, 0.6], [470, 560, 230, 120, 2, 9, 0.6], [820, 540, 280, 170, 3, 9, 0.6], [1180, 560, 250, 130, 4, 8, 0.6], [1540, 575, 230, 100, 5, 9, 0.6], [900, 590, 700, 60, 6, 12, 0.7]];
  o += clouds(L);
  return svg(1800, 600, o);
}

function rain(n, x0, y0, x1, y1, fill, sd = 4, len = 22) {
  seed(sd);
  let o = '';
  for (let i = 0; i < n; i++) { const x = x0 + rnd() * (x1 - x0), y = y0 + rnd() * (y1 - y0); o += `M${Math.round(x)} ${Math.round(y)}l${-Math.round(len * 0.3)} ${Math.round(len * (0.8 + rnd() * 0.5))}l2 0z`; }
  return P(o, fill);
}

export function p1() {
  seed(11);
  let o = '';
  o += P('M0 0H1600V900H0Z', '#fff');
  o += P('M0 0H1600V540H0Z', CHAR);
  o += P('M0 540H1600V900H0Z', '#fff');
  o += '<!--L:clouds-->';
  o += clouds([[520, 190, 420, 130, 2, 9], [1150, 130, 330, 95, 5, 9], [160, 330, 200, 70, 7, 7], [1480, 330, 220, 70, 9, 7]], '#f4f2ee', '#bdbab3');
  o += '<!--L:fig-->';
  // gedung jauh (arsir)
  const far = [[560, 360, 90, 200], [660, 300, 110, 260], [790, 340, 80, 220], [880, 280, 120, 280], [1010, 350, 90, 210], [1110, 310, 100, 250]];
  far.forEach(([x, y, w, h]) => { o += P(shape(box(x, y, w, h), { sharp: true }), '#fff') + P(shape(box(x, y, w, h), { sharp: true }), 'url(#hd)') + P(ink(box(x, y, w, h), { w: 4, closed: true, sharp: true }), INK, ' fill-rule="evenodd"'); });
  // gedung dekat kiri dan kanan (hitam)
  const near = [[0, 190, 190, 360], [170, 290, 150, 260], [300, 130, 170, 420], [1100, 230, 140, 320], [1230, 110, 190, 440], [1400, 250, 200, 300]];
  near.forEach(([x, y, w, h], i) => {
    o += P(shape(box(x, y, w, h), { sharp: true }), INK);
    o += P(shape([[x + w * 0.68, y], [x + w, y], [x + w, y + h], [x + w * 0.68, y + h]], { sharp: true }), 'url(#hw)', ' opacity=".5"');
    for (let wy = y + 24; wy < y + h - 40; wy += 36) for (let wx = x + 16; wx < x + w * 0.62; wx += 30) {
      const r = rnd();
      if (r < 0.2) o += P(shape(box(wx, wy, 14, 20), { sharp: true }), OCHRE);
      else if (r < 0.28) o += P(shape(box(wx, wy, 14, 20), { sharp: true }), '#fff');
    }
  });
  // lampu jalan dan kerucut cahaya
  o += P(shape([[404, 300], [452, 300], [620, 540], [236, 540]], { sharp: true }), '#fff', ' opacity=".92"');
  o += P(shape([[404, 300], [452, 300], [620, 540], [236, 540]], { sharp: true }), 'url(#dt)', ' opacity=".5"');
  // jalan
  o += P(shape(box(0, 536, 1600, 10), { sharp: true }), INK);
  const vp = [800, 560];
  for (const x of [-300, 100, 380, 640, 780, 960, 1250, 1560, 1900]) o += P(ink([vp, [(vp[0] + x) / 2, 735], [x, 900]], { w: 5, taper: 0.9, sharp: true, step: 90, wob: 0.5, sd: Math.abs(x) }));
  for (const [a, b] of [[560, 40], [1040, 40]]) o += P(ink([[a, 560], [a + (b ? 120 : -120), 740]], { w: 3, taper: 1, sharp: true }));
  o += P(shape([[240, 790], [600, 770], [760, 830], [420, 880]]), 'url(#h)');
  o += P(shape([[1000, 740], [1300, 770], [1200, 840], [940, 800]]), 'url(#hd)');
  // tiang lampu
  o += P(ink([[428, 296], [428, 600], [436, 640]], { w: 12, taper: 0.2, wob: 0.2 }));
  o += P(shape([[400, 288], [456, 288], [446, 316], [410, 316]], { sharp: true }), '#fff') + P(ink([[400, 288], [456, 288], [446, 316], [410, 316]], { w: 6, closed: true, sharp: true }), INK, ' fill-rule="evenodd"');
  // tokoh kecil bermantel
  o += P(shape([[760, 868], [900, 860], [940, 884], [800, 900]]), 'url(#hd)');
  o += P(shape([[815, 780], [839, 792], [838, 862], [808, 862]], { sharp: true }), INK) + P(shape([[858, 784], [880, 796], [878, 860], [852, 862]], { sharp: true }), INK);
  o += solid([[800, 640], [866, 640], [890, 790], [870, 800], [812, 802], [792, 790]], OCHRE, { w: 5 });
  o += P(shape([[848, 650], [880, 790], [868, 800], [836, 800]], { sharp: true }), 'url(#h)');
  o += P(shape(cr([[812, 640], [820, 608], [848, 600], [858, 640]], false)), INK);
  o += P(shape([[790, 638], [880, 636], [884, 650], [788, 652]], { sharp: true }), INK);
  o += '<!--L:fx-->';
  o += speed(1300, 620, 1560, 640, 4) + speed(60, 650, 220, 670, 4) + speed(1220, 840, 1500, 880, 5) + speed(80, 840, 260, 870, 4);
  return svg(1600, 900, o);
}

export function p1hp() {
  seed(21);
  let o = '';
  o += P('M0 0H1200V900H0Z', '#1a1a1a');
  o += '<!--L:fx-->';
  for (let i = 0; i < 26; i++) { const a = (i / 26) * Math.PI * 2 + 0.1, r1 = 360 + rnd() * 60, r2 = 560 + rnd() * 260; o += speed(600 + Math.cos(a) * r1, 430 + Math.sin(a) * r1, 600 + Math.cos(a) * r2, 430 + Math.sin(a) * r2, 4).replace(INK, '#fff'); }
  o = o.replace(/fill="#141414"/g, 'fill="#fff"');
  o += '<!--L:fig-->';
  o += `<g transform="translate(600 440) rotate(-8)">`;
  o += P(shape(rr(-195, -360, 390, 720, 40)), INK) + P(shape(rr(-176, -330, 352, 660, 26)), '#fff');
  o += P(shape([[-176, -330], [176, -330], [176, -250], [-176, -250]], { sharp: true }), INK);
  o += `<text x="-140" y="-272" font-family="Arial,Helvetica,sans-serif" font-weight="700" font-size="30" fill="#fff" letter-spacing="2">BOT TRADING AI</text>`;
  o += `<circle cx="132" cy="-286" r="9" fill="${RED}"/>`;
  const bub = (x, y, w, h, t, dark) => P(shape(rr(x, y, w, h, 18)), dark ? INK : '#fff') + P(ink(rr(x, y, w, h, 18), { w: 5, closed: true }), INK, ' fill-rule="evenodd"') + t.map((l, i) => `<text x="${x + 18}" y="${y + 36 + i * 32}" font-family="Arial,Helvetica,sans-serif" font-weight="700" font-size="26" fill="${dark ? '#fff' : INK}">${l}</text>`).join('');
  o += bub(-150, -220, 300, 150, ['Halo kak! Bot', 'trading AI, dijamin', 'untung 10%/hari'], false);
  o += bub(-150, -40, 220, 70, ['Klik /mulai'], true);
  o += P(shape([[-150, 60], [150, 60], [150, 200], [-150, 200]], { sharp: true }), 'url(#dt)', ' opacity=".5"');
  // tangan
  const finger = (y, i) => P(shape(rr(-250, y, 120, 58, 28)), '#fff') + P(shape(rr(-250, y + 30, 120, 28, 14)), 'url(#h)') + P(ink(rr(-250, y, 120, 58, 28), { w: 6, closed: true, sd: i + 30 }), INK, ' fill-rule="evenodd"');
  [30, 98, 166, 234].forEach((y, i) => { o += finger(y, i); });
  o += P(shape([[-240, 290], [-70, 280], [170, 300], [240, 420], [-240, 420]], { sharp: false }), '#fff');
  o += P(shape([[-100, 330], [200, 310], [240, 420], [-100, 420]]), 'url(#h)');
  o += P(ink([[-240, 290], [-70, 282], [170, 300], [240, 420]], { w: 7, taper: 0.5, sd: 40 }));
  o += solid([[-250, 410], [260, 410], [250, 600], [-240, 600]], OCHRE, { w: 7 });
  o += P(shape([[0, 410], [260, 410], [250, 600], [20, 600]], { sharp: true }), 'url(#h)', ' opacity=".8"');
  o += `</g>`;
  let t = '';
  t += P(shape(rr(120, 150, 150, 74, 36)), '#fff') + P(shape(rr(120, 190, 150, 34, 17)), 'url(#h)') + P(ink(rr(120, 150, 150, 74, 36), { w: 6, closed: true, sd: 41 }), INK, ' fill-rule="evenodd"');
  t += P(ink([[140, 180], [170, 176], [196, 180]], { w: 3, taper: 1 }));
  const wrap = (inner) => `<g transform="translate(600 440) rotate(-8)">${inner}</g>`;
  const m2 = P(shape(rr(-150, 56, 300, 104, 18)), '#fff') + P(ink(rr(-150, 56, 300, 104, 18), { w: 5, closed: true, sd: 90 }), INK, ' fill-rule="evenodd"') + `<text x="-132" y="96" font-family="Arial,Helvetica,sans-serif" font-weight="700" font-size="28" fill="${INK}">Kirim <tspan fill="${RED}">12 kata seed</tspan></text><text x="-132" y="130" font-family="Arial,Helvetica,sans-serif" font-weight="700" font-size="28" fill="${RED}">phrase<tspan fill="${INK}"> kamu ya kak</tspan></text>`;
  o += '<!--L:msg-->' + wrap(m2);
  o += '<!--L:thumb-->' + wrap(t);
  return svg(1200, 900, o);
}

export function p2inset() {
  return svgv('320 372 360 270', 1200, 900, P('M300 300H760V680H300Z', '#fff') + '<!--L:fig-->' + bust('i', 'rest') + '<!--L:eye-->' + bust('i', 'eye') + '<!--L:hat-->' + bust('i', 'hat'));
}

// Detektif berjalan ke kiri (tampak samping 3/4), dipecah per bagian untuk animasi langkah. Ruang gambar 900x1200,
// tubuh dari puncak topi y~176 sampai sol sepatu y~1072. Sendi: pinggul kiri (420,800), pinggul kanan (500,800),
// ekor mantel (572,640), bahu (440,396). Gaya wajah dan topi mengikuti potret (bust.mjs).
function walker() {
  seed(31);
  const T = '#2b2b2b';
  const ol = (pts, w, sd, o = {}) => P(ink(pts, { w, closed: true, sd, ...o }), INK, ' fill-rule="evenodd"');
  const m = {};
  // bayangan tanah
  m.shadow = P(shape(cloudPts(452, 1066, 230, 16, 5, 6, 1)), '#141414', ' opacity=".22"');
  // ekor mantel belakang (berkibar, berpangkal di pinggang di balik badan)
  const tail = [[548, 600], [596, 640], [652, 724], [712, 812], [748, 872], [730, 906], [650, 914], [570, 906], [544, 860]];
  m.tail = P(shape(tail), OCHRE) + clip('ctl', shape(tail)) + `<g clip-path="url(#ctl)">` + P(shape([[580, 620], [760, 860], [740, 920], [620, 920], [600, 760]]), 'url(#hdf)') + P(shape([[640, 760], [760, 880], [700, 920]]), INK, ' opacity=".55"') + `</g>` + P(ink([[552, 604], [600, 646], [654, 728], [712, 814], [748, 872], [730, 906], [650, 914]], { w: 7, taper: 0.6, sd: 62 })) + P(ink([[600, 700], [650, 790], [690, 880]], { w: 3, taper: 1, sd: 63 }));
  // badan mantel (trench coat, kerah berdiri, ikat pinggang)
  const coat = [[394, 388], [440, 374], [500, 372], [546, 390], [566, 470], [572, 560], [570, 640], [592, 760], [622, 888], [560, 912], [450, 910], [350, 900], [328, 884], [344, 760], [370, 640], [368, 520], [378, 430]];
  let B = P(shape(coat), OCHRE) + clip('cbd', shape(coat)) + `<g clip-path="url(#cbd)">`;
  B += P(shape([[488, 372], [570, 380], [640, 912], [520, 912], [540, 760], [520, 560]]), 'url(#hf)');
  B += P(shape([[536, 400], [580, 420], [640, 912], [574, 912], [566, 740]]), 'url(#hdf)');
  B += P(shape([[320, 820], [372, 800], [470, 912], [320, 912]], { sharp: true }), 'url(#hf)');
  B += P(shape([[360, 430], [400, 420], [392, 640], [360, 640]]), 'url(#hw)', ' opacity=".35"');
  B += `</g>`;
  B += ol(coat, 8, 52);
  // bukaan depan + lipatan rok mantel
  B += P(ink([[418, 432], [404, 640], [372, 900]], { w: 5, taper: 0.8, sd: 54 }));
  B += P(ink([[470, 664], [480, 780], [470, 904]], { w: 4, taper: 1, sd: 55 }));
  B += P(ink([[540, 680], [566, 800], [580, 900]], { w: 4, taper: 1, sd: 56 }));
  B += P(ink([[420, 700], [430, 800], [420, 900]], { w: 3, taper: 1, sd: 57 }));
  // kancing dobel
  for (const [x, y] of [[436, 470], [432, 556], [470, 470], [468, 556], [414, 700], [408, 790]]) B += `<circle cx="${x}" cy="${y}" r="8" fill="${INK}"/><circle cx="${x - 2}" cy="${y - 2}" r="2.2" fill="#fff"/>`;
  // saku miring
  B += P(shape([[488, 708], [548, 698], [552, 716], [490, 728]], { sharp: true }), OCHRE) + ol([[488, 708], [548, 698], [552, 716], [490, 728]], 3.5, 58, { sharp: true });
  // ikat pinggang + gesper
  const belt = [[366, 624], [572, 628], [574, 656], [364, 652]];
  B += P(shape(belt, { sharp: true }), '#8a7148') + ol(belt, 4, 59, { sharp: true });
  B += P(shape(box(380, 620, 34, 38), { sharp: true }), INK) + P(shape(box(388, 628, 18, 22), { sharp: true }), '#8a7148');
  B += P(ink([[396, 652], [384, 700], [392, 730]], { w: 5, taper: 0.7, sd: 64 }));
  // tali bahu (epolet)
  const ep = [[452, 378], [528, 380], [530, 398], [454, 398]];
  B += P(shape(ep, { sharp: true }), OCHRE) + ol(ep, 3.5, 65, { sharp: true }) + `<circle cx="462" cy="388" r="4.5" fill="${INK}"/>`;
  // kerah berdiri: belakang (gelap) lalu lipatan depan
  const colB = [[470, 330], [522, 312], [548, 392], [494, 404]];
  B += P(shape(colB, { sharp: true }), OCHRE) + P(shape([[500, 322], [522, 312], [548, 392], [512, 400]], { sharp: true }), 'url(#hdf)') + ol(colB, 5, 66, { sharp: true });
  const colF = [[396, 380], [430, 338], [462, 400], [428, 446]];
  B += P(shape(colF, { sharp: true }), OCHRE) + P(shape([[430, 338], [462, 400], [446, 420]], { sharp: true }), 'url(#hf)') + ol(colF, 5, 67, { sharp: true });
  m.body = B;
  // lengan depan + tangan
  const arm = [[412, 392], [462, 386], [486, 470], [486, 560], [478, 668], [430, 672], [424, 560], [408, 470]];
  let A = P(shape(arm), OCHRE) + P(shape([[448, 392], [486, 470], [486, 560], [478, 668], [458, 668], [462, 520]]), 'url(#hdf)') + ol(arm, 6, 68);
  A += P(ink([[430, 520], [452, 530], [470, 524]], { w: 3, taper: 1, sd: 69 })) + P(ink([[426, 560], [446, 566]], { w: 2.5, taper: 1, sd: 70 }));
  const cuff = [[426, 640], [480, 636], [478, 670], [428, 674]];
  A += P(shape(cuff, { sharp: true }), '#8a7148') + ol(cuff, 4, 71, { sharp: true });
  const hand = [[432, 672], [474, 670], [484, 694], [480, 722], [462, 736], [440, 732], [428, 712], [428, 690]];
  A += P(shape(hand), '#fff') + P(shape([[462, 674], [482, 694], [480, 722], [462, 734], [468, 700]]), 'url(#hf)') + ol(hand, 4, 72);
  A += P(ink([[434, 700], [454, 698]], { w: 2.4, taper: 1 })) + P(ink([[436, 714], [456, 712]], { w: 2.4, taper: 1 })) + P(ink([[446, 682], [434, 694], [440, 706]], { w: 2.4, taper: 1 }));
  m.arm = A;
  // kepala: leher, rambut belakang, wajah profil, telinga, topi fedora
  let H = P(shape([[436, 336], [480, 326], [486, 384], [440, 388]]), '#fff') + P(shape([[436, 352], [480, 326], [486, 384], [440, 388]]), 'url(#hdf)');
  H += P(shape([[478, 262], [512, 264], [520, 290], [510, 316], [492, 326], [484, 300]]), INK);
  const face = [[408, 266], [404, 286], [398, 296], [382, 318], [394, 324], [392, 332], [400, 338], [396, 346], [402, 356], [414, 364], [438, 366], [470, 346], [490, 302], [492, 264]];
  H += P(shape(face), '#fff') + clip('cfc', shape(face)) + `<g clip-path="url(#cfc)">`;
  H += P(shape([[446, 300], [496, 286], [496, 340], [470, 352], [440, 366], [458, 330]]), 'url(#hf)');
  H += P(shape([[470, 296], [496, 286], [496, 340], [478, 348]]), 'url(#hdf)');
  H += P(shape([[396, 260], [500, 256], [500, 300], [470, 308], [440, 306], [412, 304], [398, 300]]), INK);
  H += `</g>`;
  H += P(ink([[408, 268], [404, 286], [398, 296], [382, 318], [394, 324], [392, 332], [400, 338], [396, 346], [402, 356], [414, 364], [438, 366], [470, 346]], { w: 5, taper: 0.8, sd: 73 }));
  H += P(ink([[402, 334], [414, 334]], { w: 3, taper: 1 })) + P(ink([[400, 304], [408, 316]], { w: 2, taper: 1 }));
  H += P(shape([[412, 298], [426, 293], [436, 297], [424, 301]], { sharp: true }), '#fff') + `<circle cx="420" cy="297" r="2.4" fill="${INK}"/>`;
  const ear = [[466, 298], [482, 292], [490, 310], [484, 330], [468, 326]];
  H += P(shape(ear), '#fff') + ol(ear, 3.5, 74) + P(ink([[472, 304], [482, 306], [478, 320]], { w: 2, taper: 1 }));
  // fedora: mahkota bercekung, pita, bulu merah, pinggiran miring ke depan
  H += P(shape([[404, 262], [400, 226], [410, 198], [432, 182], [452, 190], [470, 180], [496, 188], [512, 216], [516, 262]]), T);
  H += P(shape([[404, 262], [400, 226], [410, 198], [432, 182], [446, 190], [440, 262]], { sharp: true }), 'url(#hw)', ' opacity=".8"');
  H += P(shape([[476, 182], [496, 188], [512, 216], [516, 262], [474, 262]]), INK);
  H += P(ink([[452, 192], [456, 220]], { w: 3, taper: 1 }), INK);
  H += P(shape([[402, 238], [516, 236], [518, 262], [403, 264]], { sharp: true }), INK);
  H += P(shape([[420, 240], [442, 240], [452, 214], [434, 226]]), RED);
  H += P(shape([[318, 284], [360, 266], [430, 256], [520, 252], [570, 260], [576, 274], [540, 282], [460, 286], [380, 292], [330, 298]]), INK);
  H += P(ink([[326, 282], [366, 268], [430, 259], [520, 255], [566, 262]], { w: 2.4, taper: 1 }), '#fff', ' opacity=".85"');
  m.head = H;
  return m;
}

export function p5() {
  seed(9);
  const RED2 = '#9E1B1B';
  let o = P('M0 0H1600V900H0Z', RED2);
  o += P('M0 0H1600V300H0Z', 'url(#hv)', ' opacity=".35"');
  o += P('M0 600H1600V900H0Z', INK, ' opacity=".35"');
  o += '<!--L:clouds-->';
  // pilar hitam berarsir
  for (const [x, w] of [[60, 120], [260, 90], [440, 70], [1090, 70], [1260, 90], [1420, 120]]) {
    o += P(shape(box(x, 40, w, 800), { sharp: true }), INK);
    o += P(shape(box(x + w * 0.62, 40, w * 0.38, 800), { sharp: true }), RED2, ' opacity=".5"');
    o += P(shape(box(x - 12, 20, w + 24, 36), { sharp: true }), INK) + P(shape(box(x - 12, 826, w + 24, 40), { sharp: true }), INK);
  }
  o += P(shape([[0, 840], [1600, 840], [1600, 900], [0, 900]], { sharp: true }), INK);
  o += P(shape(cloudPts(800, 700, 520, 100, 3, 9, 0.5)), 'url(#h)', ' opacity=".5"');
  o += '<!--L:fig-->';
  let b = bust('p').replace(/fill="#fff"/g, 'fill="#3a0f0f"').replace(/fill="#A68A5B"/g, 'fill="#141414"').replace(/fill="url\(#h[dw]?\)"/g, 'fill="#141414"').replace(/fill="#2b2b2b"/g, 'fill="#141414"');
  o += `<g transform="translate(470 130) scale(.8)">${b}</g>`;
  o += '<!--L:fx-->';
  seed(5);
  for (let i = 0; i < 14; i++) { const x = rnd() * 1600; o += speed(x, 0, x + 20, 120 + rnd() * 260, 3).replace(INK, '#2a0808'); }
  return svg(1600, 900, o);
}

function robotHead(x, y, s = 1, part = 'all') {
  let o = `<g transform="translate(${x} ${y}) scale(${s})">`;
  // antena
  o += P(ink([[110, 20], [90, -70], [70, -120]], { w: 8, taper: 0.3, sd: 61 }));
  o += P(ink([[170, 20], [196, -60], [226, -100]], { w: 8, taper: 0.3, sd: 62 }));
  o += `<circle cx="70" cy="-128" r="14" fill="${RED}"/><circle cx="226" cy="-108" r="12" fill="${INK}"/>`;
  // kepala TV
  const hd = rr(0, 20, 280, 230, 36);
  o += solid(hd, '#fff', { w: 12, sd: 63 });
  o += P(shape(rr(150, 20, 130, 230, 36)), 'url(#h)', ' opacity=".7"');
  o += P(ink(hd, { w: 12, closed: true, sd: 64 }), INK, ' fill-rule="evenodd"');
  const sc = rr(28, 48, 224, 174, 26);
  o += P(shape(sc), INK) + P(shape(rr(36, 56, 208, 158, 20)), '#fff');
  o += P(shape(rr(36, 56, 208, 158, 20)), 'url(#hv)', ' opacity=".18"');
  // wajah senyum palsu
  o += '<!--F-->';
  o += `<circle cx="100" cy="120" r="17" fill="${INK}"/><circle cx="180" cy="120" r="17" fill="${INK}"/><circle cx="95" cy="114" r="5" fill="#fff"/><circle cx="175" cy="114" r="5" fill="#fff"/>`;
  o += P(ink([[78, 160], [112, 188], [170, 188], [204, 160]], { w: 11, taper: 0.7, sd: 65 }));
  o += P(ink([[96, 176], [120, 178]], { w: 3, taper: 1 }));
  o += '<!--/F-->';
  // knob dan ventilasi
  o += `<circle cx="140" cy="236" r="6" fill="${RED}"/>`;
  o += `</g>`;
  const F = /<!--F-->([\s\S]*?)<!--\/F-->/;
  if (part === 'face') return `<g transform="translate(${x} ${y}) scale(${s})">` + (o.match(F) || ['', ''])[1] + '</g>';
  if (part === 'head') return o.replace(F, '');
  return o.replace(/<!--\/?F-->/g, '');
}

export function p3() {
  seed(41);
  let o = P('M0 0H1600V900H0Z', CHAR);
  o += P('M0 0H1600V900H0Z', 'url(#hw)', ' opacity=".18"');
  o += '<!--L:clouds-->';
  // kerucut cahaya
  const cone = [[784, 96], [816, 96], [1500, 880], [100, 880]];
  o += P(shape(cone, { sharp: true }), '#fff');
  o += P(shape([[784, 96], [816, 96], [1500, 880], [1200, 880]], { sharp: true }), 'url(#dt)', ' opacity=".45"');
  o += P(shape([[784, 96], [816, 96], [200, 880], [100, 880]], { sharp: true }), 'url(#dt)', ' opacity=".45"');
  // lampu gantung
  o += P(ink([[800, 0], [800, 78]], { w: 5, taper: 0, wob: 0 }));
  o += P(shape([[760, 110], [770, 80], [830, 80], [840, 110]], { sharp: true }), INK) + P(shape(cloudPts(800, 112, 40, 10, 2, 4, 1)), '#fff');
  o += '<!--L:fig-->';
  // detektif (kiri, menghadap kanan)
  o += `<g transform="translate(560 270) scale(-0.62 0.62)">${bust('d')}</g>`;
  o += '<!--L:rob-->';
  // robot (kanan)
  o += solid([[1180, 600], [1420, 600], [1480, 900], [1120, 900]], '#fff', { w: 10, sd: 66 });
  o += P(shape([[1330, 600], [1420, 600], [1480, 900], [1320, 900]], { sharp: true }), 'url(#h)');
  o += P(shape(box(1210, 640, 80, 90)), INK) + P(shape(box(1220, 650, 60, 8)), '#fff') + P(shape(box(1220, 672, 60, 8)), '#fff') + P(shape(box(1220, 694, 60, 8)), '#fff');
  o += solid([[1250, 540], [1350, 540], [1350, 610], [1250, 610]], INK, { w: 6 });
  o += robotHead(1160, 300, 1.0, 'head');
  // meja
  o += P(shape([[250, 700], [1350, 700], [1460, 780], [140, 780]], { sharp: true }), INK);
  o += P(ink([[250, 704], [1350, 704]], { w: 4, taper: 0.6 }), '#fff');
  o += P(shape([[170, 780], [1430, 780], [1430, 900], [170, 900]], { sharp: true }), INK);
  o += P(shape([[170, 800], [1430, 800], [1430, 900], [170, 900]], { sharp: true }), 'url(#hw)', ' opacity=".35"');
  // lima kartu
  ['T1', 'T2', 'T3', 'T4', 'T5'].forEach((t, i) => {
    const x = 540 + i * 108, y = 710 + (i % 2) * 6, r = (i - 2) * 4;
    o += `<g transform="translate(${x} ${y}) rotate(${r})">` + P(shape(rr(0, 0, 84, 50, 4), { sharp: true }), '#fff') + P(ink(rr(0, 0, 84, 50, 4), { w: 4, closed: true, sharp: true, sd: i }), INK, ' fill-rule="evenodd"') + `<text x="42" y="36" text-anchor="middle" font-family="Georgia,serif" font-weight="700" font-size="30" fill="${i === 2 ? RED : INK}">${t}</text></g>`;
  });
  // lengan robot ke meja
  o += solid([[1190, 640], [1110, 700], [1060, 740], [1090, 770], [1170, 730], [1230, 690]], '#fff', { w: 8, sd: 67 });
  o += solid([[1040, 726], [1090, 722], [1096, 772], [1046, 780]], '#fff', { w: 7, sd: 68 });
  o += P(ink([[1040, 730], [1010, 722], [1000, 744]], { w: 7, taper: 0.6 })) + P(ink([[1046, 772], [1010, 782], [1004, 762]], { w: 7, taper: 0.6 }));
  o += '<!--L:rface-->' + robotHead(1160, 300, 1.0, 'face');
  o += '<!--L:fx-->';
  for (const [a, b, c, d] of [[40, 140, 200, 120], [60, 520, 180, 540], [1420, 180, 1560, 150], [1460, 480, 1580, 520], [20, 820, 150, 840]]) o += speed(a, b, c, d, 4).replace('#141414', '#fff');
  return svg(1600, 900, o);
}

export function p4() {
  seed(51);
  let o = P('M-200 0H1400V900H-200Z', CHAR);
  // sinar fokus ke dompet
  for (let i = 0; i < 18; i++) { const a = (i / 18) * Math.PI * 2; o += speed(560 + Math.cos(a) * 250, 440 + Math.sin(a) * 250, 560 + Math.cos(a) * 520, 440 + Math.sin(a) * 520, 4).replace('#141414', '#fff'); }
  o += '<!--L:clouds-->';
  o += clouds([[300, 700, 380, 110, 2, 9], [900, 780, 360, 100, 4, 9], [120, 260, 160, 55, 7, 7], [1050, 200, 200, 60, 9, 8], [-60, 520, 200, 70, 3, 8], [1320, 640, 240, 90, 6, 9], [1330, 180, 160, 50, 4, 7]], '#f4f2ee', '#bdbab3');
  o += '<!--L:fig-->';
  // kenari
  const body = [[250, 420], [330, 360], [450, 360], [540, 410], [560, 490], [500, 540], [390, 540], [300, 500]];
  o += P(shape(body), OCHRE);
  o += clip('kb', shape(body));
  o += `<g clip-path="url(#kb)">` + P(shape([[400, 480], [580, 440], [580, 560], [380, 560]]), 'url(#h)') + P(shape([[470, 500], [580, 470], [580, 560], [450, 560]]), 'url(#hd)') + `</g>`;
  o += P(ink(body, { w: 9, closed: true, sd: 71 }), INK, ' fill-rule="evenodd"');
  // ekor
  const tail = [[270, 470], [150, 520], [90, 600], [200, 560], [300, 520]];
  o += P(shape(tail), OCHRE) + P(shape(tail), 'url(#h)') + P(ink(tail, { w: 7, closed: true, sd: 73 }), INK, ' fill-rule="evenodd"');
  // kepala
  o += `<circle cx="540" cy="400" r="70" fill="${OCHRE}"/>`;
  o += P(ink(cr([[470, 400], [490, 340], [550, 325], [605, 360], [610, 420], [570, 466], [510, 460]], true), { w: 9, closed: true, sd: 74 }), INK, ' fill-rule="evenodd"');
  o += P(shape([[604, 384], [680, 416], [606, 436]], { sharp: true }), INK);
  o += `<circle cx="566" cy="386" r="16" fill="#fff"/><circle cx="570" cy="388" r="9" fill="${INK}"/><circle cx="574" cy="384" r="3" fill="#fff"/>`;
  o += P(ink([[540, 356], [570, 350], [596, 364]], { w: 6, taper: 0.9 }));
  // kaki dan dompet
  o += P(ink([[440, 536], [440, 610]], { w: 7, taper: 0.1 })) + P(ink([[480, 530], [488, 610]], { w: 7, taper: 0.1 }));
  o += P(ink([[420, 610], [440, 620], [462, 606]], { w: 6 })) + P(ink([[470, 610], [490, 620], [512, 606]], { w: 6 }));
  o += solid([[410, 612], [540, 604], [550, 690], [416, 698]], '#fff', { w: 8, sd: 75 });
  o += P(shape([[410, 612], [540, 604], [544, 636], [412, 646]], { sharp: true }), 'url(#h)');
  o += P(shape(rr(502, 640, 36, 30, 6)), RED) + P(ink(rr(502, 640, 36, 30, 6), { w: 4, closed: true }), INK, ' fill-rule="evenodd"');
  o += '<!--L:wing-->';
  // sayap
  const wing = [[360, 430], [320, 300], [250, 230], [330, 250], [430, 330], [480, 420], [440, 470]];
  o += P(shape(wing), '#fff') + P(shape([[360, 430], [330, 320], [440, 340], [470, 420]]), 'url(#h)') + P(ink(wing, { w: 8, closed: true, sd: 72 }), INK, ' fill-rule="evenodd"');
  for (const [a, b, c, d] of [[340, 330, 290, 250], [380, 360, 340, 270], [420, 380, 390, 300]]) o += P(ink([[a, b], [c, d]], { w: 4, taper: 1 }));
  o += '<!--L:claw-->';
  // cakar robot dari kanan
  o += solid([[1440, 400], [980, 440], [900, 470], [900, 520], [980, 520], [1440, 520]], '#fff', { w: 10, sd: 76 });
  o += P(shape([[1100, 400], [1440, 400], [1440, 520], [1040, 520]], { sharp: true }), 'url(#h)');
  for (const x of [1030, 1080, 1130]) o += P(ink([[x, 400], [x, 520]], { w: 6, taper: 0.2 }));
  o += solid([[900, 460], [840, 420], [760, 440], [790, 470], [850, 480]], '#fff', { w: 8, sd: 77 });
  o += solid([[900, 500], [830, 560], [750, 560], [780, 520], [850, 500]], '#fff', { w: 8, sd: 78 });
  o += P(ink([[790, 470], [760, 440]], { w: 10, taper: 0.5 }));
  o += solid([[900, 472], [840, 490], [770, 484], [800, 505], [880, 520]], '#fff', { w: 7, sd: 79 });
  o += `<circle cx="1150" cy="460" r="12" fill="${RED}"/>`;
  o += '<!--L:fx-->';
  return svgv('-200 0 1600 900', 1600, 900, o);
}

// Rangka kaki detektif (dianimasikan di peramban, src/scripts/comic.ts): tiap kaki = paha, betis, sepatu dalam koordinat
// lokal sendi (paha/betis menjulur ke +y dari sendi atasnya, sepatu berpusat di pergelangan, ujung sepatu ke -x).
// Satuan = ruang gambar walker() (900x1200). Proporsi dibuat supaya kaki tumpu hampir lurus (lutut ~20 derajat).
// sol/toe/heel = titik kontak tanah (dihitung dari bentuk sepatu di build.mjs) saat rata, jinjit dan mendarat di tumit
export const RIG = { a: 118, b: 130, jinjit: -28, tumit: 16, sol: 28, toe: [-92, 28], heel: [40, 28] };
export function kakiRig() {
  seed(41);
  const ol = (pts, w, sd, o = {}) => P(ink(pts, { w, closed: true, sd, ...o }), INK, ' fill-rule="evenodd"');
  const { a: A, b: B } = RIG;
  const leg = (dekat) => {
    const T = dekat ? '#2b2b2b' : '#1a1a1a', sd = dekat ? 80 : 90;
    const paha = [[-37, -16], [37, -16], [31, A + 10], [-31, A + 10]];
    const betis = [[-31, -10], [30, -10], [27, B - 16], [32, B + 6], [-34, B + 6], [-28, B - 16]];
    const thigh = P(shape(paha), T) + (dekat ? P(shape([[-37, -16], [-14, -16], [-12, A], [-31, A]]), 'url(#hw)', ' opacity=".3"') : '') + ol(paha, 3.5, sd, { sharp: true });
    let shin = P(shape(betis), T) + P(shape([[8, -10], [30, -10], [27, B - 16], [32, B + 6], [10, B + 6]]), 'url(#hdf)');
    if (dekat) shin += P(shape([[-31, -10], [-16, -10], [-15, B - 16], [-28, B - 16]]), 'url(#hw)', ' opacity=".45"');
    // lipatan celana: garis setrika + kerutan di atas sepatu
    shin += P(ink([[-4, 0], [-6, B * 0.55], [-2, B - 18]], { w: 2, taper: 1 }), dekat ? '#5a5a5a' : '#444');
    shin += ol(betis, 3.5, sd + 1, { sharp: true }) + P(ink([[-28, B - 16], [-6, B - 8], [8, B - 14], [27, B - 16]], { w: 2.5, taper: 1 }));
    const sp = [[-24, -12], [30, -14], [40, 0], [42, 20], [40, 26.5], [-70, 26.5], [-98, 23], [-104, 12], [-92, 2], [-62, -4], [-40, -7]];
    let shoe = P(shape(sp), INK);
    shoe += P(shape([[-100, 22], [42, 22], [42, 28], [-96, 28]], { sharp: true }), '#2a2a2a');
    shoe += P(shape([[12, 18], [42, 18], [42, 28], [14, 28]], { sharp: true }), INK);
    shoe += P(ink([[-96, 8], [-74, -1], [-46, -4]], { w: 3.2, taper: 1 }), '#fff', dekat ? ' opacity=".75"' : ' opacity=".35"');
    shoe += P(ink([[-40, -6], [-34, 6]], { w: 2, taper: 1 }), '#fff', ' opacity=".35"');
    return { thigh, shin, shoe };
  };
  // bayangan kontak: elips di tanah, digeser + dipudarkan per kaki
  const kontak = P(shape(cloudPts(0, 0, 78, 9, 3, 6, 1)), '#141414');
  return { dekat: leg(true), jauh: leg(false), kontak };
}

// posisi detektif di panel pembuka (1600x900): ruang gambar walker() 900x1200 digeser lalu diskalakan
export const FIG = { tx: 523, ty: 44, k: 0.62 };
export function p2() {
  const fig = walker();
  seed(33);
  let o = P('M0 0H1600V900H0Z', '#fff') + P('M0 0H1600V570H0Z', CHAR) + P('M0 566H1600V576H0Z', INK);
  const vp = [800, 580];
  for (const x of [-300, 100, 400, 640, 760, 840, 960, 1200, 1500, 1900]) o += P(ink([vp, [(vp[0] + x) / 2, 740], [x, 900]], { w: 5, taper: 0.9, sharp: true, step: 90, wob: 0.5, sd: Math.abs(x) + 3 }));
  o += '<!--L:clouds-->';
  o += clouds([[300, 260, 340, 110, 3, 9], [800, 150, 280, 80, 6, 9], [1280, 300, 330, 110, 5, 9], [1560, 120, 200, 60, 7, 8], [120, 480, 220, 60, 8, 7], [1440, 500, 260, 70, 4, 8]], '#f4f2ee', '#bdbab3');
  o += '<!--L:fig-->';
  for (const part of ['shadow', 'tail', 'body', 'arm', 'head']) o += `<!--L:${part}--><g transform="translate(${FIG.tx} ${FIG.ty}) scale(${FIG.k})">${fig[part]}</g>`;
  o += '<!--L:fx-->';
  o += clouds([[260, 850, 300, 50, 9, 8, 0.7], [1320, 860, 320, 52, 12, 8, 0.7], [800, 880, 220, 40, 3, 8, 0.7]], '#f4f2ee', '#c4c1ba');
  for (const [a, b, c, d] of [[60, 200, 300, 190], [100, 420, 360, 440], [1300, 220, 1540, 200], [1260, 420, 1500, 450], [80, 760, 280, 780], [1320, 760, 1540, 740]]) o += speed(a, b, c, d, 4);
  return svg(1600, 900, o);
}

export function p5mata() {
  seed(77);
  let o = P('M0 0H1200V400H0Z', WHITE) + '<!--L:fig-->';
  // bayangan sekitar mata
  o += P(shape([[0, 70], [1200, 70], [1200, 400], [0, 400]], { sharp: true }), 'url(#hd)', ' opacity=".18"');
  o += P(shape([[530, 120], [670, 120], [690, 400], [510, 400]], { sharp: true }), 'url(#h)', ' opacity=".7"');
  for (const cx of [330, 870]) {
    const eye = [[cx - 190, 240], [cx - 90, 170], [cx + 20, 150], [cx + 130, 175], [cx + 195, 235], [cx + 100, 295], [cx - 20, 310], [cx - 120, 285]];
    o += P(shape(eye), '#fff');
    o += clip('e' + cx, shape(eye));
    o += `<g clip-path="url(#e${cx})">` + `<circle cx="${cx + 15}" cy="232" r="82" fill="#8c8a80"/>` + P(shape(cloudPts(cx + 15, 232, 82, 82, 3, 8, 1)), 'url(#h)') + `<circle cx="${cx + 15}" cy="232" r="38" fill="${INK}"/><circle cx="${cx + 2}" cy="214" r="12" fill="#fff"/>` + P(shape([[cx - 200, 120], [cx + 210, 120], [cx + 210, 200], [cx - 200, 215]], { sharp: true }), 'url(#hd)', ' opacity=".9"') + `</g>`;
    o += P(ink(eye, { w: 11, closed: true, sd: cx }), INK, ' fill-rule="evenodd"');
    o += P(ink([[cx - 200, 232], [cx - 90, 160], [cx + 20, 138], [cx + 130, 165], [cx + 205, 232]], { w: 20, taper: 0.8, sd: cx + 1 }));
    o += P(ink([[cx - 170, 126], [cx - 40, 92], [cx + 120, 100], [cx + 220, 150]], { w: 24, taper: 0.9, sd: cx + 2 }));
    for (let i = 0; i < 7; i++) o += P(ink([[cx - 120 + i * 40, 320 + (i % 2) * 8], [cx - 100 + i * 40, 345 + (i % 3) * 6]], { w: 3, taper: 1 }));
  }
  o += P(shape([[0, 0], [1200, 0], [1200, 62], [820, 78], [380, 70], [0, 64]], { sharp: true }), INK);
  return svg(1200, 400, o);
}

// Potret detektif tampak samping besar (adegan 2), tanpa latar: tampil di depan panel pucat.
export function p6() {
  seed(81);
  return svgv('0 0 900 1200', 900, 1200, '<!--L:fig-->' + bust('q', 'rest') + '<!--L:eye-->' + bust('q', 'eye') + '<!--L:hat-->' + bust('q', 'hat'));
}
