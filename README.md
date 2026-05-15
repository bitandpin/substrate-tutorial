# Substrate Tutorial

A minimal Substrate-based solochain using AURA for block production and GRANDPA
for finality. Built against the [polkadot-sdk](https://github.com/paritytech/polkadot-sdk)
`stable2603` branch.

## Toolchain

```bash
rustup show
rustup target add wasm32v1-none
```

The toolchain file pins Rust 1.93.0 — the version polkadot-sdk `stable2603` was
built and tested against.

## Build

```bash
cargo build --release
```

## Run a dev node

```bash
./target/release/substrate-tutorial --dev
```

`--dev` selects the development chain spec: a single-validator (Alice) chain
with `Alice`, `Bob`, `AliceStash` and `BobStash` endowed at genesis. State is
purged on restart unless `--base-path` is set.

## Run a local two-node testnet

Use the `local` chain spec on both nodes (Alice + Bob as authorities):

```bash
./target/release/substrate-tutorial --chain local --alice --base-path /tmp/substrate-tutorial/alice
./target/release/substrate-tutorial --chain local --bob   --base-path /tmp/substrate-tutorial/bob \
  --bootnodes /ip4/127.0.0.1/tcp/30333/p2p/<alice-peer-id>
```

## Chain parameters

| Property              | Value                       |
| --------------------- | --------------------------- |
| Block time            | 6 s (AURA)                  |
| Finality              | GRANDPA                     |
| Token symbol          | UNIT (12 decimals)          |
| Existential deposit   | 1 mUNIT                     |
| SS58 prefix           | 42                          |
| Spec / impl version   | `100` / `1`                 |

## Pallets

`System`, `Timestamp`, `Aura`, `Grandpa`, `Balances`, `TransactionPayment`.
