# Contributing to StellarSage

Thanks for helping. StellarSage spans three repositories:
[contract](https://github.com/StellarSage-xyz/stellarsage-contract) · [backend](https://github.com/StellarSage-xyz/stellarsage-backend) · [app](https://github.com/StellarSage-xyz/stellarsage-app).

## Claiming an issue

1. Pick an open issue. New to the project? Start with **`good first issue`** or **`size: trivial`**. Each issue lists its Problem, Evidence, Scope, "Done when" checks and what is Out of scope.
2. Comment on the issue with a one-line plan ("I'll add a `DuplicateWorker` error and a test"). A maintainer replies and assigns it to you, usually within 48 hours. Wait for the assignment before starting, so two people don't build the same thing.
3. If an assigned issue has no PR or update for 7 days, it may be unassigned so someone else can take it. Say so if you need more time.
4. Open one PR per issue, with `Fixes #N` in the description, and tick the "Done when" boxes you've met.
5. If a change crosses repos (for example a new contract method the backend calls), open a linked PR in each repo and say which one has to merge first.

Sizes: **`size: trivial`** is small and self-contained; **`size: medium`** touches one component; **`size: high`** is cross-cutting or security-sensitive. For these, post a short design comment on the issue (approach, files touched, how you'll test it) and wait for a maintainer to approve it before writing code, because these changes touch escrowed funds or settlement.

## Checks to run before opening a PR

CI runs these on every PR, and a PR can't merge while they're red:

| Repo | Commands |
|---|---|
| contract | `cargo test`, then `stellar contract build` (the optimised wasm must stay under 10 KB) |
| backend | `npm ci`, `npm test`, `node --check src/*.js`, `npm audit --omit=dev --audit-level=high` |
| app | `cd app && npm ci && npm run build`; `node --check demo-agent/*.js`; serve with `npx vite preview --port 4173` and run `node e2e/run.mjs http://localhost:4173/` |

## Standards

- **Fail closed.** Any code path that settles money must end in exactly one `resolve` or `refund`. PRs that add a path without a test for it won't be merged.
- **No secrets in code or commits.** Use `.env` (git-ignored) and keep `.env.example` up to date.
- **Contract error codes are append-only.** Never renumber an existing code.

## Commit messages

Use the imperative mood with a short summary line ("Add payer timeout refund"), and refer to the issue (`Fixes #3`).

## Reporting security issues

Don't open a public issue. Use GitHub's private vulnerability reporting (**Security → Report a vulnerability**) as described in [SECURITY.md](SECURITY.md).
