//! `ConsensusDataProvider` for BABE.
//!
//! Used by Frontier's pending-block simulation: when the eth RPC handles a
//! query against `"pending"`, it fabricates the next block by calling
//! `Executive::initialize_block(&fake_header)`. That `fake_header`'s digest is
//! produced here. Without a BABE pre-digest, `pallet_babe::on_initialize`
//! wouldn't know which slot it's in, `pallet_authorship::FindAuthor` would
//! return `None`, and EVM `block.coinbase` would simulate as the zero address.
//!
//! For pending-block simulation a secondary-plain pre-digest is sufficient —
//! we don't have access to a VRF here (no signing key handy) and pending blocks
//! don't actually have to be valid for production, just consistent enough that
//! `on_initialize` succeeds and consensus-dependent state is reasonable.

use std::{marker::PhantomData, sync::Arc};

use fc_rpc::pending::ConsensusDataProvider;
use sc_client_api::{AuxStore, UsageProvider};
use sp_api::ProvideRuntimeApi;
use sp_consensus_babe::{
	digests::{CompatibleDigestItem, PreDigest, SecondaryPlainPreDigest},
	BabeApi, Slot, SlotDuration,
};
use sp_inherents::InherentData;
use sp_runtime::{generic::DigestItem, traits::Block as BlockT, Digest};
use sp_timestamp::TimestampInherentData;

/// BABE pre-digest provider for Frontier's pending-block simulation.
pub struct BabeConsensusDataProvider<B, C> {
	slot_duration: SlotDuration,
	_phantom: PhantomData<(B, C)>,
}

impl<B, C> BabeConsensusDataProvider<B, C>
where
	B: BlockT,
	C: AuxStore + ProvideRuntimeApi<B> + UsageProvider<B>,
	C::Api: BabeApi<B>,
{
	pub fn new(client: Arc<C>) -> Self {
		let babe_config = sc_consensus_babe::configuration(&*client)
			.expect("BABE config is always present at startup; qed");
		Self { slot_duration: babe_config.slot_duration(), _phantom: PhantomData }
	}
}

impl<B: BlockT, C: Send + Sync> ConsensusDataProvider<B> for BabeConsensusDataProvider<B, C> {
	fn create_digest(
		&self,
		_parent: &B::Header,
		data: &InherentData,
	) -> Result<Digest, sp_inherents::Error> {
		let timestamp = data
			.timestamp_inherent_data()?
			.expect("Timestamp inherent is always present; qed");
		let slot = Slot::from_timestamp(timestamp, self.slot_duration);
		let pre_digest =
			PreDigest::SecondaryPlain(SecondaryPlainPreDigest { authority_index: 0, slot });
		let digest_item = <DigestItem as CompatibleDigestItem>::babe_pre_digest(pre_digest);
		Ok(Digest { logs: vec![digest_item] })
	}
}
