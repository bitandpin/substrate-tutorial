# Lesson 7 — H160: an Ethereum-flavored account model

> **Commit:** [`2931bdb`](https://github.com/bitandpin/substrate-tutorial/commit/2931bdb) — *Make accounts Ethereum-native: H160 addresses and secp256k1 signatures*
>
> **Reading time:** ~10 min.
>
> **Where we are.** After lesson 6 we have a full institutional substrate solochain — BABE/GRANDPA, NPoS, OpenGov, treasury, identity bundle — running with 32-byte `AccountId32` addresses signed by `MultiSignature` (sr25519 + ed25519 + ecdsa wrapped in an enum). Every account is something like `5GrwvaEF5zXb26Fz9rcQpDWS57CtERHpNehXCPcNoHGKutQY` in SS58 form. This lesson tears that out and replaces it with **20-byte H160 addresses signed by secp256k1**, the same address format and signature scheme Ethereum uses. Spec version 105 → 106.

## Goal

Two consequential things land together:

1. **The runtime's account type becomes `AccountId20` (H160) instead of `AccountId32`.** All storage keyed by `AccountId` — balances, identity, staking, governance, treasury, proxies — keys on 20 bytes instead of 32. Every type derived from the account chain (`Signature`, `Address`, `Lookup`) shifts to match.
2. **Signatures become ECDSA / secp256k1 (`EthereumSignature`).** Accounts use the same key material and address derivation as Ethereum — an account's H160 is *identical* to the address you'd see for that key in MetaMask. But be precise about what "sign extrinsics" means here: a native Substrate extrinsic is signed over the SCALE-encoded signing payload (see ["What `EthereumSignature` actually verifies"](#what-ethereumsignature-actually-verifies) below), *not* over an Ethereum transaction. MetaMask can't produce that signature — its `eth_sendTransaction` signs an RLP Ethereum transaction and its `personal_sign` adds the EIP-191 prefix, neither of which matches. So native extrinsics are signed through the Ethereum *crypto path* by a signer that holds the raw key — Polkadot.js Apps does this when the chain advertises `isEthereum: true`. MetaMask itself enters the picture in Lesson 8, where it signs *EVM* transactions (`pallet-ethereum`'s self-contained `transact`), which really are RLP Ethereum transactions.

The chain still does everything it did before — BABE produces blocks, GRANDPA finalises them, validators bond and earn, governance referenda execute, treasury collects fees. Only the *account model* changes. Most pallet `Config` impls don't notice — they're generic over `Self::AccountId`. The places that *do* notice are the type aliases in `lib.rs` and one type override in `frame_system::Config`.

A new helper crate, `substrate-tutorial-keyring`, lands alongside the runtime change — it owns the six well-known test identities (Alith, Baltathar, Charleth, Dorothy, Ethan, Faith) and binds each to the substrate sr25519/ed25519 keypairs we use for consensus session keys. Genesis presets are now expressed in terms of `Keyring` rather than ad-hoc literals.

## Background

### Why an H160-native runtime at all

Substrate is account-agnostic — `frame_system::Config::AccountId` is generic; pallets are generic over it. The default 32-byte AccountId32 made sense for Polkadot's launch (sr25519 keys, SS58 address encoding, polkadot identicons) but it's not the only choice. Three reasons to prefer H160 for some chains:

- **Wallet interoperability.** Ethereum wallets (MetaMask, Rabby, Coinbase Wallet, hardware wallets like Ledger's Ethereum app) only know how to handle 20-byte addresses and secp256k1 signatures. Sharing Ethereum's address derivation means an account has one identity across both worlds, and — once the EVM lands in Lesson 8 — those wallets can sign *EVM* transactions against the chain directly. (They still can't sign native Substrate extrinsics: those aren't Ethereum transactions, so they go through a signer that holds the raw key, like Polkadot.js Apps. A chain on AccountId32 + sr25519 shares neither the address format nor the signing scheme, so it needs a fully custom wallet integration for even the EVM case.)
- **EVM-friendliness.** If the chain will later run an EVM (via Frontier or pallet-revive), it eventually needs to address contracts and EOAs in 20-byte form. Doing the account migration *before* EVM lands is much cleaner than doing it after (or running a dual-account model — see "Other paths").
- **Tooling.** Ethereum's block explorers, indexers, RPC clients, and address-format conventions are mature and well-understood. A chain that "looks like" an Ethereum chain to off-chain tooling has lower onboarding friction.

For Substrate Tutorial specifically, the impending Frontier integration (lesson 8) is the immediate motivator, but the change is independently useful.

### The four types that need to change

Every substrate runtime declares a chain of related type aliases that pin down how accounts work. The cascade for Substrate Tutorial is:

```rust
pub type Signature = EthereumSignature;
pub type AccountId = <<Signature as Verify>::Signer as IdentifyAccount>::AccountId;
pub type Address = AccountId;
// frame_system::Config:
type Lookup = IdentityLookup<AccountId>;
```

- **`Signature`** — what wire-format signature do extrinsics carry? Previously `MultiSignature` (an enum over sr25519/ed25519/ecdsa). Now `EthereumSignature` (just secp256k1, 65 bytes: 64-byte sig + 1-byte recovery id).
- **`AccountId`** — what does the runtime use internally to key accounts? Previously `AccountId32` (32 bytes, derived from sr25519/ed25519 public keys). Now `AccountId20` (a thin wrapper around `[u8; 20]`, the same shape as Ethereum addresses). The derivation `<<Signature as Verify>::Signer as IdentifyAccount>::AccountId` resolves to `AccountId20` because `EthereumSignature::Signer` is `EthereumSigner`, whose `IdentifyAccount::AccountId` is `AccountId20`. So changing only `Signature` cascades naturally.
- **`Address`** — what's the on-wire address format for extrinsic signers? Previously `MultiAddress<AccountId, ()>`, which let users use either a raw account id or a numeric index from `pallet-indices`. Now `AccountId` (just H160 bytes — no enum, no indices).
- **`Lookup`** — how does the runtime translate wire addresses to internal account ids? Previously `AccountIdLookup<AccountId32, ()>`, which walked the `MultiAddress` enum and read `pallet-indices` storage for `Index(i)` cases. Now `IdentityLookup<AccountId>`, the trivial implementation that returns its input unchanged.

The `Lookup` change is the only one not implied by the others — it has to be set explicitly in `frame_system::Config` because the `SolochainDefaultConfig` prelude defaults it to `AccountIdLookup<AccountId32, ()>`, which would refuse to compile alongside the new `AccountId = AccountId20`.

### Why `IdentityLookup` is the right choice here

`IdentityLookup<A>` is the trivial `StaticLookup` impl where `Source = Target = A`. Translation is `Ok(input)` — the wire address *is* the account id. No indirection, no storage reads.

The alternative we don't pick — `AccountIdLookup<AccountId20, AccountIndex>` — would wrap H160 in `MultiAddress` again to support numeric aliases (`MultiAddress::Index(42)` resolving via `pallet-indices`). H160 addresses are already short enough for human use, MetaMask-style wallets don't render numeric aliases, and the indirection adds a pallet plus per-call storage reads. Moonbeam, Astar, and every other H160-native substrate chain skip it.

### What `EthereumSignature` actually verifies

A raw secp256k1 signature over the Keccak-256 hash of the SCALE-encoded signing payload — the same curve and hash Ethereum uses, but over Substrate's extrinsic payload directly (no EIP-191 `personal_sign` wrapper). Concretely:

1. The signer takes the extrinsic's SCALE-encoded signing payload as-is — no Ethereum message prefix is added.
2. They sign `keccak256(payload)` with the user's secp256k1 private key (a raw ECDSA sign over the hash, not `personal_sign`).
3. The signature is 65 bytes: `(r, s, v)` where `v` is the recovery id (0 or 1, with optional `+ 27` offset for legacy compatibility).
4. The runtime, given the payload and the signature, calls `secp256k1::recover()` to derive the public key, then hashes the public key with Keccak-256 and takes the last 20 bytes — that's the recovered H160 (the signer's address). It compares this to the address on the wire; match means signature valid.

This is the same recovery flow Ethereum uses for transaction signatures. The runtime's `Checkable` impl handles it via `fp_account::EthereumSignature: Verify<Signer = EthereumSigner>`.

### Genesis test identities

The Substrate world has well-known test keyrings (Alice / Bob / Charlie / …) whose sr25519 / ed25519 keypairs are derived from a published mnemonic. Ethereum has its own well-known test set — the "Moonbeam test accounts": Alith, Baltathar, Charleth, Dorothy, Ethan, Faith. Each has a *published* secp256k1 private key (32 bytes of hex, written in the Moonbeam docs and in our `substrate-tutorial-keyring` source file). Anyone can derive their H160 address from that secret and import the secret into MetaMask to sign as them.

| Test name | H160 |
|---|---|
| Alith | `0xf24FF3a9CF04c71Dbc94D0b566f7A27B94566cac` |
| Baltathar | `0x3Cd0A705a2DC65e5b1E1205896BaA2be8A07c6e0` |
| Charleth | `0x798d4Ba9baf0064Ec19eB4F0a1a45785ae9D6DFc` |
| Dorothy | `0x773539d4Ac0e786233D90A233654ccEE26a613D9` |
| Ethan | `0xFf64d3F6efE2317EE2807d223a0Bdc4c0c49dfDB` |
| Faith | `0xC0F0f4ab324C46e55D02D0033343B4Be8A55532d` |

Genesis presets endow all six with ~1.15 million UNIT each (`1u128 << 60` base units). Alith is bonded as the sole dev validator; in the local-testnet preset, Baltathar is the second validator.

### Session keys stay substrate-flavored

BABE blocks are signed with sr25519 keys, GRANDPA votes with ed25519, ImOnline heartbeats with sr25519. None of these are secp256k1 — block-production consensus pre-dates Ethereum-style account models and uses primitives chosen for performance, not wallet compatibility. Switching the *user* account model to H160 doesn't change what session keys look like.

So Substrate Tutorial's validators have two distinct cryptographic identities:

- **Stash account** — H160, e.g. Alith. Holds the bonded UNIT, receives rewards, controls validator parameters.
- **Session keys** — sr25519 + ed25519 + sr25519. Sign blocks, votes, heartbeats. Rotated independently of the stash.

For test deployments, `substrate-tutorial-keyring` binds the two together with a fixed mapping: Alith's session keys = Alice's sr25519/ed25519; Baltathar's = Bob's; etc. In production, validators generate fresh session keys via `author_rotateKeys` and submit them via `session.setKeys` — the stash account is just an H160 controller for the bonded stake.

## The path we chose

**Full H160 swap rather than dual-account hashed mapping.** The runtime is built around `AccountId = AccountId20`, end to end. No substrate-flavored accounts coexist; there's no `HashedAddressMapping` translating between AccountId32 and H160. This is the same posture Moonbeam and Astar take.

**`EthereumSignature` alone, no `MultiSignature` fallback.** Every extrinsic must be signed by an Ethereum-style ECDSA signature against an H160 address. We're not trying to support both signing schemes.

**`substrate-tutorial-keyring` as a dedicated crate, not inline helpers in `genesis_config_presets.rs`.** Reusable from the runtime, the node, future tests, and any out-of-tree tooling. Single source of truth for the six well-known H160s and their bound session keys.

**Moonbeam test-set names (Alith / Baltathar / …), not custom names.** The Moonbeam set is published, recognised by Polkadot.js Apps when `isEthereum: true` is advertised, and the private keys are documented in our keyring source. A custom set would require shipping our own private keys somewhere, which is a worse onboarding story for "import a test account into MetaMask".

**`isEthereum: true` in chain spec properties.** Tells Polkadot.js Apps to use the Ethereum signing path, render hex addresses instead of SS58, and apply the Moonbeam name table. Without this flag the runtime would still work but the Apps UI would mis-render every address and route signing through the substrate path, producing invalid signatures.

## Code walkthrough

### `substrate-tutorial-keyring` (new crate)

About 100 lines. Six enum variants, methods to get the H160 (`to_account_id() -> AccountId20`), the bound sr25519 / ed25519 keypair (`sr25519() -> Sr25519Keyring`, `ed25519() -> Ed25519Keyring`), and the iterators / public-key getters that downstream callers want.

```rust
pub enum Keyring {
    Alith, Baltathar, Charleth, Dorothy, Ethan, Faith,
}

impl Keyring {
    pub const fn to_account_id(self) -> AccountId20 { /* hex_literal H160 per variant */ }
    pub const fn sr25519(self) -> Sr25519Keyring { /* Alice / Bob / Charlie / Dave / Eve / Ferdie */ }
    pub const fn ed25519(self) -> Ed25519Keyring { /* same mapping */ }
    pub fn iter() -> impl Iterator<Item = Keyring> { /* … */ }
}
```

The crate is `no_std` so the runtime can pull it in for genesis presets without bloat. It exposes `From<Keyring> for AccountId20` for ergonomic conversion.

### `runtime/src/lib.rs` — the type cascade

Three lines of meaningful diff:

```rust
// Before:
pub type Signature = MultiSignature;
pub type AccountId = <<Signature as Verify>::Signer as IdentifyAccount>::AccountId;
pub type Address = MultiAddress<AccountId, ()>;

// After:
pub type Signature = EthereumSignature;
pub type AccountId = <<Signature as Verify>::Signer as IdentifyAccount>::AccountId;
pub type Address = AccountId;
```

Plus dropping the `MultiAddress` / `MultiSignature` imports and adding `use fp_account::EthereumSignature;`.

The `AccountId` line is unchanged textually — but resolves to a different type because `Signature` changed. That's the whole leverage of the `Verify::Signer::IdentifyAccount::AccountId` chain: it propagates through.

### `runtime/src/configs.rs` — the lookup override

One additional line in `impl frame_system::Config for Runtime`:

```rust
type Lookup = IdentityLookup<AccountId>;
```

The `SolochainDefaultConfig` prelude pins `Lookup` to `AccountIdLookup<AccountId32, ()>`, which doesn't match our new `AccountId = AccountId20`. Overriding with `IdentityLookup<AccountId>` makes the lookup trivial: `Source = Target = AccountId20`, no enum walk, no storage reads, no `pallet-indices`.

Every other pallet `Config` in this file is generic over `Self::AccountId` and adapts to the new type without explicit changes.

### `runtime/src/genesis_config_presets.rs` — keyring-driven presets

The pre-H160 version constructed authority keys by name (`Sr25519Keyring::Alice.to_account_id()`, etc.) and listed endowed accounts as a `vec![]` of test keyring outputs. The new version is one-liners off `substrate_tutorial_keyring::Keyring`:

```rust
fn authority_keys(k: Keyring) -> AuthorityKeys {
    (
        k.to_account_id(),
        k.sr25519_public().into(),
        k.ed25519_public().into(),
        k.sr25519_public().into(),
    )
}

pub fn development_config_genesis() -> Value {
    testnet_genesis(
        vec![authority_keys(Keyring::Alith)],
        Keyring::iter().map(Keyring::to_account_id).collect(),
    )
}
```

The dev preset endows all six Moonbeam test accounts; only Alith is bonded as a validator. The local preset endows the same six and seats both Alith and Baltathar as validators.

### `node/src/chain_spec.rs` — `isEthereum: true`

One property added to `substrate_tutorial_properties()`:

```rust
p.insert("isEthereum".into(), true.into());
```

This is what Polkadot.js Apps reads when it loads the chain. It's the *client-side* counterpart to the runtime-side `EthereumSignature` swap — without it, Apps doesn't know to route signing through the Ethereum prompt path, and addresses would render as SS58 instead of hex.

### `Cargo.toml`, `runtime/Cargo.toml`, `keyring/Cargo.toml`

Three new dependencies enter the workspace:

- `fp-account` (Frontier's account primitives — provides `AccountId20`, `EthereumSignature`, `EthereumSigner`)
- `hex-literal` (compile-time hex byte literals, for embedding the six known H160s into source)
- `substrate-tutorial-keyring` (the new in-tree crate)

`keyring/` joins the workspace member list. Its `Cargo.toml` depends on `fp-account`, `hex-literal`, `sp-core`, `sp-keyring` — the minimum needed to express the enum and the sr25519/ed25519 mappings.

## Other paths we could have taken

### Dual-account hashed mapping (`HashedAddressMapping`)

This is what Frontier's basic template does on chains that *don't* go H160-native: keep `AccountId = AccountId32`, and add a Frontier `AddressMapping` that hashes an H160 to a deterministic AccountId32 for storage lookups. The chain has two parallel account spaces — H160 for EVM transactions, AccountId32 for substrate transactions. Each H160 has a corresponding substrate account derivable by hashing; AccountId32s have no H160 counterpart.

**Pros**: backwards-compatible with existing substrate keyrings, no migration of pallet storage. Existing chains can adopt EVM without changing their account model.

**Cons**: two parallel accounting universes is confusing for users. The same balance can show up in different forms depending on which API you read. Wallet integration is awkward — you can't seamlessly "send to Alice" from MetaMask because Alice's AccountId32 has no canonical H160 representation. Most chains that go this route eventually wish they'd gone H160-native.

We don't want this. Substrate Tutorial's account model is H160-only.

### Custom signature type bridging sr25519 and ECDSA

A chain could implement its own `Signature` enum that wraps either an `Sr25519Signature` or an `EcdsaSignature`, with `Signer::IdentifyAccount` producing a single `AccountId` either way. This lets the same chain accept signatures from both substrate keyrings and Ethereum wallets, deriving the same account id via different cryptographic paths.

**Pros**: maximum flexibility. Users can sign with whichever wallet they have.

**Cons**: complex address-derivation logic. The mapping from sr25519 public key to AccountId is different from the mapping from secp256k1 public key to AccountId, so each signing path produces a different account id for the same conceptual user. Or: you collapse both to AccountId20 and lose information. Or: you add lookup tables that map sr25519 keys to H160s explicitly, which requires user-side registration. None of these is clean.

We don't do this. One signature scheme per chain.

### Keep `MultiAddress` for forward-compat with `pallet-indices`

Even with H160 accounts, we *could* wrap addresses in `MultiAddress<AccountId, AccountIndex>` to support numeric aliases via `pallet-indices`. Users would write `MultiAddress::Index(42)` instead of a hex H160.

**Pros**: shorter user-visible addresses.

**Cons**: pallet-indices is a separate pallet with state, transaction surface, and integration complexity. H160 is already short (20 bytes vs the variable encoding of MultiAddress). Ethereum wallets don't render indices. The pattern is Polkadot-specific and doesn't fit the Ethereum mental model.

We use `Address = AccountId` directly. If we ever want numeric aliases, we can switch later.

### Different test-account set (custom names instead of Moonbeam's)

We could ship a Substrate-Tutorial-specific set: Harborer, Anchorman, etc., each with our own private keys. Or we could not have well-known test accounts at all and require users to generate their own.

**Pros**: brand identity. No accidental confusion with other H160 chains.

**Cons**: every user has to manage another set of test keys. Apps doesn't recognise custom names (no built-in mapping). The Moonbeam set is well-documented, well-supported, and exact private keys are public — anyone can import them in seconds.

We pick the Moonbeam set. The keyring crate documents the private keys at the top, so users don't have to look them up elsewhere.

## Trade-offs and caveats

- **Existing substrate accounts are gone.** Every account-keyed storage item is now keyed on H160. The previous sr25519-derived AccountId32 accounts simply don't exist in this runtime; their data is unreachable. This is acceptable because Substrate Tutorial is pre-launch — there's no existing state to migrate. For a chain that's already running, the H160 cutover requires either a one-time migration (write a sr25519-AccountId32 → H160 mapping at genesis) or accepting that pre-cutover state is wiped.

- **Polkadot.js Apps without `isEthereum: true` will mis-sign.** If you load the chain in an old version of Apps that doesn't recognise the flag, or if you accidentally drop the flag from chain spec properties, the UI will let you sign extrinsics with substrate keyrings — and those signatures will be invalid against the `EthereumSignature` runtime path. The Apps UI shows no error; the extrinsic just silently fails on submission. Always test signing after running for the first time.

- **Validator session keys are still sr25519/ed25519.** A validator operator generates session keys via `author_rotateKeys` (which uses substrate's keystore, sr25519/ed25519-aware). They submit those via `session.setKeys` signed by their *stash* (H160) account. The two cryptographic systems coexist: ECDSA for user extrinsics, sr25519/ed25519 for consensus. This is fine but worth being explicit about.

- **`ss58Format: 42` is still in chain spec.** Apps reads it when rendering substrate-style addresses, but with `isEthereum: true` it's effectively unused — addresses are H160 hex. We keep it because dropping it might confuse tooling that expects the field to exist.

- **Treasury and other pallet-derived accounts shift to H160.** `PalletId(*b"st/trsry").into_account_truncating()` now produces a 20-byte address (`0x6d6f646c73742f7472737279_0000000000000000`) instead of the 32-byte version it produced under AccountId32. Same derivation formula, fewer trailing zeros. No migration needed (we never had a treasury under the old model in this code path).

- **No `pallet-indices`.** Users address each other by 20-byte H160 hex. No 6-character numeric aliases. This matches every Ethereum-native chain's UX.

- **`substrate-tutorial-keyring` is `no_std`-compatible.** The runtime pulls it in for genesis presets, which requires `no_std` for wasm builds. The keyring's API is split: `to_account_id`, `sr25519`, `ed25519` work in `no_std`; the `*_public` getters require `std` (they call into `sp-keyring` for the actual key bytes, which is std-only). Genesis presets use the std path because they're built in std context.

- **Spec version 105 → 106.** The on-wire encoding of an extrinsic changed (Address shrunk from MultiAddress to a 20-byte H160; Signature changed schema). Existing dev databases must be purged.

## What's next

The motivating reason for H160-native account model is the next lesson: **Frontier EVM**. With AccountId20 already in place, wiring `pallet-evm` and `pallet-ethereum` is straightforward — they expect to address contracts and EOAs by H160 directly, and the new account model gives them that natively. Lesson 8 adds the EVM pallets, runtime APIs (`fp_rpc::EthereumRuntimeRPCApi`, `fp_rpc::ConvertTransactionRuntimeApi`), node-side Frontier RPC (`eth_*`, `web3_*`, `net_*` namespaces), and the `MappingSyncWorker` that maps substrate blocks to Ethereum block hashes.

Beyond Frontier the design space opens up: custom precompiles that dispatch into substrate pallets, contract-account semantics, MetaMask-first user flows. See [99-where-to-next.md](99-where-to-next.md) for the broader roadmap.

## References

- [Frontier `fp-account`](https://github.com/polkadot-evm/frontier/tree/stable2603/primitives/account) — `AccountId20`, `EthereumSignature`, `EthereumSigner` source. Read `lib.rs` if you want to see exactly how secp256k1 → H160 is derived.
- [Moonbeam dev accounts](https://docs.moonbeam.network/builders/get-started/networks/moonbeam-dev/#pre-funded-development-accounts) — the canonical Alith / Baltathar / etc. set with private keys.
- [`StaticLookup` trait](https://docs.rs/sp-runtime/latest/sp_runtime/traits/trait.StaticLookup.html) — what `frame_system::Config::Lookup` plugs into.
- [polkadot-js/apps `enableEthereum` handling](https://github.com/polkadot-js/apps) — where the `isEthereum` chain-spec property is read.

---

**Next up:** [Lesson 8 — Frontier EVM](09-frontier-evm.md).
