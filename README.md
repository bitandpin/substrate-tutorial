# Substrate Tutorial

A minimal Substrate-based solochain with BABE block production and GRANDPA
finality. Validator session keys rotate through `pallet-session` at epoch
boundaries. Built against the
[polkadot-sdk](https://github.com/paritytech/polkadot-sdk) `stable2603` branch.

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

| Property              | Value                                  |
| --------------------- | -------------------------------------- |
| Block production      | BABE (`PrimaryAndSecondaryPlainSlots`) |
| Finality              | GRANDPA                                |
| Block / slot time     | 6 s                                    |
| Epoch length          | 100 slots (≈ 10 min)                   |
| Primary slot prob.    | 1/4                                    |
| Token symbol          | UNIT (12 decimals)                     |
| Existential deposit   | 1 mUNIT                                |
| SS58 prefix           | 42                                     |
| Spec / impl version   | `101` / `1`                            |

## Pallets

8 pallets, indices 0–7:

`System`, `Babe`, `Timestamp`, `Authorship`, `Session`, `Grandpa`, `Balances`,
`TransactionPayment`.

### Session keys

Two keys per validator: `babe` (sr25519) and `grandpa` (ed25519). Set at
genesis; future lessons will wire rotation through `pallet_session::set_keys`
against a validator's controller account.

## JSON-RPC

Beyond the standard `chain_*` / `state_*` / `system_*` namespaces:

- `babe_epochAuthorship` (which authorities are eligible per slot of the
  current epoch — `sc_consensus_babe_rpc`)
- `grandpa_roundState`, `grandpa_proveFinality`,
  `grandpa_subscribeJustifications` (`sc_consensus_grandpa_rpc`)

## Caveats

- **Equivocation reporting is stubbed.** `KeyOwnerProof = sp_core::Void` and
  `EquivocationReportSystem = ()` — provable double-signing offences would be
  recognised by BABE/GRANDPA but cannot be prosecuted on-chain. Lesson 3
  (staking + offences) wires this up.
- **No session manager.** `SessionManager = ()`, so the genesis validator set
  never rotates. Lesson 3 introduces NPoS, after which the validator set is
  reseeded every era by an on-chain election.
- **Existing databases must be purged** when crossing a runtime version
  boundary (spec_version changes).
