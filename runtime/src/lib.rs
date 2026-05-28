#![cfg_attr(not(feature = "std"), no_std)]
#![recursion_limit = "256"]

#[cfg(feature = "std")]
include!(concat!(env!("OUT_DIR"), "/wasm_binary.rs"));

pub mod apis;
pub mod configs;
pub mod genesis_config_presets;
pub mod origins;
pub mod precompiles;
pub mod tracks;

extern crate alloc;
use alloc::vec::Vec;
use core::marker::PhantomData;
use fp_account::EthereumSignature;
use frame_support::{traits::FindAuthor, ConsensusEngineId};
use pallet_session::historical as pallet_session_historical;
use sp_core::H160;
use sp_runtime::{
	generic, impl_opaque_keys,
	traits::{
		BlakeTwo256, DispatchInfoOf, Dispatchable, IdentifyAccount, PostDispatchInfoOf, Verify,
	},
	transaction_validity::{TransactionValidity, TransactionValidityError},
	RuntimeAppPublic,
};
#[cfg(feature = "std")]
use sp_version::NativeVersion;
use sp_version::RuntimeVersion;

pub use frame_system::Call as SystemCall;
pub use pallet_balances::Call as BalancesCall;
pub use pallet_timestamp::Call as TimestampCall;
#[cfg(any(feature = "std", test))]
pub use sp_runtime::BuildStorage;

/// Opaque types — used by the CLI to instantiate machinery that does not need to
/// know the specifics of the runtime.
pub mod opaque {
	use super::*;
	use sp_runtime::{
		generic,
		traits::{BlakeTwo256, Hash as HashT},
	};

	pub use sp_runtime::OpaqueExtrinsic as UncheckedExtrinsic;

	pub type Header = generic::Header<BlockNumber, BlakeTwo256>;
	pub type Block = generic::Block<Header, UncheckedExtrinsic>;
	pub type BlockId = generic::BlockId<Block>;
	pub type Hash = <BlakeTwo256 as HashT>::Output;
}

impl_opaque_keys! {
	pub struct SessionKeys {
		pub babe: Babe,
		pub grandpa: Grandpa,
		pub im_online: ImOnline,
	}
}

#[sp_version::runtime_version]
pub const VERSION: RuntimeVersion = RuntimeVersion {
	spec_name: alloc::borrow::Cow::Borrowed("substrate-tutorial-runtime"),
	impl_name: alloc::borrow::Cow::Borrowed("substrate-tutorial-runtime"),
	authoring_version: 2,
	spec_version: 107,
	impl_version: 1,
	apis: apis::RUNTIME_API_VERSIONS,
	transaction_version: 5,
	system_version: 1,
};

mod block_times {
	/// Average expected block time. BABE's slot duration is the same; with
	/// `PrimaryAndSecondaryPlainSlots` every slot produces a block, so blocks
	/// and slots are 1:1.
	pub const MILLI_SECS_PER_BLOCK: u64 = 6000;

	// NOTE: Slot duration cannot be changed after launch without bricking block production.
	pub const SLOT_DURATION: u64 = MILLI_SECS_PER_BLOCK;
}
pub use block_times::*;

// Time is measured by number of blocks.
pub const MINUTES: BlockNumber = 60_000 / (MILLI_SECS_PER_BLOCK as BlockNumber);
pub const HOURS: BlockNumber = MINUTES * 60;
pub const DAYS: BlockNumber = HOURS * 24;

pub const BLOCK_HASH_COUNT: BlockNumber = 2400;

/// Length of an epoch in blocks. With one block per slot, also the number of slots per epoch.
pub const EPOCH_DURATION_IN_BLOCKS: BlockNumber = 10 * MINUTES;
/// Length of an epoch in slots — identical to blocks for `PrimaryAndSecondaryPlainSlots`.
pub const EPOCH_DURATION_IN_SLOTS: u64 = EPOCH_DURATION_IN_BLOCKS as u64;

/// BABE primary-slot probability. Numerator/denominator: probability that any one authority
/// wins a given primary slot. Matches substrate/bin/node's default.
pub const PRIMARY_PROBABILITY: (u64, u64) = (1, 4);

/// Genesis BABE epoch configuration.
pub const BABE_GENESIS_EPOCH_CONFIG: sp_consensus_babe::BabeEpochConfiguration =
	sp_consensus_babe::BabeEpochConfiguration {
		c: PRIMARY_PROBABILITY,
		allowed_slots: sp_consensus_babe::AllowedSlots::PrimaryAndSecondaryPlainSlots,
	};

// UNIT = the base number of indivisible units for balances
pub const UNIT: Balance = 1_000_000_000_000;
pub const MILLI_UNIT: Balance = 1_000_000_000;
pub const MICRO_UNIT: Balance = 1_000_000;

/// Existential deposit.
pub const EXISTENTIAL_DEPOSIT: Balance = MILLI_UNIT;

// ── EVM gas parameters ────────────────────────────────────────────────────────

/// Block gas limit. Mirrors frontier-template's default.
pub const BLOCK_GAS_LIMIT: u64 = 75_000_000;
/// Compute budget per block, used to derive `WeightPerGas` for the EVM.
pub const WEIGHT_MILLISECS_PER_BLOCK: u64 = 2000;
/// Maximum POV (proof-of-validity) size per block.
pub const MAX_POV_SIZE: u64 = 5 * 1024 * 1024;
/// Maximum storage growth per block in bytes.
pub const MAX_STORAGE_GROWTH: u64 = 400 * 1024;

#[cfg(feature = "std")]
pub fn native_version() -> NativeVersion {
	NativeVersion { runtime_version: VERSION, can_author_with: Default::default() }
}

pub type Signature = EthereumSignature;
pub type AccountId = <<Signature as Verify>::Signer as IdentifyAccount>::AccountId;
pub type Balance = u128;
pub type Nonce = u32;
pub type Hash = sp_core::H256;
pub type BlockNumber = u32;
pub type Address = AccountId;
pub type Header = generic::Header<BlockNumber, BlakeTwo256>;
pub type Block = generic::Block<Header, UncheckedExtrinsic>;
pub type SignedBlock = generic::SignedBlock<Block>;
pub type BlockId = generic::BlockId<Block>;

pub type TxExtension = (
	frame_system::AuthorizeCall<Runtime>,
	frame_system::CheckNonZeroSender<Runtime>,
	frame_system::CheckSpecVersion<Runtime>,
	frame_system::CheckTxVersion<Runtime>,
	frame_system::CheckGenesis<Runtime>,
	frame_system::CheckEra<Runtime>,
	frame_system::CheckNonce<Runtime>,
	frame_system::CheckWeight<Runtime>,
	pallet_transaction_payment::ChargeTransactionPayment<Runtime>,
	frame_metadata_hash_extension::CheckMetadataHash<Runtime>,
	frame_system::WeightReclaim<Runtime>,
);

pub type UncheckedExtrinsic =
	fp_self_contained::UncheckedExtrinsic<Address, RuntimeCall, Signature, TxExtension>;
pub type CheckedExtrinsic =
	fp_self_contained::CheckedExtrinsic<AccountId, RuntimeCall, TxExtension, H160>;
pub type SignedPayload = generic::SignedPayload<RuntimeCall, TxExtension>;
pub type Executive = frame_executive::Executive<
	Runtime,
	Block,
	frame_system::ChainContext<Runtime>,
	Runtime,
	AllPalletsWithSystem,
>;

// Offchain transaction-creation glue, required by pallets that submit unsigned extrinsics
// (BABE/GRANDPA equivocation reports, ImOnline heartbeats).

impl frame_system::offchain::SigningTypes for Runtime {
	type Public = <Signature as Verify>::Signer;
	type Signature = Signature;
}

impl<C> frame_system::offchain::CreateTransactionBase<C> for Runtime
where
	RuntimeCall: From<C>,
{
	type Extrinsic = UncheckedExtrinsic;
	type RuntimeCall = RuntimeCall;
}

impl<LocalCall> frame_system::offchain::CreateBare<LocalCall> for Runtime
where
	RuntimeCall: From<LocalCall>,
{
	fn create_bare(call: RuntimeCall) -> UncheckedExtrinsic {
		UncheckedExtrinsic::new_bare(call)
	}
}

// ── Frontier: FindAuthor adapter for the EVM ──────────────────────────────────
//
// pallet_evm::Config::FindAuthor needs an `H160` (used as `block.coinbase` in
// EVM execution). BABE's session-key-based author lookup yields an authority
// index; we resolve that to the BABE authority's sr25519 public key and take
// 20 bytes of it as the EVM-side coinbase. This matches frontier-template's
// pattern (just adapted from Aura → Babe). The H160 is a deterministic
// function of the consensus identity but isn't a "real" account on the chain.
pub struct FindAuthorTruncated<F>(PhantomData<F>);
impl<F: FindAuthor<u32>> FindAuthor<H160> for FindAuthorTruncated<F> {
	fn find_author<'a, I>(digests: I) -> Option<H160>
	where
		I: 'a + IntoIterator<Item = (ConsensusEngineId, &'a [u8])>,
	{
		let author_index = F::find_author(digests)?;
		let authorities = pallet_babe::Authorities::<Runtime>::get();
		let (authority_id, _weight) = authorities.get(author_index as usize)?;
		Some(H160::from_slice(&authority_id.to_raw_vec()[4..24]))
	}
}

// ── Frontier: SelfContainedCall dispatch for Ethereum transactions ────────────
//
// Ethereum transactions are submitted as `pallet_ethereum::Call::transact` and
// carry their own ECDSA signature inside the call payload (the substrate
// signed-extension envelope is `None`). `fp_self_contained::SelfContainedCall`
// teaches the runtime to detect those calls, recover the H160 sender, and
// dispatch them via `pallet_ethereum::RawOrigin::EthereumTransaction`.
impl fp_self_contained::SelfContainedCall for RuntimeCall {
	type SignedInfo = H160;

	fn is_self_contained(&self) -> bool {
		match self {
			RuntimeCall::Ethereum(call) => call.is_self_contained(),
			_ => false,
		}
	}

	fn check_self_contained(&self) -> Option<Result<Self::SignedInfo, TransactionValidityError>> {
		match self {
			RuntimeCall::Ethereum(call) => call.check_self_contained(),
			_ => None,
		}
	}

	fn validate_self_contained(
		&self,
		info: &Self::SignedInfo,
		dispatch_info: &DispatchInfoOf<RuntimeCall>,
		len: usize,
	) -> Option<TransactionValidity> {
		match self {
			RuntimeCall::Ethereum(call) => call.validate_self_contained(info, dispatch_info, len),
			_ => None,
		}
	}

	fn pre_dispatch_self_contained(
		&self,
		info: &Self::SignedInfo,
		dispatch_info: &DispatchInfoOf<RuntimeCall>,
		len: usize,
	) -> Option<Result<(), TransactionValidityError>> {
		match self {
			RuntimeCall::Ethereum(call) => {
				call.pre_dispatch_self_contained(info, dispatch_info, len)
			},
			_ => None,
		}
	}

	fn apply_self_contained(
		self,
		info: Self::SignedInfo,
	) -> Option<sp_runtime::DispatchResultWithInfo<PostDispatchInfoOf<Self>>> {
		match self {
			call @ RuntimeCall::Ethereum(pallet_ethereum::Call::transact { .. }) => {
				Some(call.dispatch(RuntimeOrigin::from(
					pallet_ethereum::RawOrigin::EthereumTransaction(info),
				)))
			},
			_ => None,
		}
	}
}

// ── Frontier: TransactionConverter (Ethereum tx → substrate extrinsic) ────────
//
// `fp_rpc::ConvertTransaction` is used by node-side RPC (`eth_sendRawTransaction`)
// to wrap an Ethereum-format transaction in our `UncheckedExtrinsic` envelope
// so substrate's transaction pool can ingest it.
pub struct TransactionConverter<B>(PhantomData<B>);
impl<B> Default for TransactionConverter<B> {
	fn default() -> Self {
		Self(PhantomData)
	}
}
impl<B: sp_runtime::traits::Block>
	fp_rpc::ConvertTransaction<<B as sp_runtime::traits::Block>::Extrinsic>
	for TransactionConverter<B>
{
	fn convert_transaction(
		&self,
		transaction: pallet_ethereum::Transaction,
	) -> <B as sp_runtime::traits::Block>::Extrinsic {
		let extrinsic = UncheckedExtrinsic::new_bare(
			pallet_ethereum::Call::<Runtime>::transact { transaction }.into(),
		);
		let encoded = codec::Encode::encode(&extrinsic);
		codec::Decode::decode(&mut &encoded[..]).expect("Encoded extrinsic is always valid")
	}
}

#[frame_support::runtime]
mod runtime {
	#[runtime::runtime]
	#[runtime::derive(
		RuntimeCall,
		RuntimeEvent,
		RuntimeError,
		RuntimeOrigin,
		RuntimeFreezeReason,
		RuntimeHoldReason,
		RuntimeSlashReason,
		RuntimeLockId,
		RuntimeTask,
		RuntimeViewFunction
	)]
	pub struct Runtime;

	#[runtime::pallet_index(0)]
	pub type System = frame_system;

	#[runtime::pallet_index(1)]
	pub type Babe = pallet_babe;

	#[runtime::pallet_index(2)]
	pub type Timestamp = pallet_timestamp;

	#[runtime::pallet_index(3)]
	pub type Authorship = pallet_authorship;

	#[runtime::pallet_index(4)]
	pub type Balances = pallet_balances;

	#[runtime::pallet_index(5)]
	pub type TransactionPayment = pallet_transaction_payment;

	#[runtime::pallet_index(6)]
	pub type Staking = pallet_staking;

	#[runtime::pallet_index(7)]
	pub type Session = pallet_session;

	#[runtime::pallet_index(8)]
	pub type Historical = pallet_session_historical;

	#[runtime::pallet_index(9)]
	pub type Grandpa = pallet_grandpa;

	#[runtime::pallet_index(10)]
	pub type ImOnline = pallet_im_online;

	#[runtime::pallet_index(11)]
	pub type Offences = pallet_offences;

	#[runtime::pallet_index(12)]
	pub type Scheduler = pallet_scheduler;

	#[runtime::pallet_index(13)]
	pub type Preimage = pallet_preimage;

	#[runtime::pallet_index(14)]
	pub type ConvictionVoting = pallet_conviction_voting;

	#[runtime::pallet_index(15)]
	pub type Referenda = pallet_referenda;

	#[runtime::pallet_index(16)]
	pub type Origins = origins::pallet_custom_origins;

	#[runtime::pallet_index(17)]
	pub type Treasury = pallet_treasury;

	#[runtime::pallet_index(18)]
	pub type Identity = pallet_identity;

	#[runtime::pallet_index(19)]
	pub type Utility = pallet_utility;

	#[runtime::pallet_index(20)]
	pub type Multisig = pallet_multisig;

	#[runtime::pallet_index(21)]
	pub type Proxy = pallet_proxy;

	#[runtime::pallet_index(22)]
	pub type Ethereum = pallet_ethereum;

	#[runtime::pallet_index(23)]
	pub type EVM = pallet_evm;

	#[runtime::pallet_index(24)]
	pub type EVMChainId = pallet_evm_chain_id;

	#[runtime::pallet_index(25)]
	pub type BaseFee = pallet_base_fee;

	#[runtime::pallet_index(26)]
	pub type DynamicFee = pallet_dynamic_fee;
}
