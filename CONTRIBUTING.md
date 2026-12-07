# Contributing to StellarSage

Thanks for helping. StellarSage spans three repositories:
[contract](https://github.com/StellarSage-xyz/stellarsage-contract) · [backend](https://github.com/StellarSage-xyz/stellarsage-backend) · [app](https://github.com/StellarSage-xyz/stellarsage-app).

## Before you start

- Look at the roadmap in the README and the open issues. Comment on an issue before starting large work.
- One issue per PR. Keep diffs small and focused.
- If a change crosses repos (for example a new contract method the backend calls), open a linked PR in each repo and say which one has to merge first.

## Standards

- **Fail closed.** Any code path that settles money must end in exactly one `resolve` or `refund`. PRs that add a path without a test for it won't be merged.
- **No secrets in code or commits.** Use `.env` (git-ignored) and keep `.env.example` up to date.
- **Tests:** `cargo test` (contract), `npm test` (backend), `npm run build` plus `e2e/run.mjs` (app) must pass.
- **Contract error codes are append-only.** Never renumber an existing code.

## Commit messages

Use the imperative mood with a short summary line ("Add payer timeout refund"), and refer to the issue (`Fixes #3`).

## Reporting security issues

Don't open a public issue. See [SECURITY.md](SECURITY.md).
