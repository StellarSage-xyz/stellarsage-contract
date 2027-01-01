# stellarsage-contract

[![CI](https://github.com/StellarSage-xyz/stellarsage-contract/actions/workflows/ci.yml/badge.svg)](https://github.com/StellarSage-xyz/stellarsage-contract/actions/workflows/ci.yml) [![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE) ![Network: Stellar testnet](https://img.shields.io/badge/network-Stellar%20testnet-7d00ff) ![Status: v0.1 testnet](https://img.shields.io/badge/status-v0.1%20testnet-orange) [![Issues](https://img.shields.io/github/issues/StellarSage-xyz/stellarsage-contract)](https://github.com/StellarSage-xyz/stellarsage-contract/issues)

> The Soroban escrow contract behind StellarSage: it locks each question's USDC and releases it exactly once, either to the workers who answered or back to the payer.

Part of **StellarSage**: study answers, checked by people, settled on Stellar. See [Architecture and repositories](#architecture-and-repositories) for how the three repos fit together.

## Contents

- [What is StellarSage?](#what-is-stellarsage)
- [Built on Stellar](#built-on-stellar)
- [How it works](#how-it-works)
- [Architecture and repositories](#architecture-and-repositories)
- [This repository](#this-repository)
- [Getting started](#getting-started)
- [Reference](#reference)
- [Testing](#testing)
- [Roadmap](#roadmap)
- [Security model and known limitations](#security-model-and-known-limitations)
- [Contributing](#contributing)

## What is StellarSage?

StellarSage gives students a **second opinion on a study answer**. You type the question and the answer you came up with, and people who are online say if it's correct. You pay 0.25 USDC, and only if enough of them agree. Otherwise you get all of it back.

**Who it's for:** adult learners, 18 or over, who study on their own or at a university and have nobody to ask right now. Study tools and AI tutors can use the same thing through one HTTP endpoint.

**What it isn't:** the people who answer are not verified teachers, so an answer is a second opinion, not a grade. It is not for children, exams or graded work. Nothing checks age or qualifications yet, which has to be solved before any use in schools.

In the code and the API, the people who answer are called *workers* and the service is called the *oracle*.

**The promise:** every paid question ends in exactly one of two ways:

| Outcome | When | What happens to the 0.25 USDC |
|---|---|---|
| **Resolved** | Enough workers answered and a confident majority agreed | 80% is split evenly across the workers who matched the consensus, and 20% goes to the platform |
| **Refunded** | Too few answers, no clear majority, or the payout failed for any reason | 100% goes back to the payer |

The escrow contract enforces this: each question can be settled only once, and only into one of those two states. The system fails closed: when in doubt, it refunds. Until it's settled, the payment waits in escrow. From v0.2, if the backend never settles it, anyone can trigger a full refund to the payer after 720 ledgers (about 1 hour).

> **v0.2 is live on testnet** since 31 December 2026. The earlier v0.1 contract used `initialize`, identified questions by `question_id` alone, and had no `reclaim` or events; the v0.2 backend and app don't work with it. The contract is unaudited: testnet only.

> **Status: v0.1 live, Stellar testnet only.** The full loop has run end to end on testnet ([payout](https://stellar.expert/explorer/testnet/tx/b60eb3fd19393e16a09e58c9455b2ec141e0d949ab4426c3dfdcaf0d4c803a37), [refund](https://stellar.expert/explorer/testnet/tx/310377138f45a970c3334014778e4dbd84d7ff408e89532af8756a5ab34420ad), [zero-XLM payment](https://stellar.expert/explorer/testnet/tx/4bd23f7c6b7dc14b92b0b76eb0e7057113b01456876a87673cfa7e0028fa14d4)). The contract has **not been audited**, only the landing page is hosted, and several safety items on the [roadmap](#roadmap) must land before mainnet. Don't use it with real funds.

### Verify it in 2 minutes

- **Landing page:** [https://stellarsage-xyz.github.io/stellarsage-app/](https://stellarsage-xyz.github.io/stellarsage-app/)
- **Escrow contract on testnet (v0.2):** [`CAVC…23IW` on stellar.expert](https://stellar.expert/explorer/testnet/contract/CAVCIOGZD4CXIGLPFDFX33IRYYEMM73OZY4AGV2EB3THJGQCI6X623IW)
- **A resolved question** (0.25 USDC escrowed, split between the matching workers and the platform): [b60eb3fd…](https://stellar.expert/explorer/testnet/tx/b60eb3fd19393e16a09e58c9455b2ec141e0d949ab4426c3dfdcaf0d4c803a37)
- **A refunded question** (workers disagreed, so the payer got 100% back): [310377…](https://stellar.expert/explorer/testnet/tx/310377138f45a970c3334014778e4dbd84d7ff408e89532af8756a5ab34420ad)
- **A zero-XLM payment** (the asker held no XLM; the platform paid the fee by fee-bump): [4bd23f7c…](https://stellar.expert/explorer/testnet/tx/4bd23f7c6b7dc14b92b0b76eb0e7057113b01456876a87673cfa7e0028fa14d4)
- **CI on every PR:** [contract](https://github.com/StellarSage-xyz/stellarsage-contract/actions/workflows/ci.yml) · [backend](https://github.com/StellarSage-xyz/stellarsage-backend/actions/workflows/ci.yml) · [app](https://github.com/StellarSage-xyz/stellarsage-app/actions/workflows/ci.yml)

The worker app and the oracle API are not hosted yet; run them locally with [Getting started](#getting-started).

## Built on Stellar

| Stellar feature | Used in | What it does here |
|---|---|---|
| **Soroban smart contract** (Rust, `soroban-sdk` 23) | contract | Holds each question's USDC in escrow and settles it exactly once: resolve or refund |
| **USDC through the Stellar Asset Contract** (SEP-41 token interface) | contract, backend | Payments, payouts and refunds are SAC `transfer` calls on Circle's testnet USDC |
| **Stellar RPC** (`simulateTransaction`, `prepareTransaction`, `sendTransaction`, `getTransaction`) | backend, demo-agent | Builds, simulates and submits every contract call |
| **Sponsored reserves** (CAP-33) | backend | The platform pays the XLM reserve for a new worker's account and USDC trustline |
| **Fee-bump transactions** (CAP-15) | backend | The platform pays the network fee, so an asker can pay with zero XLM |
| **Horizon** | backend | Loads accounts and submits the classic onboarding transaction |
| **Stellar Wallets Kit** 2.8 | app | Multi-wallet connect and signing (Freighter, xBull, Albedo, LOBSTR and others) |
| **`@stellar/stellar-sdk`** 17 and **stellar CLI** 27 | all | Transaction building and XDR; contract build, optimisation and deploy |

## How it works

StellarSage has three kinds of user.

### 1. Asker: pays for an answer

1. **Ask.** `POST /oracle {"question": "..."}`. The backend replies **`402 Payment Required`** with a `questionId`, the price (0.25 USDC) and the escrow contract to pay.
2. **Pay.** Sign and submit `submit(payer, questionId, 2500000)` on the escrow contract, which locks 0.25 USDC. No XLM? Sign the same call and send it to `POST /sponsor/pay`; the platform pays the network fee.
3. **Get the answer.** Repeat the `POST /oracle` with the headers `X-Payment-Tx` and `X-Question-Id`. The request stays open while workers answer (up to 45 seconds), then returns `outcome: "resolved"` with the consensus answer and payout transaction, or `outcome: "refunded"` with the reason and refund transaction.

### 2. Worker: answers and gets paid

1. **Connect** a Stellar wallet (Freighter, LOBSTR, xBull, Albedo, Hana, HOT Wallet…) in the worker app.
2. **Onboard for free.** The platform sponsors the account and the USDC trustline, so the worker needs **0 XLM**.
3. **Go online.** Questions arrive in real time over Server-Sent Events, with a countdown.
4. **Answer.** If the answer matches the consensus, the worker's share arrives in their wallet in the same transaction that settles the question. There are no invoices and no payout schedule.

### 3. Operator: runs the platform

Deploys the escrow contract, holds its admin key in the backend, and runs the backend. The admin key is the only key that can call `resolve` or `refund`. Whoever holds it chooses which addresses `resolve` pays, so it must be kept safe; the contract fixes the 80/20 split and allows each question to be settled only once.

### One paid question, end to end

```mermaid
sequenceDiagram
    autonumber
    participant A as Asker
    participant B as Backend
    participant C as Escrow contract
    participant W as Workers
    participant L as Claude
    A->>B: POST /oracle {question}
    B-->>A: 402 {questionId, price, contractId}
    A->>C: submit(payer, questionId, 0.25 USDC)
    Note over C: USDC locked, status Pending
    A->>B: POST /oracle + X-Payment-Tx, X-Question-Id
    B->>C: get_question (read-only check)
    B->>W: SSE "question" to every online worker
    W->>B: POST /app/answer (until quorum or timeout)
    B->>L: reconcile answers (exact-match vote if unavailable)
    alt confident consensus
        B->>C: resolve(payer, questionId, matching workers)
        C-->>W: share each, fee + dust to platform
    else anything else
        B->>C: refund(payer, questionId)
        C-->>A: full 0.25 USDC back
    end
    Note over A,C: If the backend never settles, anyone can call<br/>reclaim(payer, questionId) after 720 ledgers: full refund to the payer
    B-->>A: 200 {outcome, answer or reason, tx hash}
```

## Architecture and repositories

StellarSage is split into three repositories, one per component. They're deployed and versioned separately, and they talk to each other only through the interfaces shown below.

| Repository | Role |
|---|---|
| [`stellarsage-contract`](https://github.com/StellarSage-xyz/stellarsage-contract) | Soroban escrow contract **← you are here** |
| [`stellarsage-backend`](https://github.com/StellarSage-xyz/stellarsage-backend) | Oracle service and API |
| [`stellarsage-app`](https://github.com/StellarSage-xyz/stellarsage-app) | Worker app, demo agents, e2e check, landing page |

```mermaid
flowchart LR
    subgraph app["stellarsage-app"]
        UI["Worker web app"]
        DEMO["Demo agents<br/>ask · worker-sim · sponsored-demo"]
        LAND["Landing page"]
    end
    subgraph backend["stellarsage-backend"]
        API["Express API<br/>402 · SSE · sponsorship"]
        REC["Reconciliation<br/>Claude + exact-match fallback"]
    end
    subgraph contract["stellarsage-contract"]
        ESC["oracle-escrow<br/>(Soroban)"]
    end
    USDC[("USDC<br/>Stellar Asset Contract")]
    UI -- "HTTP + SSE" --> API
    DEMO -- "HTTP" --> API
    DEMO -- "signs submit()" --> ESC
    API --> REC
    API -- "admin-signed resolve / refund<br/>read-only get_question" --> ESC
    ESC -- "transfer" --> USDC
```

**How they connect:**

- **app → backend:** the worker app and the demo agents use the backend's HTTP API (`/oracle`, `/sponsor/*`, `/app/events`, `/app/answer`). They don't hold any platform secrets.
- **backend → contract:** the backend is the **only** caller of `resolve` and `refund`, signing with the contract's admin key. It reads payment state through a free, read-only `get_question` simulation.
- **payers → contract:** payers sign `submit` themselves, so the backend never holds payer or worker keys.
- **anyone → contract:** `reclaim` needs no signature from the payer or the platform. It only ever pays the payer, and only after the timeout.
- **Shared settings:** the contract ID (`ORACLE_CONTRACT_ID` in the backend) and the USDC asset (code, issuer and asset contract ID) must match across all three repos.

**Live on testnet (v0.2):** contract [`CAVCIOGZD4CXIGLPFDFX33IRYYEMM73OZY4AGV2EB3THJGQCI6X623IW`](https://stellar.expert/explorer/testnet/contract/CAVCIOGZD4CXIGLPFDFX33IRYYEMM73OZY4AGV2EB3THJGQCI6X623IW) · USDC asset contract `CBIELTK6YBZJU5UP2WWQEUCYKLPU6AUNZ2BQ4WWFEIE3USCIHMXQDAMA` (Circle testnet issuer `GBBD47…FLA5`).

### Economics

| | Stroops (7 decimals) | USDC |
|---|---|---|
| Price per question | 2,500,000 | 0.25 |
| Platform fee (20%) | 500,000 | 0.05 |
| Worker pool (80%) | 2,000,000 | 0.20 |
| Each of 3 matching workers | 666,666 | 0.0666666 |
| Rounding dust (to platform) | 2 | 0.0000002 |

All the maths is done in integers inside the contract. Rounding dust always goes to the platform and is never lost.

## This repository

`oracle-escrow` is the only part of StellarSage that ever holds money. It's written in Rust with `soroban-sdk` 23, built `#![no_std]`, and is a few hundred lines with no dependencies beyond the SDK.

```
stellarsage-contract/
├── Cargo.toml                    # workspace + size-optimised release profile
└── contracts/oracle-escrow/
    ├── Cargo.toml
    └── src/
        ├── lib.rs                # contract: storage, types, errors, methods
        └── test.rs               # 33 tests (mocked auth, test USDC asset contract)
```

## Getting started

**Prerequisites:** Rust (stable) with the `wasm32v1-none` target, and the [Stellar CLI](https://developers.stellar.org/docs/tools/cli) v23 or later.

```bash
git clone https://github.com/StellarSage-xyz/stellarsage-contract && cd stellarsage-contract
cargo test                  # 33 tests
stellar contract build      # → target/wasm32v1-none/release/oracle_escrow.wasm (9,455 bytes; CI limit 10,240)
```

**Deploy on testnet.** The constructor arguments go after `--`. Setup happens in the same transaction as the deployment, so nobody can configure the contract before you do.

```bash
stellar keys generate admin --network testnet --fund
stellar contract deploy --wasm target/wasm32v1-none/release/oracle_escrow.wasm \
  --source admin --network testnet -- \
  --admin $(stellar keys address admin) \
  --token CBIELTK6YBZJU5UP2WWQEUCYKLPU6AUNZ2BQ4WWFEIE3USCIHMXQDAMA \
  --platform $(stellar keys address admin)               # prints <CONTRACT_ID>
```

Check the three addresses before you deploy: they can never be changed.

**Next:** put `<CONTRACT_ID>` and the admin key into [stellarsage-backend](https://github.com/StellarSage-xyz/stellarsage-backend) as `ORACLE_CONTRACT_ID`, `PLATFORM_SECRET` and `PLATFORM_ADDRESS`. The platform account needs a USDC trustline to receive fees.

## Reference

This describes v0.2. A question is identified by **`(payer, question_id)`**, so two payers can use the same `question_id` without affecting each other, and nobody can occupy another payer's ID.

### Methods

| Method | Who must sign | Effect | Errors |
|---|---|---|---|
| `__constructor(admin, token, platform)` | deployer | Runs once, as part of the deployment | none |
| `submit(payer, question_id: u64, amount: i128)` | payer | Moves `amount` from the payer into escrow and creates a `Pending` question | `InvalidAmount`, `QuestionAlreadyExists` |
| `resolve(payer, question_id, workers: Vec<Address>)` | admin | 20% fee plus rounding dust to the platform, the other 80% split evenly across `workers`, then sets `Resolved` | `QuestionNotFound`, `QuestionNotPending`, `NoWorkers`, `TooManyWorkers`, `DuplicateWorker` |
| `refund(payer, question_id)` | admin | Returns the full amount to the payer and sets `Refunded` | `QuestionNotFound`, `QuestionNotPending` |
| `reclaim(payer, question_id)` | anyone | Same as `refund`, but only from ledger `created_at + 720` (about 1 hour) | `QuestionNotFound`, `QuestionNotPending`, `TimeoutNotReached` |
| `get_question(payer, question_id)` | anyone | Reads `{ payer, amount, status, created_at }` | `QuestionNotFound` |

**Limits and rules**

- `resolve` takes **1 to 20 workers**. Duplicates are rejected, not merged, because a duplicate means the caller has a bug. Callers should cap their quorum at 20.
- `resolve` is all or nothing. If any one worker can't receive the token (for example, no trustline), the whole call fails, the question stays `Pending`, and it can still be refunded.
- Zero-value transfers are skipped. This only matters for tiny amounts, where the fee or the share rounds down to 0.
- `submit` accepts any amount above 0. The contract doesn't know the price, so the backend must check `amount` before it dispatches a question.
- From the timeout on, `reclaim` can race with a late `resolve`. Whichever lands first wins, and the other fails with `QuestionNotPending`.
- **Callers must check `created_at` before dispatching a question.** If the timeout has passed, or could pass while workers are answering, the payer could get both the answer and the refund. Dispatch only when enough ledgers remain to finish and settle.

### Storage and TTL

| Key | Value | Storage type |
|---|---|---|
| `Admin`, `Token`, `Platform` | `Address` | instance |
| `Question(Address, u64)` (payer, question_id) | `{ payer, amount, status, created_at }` | persistent |

`Status` only moves `Pending → Resolved` or `Pending → Refunded`. No settlement method runs on a question that isn't `Pending`, which is why a refund can never undo a payout.

Every write extends a question entry to 500,000 ledgers (about 29 days) once fewer than 100,000 remain. The contract instance and its code live longer on a rolling basis: the deployment, `resolve` and `refund` extend them to 257,280 ledgers (about 15 days) once fewer than 240,000 remain. `submit` and `reclaim` never do, because rent for the code is large (measured on testnet: about 4.5 XLM for 400,000 ledgers) and would land on whichever user happened to call next. The admin account pays it instead, about a day at a time while questions are being settled, so keep that account funded with XLM. If nothing is settled for about two weeks, the instance and code are archived; no funds are lost, but the next call has to restore them first.

### Events

Each state-changing call emits exactly one event of its own, next to the token contract's `transfer` events. The data is a map with the field names shown.

| Topics | Data |
|---|---|
| `"submit", payer, question_id` | `{ amount }` |
| `"resolve", payer, question_id` | `{ workers, share, platform_amount }`: `share` is paid to each worker, `platform_amount` is fee plus dust |
| `"refund", payer, question_id` | `{ amount }` |
| `"reclaim", payer, question_id` | `{ amount }` |

### Error codes

`InvalidAmount = 3` · `QuestionAlreadyExists = 4` · `QuestionNotFound = 5` · `QuestionNotPending = 6` · `NoWorkers = 7` · `DuplicateWorker = 8` · `TooManyWorkers = 9` · `TimeoutNotReached = 10`. New codes are always added at the end; existing numbers never change. Codes 1 and 2 belonged to v0.1's `initialize` and won't be reused.

### Immutability and migration

**Decision: the contract is immutable.** It has no upgrade method and no setters. An upgrade key could replace the payout rules while funds are in escrow, so payers would have to trust that key with everything. Without one, the deployed code is the whole promise. The cost is that a bug fix, or a change of admin or platform address, needs a new contract. Questions are short-lived, so there is little state to move.

To migrate (this runbook has not been rehearsed on testnet yet):

1. Build the new version, run the tests, and deploy it with the constructor arguments above. Record the new contract ID and wasm hash.
2. Try `submit` → `resolve` and `submit` → `refund` on the new contract with a test payer.
3. Stop issuing new questions against the old contract. Wait until every issued payment request has expired.
4. Drain the old contract: let the backend settle each `Pending` question. Keep the old admin key until this is finished.
5. Set `ORACLE_CONTRACT_ID` to the new ID in the backend, restart it, and update the ID wherever the app and READMEs show it.
6. For anything still `Pending` on the old contract, call `reclaim(payer, question_id)` once its timeout passes. v0.1 has no `reclaim`, so when moving from v0.1 the admin must `refund` those questions instead.
7. Check that the old contract's token balance is 0, then retire its admin key.

## Testing

```bash
cargo test
```

The tests cover:

- **Submit:** funds locked, duplicate and reused IDs, two payers using the same ID, invalid amounts, not enough balance.
- **Resolve:** fee, split and dust; zero, duplicate, 20 and 21 workers; an amount of 1; the largest possible amount; a worker who can't be paid.
- **Refund and reclaim:** full refunds; reclaim before, exactly at and after the timeout; reclaim with no signatures; settling twice in every order.
- **Auth:** `submit` needs the payer, and `resolve` and `refund` reject every signer but the admin.
- **TTL and events:** settlements extend the instance in small steps, calls that users pay for never do, and every state-changing call emits exactly one event.
- **Payout property:** for 1 to 20 workers and fixed plus seeded pseudo-random amounts up to `i64::MAX`, platform + n × share equals the amount, dust is smaller than n, no transfer is zero, and escrow ends at 0.

## Roadmap

Each item links to its tracking issue. Ticked contract items are live on testnet. Work moves top to bottom: nothing goes to mainnet before Milestone 1 is done.

### ✅ Milestone 0: Testnet v0.1 (done)
- [x] Escrow contract: `submit / resolve / refund / get_question`, 12 unit tests, deployed to testnet
- [x] Backend: 402 flow, live worker dispatch, Claude reconciliation with a deterministic fallback, fail-closed settlement
- [x] Sponsored onboarding and fee-bumped payments (payers and workers need 0 XLM), with protections against abuse
- [x] Worker app with multi-wallet connect, demo agents, and a headless wallet-connect check
- [x] End-to-end proof on testnet: resolved, refunded, and zero-XLM paths
- [x] Split into three repositories; landing page

### 🔒 Milestone 1: Safety hardening (next, blocks everything else)
- [x] Extend the contract's instance TTL so it can't expire: [contract#1](https://github.com/StellarSage-xyz/stellarsage-contract/issues/1)
- [x] Stop question-ID squatting on-chain by keying questions by payer: [contract#2](https://github.com/StellarSage-xyz/stellarsage-contract/issues/2)
- [ ] Unguessable question IDs: [backend#1](https://github.com/StellarSage-xyz/stellarsage-backend/issues/1)
- [x] Let payers reclaim their payment after a timeout if the backend disappears: [contract#3](https://github.com/StellarSage-xyz/stellarsage-contract/issues/3)
- [ ] Persist pending questions and refund orphaned payments after a restart: [backend#2](https://github.com/StellarSage-xyz/stellarsage-backend/issues/2)
- [ ] Authenticate workers with a signed challenge: [backend#3](https://github.com/StellarSage-xyz/stellarsage-backend/issues/3), and fix the two-tab loop [app#1](https://github.com/StellarSage-xyz/stellarsage-app/issues/1)
- [ ] Rate-limit `/oracle` and the sponsor routes: [backend#4](https://github.com/StellarSage-xyz/stellarsage-backend/issues/4)
- [ ] Unit-test every fail-closed branch: [backend#8](https://github.com/StellarSage-xyz/stellarsage-backend/issues/8)

### ⚙️ Milestone 2: Reliability and developer experience
- [x] Contract: reject duplicate workers [contract#4](https://github.com/StellarSage-xyz/stellarsage-contract/issues/4), cap workers [contract#5](https://github.com/StellarSage-xyz/stellarsage-contract/issues/5), emit events [contract#6](https://github.com/StellarSage-xyz/stellarsage-contract/issues/6), payout property tests [contract#9](https://github.com/StellarSage-xyz/stellarsage-contract/issues/9)
- [ ] Backend: only fee-bump issued questions [backend#5](https://github.com/StellarSage-xyz/stellarsage-backend/issues/5), require payable workers [backend#6](https://github.com/StellarSage-xyz/stellarsage-backend/issues/6), result recovery via `GET /oracle/:id` [backend#7](https://github.com/StellarSage-xyz/stellarsage-backend/issues/7), golden-set evaluation for reconciliation [backend#9](https://github.com/StellarSage-xyz/stellarsage-backend/issues/9)
- [ ] App: default the backend URL to the page's own origin [app#5](https://github.com/StellarSage-xyz/stellarsage-app/issues/5), browser test of the full worker flow [app#6](https://github.com/StellarSage-xyz/stellarsage-app/issues/6), worker-sim reconnects [app#8](https://github.com/StellarSage-xyz/stellarsage-app/issues/8)
- [ ] CI in every repo: [contract#10](https://github.com/StellarSage-xyz/stellarsage-contract/issues/10) · [backend#10](https://github.com/StellarSage-xyz/stellarsage-backend/issues/10) · [app#10](https://github.com/StellarSage-xyz/stellarsage-app/issues/10)

### 💸 Milestone 3: Worker experience
- [ ] Earnings and payout history in the app: [app#2](https://github.com/StellarSage-xyz/stellarsage-app/issues/2)
- [ ] Load the wallet kit only when Connect is clicked (smaller bundle): [app#3](https://github.com/StellarSage-xyz/stellarsage-app/issues/3)
- [ ] Mobile and in-wallet-browser support: [app#4](https://github.com/StellarSage-xyz/stellarsage-app/issues/4)
- [ ] Accessibility pass: [app#7](https://github.com/StellarSage-xyz/stellarsage-app/issues/7)
- [ ] Remember the connected wallet: [app#9](https://github.com/StellarSage-xyz/stellarsage-app/issues/9)
- [ ] Host the worker app, backend and landing page (no issue yet)

### 🌐 Milestone 4: Mainnet
- [ ] Two-step admin key rotation: [contract#7](https://github.com/StellarSage-xyz/stellarsage-contract/issues/7)
- [x] Decide on upgradability: immutable, see [Immutability and migration](#immutability-and-migration), [contract#8](https://github.com/StellarSage-xyz/stellarsage-contract/issues/8)
- [ ] Rehearse the migration runbook on testnet: [contract#8](https://github.com/StellarSage-xyz/stellarsage-contract/issues/8)
- [ ] Keep the admin key in a KMS or HSM, not in an env file (no issue yet)
- [ ] Independent security audit of the contract and the settlement path (no issue yet)
- [ ] Switch to mainnet: network passphrase, RPC and Horizon URLs, real USDC asset contract (no issue yet)

## Security model and known limitations

| Who | Holds | Can do |
|---|---|---|
| Payer | Their own Stellar key | Sign `submit`. Gets a full refund unless a confident consensus is reached. Can `reclaim` after the timeout |
| Worker | Their own Stellar key | Answer questions. Is paid by the contract and never signs a payout |
| Backend / platform | The contract's admin key | Call `resolve` and `refund`, choosing which addresses are paid. Pays sponsored fees and reserves |
| Contract | The escrowed USDC | The only place funds sit between payment and settlement |

**Known limitations.**
- One admin key settles everything, and it can't be rotated ([contract#7](https://github.com/StellarSage-xyz/stellarsage-contract/issues/7)). Until a question is settled or reclaimed, a stolen admin key could `resolve` it to any addresses.
- On the live v0.1 contract, payers can't reclaim their own funds after a timeout. v0.2 fixes this.
- Pending questions are kept in the backend's memory, so a restart after a payment can strand that payment.
- A worker is only identified by an address on an open connection, so one person can pose as many workers.
- There's no rate limiting, and each sponsored onboarding permanently locks about 1.5 XLM of platform funds.

Found a vulnerability? See [SECURITY.md](SECURITY.md). Please don't open a public issue.

## Contributing

Issues and pull requests are welcome. Start with the [roadmap](#roadmap) and the [open issues](https://github.com/StellarSage-xyz/stellarsage-contract/issues), and read [CONTRIBUTING.md](CONTRIBUTING.md). Cross-repo changes (for example a new contract method the backend calls) need a linked PR in each repo they touch.

## License

[Apache-2.0](LICENSE)
