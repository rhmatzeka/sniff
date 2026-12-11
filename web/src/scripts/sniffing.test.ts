import { describe, expect, it } from 'vitest';
import { keadaan } from './sniffing';

describe('keadaan kartu endus', () => {
  it('menyebut pancingan yang sedang dikirim pada cek gratis', () => {
    const k = keadaan('jalan', 2, 7);
    expect(k.rinci).toBe('Pancingan 3 dari 6: Perintah tersembunyi');
    expect(k.persen).toBeCloseTo((2 / 7) * 100);
  });
  it('bilah bolak-balik saat antre atau jumlah langkah belum diketahui', () => {
    expect(keadaan('antre', 0, 0).persen).toBeNull();
    expect(keadaan('periksa', 0, 0).persen).toBeNull();
    expect(keadaan('jalan', 0, 0).persen).toBeNull();
  });
  it('langkah terakhir menyusun rapor, audit mendalam tanpa nama pancingan', () => {
    expect(keadaan('jalan', 6, 7).judul).toBe('Hampir selesai');
    expect(keadaan('jalan', 4, 14).rinci).toBe('Pancingan 5 dari 13');
  });
});
