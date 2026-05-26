use sc_service::{ChainType, Properties};
use substrate_tutorial_runtime::WASM_BINARY;

/// Specialized `ChainSpec`. This is a specialization of the general Substrate ChainSpec type.
pub type ChainSpec = sc_service::GenericChainSpec;

fn substrate_tutorial_properties() -> Properties {
	let mut p = Properties::new();
	p.insert("tokenSymbol".into(), "UNIT".into());
	p.insert("tokenDecimals".into(), 12.into());
	p.insert("ss58Format".into(), 42.into());
	p.insert("isEthereum".into(), true.into());
	p
}

pub fn development_chain_spec() -> Result<ChainSpec, String> {
	Ok(ChainSpec::builder(
		WASM_BINARY.ok_or_else(|| "Development wasm not available".to_string())?,
		None,
	)
	.with_name("Substrate Tutorial Development")
	.with_id("substrate-tutorial-dev")
	.with_chain_type(ChainType::Development)
	.with_properties(substrate_tutorial_properties())
	.with_genesis_config_preset_name(sp_genesis_builder::DEV_RUNTIME_PRESET)
	.build())
}

pub fn local_chain_spec() -> Result<ChainSpec, String> {
	Ok(ChainSpec::builder(
		WASM_BINARY.ok_or_else(|| "Development wasm not available".to_string())?,
		None,
	)
	.with_name("Substrate Tutorial Local Testnet")
	.with_id("substrate-tutorial-local")
	.with_chain_type(ChainType::Local)
	.with_properties(substrate_tutorial_properties())
	.with_genesis_config_preset_name(sp_genesis_builder::LOCAL_TESTNET_RUNTIME_PRESET)
	.build())
}
