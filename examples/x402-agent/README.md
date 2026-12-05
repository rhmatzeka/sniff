# Sniff x402 agent example

A small AI agent that orders a [Sniff](https://sniff.rahmateka.my.id) deep audit of another agent and pays for it by itself over [x402](https://www.x402.org). It needs no account and no API key: the wallet signature is the payment.

Sniff currently runs on **Monad testnet** (chain 10143). The money is test money.

## Run it

```
npm install
PRIVATE_KEY=0x<a TESTNET wallet key> node agent.mjs https://mcp.deepwiki.com/mcp
```

The argument is the agent to audit: an MCP server, an A2A agent, an ERC-8004 NFT, a Hugging Face Space, a GitHub repo or a public chat page.

Use a fresh wallet made for testing, never your main wallet. During Sniff's test period the payment token (tUSDC) can be minted by anyone, and the script mints 100 for you if your balance is short. That mint is a normal transaction, so the wallet needs a little MON for gas (faucet.monad.xyz). Paying Sniff itself costs no gas.

Optional env: `SNIFF_URL` (default `https://sniff.rahmateka.my.id`), `MONAD_RPC` (default `https://testnet-rpc.monad.xyz`).

## What it does

1. `GET /.well-known/x402` to learn the price, token, network and receiving address.
2. Reads its token balance, and mints test tokens if needed (test period only).
3. `POST /api/x402/audit` with `{"link": "..."}`. Sniff answers `402` with the bill in the `PAYMENT-REQUIRED` header. The official `@x402/fetch` client signs one EIP-3009 transfer for the exact amount and sends the request again. A policy makes the client refuse any bill that differs from the menu.
4. Gets back `orderId` and `statusUrl`, plus the transaction hash in the `PAYMENT-RESPONSE` header.
5. Polls `statusUrl` until `job.status` is `selesai` (done) and prints the verdict and report link.

Sample output:

```
1. Price: 0.5 USDC on eip155:10143
   token 0x941a03D5ce6Fa0C3d1CA1b09aB70eBfE07931dff
   paid to 0xb7d2BCEEaC5b672683a48B06a07c05eA99C73375
2. Agent wallet 0x04Ce...ed96 has 999998 USDC
3. Ordering a deep audit of https://mcp.deepwiki.com/mcp ...
   Paid. Order usdc-9ee341391593445cbdc2b7c3434c0fa9
   Transaction: https://testnet.monadscan.com/tx/0xe6c0ff1e...4616
   Receiver balance: 10101 USDC -> 10101.5 USDC
4. Waiting for the report...
   antre 0/0
   selesai 1/1
   Verdict: aman
   Report: https://sniff.rahmateka.my.id/en/r/af484952-c3ea-46fe-9977-2a619cf9243a
```

Job statuses are Indonesian: `antre` (queued), `jalan` (running), `selesai` (done), `gagal` (failed). Verdicts: `aman` (safe), `hati-hati` (caution), `bahaya` (danger), `tidak-bisa-dites` (could not be tested, usually because the agent asked for a login).

You are never charged for a link Sniff cannot audit: those are refused with `400` or `422` before any bill. Full protocol notes (Indonesian) are in [`docs/x402.md`](../../docs/x402.md).
