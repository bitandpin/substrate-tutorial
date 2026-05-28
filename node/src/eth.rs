//! Frontier-side helpers: DB backend, mapping sync worker, fee-history task.
//!
//! Substrate Tutorial uses Frontier's KeyValue backend (no SQL). The Frontier DB is opened
//! alongside the substrate DB and indexes Substrate blocks to Ethereum block
//! hashes so the eth_* RPC namespaces can answer queries about Ethereum blocks
//! and transactions.

use std::{
	collections::BTreeMap,
	path::PathBuf,
	sync::{Arc, Mutex},
	time::Duration,
};

use futures::{future, prelude::*};
use sc_client_api::BlockchainEvents;
use sc_network_sync::SyncingService;
use sc_service::{error::Error as ServiceError, Configuration, TaskManager};
use substrate_tutorial_runtime::opaque::Block;

pub use fc_consensus::FrontierBlockImport;
use fc_rpc::EthTask;
pub use fc_rpc_core::types::{FeeHistoryCache, FeeHistoryCacheLimit, FilterPool};
pub use fc_storage::{StorageOverride, StorageOverrideHandler};

use crate::service::{FullBackend, FullClient};

/// Frontier DB backend type alias for substrate-tutorial's concrete client.
pub type FrontierBackend = fc_db::Backend<Block, FullClient>;

/// Frontier DB location: `<base-path>/<chain-id>/`.
pub fn db_config_dir(config: &Configuration) -> PathBuf {
	config.base_path.config_dir(config.chain_spec.id())
}

/// CLI knobs for the Ethereum-compatibility layer. Parsed by the node's
/// top-level `Cli` struct via `#[command(flatten)]`.
#[derive(Clone, Debug, clap::Parser)]
pub struct EthConfiguration {
	/// Maximum number of logs in a single eth_getLogs response.
	#[arg(long, default_value = "10000")]
	pub max_past_logs: u32,

	/// Maximum block range to query logs from.
	#[arg(long, default_value = "1024")]
	pub max_block_range: u32,

	/// Maximum fee history cache size.
	#[arg(long, default_value = "2048")]
	pub fee_history_limit: u64,

	/// Enable the unsigned-tx dev signer for testing.
	#[arg(long)]
	pub enable_dev_signer: bool,

	/// Target gas price the dynamic-fee pallet uses (set by block author).
	#[arg(long, default_value = "1")]
	pub target_gas_price: u64,

	/// Multiplier applied to `block.gas_limit` for eth_call / eth_estimateGas.
	#[arg(long, default_value = "10")]
	pub execute_gas_limit_multiplier: u64,

	/// Allow RPC submission of unprotected legacy transactions (without EIP-155 chain id).
	#[arg(long, default_value_t = false)]
	pub rpc_allow_unprotected_txs: bool,

	/// LRU cache size (entries) for block data.
	#[arg(long, default_value = "50")]
	pub eth_log_block_cache: usize,

	/// LRU cache size (entries) for transaction-statuses data.
	#[arg(long, default_value = "50")]
	pub eth_statuses_cache: usize,

	/// Max pending pubsub notifications per subscriber before dropping.
	#[arg(long, default_value = "512")]
	pub pubsub_max_pending_notifications: usize,

	/// Max retained bytes across the reorg-aware log journal.
	#[arg(long, default_value = "536870912")]
	pub logs_journal_max_total_bytes: usize,
}

/// Auxiliary state that the Frontier RPC machinery and background tasks share.
pub struct FrontierPartialComponents {
	pub filter_pool: Option<FilterPool>,
	pub fee_history_cache: FeeHistoryCache,
	pub fee_history_cache_limit: FeeHistoryCacheLimit,
}

pub fn new_frontier_partial(
	config: &EthConfiguration,
) -> Result<FrontierPartialComponents, ServiceError> {
	Ok(FrontierPartialComponents {
		filter_pool: Some(Arc::new(Mutex::new(BTreeMap::new()))),
		fee_history_cache: Arc::new(Mutex::new(BTreeMap::new())),
		fee_history_cache_limit: config.fee_history_limit,
	})
}

/// Spawn the persistent Frontier maintenance tasks:
/// - `frontier-mapping-sync-worker`: indexes substrate-block → Ethereum-block hashes.
/// - `frontier-filter-pool`: prunes expired `eth_getFilterChanges` filters.
/// - `frontier-fee-history`: maintains the EIP-1559 fee-history cache.
pub fn spawn_frontier_tasks(
	task_manager: &TaskManager,
	client: Arc<FullClient>,
	backend: Arc<FullBackend>,
	frontier_backend: Arc<FrontierBackend>,
	filter_pool: Option<FilterPool>,
	storage_override: Arc<dyn StorageOverride<Block>>,
	fee_history_cache: FeeHistoryCache,
	fee_history_cache_limit: FeeHistoryCacheLimit,
	state_pruning_blocks: Option<u64>,
	sync: Arc<SyncingService<Block>>,
	pubsub_notification_sinks: Arc<
		fc_mapping_sync::EthereumBlockNotificationSinks<
			fc_mapping_sync::EthereumBlockNotification<Block>,
		>,
	>,
) {
	if let fc_db::Backend::KeyValue(b) = &*frontier_backend {
		task_manager.spawn_essential_handle().spawn(
			"frontier-mapping-sync-worker",
			Some("frontier"),
			fc_mapping_sync::kv::MappingSyncWorker::new(
				client.import_notification_stream(),
				Duration::new(6, 0),
				client.clone(),
				backend,
				storage_override.clone(),
				b.clone(),
				3,
				0u32.into(),
				state_pruning_blocks,
				fc_mapping_sync::SyncStrategy::Normal,
				sync,
				pubsub_notification_sinks,
			)
			.for_each(|()| future::ready(())),
		);
	}

	if let Some(filter_pool) = filter_pool {
		// Filters retained for 100 blocks then evicted.
		const FILTER_RETAIN_THRESHOLD: u64 = 100;
		task_manager.spawn_essential_handle().spawn(
			"frontier-filter-pool",
			Some("frontier"),
			EthTask::filter_pool_task(client.clone(), filter_pool, FILTER_RETAIN_THRESHOLD),
		);
	}

	task_manager.spawn_essential_handle().spawn(
		"frontier-fee-history",
		Some("frontier"),
		EthTask::fee_history_task(
			client,
			storage_override,
			fee_history_cache,
			fee_history_cache_limit,
		),
	);
}
