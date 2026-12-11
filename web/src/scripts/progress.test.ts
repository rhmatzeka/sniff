import { describe, expect, it } from 'vitest';
import { durasi, keadaanAudit } from './progress';

describe('keadaanAudit', () => {
  it('job masih antre', () => {
    const k = keadaanAudit({ status: 'antre', done: 0, total: 0 });
    expect(k.judul).toContain('antrean');
    expect(k.persen).toBeNull();
  });
  it('job sudah jalan tapi jumlah langkah belum diketahui: bukan "antrean"', () => {
    const k = keadaanAudit({ status: 'jalan', done: 0, total: 0 });
    expect(k.judul).not.toContain('antrean');
    expect(k.judul).toContain('membuka agent');
    expect(k.persen).toBeNull();
  });
  it('job jalan dengan langkah: persen dan teks langkah', () => {
    const k = keadaanAudit({ status: 'jalan', done: 3, total: 8 });
    expect(k.judul).toContain('3 dari 8');
    expect(k.persen).toBe(37.5);
  });
  it('persen tidak lewat 100', () => {
    expect(keadaanAudit({ status: 'jalan', done: 9, total: 8 }).persen).toBe(100);
  });
  it('job belum dibuat', () => {
    const k = keadaanAudit(undefined);
    expect(k.judul).toContain('disiapkan');
    expect(k.persen).toBeNull();
  });
});

describe('durasi', () => {
  it('menit:detik', () => {
    expect(durasi(0)).toBe('0:00');
    expect(durasi(7_400)).toBe('0:07');
    expect(durasi(83_000)).toBe('1:23');
    expect(durasi(-5)).toBe('0:00');
  });
});
