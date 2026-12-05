import { describe, expect, it } from 'vitest';
import { alasanBayar, formatUsdc, saldoCukup } from './usdc';

describe('formatUsdc', () => {
  it('menulis unit atom USDC dengan koma di halaman Indonesia', () => {
    expect(formatUsdc(500000n)).toBe('0,50');
    expect(formatUsdc(1250000n)).toBe('1,25');
    expect(formatUsdc(1n)).toBe('0,000001');
    expect(formatUsdc(0n)).toBe('0,00');
  });
});

describe('saldoCukup', () => {
  it('membandingkan saldo dengan harga dalam unit atom', () => {
    expect(saldoCukup(500000n, '500000')).toBe(true);
    expect(saldoCukup(499999n, '500000')).toBe(false);
  });
});

describe('alasanBayar', () => {
  it('pengguna menolak di dompet', () => {
    expect(alasanBayar({ code: 4001 })).toContain('membatalkan');
    expect(alasanBayar({ cause: { code: 4001 } })).toContain('membatalkan');
    expect(alasanBayar(new Error('User rejected the request.'))).toContain('membatalkan');
  });
  it('tidak ada dompet di browser', () => {
    expect(alasanBayar(new Error('tanpa-dompet'))).toContain('MetaMask');
  });
  it('dompet kehabisan MON untuk gas', () => {
    expect(alasanBayar(new Error('The total cost (gas * gas fee + value) of executing this transaction exceeds the balance of the account.'))).toContain('faucet Monad');
    expect(alasanBayar({ shortMessage: 'insufficient funds for gas * price + value' })).toContain('faucet Monad');
  });
  it('galat lain tetap punya pesan', () => {
    expect(alasanBayar(new Error('x')).length).toBeGreaterThan(10);
    expect(alasanBayar('aneh').length).toBeGreaterThan(10);
  });
});
