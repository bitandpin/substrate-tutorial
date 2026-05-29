# Lesson 2 — From AURA to BABE: randomness in the slot lottery

> **Commit:** [`3a0a139`](https://github.com/bitandpin/substrate-tutorial/commit/3a0a139) — *Swap AURA for BABE so block production isn't a fixed rota*
>
> **Reading time:** ~13 min.
>
> **Where we are.** From lesson 1, a working solochain with AURA + GRANDPA, 6 pallets, no sudo, no governance. This lesson replaces AURA with BABE, adds `pallet-session` and `pallet-authorship`, and wires the canonical Babe + Grandpa JSON-RPC namespaces. Spec version 100 → 101.

## Goal

By the end of this lesson, block production is driven by BABE — a slot-based protocol where validators are picked per-slot by a verifiable random function (VRF) instead of by a deterministic round-robin order. We also gain the ability to rotate validator session keys via `pallet-session`, identify block authors via `pallet-authorship`, and expose `babe_*` / `grandpa_*` RPC methods that polkadot-apps and other tooling expect. The runtime grows from 6 to 8 pallets.

The chain still has no economic security — no staking, no slashing — but it now has the *machinery* slashing will plug into in lesson 3.

## Background

### Why AURA isn't enough

AURA's authority set is fixed at genesis. Block production is `slot_index mod N` — perfectly predictable. Two consequences:

1. **An adversary knows in advance who'll author each block.** That makes targeted DoS, censorship, and bribery attacks straightforward. The threat model is "trusted authorities"; it doesn't scale beyond trusted networks.
2. **No way to introduce randomness.** Many runtime use cases need on-chain randomness — lotteries, election seeds, leader selection in other pallets. AURA doesn't provide any.

BABE solves both by replacing the round-robin with a slot lottery driven by VRF. Each validator computes a VRF output for each slot; if their output is below a threshold, they're a "primary" author for that slot. The threshold is configured by the constant **c** (we use 1/4). The precise meaning of `c` is a *network-wide* property: `1 - c` is the probability that a slot has **no** primary author at all. So `c = 1/4` means ~25% of slots have some primary author across the whole validator set (and ~75% are empty of primaries). Each individual validator's per-slot win probability is smaller — `1 - (1 - c)^θ` where `θ` is its relative stake weight — and only equals 25% in the degenerate single-validator case.

### Slot, epoch, session — three units of time

- **Slot** — 6 seconds. One slot can produce one block.
- **Epoch** — a sequence of slots over which BABE's authority set and randomness are fixed. We use 100 slots ≈ 10 minutes.
- **Session** — the validator-set rotation unit. In our setup, 1 session = 1 epoch (the most common convention).

The validator set is locked in for each epoch (no mid-epoch changes), and at epoch boundary BABE produces fresh randomness from the past epoch's VRF outputs.

### VRF in 60 seconds

A VRF is "a signature you can verify, that also acts as a random number." You sign some input with your private key; the output is deterministic for that input (so anyone can re-derive it given your public key and the input) but unpredictable to anyone who doesn't know your private key. BABE inputs the slot number into the VRF, so:

- Each validator computes their own VRF output for slot N.
- They check `VRF_output < threshold(c)` to decide if they "won" the primary lottery.
- Anyone can verify the output is correct by re-checking the signature, without re-running the VRF.

This gives you randomness that's:
- Per-slot (different number per slot)
- Per-validator (different number per validator)
- Verifiable (nobody can fake their lottery win)
- Unpredictable (nobody knows the result for future slots until those slots arrive)

### Secondary slots

If no validator wins a slot's VRF lottery (across the whole set this happens ~75% of the time at c=1/4), the slot would be empty. BABE adds *secondary* slots: a deterministic fallback. We use **PrimaryAndSecondaryPlainSlots**, the simplest secondary policy: the secondary author for a slot is `blake2_256(epoch_randomness ++ slot_number) % N` — deterministic given the epoch's randomness, but folded through a hash rather than a plain modulo of the raw slot number. Always-on block production. The downside: predictable enough to be DoS-target-able when no primary wins. Polkadot uses **PrimaryAndSecondaryVRFSlots** which adds a second VRF round for the secondary; we don't because at our scale the simpler policy is fine.

### Why pallet-session

When AURA used a fixed authority set, validators could not rotate their session keys. BABE doesn't strictly require `pallet-session`, but in practice every real BABE chain uses it because BABE's authority set is allowed to change per epoch — and `pallet-session` is the machinery that handles "what are the validator keys this epoch?" cleanly. It also gives us a hook point for everything that eventually becomes "key rotation" — when a validator wants to change their consensus keys without restarting their node, they call `session.set_keys` and the change takes effect at the next session boundary.

### Why pallet-authorship

BABE writes "who authored this block" into the block header's pre-digest. `pallet-authorship` reads that and exposes it on-chain — useful for paying rewards to the right validator (lesson 3) and for tracking block authorship in events.

## The path we chose

**BABE with `PrimaryAndSecondaryPlainSlots`, c = 1/4, 100-slot epoch.** These match polkadot-sdk's defaults for small chains. The slot policy guarantees always-on block production (no empty slots), the c parameter targets ~25% of slots having a primary author across the set (the other ~75% fall to secondary), the epoch length of 100 slots is short enough to see rotation behavior during local testing.

**`pallet-session` without a real `SessionManager`.** We set `SessionManager = ()`, which means the session pallet rotates session boundaries but never rotates the validator set. The validator set is what was in genesis, forever. This is the smallest viable session setup — it gives us the *machinery* (key rotation, session-key registration) without the *economics* (which validator earned the right to be in the next set). Lesson 3 plugs `pallet-staking` in as the real session manager.

**`pallet-authorship::EventHandler = ()`.** Block authors are *resolved* via `FindAccountFromAuthorIndex<Self, Babe>` (reading the BABE pre-digest), but nothing acts on them. Again, this is machinery now, with no hook implementations yet. Staking will provide a real `EventHandler` in lesson 3 (for noting authorship → rewards).

**Babe + Grandpa RPC wired through the node**, with one important side-effect: it keeps the `babe-worker` background task alive. (More on that below — there's a subtle bug-fix-flavored detail here.)

## Code walkthrough

### Six places change in the runtime

**1. Session keys gain a `babe` field, lose `aura`:**

```rust
impl_opaque_keys! {
    pub struct SessionKeys {
        pub babe: Babe,
        pub grandpa: Grandpa,
    }
}
```

The key type changes (BABE uses sr25519 like AURA but a different `KeyTypeId`).

**2. New constants for BABE epoch geometry:**

```rust
pub const EPOCH_DURATION_IN_BLOCKS: BlockNumber = 10 * MINUTES;
pub const EPOCH_DURATION_IN_SLOTS: u64 = EPOCH_DURATION_IN_BLOCKS as u64;
pub const PRIMARY_PROBABILITY: (u64, u64) = (1, 4);
pub const BABE_GENESIS_EPOCH_CONFIG: sp_consensus_babe::BabeEpochConfiguration =
    sp_consensus_babe::BabeEpochConfiguration {
        c: PRIMARY_PROBABILITY,
        allowed_slots: sp_consensus_babe::AllowedSlots::PrimaryAndSecondaryPlainSlots,
    };
```

**3. Pallet declaration grows from 6 to 8:**

```rust
#[runtime::pallet_index(1)] pub type Babe = pallet_babe;
#[runtime::pallet_index(2)] pub type Timestamp = pallet_timestamp;
#[runtime::pallet_index(3)] pub type Authorship = pallet_authorship;
#[runtime::pallet_index(4)] pub type Session = pallet_session;
#[runtime::pallet_index(5)] pub type Grandpa = pallet_grandpa;
#[runtime::pallet_index(6)] pub type Balances = pallet_balances;
#[runtime::pallet_index(7)] pub type TransactionPayment = pallet_transaction_payment;
```

Pallet ordering matters now because hook execution depends on it. BABE's `on_initialize` updates slot/randomness state and must run before Authorship reads the digest, which must run before Session inspects "should this session end?".

**4. New configs in `configs.rs`:**

```rust
impl pallet_babe::Config for Runtime {
    type EpochDuration = EpochDuration;
    type ExpectedBlockTime = ExpectedBlockTime;
    type EpochChangeTrigger = pallet_babe::ExternalTrigger;
    type DisabledValidators = ();
    type WeightInfo = ();
    type MaxAuthorities = MaxAuthorities;  // parameter_types! const = 32
    type MaxNominators = ConstU32<0>;
    type KeyOwnerProof = sp_core::Void;
    type EquivocationReportSystem = ();
    // …
}

impl pallet_authorship::Config for Runtime {
    type FindAuthor = pallet_session::FindAccountFromAuthorIndex<Self, Babe>;
    type EventHandler = ();
}

impl pallet_session::Config for Runtime {
    type ValidatorIdOf = ConvertInto;
    type ShouldEndSession = Babe;
    type NextSessionRotation = Babe;
    type SessionManager = ();
    type SessionHandler = <SessionKeys as sp_runtime::traits::OpaqueKeys>::KeyTypeIdProviders;
    type Keys = SessionKeys;
    type DisablingStrategy = pallet_session::disabling::UpToLimitWithReEnablingDisablingStrategy;
    // …
}
```

The pieces with the most semantic weight:

- `ShouldEndSession = Babe` — BABE decides when a session ends (at epoch boundary).
- `NextSessionRotation = Babe` — BABE provides estimation of when the next session will end (for off-chain consumers).
- `SessionManager = ()` — nobody manages the set. Same validators every session.
- `EpochChangeTrigger = ExternalTrigger` — epoch transitions are triggered externally (i.e., by the session pallet), not by BABE itself counting blocks.

**5. `BabeApi` replaces `AuraApi` in `apis.rs`:**

```rust
impl sp_consensus_babe::BabeApi<Block> for Runtime {
    fn configuration() -> sp_consensus_babe::BabeConfiguration { … }
    fn current_epoch_start() -> sp_consensus_babe::Slot { Babe::current_epoch_start() }
    fn current_epoch() -> sp_consensus_babe::Epoch { Babe::current_epoch() }
    fn next_epoch() -> sp_consensus_babe::Epoch { Babe::next_epoch() }
    fn generate_key_ownership_proof(...) -> Option<...> { None }  // stub
    fn submit_report_equivocation_unsigned_extrinsic(...) -> Option<()> { None }  // stub
}
```

The last two are stubbed because we have no equivocation reporting infrastructure yet (`pallet-offences`, `pallet-session::historical`). Lesson 3 unstubs them.

**6. Genesis adopts session keys, drops `aura` genesis:**

```rust
session: SessionConfig {
    keys: initial_authorities
        .iter()
        .map(|x| (x.0.clone(), x.0.clone(), session_keys(x.1.clone(), x.2.clone())))
        .collect::<Vec<_>>(),
},
babe: BabeConfig { epoch_config: BABE_GENESIS_EPOCH_CONFIG },
```

`pallet-grandpa::GenesisConfig` disappears entirely — GRANDPA authorities are populated by `pallet-session::on_genesis_session` calling into GRANDPA's `OneSessionHandler` impl. Same path will be used for BABE in production rotation.

### The node service — wiring BABE

The node side flips `sc_consensus_aura` → `sc_consensus_babe`:

```rust
let babe_config = sc_consensus_babe::configuration(&*client)?;
let (block_import, babe_link) = sc_consensus_babe::block_import(
    babe_config,
    grandpa_block_import,
    client.clone(),
    Arc::new(move |_, _| async move {
        let timestamp = sp_timestamp::InherentDataProvider::from_system_time();
        let slot =
            sp_consensus_babe::inherents::InherentDataProvider::from_timestamp_and_slot_duration(
                *timestamp, slot_duration,
            );
        Ok((slot, timestamp))
    }) as BabeCreateInherentDataProviders<Block>,
    select_chain.clone(),
    OffchainTransactionPoolFactory::new(transaction_pool.clone()),
)?;

let (import_queue, babe_worker_handle) =
    sc_consensus_babe::import_queue(sc_consensus_babe::ImportQueueParams { … })?;
```

Two subtleties worth flagging.

**Subtlety 1: the `BabeCreateInherentDataProviders<Block>` cast.** `Arc::new(closure)` doesn't implement `CreateInherentDataProviders` directly. The trait is implemented for `Arc<dyn CreateInherentDataProviders<...>>`. The `as BabeCreateInherentDataProviders<Block>` cast coerces the concrete `Arc<closure>` into the trait-object form. Without it, you get a non-obvious "trait not implemented" error.

**Subtlety 2: `babe_worker_handle` must stay alive.** `sc_consensus_babe::import_queue` spawns an *essential* background task called `babe-worker` that answers requests from a channel. The `BabeWorkerHandle` it returns holds the only sender for that channel. If you drop the handle (e.g., bind to `_babe_worker_handle`), the channel closes, the worker task exits cleanly — and because it was spawned as "essential," the task manager interprets the clean exit as a fatal failure and shuts the whole service down.

The fix is to thread the handle into the RPC closure, where it lives for the lifetime of the RPC service. This is why the RPC wiring is not optional — without it, the node crashes on startup with `Essential task 'babe-worker' failed`.

### The RPC layer

`sc-consensus-babe-rpc` and `sc-consensus-grandpa-rpc` are added to the workspace. The node's `rpc.rs` gains `BabeDeps`, `GrandpaDeps<B>`, and threads `babe_worker_handle`, `keystore`, `select_chain`, plus four GRANDPA values (`shared_authority_set`, `shared_voter_state`, `justification_stream`, `finality_proof_provider`) into the RPC builder closure.

The closure captures `babe_worker_handle.clone()` — solving the lifetime problem from Subtlety 2 above — and on each RPC server build, instantiates:

```rust
Babe::new(client, babe_worker_handle, keystore, select_chain).into_rpc()
Grandpa::new(subscription_executor, shared_authority_set,
             shared_voter_state, justification_stream, finality_provider).into_rpc()
```

The result is a node that exposes `babe_epochAuthorship` (validator-eligibility info for the current epoch) and `grandpa_roundState` / `grandpa_proveFinality` / `grandpa_subscribeJustifications`. Polkadot-apps's Network → Finality panel and Validator → Authorship view both depend on these.

## Other paths we could have taken

### Stay on AURA

If your chain has a fixed authority set that will *never* change, AURA is fine and BABE is overhead. Examples: consortium chains, internal testnets, networks where validators are out-of-band coordinated. AURA's CPU cost is negligible compared to BABE; its block headers are smaller; its mental model is simpler. The cost: no on-chain randomness, no validator rotation, no future migration path to PoS without rewriting half the runtime.

### BABE with a different secondary slot policy

We picked **PrimaryAndSecondaryPlainSlots**. The two alternatives:

- **PrimarySlots only.** No secondary slots. If no validator wins the VRF primary at slot N, that slot is empty (no block). With c = 1/4 and few validators, ~75% of slots would be empty — the chain would feel sluggish. Useful only at large validator counts where the per-slot win probability across the set saturates near 100%.
- **PrimaryAndSecondaryVRFSlots.** Secondary winner is chosen by a *second* VRF round, instead of a deterministic round-robin. Polkadot uses this. The win: secondary winners are unpredictable. The cost: an extra VRF computation per slot, and more complex security analysis. At Substrate Tutorial's scale (< 100 validators, low-stakes), the difference is academic.

### Sassafras

Sassafras is BABE's in-development successor, designed to reduce the predictability of secondary slots without VRF cost. As of stable2603 it's not production-ready. Watch the polkadot-sdk roadmap; consider migrating once it stabilizes.

### Skip `pallet-session`

You can run BABE without session — hardcode authorities at genesis, never rotate, set `EpochChangeTrigger = pallet_babe::SameAuthoritiesForever`. This is the rare configuration. The cost: validators cannot rotate keys without a full chain restart, and you've eliminated the cleanest path to ever adding staking later. The upside: ~80 lines of config disappear.

### Skip the RPC layer

You can drop both `sc-consensus-babe-rpc` and `sc-consensus-grandpa-rpc`. The chain still works; clients lose access to `babe_*` and `grandpa_*` methods. Polkadot-apps degrades gracefully (most panels still work; "Authority eligibility" and "Finality status" panels go blank). BUT: you'd still need to keep `babe_worker_handle` alive somehow (e.g., a dummy keep-alive task). If you're not exposing RPC, that becomes an explicit decision you have to make.

### Different epoch length

We picked 100 slots ≈ 10 minutes. Tradeoffs:

- **Shorter epoch (e.g., 30 slots ≈ 3 min).** Validators rotate faster, randomness refreshes faster. Cost: more on-chain epoch-rotation overhead, more session-key registration churn.
- **Longer epoch (e.g., 600 slots = 1 hour).** Less overhead, but if a validator goes down mid-epoch they miss more authorship opportunities before rotation can exclude them. Polkadot uses 4-hour epochs.

For a local dev chain, 10 minutes is short enough to observe epoch transitions during a test session.

### Different `EpochChangeTrigger`

We use `ExternalTrigger` — `pallet-session` calls into BABE to drive epoch boundaries. The alternative is `pallet_babe::SameAuthoritiesForever`, which… does what it says. Useful in test runtimes; not in real chains.

## Trade-offs and caveats

- **Equivocation reporting is still stubbed.** `KeyOwnerProof = sp_core::Void`, `EquivocationReportSystem = ()`. A validator caught double-signing now is detected at the verifier level but the runtime reports nothing. Lesson 3 wires this up.
- **No validator rotation.** `SessionManager = ()` means the genesis validator set is the validator set forever. Session boundaries happen — but the set doesn't change.
- **No staking.** Validators can't be added/removed/rewarded/slashed at the economic layer. Lesson 3.
- **Spec version 100 → 101.** Existing dev nodes need their DB purged before running this lesson's binary.

## What's next

Lesson 3 adds the validator economics: `pallet-staking` with NPoS election, `pallet-im-online` for liveness, `pallet-offences` as the slashing ledger, and `pallet-session::historical` so that equivocation reports from past sessions can still be proven. The `SessionManager` flips from `()` to `pallet_session::historical::NoteHistoricalRoot<Self, Staking>` — the same plumbing we left empty here gets a real handler. The `KeyOwnerProof` flips from `Void` to `sp_session::MembershipProof`. The `EquivocationReportSystem` flips from `()` to the real `pallet_babe::EquivocationReportSystem<Self, Offences, Historical, ReportLongevity>`. Each of those flips becomes a real slashing flow.

## References

- [BABE specification](https://spec.polkadot.network/sect-block-production#sect-block-production-babe) — the canonical math.
- [polkadot-sdk `sc-consensus-babe`](https://github.com/paritytech/polkadot-sdk/tree/stable2603/substrate/client/consensus/babe) — node-side BABE implementation.
- [polkadot-sdk `pallet-babe`](https://github.com/paritytech/polkadot-sdk/tree/stable2603/substrate/frame/babe) — runtime-side.
- [polkadot-sdk `pallet-session`](https://github.com/paritytech/polkadot-sdk/tree/stable2603/substrate/frame/session) — session and historical sub-pallet.
- [BabeCreateInherentDataProviders type alias](https://github.com/paritytech/polkadot-sdk/blob/stable2603/substrate/primitives/consensus/babe/src/inherents.rs) — the trait-object coercion you'll hit.

---

**Next up:** [Lesson 3 — Validator economics: NPoS, slashing, and ImOnline](04-staking-and-slashing.md)
