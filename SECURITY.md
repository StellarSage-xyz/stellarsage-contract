# Security policy

StellarSage moves money. Please report vulnerabilities privately.

## Reporting

Use GitHub's **private vulnerability reporting** on this repository (Security tab → *Report a vulnerability*). Include the affected component, the steps to reproduce, and the impact. Please don't open public issues or PRs for vulnerabilities.

We aim to acknowledge reports within 3 business days.

## Scope

- `stellarsage-contract`: escrow logic, authorisation, payout maths, storage and TTL
- `stellarsage-backend`: settlement path, sponsorship and fee-bump abuse, worker identity, injection into reconciliation
- `stellarsage-app`: wallet signing flows, XSS, leaking keys or secrets

## Status

v0.1 runs on **Stellar testnet only** and has **not been audited**. Known limitations are listed in the README and tracked as public issues. Reports of those exact items are still welcome if you've found a new way to exploit them.
