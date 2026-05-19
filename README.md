# Substrate Tutorial

A Substrate-based solochain with BABE block production, GRANDPA finality, and
NPoS validator economics with equivocation and liveness slashing. Built against
the [polkadot-sdk](https://github.com/paritytech/polkadot-sdk) `stable2603` branch.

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
with `Alice`, `Bob`, `AliceStash` and `BobStash` endowed at genesis. Alice is
bonded as the genesis validator with 100 UNIT and marked invulnerable. State
is purged on restart unless `--base-path` is set.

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
| Sessions per era      | 144 (≈ 24 h)                           |
| Bonding duration      | 28 eras (≈ 28 days)                    |
| Slash defer duration  | 27 eras                                |
| Primary slot prob.    | 1/4                                    |
| Reward curve          | Polkadot (2.5%–10%, target 50% staked) |
| Token symbol          | UNIT (12 decimals)                     |
| Existential deposit   | 1 mUNIT                                |
| Genesis validator bond| 100 UNIT                               |
| SS58 prefix           | 42                                     |
| Spec / impl version   | `102` / `1`                            |

## Pallets

12 pallets, indices 0–11:

`System`, `Babe`, `Timestamp`, `Authorship`, `Balances`, `TransactionPayment`,
`Staking`, `Session`, `Historical`, `Grandpa`, `ImOnline`, `Offences`.

### Session keys

Three keys per validator: `babe` (sr25519), `grandpa` (ed25519), `im_online`
(sr25519). Rotate with `author_rotateKeys` against a validator RPC port and
submit the resulting blob via `session.setKeys` from the validator's stash
account.

### Validator economics

NPoS with on-chain Phragmén election. Validators bond UNIT, optionally
nominators delegate stake to them (up to 16 nominations per nominator), and
each era an on-chain election picks up to 100 validators by total backing.
Rewards follow the Polkadot reward curve: ~2.5% min inflation, ~10% max,
targeting 50% of total issuance staked. Reward dust (`RewardRemainder`) is
burned for now; slashes accumulate in a holding account until a treasury
exists.

### Slashing

- **BABE / GRANDPA equivocation** — provable double-signing by a validator;
  reported through the `sp_consensus_*` runtime APIs (real `KeyOwnerProof`
  now, not stubbed), prosecuted by `pallet_offences`.
- **Liveness (ImOnline)** — validators send unsigned heartbeats each session;
  missing heartbeats trigger an `UnresponsivenessOffence`.

Slashes are deferred 27 eras before execution. Genesis validators are marked
invulnerable.

## JSON-RPC

Beyond the standard `chain_*` / `state_*` / `system_*` namespaces:

- `babe_epochAuthorship` (which authorities are eligible per slot of the
  current epoch — `sc_consensus_babe_rpc`)
- `grandpa_roundState`, `grandpa_proveFinality`,
  `grandpa_subscribeJustifications` (`sc_consensus_grandpa_rpc`)
- `pallet_staking_runtime_api::StakingApi`: `nominations_quota`,
  `eras_stakers_page_count`, `pending_rewards` — accessed by frontends
  through the standard `state_call` path.

## Caveats

- **No governance yet.** Administrative calls (`force_new_era`,
  `cancel_deferred_slash`, `set_code`) still require `EnsureRoot`, which has
  no on-chain reach. Lesson 4 introduces OpenGov so referenda can dispatch
  through Root and admin tracks.
- **No bags-list, no nomination-pools, no multi-phase election.** On-chain
  Phragmén is fine up to ~1000 stakers. Beyond that, add those pallets.
- **Existing databases must be purged** when crossing a runtime version
  boundary (spec_version changes).
