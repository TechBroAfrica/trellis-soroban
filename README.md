# Trellis

Reusable, tested smart contracts for [Soroban](https://developers.stellar.org/docs/build/smart-contracts/overview), Stellar's smart contract platform.

Many Stellar apps need the same few building blocks: holding money until a condition is met, releasing it over time, or requiring several people to approve a payment. Trellis aims to provide those blocks so developers don't have to write them from scratch.

> **Warning: unaudited.** This code has not been security audited. Use it on testnet only. Do not use it with real funds.

## Contracts

| Contract | Status | What it does |
|----------|--------|--------------|
| [`escrow`](contracts/escrow) | Done (v0.1) | Locks tokens for a recipient. An arbiter releases or refunds. The depositor can reclaim after a deadline. |
| `vesting` | Planned | Releases tokens gradually on a schedule. |
| `multisig` | Planned | Requires M of N signers to approve a payment. |

A TypeScript client package for each contract is also planned.

## Escrow at a glance

1. `create(depositor, recipient, arbiter, token, amount, deadline)` locks funds and returns an escrow id.
2. The arbiter calls `release(id)` to pay the recipient, or `refund(id)` to return funds to the depositor.
3. If the arbiter does nothing, the depositor can call `reclaim(id)` after the deadline.

For a simple "client approves the work" flow, set `arbiter` to the depositor's own address.

## Getting started

You need [Rust](https://rustup.rs) and the [Stellar CLI](https://developers.stellar.org/docs/tools/cli/install-cli).

```bash
git clone https://github.com/<your-org>/trellis-soroban
cd trellis-soroban
cargo test
```

To build the contract for deployment (requires Stellar CLI v30 or newer):

```bash
rustup target add wasm32v1-none
stellar contract build
```

## Contributing

Contributions are welcome, including through [Drips Wave](https://www.drips.network/wave). Look for issues labeled `good first issue`, `docs`, or `tests`. Before opening a pull request, run:

```bash
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test --all
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for details.

## License

MIT. See [LICENSE](LICENSE).
# trellis-soroban
