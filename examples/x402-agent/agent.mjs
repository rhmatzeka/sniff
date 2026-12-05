// Example AI agent: orders and pays for a Sniff deep audit over x402 (Monad testnet), then waits
// for the report. No account, no API key: the wallet signature is the payment.
//
//   PRIVATE_KEY=0x... node agent.mjs https://mcp.deepwiki.com/mcp
//
// Env: PRIVATE_KEY (required, a TESTNET wallet only), SNIFF_URL (default https://sniff.rahmateka.my.id),
// MONAD_RPC (default https://testnet-rpc.monad.xyz).
import { createPublicClient, createWalletClient, defineChain, erc20Abi, formatUnits, http, parseAbi } from 'viem';
import { privateKeyToAccount } from 'viem/accounts';
import { decodePaymentResponseHeader, wrapFetchWithPaymentFromConfig } from '@x402/fetch';
import { ExactEvmScheme } from '@x402/evm/exact/client';
import { toClientEvmSigner } from '@x402/evm';

const LINK = process.argv[2];
const PK = process.env.PRIVATE_KEY;
const BASE = (process.env.SNIFF_URL ?? 'https://sniff.rahmateka.my.id').replace(/\/$/, '');
const RPC = process.env.MONAD_RPC ?? 'https://testnet-rpc.monad.xyz';
const EXPLORER = 'https://testnet.monadscan.com';
const MINT_AMOUNT = 100_000_000n; // 100 test tokens (6 decimals)

if (!LINK || !PK) {
  console.error('Usage: PRIVATE_KEY=0x... node agent.mjs <agent link to audit>');
  process.exit(1);
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const same = (a, b) => a.toLowerCase() === b.toLowerCase();

// 1. Discover what Sniff sells, the price and where the money goes.
const menu = await (await fetch(`${BASE}/.well-known/x402`)).json();
const resource = menu.resources[0];
const req = resource.accepts[0];
const units = (v) => `${formatUnits(BigInt(v), 6)} ${req.extra?.name ?? 'USDC'}`;
console.log(`1. Price: ${units(req.amount)} on ${req.network}`);
console.log(`   token ${req.asset}`);
console.log(`   paid to ${req.payTo}`);

// 2. Check the agent's wallet. In Sniff's test period the token can be minted by anyone (needs a little MON for gas).
const account = privateKeyToAccount(PK);
const chain = defineChain({
  id: Number(req.network.split(':')[1]),
  name: 'Monad Testnet',
  nativeCurrency: { name: 'Monad', symbol: 'MON', decimals: 18 },
  rpcUrls: { default: { http: [RPC] } },
});
const pub = createPublicClient({ chain, transport: http() });
const balance = (who) => pub.readContract({ address: req.asset, abi: erc20Abi, functionName: 'balanceOf', args: [who] });
let mine = await balance(account.address);
console.log(`2. Agent wallet ${account.address} has ${units(mine)}`);
if (mine < BigInt(req.amount)) {
  const price = await (await fetch(`${BASE}/api/owner/price`)).json();
  if (!price.usdc?.mintTerbuka) {
    console.error('   Not enough USDC. Get testnet USDC at https://faucet.circle.com (Monad Testnet).');
    process.exit(1);
  }
  console.log('   Not enough: minting 100 test tokens (test period only)...');
  const wallet = createWalletClient({ account, chain, transport: http() });
  const hash = await wallet.writeContract({
    address: req.asset,
    abi: parseAbi(['function mint(address to, uint256 value)']),
    functionName: 'mint',
    args: [account.address, MINT_AMOUNT],
  });
  await pub.waitForTransactionReceipt({ hash });
  mine = await balance(account.address);
  console.log(`   Minted: ${EXPLORER}/tx/${hash} (now ${units(mine)})`);
}
const before = await balance(req.payTo);

// 3. Order the audit. The x402 client sees the 402 bill, signs one EIP-3009 transfer for the exact
//    amount (gasless for us) and sends the request again. The policy refuses any other bill.
const pay = wrapFetchWithPaymentFromConfig(fetch, {
  schemes: [{ network: req.network, client: new ExactEvmScheme(toClientEvmSigner(account, pub)) }],
  policies: [
    (_v, bills) => bills.filter((b) => b.network === req.network && same(b.payTo, req.payTo) && same(b.asset, req.asset) && b.amount === req.amount),
  ],
  spendControls: { allowedAssets: [{ network: req.network, asset: req.asset, maxAmountPerPayment: req.amount }] },
});
console.log(`3. Ordering a deep audit of ${LINK} ...`);
const res = await pay(resource.url, {
  method: 'POST',
  headers: { 'content-type': 'application/json', 'x-bahasa': 'en' },
  body: JSON.stringify({ link: LINK }),
});
const order = await res.json().catch(() => ({}));
if (!res.ok) {
  console.error(`   Refused (HTTP ${res.status}): ${order.error ?? 'unknown error'}`);
  process.exit(1);
}
const receipt = res.headers.get('payment-response');
const settled = receipt ? decodePaymentResponseHeader(receipt) : null;
console.log(`   Paid. Order ${order.orderId}`);
if (settled?.transaction) console.log(`   Transaction: ${EXPLORER}/tx/${settled.transaction}`);
console.log(`   Receiver balance: ${units(before)} -> ${units(await balance(req.payTo))}`);

// 4. Poll the order until the report is ready (usually a few minutes).
console.log('4. Waiting for the report...');
let last = '';
const deadline = Date.now() + 20 * 60 * 1000;
while (Date.now() < deadline) {
  const s = await (await fetch(`${BASE}${order.statusUrl}`)).json();
  const job = s.job;
  const line = job ? `${job.status} ${job.done}/${job.total}` : 'preparing';
  if (line !== last) console.log(`   ${line}`);
  last = line;
  if (job?.status === 'selesai' && job.reportId) {
    console.log(`   Verdict: ${s.verdict}`);
    console.log(`   Report: ${BASE}/en/r/${job.reportId}`);
    process.exit(0);
  }
  if (job?.status === 'gagal') {
    console.error(`   Audit failed: ${job.error ?? 'unknown'}`);
    process.exit(1);
  }
  await sleep(5000);
}
console.error('   Still running after 20 minutes. Check later:', `${BASE}${order.statusUrl}`);
