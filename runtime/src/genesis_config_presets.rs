// Genesis presets exposed through `sp_genesis_builder::GenesisBuilder`.

use crate::{
	AccountId, BabeConfig, BalancesConfig, EVMChainIdConfig, RuntimeGenesisConfig, SessionConfig,
	SessionKeys, StakingConfig, BABE_GENESIS_EPOCH_CONFIG, UNIT,
};
use alloc::{vec, vec::Vec};
use frame_support::build_struct_json_patch;
use pallet_im_online::sr25519::AuthorityId as ImOnlineId;
use pallet_staking::{Forcing, StakerStatus};
use serde_json::Value;
use sp_consensus_babe::AuthorityId as BabeId;
use sp_consensus_grandpa::AuthorityId as GrandpaId;
use sp_genesis_builder::{self, PresetId};
use sp_runtime::Perbill;
use substrate_tutorial_keyring::Keyring;

const VALIDATOR_BOND: u128 = 100 * UNIT;

fn session_keys(babe: BabeId, grandpa: GrandpaId, im_online: ImOnlineId) -> SessionKeys {
	SessionKeys { babe, grandpa, im_online }
}

type AuthorityKeys = (AccountId, BabeId, GrandpaId, ImOnlineId);

fn testnet_genesis(
	initial_authorities: Vec<AuthorityKeys>,
	endowed_accounts: Vec<AccountId>,
) -> Value {
	let stakers = initial_authorities
		.iter()
		.map(|x| (x.0, x.0, VALIDATOR_BOND, StakerStatus::<AccountId>::Validator))
		.collect::<Vec<_>>();

	let invulnerables = initial_authorities.iter().map(|x| x.0).collect::<Vec<_>>();

	build_struct_json_patch!(RuntimeGenesisConfig {
		balances: BalancesConfig {
			balances: endowed_accounts
				.iter()
				.cloned()
				.map(|k| (k, 1u128 << 60))
				.collect::<Vec<_>>(),
		},
		babe: BabeConfig { epoch_config: BABE_GENESIS_EPOCH_CONFIG },
		session: SessionConfig {
			keys: initial_authorities
				.iter()
				.map(|x| (x.0, x.0, session_keys(x.1.clone(), x.2.clone(), x.3.clone())))
				.collect::<Vec<_>>(),
		},
		staking: StakingConfig {
			validator_count: initial_authorities.len() as u32,
			minimum_validator_count: 1,
			invulnerables,
			slash_reward_fraction: Perbill::from_percent(10),
			force_era: Forcing::NotForcing,
			stakers,
		},
		evm_chain_id: EVMChainIdConfig { chain_id: 1337 },
	})
}

/// Build authority keys: H160 stash + BABE (sr25519) + GRANDPA (ed25519) + ImOnline (sr25519).
/// Session keys are derived from the keyring's bound sr25519/ed25519 identities.
fn authority_keys(k: Keyring) -> AuthorityKeys {
	(
		k.to_account_id(),
		k.sr25519_public().into(),
		k.ed25519_public().into(),
		k.sr25519_public().into(),
	)
}

/// Dev preset: single Alith validator + all six Moonbeam test accounts endowed.
pub fn development_config_genesis() -> Value {
	testnet_genesis(
		vec![authority_keys(Keyring::Alith)],
		Keyring::iter().map(Keyring::to_account_id).collect(),
	)
}

/// Local-testnet preset: two-validator (Alith + Baltathar) chain for a multi-node local test.
pub fn local_config_genesis() -> Value {
	testnet_genesis(
		vec![authority_keys(Keyring::Alith), authority_keys(Keyring::Baltathar)],
		Keyring::iter().map(Keyring::to_account_id).collect(),
	)
}

pub fn get_preset(id: &PresetId) -> Option<Vec<u8>> {
	let patch = match id.as_ref() {
		sp_genesis_builder::DEV_RUNTIME_PRESET => development_config_genesis(),
		sp_genesis_builder::LOCAL_TESTNET_RUNTIME_PRESET => local_config_genesis(),
		_ => return None,
	};
	Some(
		serde_json::to_string(&patch)
			.expect("serialization to json is expected to work. qed.")
			.into_bytes(),
	)
}

pub fn preset_names() -> Vec<PresetId> {
	vec![
		PresetId::from(sp_genesis_builder::DEV_RUNTIME_PRESET),
		PresetId::from(sp_genesis_builder::LOCAL_TESTNET_RUNTIME_PRESET),
	]
}
