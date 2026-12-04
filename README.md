# stellarsage-contract

The `oracle-escrow` Soroban contract (Rust, soroban-sdk 23) behind StellarSage, a pay-per-question human oracle on Stellar. It holds each question's USDC payment and moves it exactly once: `Pending → Resolved | Refunded`.

| Method | Auth | Effect |
|---|---|---|
| `initialize(admin, token, platform)` | admin | One-time setup |
| `submit(payer, question_id, amount)` | payer | Locks `amount` USDC, creates a Pending question |
| `resolve(question_id, workers)` | admin | 20% fee + integer dust → platform, 80% split evenly across `workers` |
| `refund(question_id)` | admin | Full amount back to the payer; only from Pending |
| `get_question(question_id)` | none | Read |

Errors: `AlreadyInitialized=1 NotInitialized=2 InvalidAmount=3 QuestionAlreadyExists=4 QuestionNotFound=5 QuestionNotPending=6 NoWorkers=7`.

```bash
cargo test                 # 12 tests
stellar contract build
stellar contract deploy --wasm target/wasm32v1-none/release/oracle_escrow.wasm --source <admin> --network testnet
stellar contract invoke --id <CID> --source <admin> --network testnet -- \
  initialize --admin <ADMIN> --token CBIELTK6YBZJU5UP2WWQEUCYKLPU6AUNZ2BQ4WWFEIE3USCIHMXQDAMA --platform <ADMIN>
```

Live on testnet: [`CA2IFVQOVRHYKB3API5YYAA4OYOUY34WFZ4DZ72KTL7XQ2QIQIJR7PBW`](https://stellar.expert/explorer/testnet/contract/CA2IFVQOVRHYKB3API5YYAA4OYOUY34WFZ4DZ72KTL7XQ2QIQIJR7PBW). Put the contract ID in [stellarsage-backend](https://github.com/Romansage6/stellarsage-backend)'s `ORACLE_CONTRACT_ID`.

v1 limit: only the admin key can settle. There is no payer-callable timeout refund yet.

## StellarSage repositories

| Repo | Role |
|---|---|
| [stellarsage-contract](https://github.com/Romansage6/stellarsage-contract) | Soroban escrow contract: custodies USDC, pays workers or refunds |
| [stellarsage-backend](https://github.com/Romansage6/stellarsage-backend) | Oracle service: HTTP 402 flow, worker dispatch, reconciliation, settlement, gas sponsorship |
| [stellarsage-app](https://github.com/Romansage6/stellarsage-app) | Worker web app, headless demo scripts, e2e check |
| [stellarsage](https://github.com/Romansage6/stellarsage) | Original monorepo, frozen as of 2026-12-04. All development happens in the three repos above |

How they connect: the **app** and **demo scripts** call the **backend** over HTTP/SSE; the **backend** is the only caller of the **contract**'s `resolve`/`refund`; payers sign `submit` on the **contract** directly. Testnet contract: `CA2IFVQOVRHYKB3API5YYAA4OYOUY34WFZ4DZ72KTL7XQ2QIQIJR7PBW`.

## License

Apache-2.0
