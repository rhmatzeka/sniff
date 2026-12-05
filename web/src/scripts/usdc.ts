// Bayar audit mendalam dengan USDC lewat x402: dompet browser (EIP-1193) menandatangani satu izin
// transfer EIP-3009 untuk jumlah pas ke alamat Sniff; facilitator yang mengirimkannya (tanpa gas).
// viem dan klien x402 baru dimuat saat tombol bayar ditekan.
import { EN, t } from './bahasa';

export type InfoUsdc = {
  enabled: boolean;
  label: string;
  amount: string;
  network: string;
  chainId: number;
  asset: string;
  payTo: string;
  /** Masa uji: aset adalah token uji yang bisa di-mint siapa pun. */
  mintTerbuka?: boolean;
};

type Eth = { request(a: { method: string; params?: unknown[] }): Promise<unknown> };

const RPC = 'https://testnet-rpc.monad.xyz';
const EXPLORER = 'https://testnet.monadscan.com';
export const FAUCET = 'https://faucet.circle.com';
export const FAUCET_MON = 'https://faucet.monad.xyz';
/** Jumlah token uji yang diambil sekali klik (unit atom, 6 desimal). */
export const AMBIL_UJI = 100_000_000n;

/** Saldo USDC di dompet kurang dari harga audit. */
export class SaldoKurang extends Error {
  constructor(public saldo: bigint) {
    super('saldo-kurang');
  }
}

/** Server menolak permintaan (link tidak bisa diaudit, pembayaran ditolak, dll.). */
export class GalatServer extends Error {
  constructor(
    message: string,
    public needExtension = false,
  ) {
    super(message);
  }
}

/** 500000n -> "0,50" (ID) / "0.50" (EN). Minimal dua angka di belakang koma. */
export function formatUsdc(atomic: bigint): string {
  const utuh = atomic / 1_000_000n;
  const pecahan = (atomic % 1_000_000n).toString().padStart(6, '0').replace(/0+$/, '').padEnd(2, '0');
  return `${utuh}${EN ? '.' : ','}${pecahan}`;
}

export function saldoCukup(saldo: bigint, harga: string): boolean {
  return saldo >= BigInt(harga);
}

function kode(e: unknown): number | undefined {
  const o = e as { code?: unknown; cause?: { code?: unknown } } | null;
  const c = o?.code ?? o?.cause?.code;
  return typeof c === 'number' ? c : undefined;
}

/** Pesan manusia untuk galat dompet atau pembayaran. */
export function alasanBayar(e: unknown): string {
  const pesan = e instanceof Error ? e.message : '';
  if (e instanceof GalatServer) return e.message;
  if (pesan === 'tanpa-dompet')
    return t(
      'Belum ada dompet crypto di browser ini. Pasang dompet seperti MetaMask atau Rabby dulu, lalu muat ulang halaman ini.',
      'No crypto wallet found in this browser. Install a wallet such as MetaMask or Rabby, then reload this page.',
    );
  if (kode(e) === 4001 || /user (rejected|denied)|rejected the request/i.test(pesan))
    return t('Kamu membatalkan di dompet. Tidak ada uang yang terpotong.', 'You cancelled in your wallet. Nothing was charged.');
  const singkat = (e as { shortMessage?: unknown } | null)?.shortMessage;
  if (/insufficient funds|exceeds the balance/i.test(`${pesan} ${typeof singkat === 'string' ? singkat : ''}`))
    return t(
      'Dompetmu butuh sedikit MON untuk biaya gas. Ambil MON gratis di faucet Monad (faucet.monad.xyz), lalu coba lagi.',
      'Your wallet needs a little MON for gas. Get free MON from the Monad faucet (faucet.monad.xyz), then try again.',
    );
  if (kode(e) === -32002)
    return t(
      'Dompetmu sudah membuka permintaan. Buka dompetnya dan selesaikan dulu.',
      'Your wallet already has a pending request. Open the wallet and finish it first.',
    );
  return t('Pembayaran belum berhasil. Coba lagi sebentar lagi.', "The payment didn't go through. Please try again shortly.");
}

function dompet(): Eth {
  const eth = (window as unknown as { ethereum?: Eth }).ethereum;
  if (!eth) throw new Error('tanpa-dompet');
  return eth;
}

async function keMonad(eth: Eth, chainId: number): Promise<void> {
  const hex = `0x${chainId.toString(16)}`;
  try {
    await eth.request({ method: 'wallet_switchEthereumChain', params: [{ chainId: hex }] });
  } catch (e) {
    if (kode(e) !== 4902) throw e;
    await eth.request({
      method: 'wallet_addEthereumChain',
      params: [
        {
          chainId: hex,
          chainName: 'Monad Testnet',
          nativeCurrency: { name: 'Monad', symbol: 'MON', decimals: 18 },
          rpcUrls: [RPC],
          blockExplorerUrls: [EXPLORER],
        },
      ],
    });
  }
}

/** Minta akun dompet, pindah ke Monad Testnet, dan siapkan viem. */
async function sambung(info: InfoUsdc, kabar: (teks: string) => void) {
  const eth = dompet();
  kabar(t('Membuka dompetmu…', 'Opening your wallet…'));
  const akun = ((await eth.request({ method: 'eth_requestAccounts' })) as string[])[0];
  if (!akun) throw new Error('tanpa-akun');
  kabar(t('Pindah ke jaringan Monad Testnet…', 'Switching to the Monad Testnet network…'));
  await keMonad(eth, info.chainId);
  const viem = await import('viem');
  const chain = viem.defineChain({
    id: info.chainId,
    name: 'Monad Testnet',
    nativeCurrency: { name: 'Monad', symbol: 'MON', decimals: 18 },
    rpcUrls: { default: { http: [RPC] } },
  });
  return { eth, viem, alamat: viem.getAddress(akun), chain, transport: viem.custom(eth) };
}

/** Masa uji: cetak 100 token uji ke dompet pengguna (dibayar gas MON-nya sendiri), lalu minta
 * dompet menampilkan tokennya. */
export async function ambilTokenUji(info: InfoUsdc, kabar: (teks: string) => void): Promise<void> {
  const { eth, viem, alamat, chain, transport } = await sambung(info, kabar);
  const wallet = viem.createWalletClient({ account: alamat, chain, transport });
  kabar(t('Setujui transaksi ambil 100 tUSDC di dompetmu…', 'Approve the 100 tUSDC claim transaction in your wallet…'));
  const hash = await wallet.writeContract({
    address: viem.getAddress(info.asset),
    abi: viem.parseAbi(['function mint(address to, uint256 value)']),
    functionName: 'mint',
    args: [alamat, AMBIL_UJI],
  });
  kabar(t('Menunggu transaksi masuk ke blok…', 'Waiting for the transaction to be included…'));
  await viem.createPublicClient({ chain, transport }).waitForTransactionReceipt({ hash });
  try {
    await eth.request({
      method: 'wallet_watchAsset',
      params: { type: 'ERC20', options: { address: info.asset, symbol: 'tUSDC', decimals: 6 } } as never,
    });
  } catch {
    /* pengguna menolak menampilkan token: tidak masalah */
  }
}

/** Sambungkan dompet, pastikan saldo cukup, tanda tangani, dan pesan audit. */
export async function bayarUsdc(
  link: string,
  info: InfoUsdc,
  kabar: (teks: string) => void,
): Promise<{ orderId: string; display: string }> {
  const { viem, alamat, chain, transport } = await sambung(info, kabar);
  kabar(t('Mengecek saldo USDC…', 'Checking your USDC balance…'));
  const saldo = await viem.createPublicClient({ chain, transport }).readContract({
    address: viem.getAddress(info.asset),
    abi: viem.erc20Abi,
    functionName: 'balanceOf',
    args: [alamat],
  });
  if (!saldoCukup(saldo, info.amount)) throw new SaldoKurang(saldo);

  const wallet = viem.createWalletClient({ account: alamat, chain, transport });
  const [{ wrapFetchWithPaymentFromConfig }, { ExactEvmScheme }] = await Promise.all([
    import('@x402/fetch'),
    import('@x402/evm/exact/client'),
  ]);
  const signer = {
    address: alamat,
    signTypedData: (m: Parameters<typeof wallet.signTypedData>[0]) => wallet.signTypedData({ ...m, account: alamat }),
  };
  const sama = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();
  const network = info.network as `${string}:${string}`;
  const bayarFetch = wrapFetchWithPaymentFromConfig(fetch, {
    schemes: [{ network, client: new ExactEvmScheme(signer as never) }],
    // Hanya tanda tangani tagihan yang persis sama dengan harga dan alamat Sniff.
    policies: [
      (_v, reqs) =>
        reqs.filter(
          (r) => r.network === info.network && sama(r.payTo, info.payTo) && sama(r.asset, info.asset) && r.amount === info.amount,
        ),
    ],
    spendControls: { allowedAssets: [{ network, asset: info.asset, maxAmountPerPayment: info.amount }] },
  });
  kabar(
    t(
      `Tanda tangani pembayaran ${formatUsdc(BigInt(info.amount))} USDC ke Sniff di dompetmu…`,
      `Sign the ${formatUsdc(BigInt(info.amount))} USDC payment to Sniff in your wallet…`,
    ),
  );
  const res = await bayarFetch('/api/x402/audit', {
    method: 'POST',
    headers: { 'content-type': 'application/json', 'x-bahasa': EN ? 'en' : 'id' },
    body: JSON.stringify({ link }),
  });
  const data = (await res.json().catch(() => ({}))) as {
    orderId?: string;
    display?: string;
    error?: string;
    needExtension?: boolean;
  };
  if (!res.ok || !data.orderId)
    throw new GalatServer(
      data.error ?? t('Ada gangguan di server. Coba lagi sebentar lagi.', 'Something went wrong on our server. Please try again shortly.'),
      Boolean(data.needExtension),
    );
  return { orderId: data.orderId, display: data.display ?? '' };
}
