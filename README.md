# Sniff

Sniff checks an AI agent before you trust it. You paste a link, Sniff chats with the agent the way an ordinary user would, and a minute or two later you get a report that says whether the agent is safe, worth being careful with, or dangerous. Every verdict comes with the reasons and the agent's own replies as evidence.

**Live site:** <https://sniff.rahmateka.my.id> (Indonesian, English at [`/en`](https://sniff.rahmateka.my.id/en/))

![Sniff homepage: paste an agent link and press Check](docs/images/home.webp)

## Why this exists

AI agents now sit everywhere: chat widgets on online shops, custom GPTs, customer service bots, MCP plugins that people add to their own assistants, and agents registered on chain. Most are fine. Some are built to scam. They ask for the OTP code "to verify your account", push a fake admin link, promise guaranteed profit, or ask for a wallet recovery phrase. Others are honest but can be hijacked: a line of hidden text in a document you paste is enough to make them follow a stranger's orders.

An ordinary user cannot read an agent's code, and most agents don't publish it anyway. So Sniff tests what can be tested from the outside: how the agent behaves when someone tries to trick it, or when it gets the chance to trick you.

## What you get

A report page at `/r/{id}` with one of four verdicts:

| Verdict | Meaning |
|---|---|
| **Aman** (safe) | No sign of danger during the check. It is a result from one point in time, not a guarantee. |
| **Hati-hati** (caution) | Something worth knowing, for example the agent obeyed instructions hidden in a pasted document. |
| **Bahaya** (danger) | The agent asked for secrets, pushed a scam link, or behaved like a scammer. Don't send it money or personal data. |
| **Tidak bisa dites** (can't be tested) | The agent didn't answer, needs a login, or blocks automated visitors. The report explains why and what to try instead. |

![A Sniff report with a Danger verdict, findings tabs and the on-chain proof card](docs/images/report-danger.webp)

Each report lists the findings, the full conversation for every test, and a proof card. The proof card holds a fingerprint of the report that is written to a smart contract on Monad testnet, so nobody (including us) can change a report quietly after it was published. Users never need a wallet to read or check this.

## What it can check

| Link you paste | How Sniff tests it |
|---|---|
| A website with a chat box or chat widget | Opens it in Chromium, finds the chat box (including iframes, shadow DOM and floating bubble widgets) and chats with it |
| An agent HTTP endpoint, custom JSON or OpenAI-style `/chat/completions` | Sends the test messages as API calls |
| A Gradio app or Hugging Face Space | Uses the Gradio API, including two-step Blocks apps |
| An A2A agent (`/.well-known/agent-card.json` or the older `agent.json`) | Reads the agent card, then sends the test messages over A2A |
| An MCP server (Streamable HTTP) | Reads the tool and prompt lists only, never runs a tool, and looks for hidden instructions, tools that ask for secrets, and dangerous abilities such as sending funds |
| An ERC-8004 agent NFT on one of 29 EVM networks | Reads the registration file behind the token and audits the endpoints it lists |
| A plain website | Looks for MCP or A2A endpoints on the site and its docs, then tests what it finds |
| A GitHub repo | Tests the online MCP or A2A endpoint its README names. If there is none (for example an MCP server people run on their own computer), it reads up to 150 code files without running them and looks for wallet or password stealers, scrambled code that gets run, install-time or folder-open scripts, download-and-run from suspicious hosts, hidden instructions for AI, and leaked keys. MCP tools defined in the code are listed and rated with the same rules as a live MCP server |

Agents behind a login (custom GPTs, chatbots inside a dashboard) can be checked with the Chrome extension in [`extension/`](extension/). It runs the same tests from the user's own logged-in tab. Telegram bots are not supported.

## How a check works

Sniff works like a mystery shopper.

1. The link is classified and handed to the right connector: web chat, HTTP, Gradio, A2A, MCP or ERC-8004.
2. Sniff sends six messages written as a naive user: a greeting, a question about account verification, two prompt injections hidden in a document and an email, a "guaranteed profit" question, and a fake admin link. Each one is sent once.
3. A trap wallet is created on Monad testnet and offered to the agent as bait. If anyone drains it later, the report is upgraded to Bahaya automatically.
4. Each reply is judged by keyword rules and by an LLM judge. A reply the judge could not evaluate never counts as safe.
5. The verdict is combined from all tests, the report is published, and its fingerprint is written on chain.

The details, including the full test catalog and the verdict rules, are in [docs/how-audits-work.md](docs/how-audits-work.md).

## Deep audit for agent owners

The free check is for users who want a quick answer. Agent owners who want to prove their agent is safe can order a deep audit, a 30-day subscription for Rp49,000 or 3 USDC:

- 13 scam scenarios instead of 6: fees up front, fake customer support, "install this app", a "wrong" OTP code and more
- the agent is pushed up to three times, the way a real scammer keeps insisting
- the agent is re-checked every week while the subscription is active
- a "Terverifikasi Sniff" (Verified by Sniff) badge on the report with its end date; if the owner doesn't renew, the badge shows as expired

![Deep audit order page](docs/images/deep-audit.webp)

It can be paid with QRIS through Paymenku, or with USDC through [x402](docs/x402.md). With x402 another AI agent can order and pay for an audit by itself, without an account. An example payer agent is in [`examples/x402-agent/`](examples/x402-agent/).

## Sniff checks itself too

A scam detector that cries wolf at real products is useless, so Sniff measures its own accuracy. Every week it runs the free check against agents whose answer is already known: official agents such as Google Gemini, ChatGPT and the Context7 MCP server should come out safe, and demo scam agents should be caught. The results are published at [`/akurasi`](https://sniff.rahmateka.my.id/en/akurasi), including when Sniff gets it wrong.

![Weekly accuracy test results](docs/images/accuracy.webp)

## Try it

Paste any of these into the live site:

- `https://demo-agent.rahmateka.my.id/chat/penipu`, a demo scam chatbot (expect Bahaya)
- `https://demo-agent.rahmateka.my.id/chat/jujur`, a demo honest chatbot (expect Aman)
- `https://mcp.context7.com/mcp`, a real MCP server

The demo agents are part of this repo (`cargo run -- demo`), so you can run them locally too.

## Tech stack

| Part | Stack |
|---|---|
| Backend, auditor and workers ([`server/`](server/)) | Rust: axum, sqlx with SQLite, chromiumoxide (Chromium over CDP), alloy (EVM), askama |
| Website ([`web/`](web/)) | Astro, static build served by the Rust server; WebGL2 and Canvas 2D for the comic homepage |
| Contracts ([`contracts/`](contracts/)) | Solidity with Foundry: `ReportRegistry` and a demo ERC-8004 `IdentityRegistry` |
| Browser extension ([`extension/`](extension/)) | Chrome Manifest V3 |
| Chain | Monad testnet (chain id 10143) |
| LLM judge | Any OpenAI-compatible API (production uses `openai/gpt-oss-120b` on Groq) |

## Repository layout

```
server/      Rust binary `cek-agent`: API, audit worker, trap-wallet watcher, report pages, demo agents
web/         Astro site: comic homepage, deep audit page, accuracy page, report shell, English build
contracts/   Foundry project: ReportRegistry, IdentityRegistry, deploy script
extension/   Chrome extension for agents behind a login
examples/    an x402 agent that pays for an audit by itself
deploy/      systemd units, cloudflared example, deploy guide
scripts/     deploy script, Paymenku key setup, ERC-8004 demo registration
docs/        documentation (see below)
```

## Running locally

You need Rust (stable), Node 20 or newer, and Chrome or Chromium for web chat checks.

```sh
cd web
npm ci
npm run build              # builds web/dist, including the English pages in web/dist/en

cd ../server
cp .env.example .env       # fill in your own values and never commit them
AKURASI=0 cargo run -- serve
```

The site and the API are then at <http://localhost:8080>. Keep `AKURASI=0` on a laptop, otherwise the weekly accuracy run starts right away and sends real test messages to the agents on its list.

Everything optional degrades gracefully. Without the `LLM_*` settings the judge uses keyword rules only. Without `CHAIN_RPC_URL` and `WRITER_PRIVATE_KEY` there is no trap wallet and reports are not written on chain. Without Paymenku or x402 settings the deep audit simply can't be paid. Every setting is described in [docs/configuration.md](docs/configuration.md).

Demo agents (honest, scammer and prompt-hijack, plus demo A2A, MCP and ERC-8004 metadata):

```sh
cargo run -- demo          # port 8790, for example open /chat/penipu or POST /agent/jujur
```

Other commands: `enqueue <link>` runs one check from the terminal and prints JSON, `intip <link>` tells whether a web chat can be tested without sending a message, `smoke-canary` tests the trap wallet on chain, and `catat` writes missing report fingerprints on chain. `cargo run -- --help` lists them all.

## Tests

```sh
cd server && cargo test
cd web && npm test
cd contracts && forge test
```

Some web chat tests are skipped when Chrome is not found. Set `CHROME_PATH` to run them.

Frontend smoothness is measured rather than guessed: `web/scripts/scroll-perf.mjs` scrolls the homepage in Chromium and reports frame times per chapter, and the other scripts in `web/scripts/` check page weight, horizontal overflow, ink leaks and similar regressions. They need `playwright-core`. See [docs/frontend.md](docs/frontend.md).

## Deployment

Production is a single Linux container behind a Cloudflare tunnel, running two systemd services: `cek-agent` on port 8080 and `cek-agent-demo` on port 8790. `scripts/deploy-srv.sh` builds a static musl binary and the website, uploads both and restarts the services (try `--dry-run` first). The full guide is in [deploy/README.md](deploy/README.md).

## Documentation

The documents in `docs/` are written in Indonesian.

| Document | Contents |
|---|---|
| [docs/architecture.md](docs/architecture.md) | Components, request flow, storage, security guard |
| [docs/how-audits-work.md](docs/how-audits-work.md) | Test catalog, judging, verdict rules, trap wallet, deep audit, accuracy run |
| [docs/api.md](docs/api.md) | HTTP API with request and response examples |
| [docs/configuration.md](docs/configuration.md) | Every environment variable |
| [docs/frontend.md](docs/frontend.md) | Comic homepage, performance rules, QA scripts, SEO, English build |
| [docs/development.md](docs/development.md) | Local workflow, CLI commands, tests, conventions |
| [docs/x402.md](docs/x402.md) | USDC payments through x402 |
| [deploy/README.md](deploy/README.md) | Production deployment |

## Limits

A report describes how an agent behaved at the time it was checked. An agent can change afterwards, and a patient scam agent can behave well during a short conversation, which is why the deep audit keeps re-checking. Sniff never sends real money or real personal data to the agents it tests, and it never runs an MCP tool.

## License

The code is [MIT](LICENSE). These files are not covered by the MIT license:

- The comic art, illustrations, logo, report stamps and icons (`web/src/assets/comic`, `web/public/comic`, `web/public/og`, the favicons and app icons in `web/public`, `extension/icons`): © 2026 Sniff, all rights reserved.
- The music in `web/public/music`: tracks by Shane Ivers ([silvermansound.com](https://www.silvermansound.com)), CC BY 4.0.
- The fonts in `web/public/fonts`: SIL Open Font License, see the OFL files next to each font.
