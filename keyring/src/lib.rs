//! Well-known H160 test identities for substrate-tutorial's dev / local chain specs.
//!
//! Each variant holds:
//! - a stable H160 address (the Moonbeam test set — published private keys, easy to
//!   import into MetaMask)
//! - a 1:1 mapping to Substrate's standard sr25519 / ed25519 test keyrings, used as
//!   the source of session-key bytes for BABE / GRANDPA / ImOnline.
//!
//! The H160 is the *stash account* the runtime treats as the validator's identity;
//! the sr25519/ed25519 keypairs are the *consensus session keys* that actually sign
//! blocks and finality votes. They're distinct cryptographic identities in our
//! H160-native runtime, but for dev/test purposes we tie them together here so each
//! named validator has predictable session bytes.
//!
//! Private keys for the H160 addresses (well-known, do not use in production):
//! - Alith     `0x5fb92d6e98884f76de468fa3f6278f8807c48bebc13595d45af5bdc4da702133`
//! - Baltathar `0x8075991ce870b93a8870eca0c0f91913d12f47948ca0fd25b49c6fa7cdbeee8b`
//! - Charleth  `0x0b6e18cafb6ed99687ec547bd28139cafdd2bffe70e6b688025de6b445aa5c5b`
//! - Dorothy   `0x39539ab1876910bbf3a223d84a29e28f1cb4e2e456503e7e91ed39b2e7223d68`
//! - Ethan     `0x7dce9bc8babb68fec1409be38c8e1a52650206a7ed90ff956ae8a6d15eeaaef4`
//! - Faith     `0xb9d2ea9a615f3165812e8d44de0d24da9bbd164b65c4f0573e1ce2c8dbd9c8df`

#![cfg_attr(not(feature = "std"), no_std)]

use fp_account::AccountId20;
use hex_literal::hex;
use sp_core::{ed25519, sr25519};
use sp_keyring::{Ed25519Keyring, Sr25519Keyring};

/// One of substrate-tutorial's six well-known H160 test identities.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Keyring {
	Alith,
	Baltathar,
	Charleth,
	Dorothy,
	Ethan,
	Faith,
}

impl Keyring {
	/// Stash account address (H160).
	pub const fn to_account_id(self) -> AccountId20 {
		match self {
			Keyring::Alith => AccountId20(hex!("f24FF3a9CF04c71Dbc94D0b566f7A27B94566cac")),
			Keyring::Baltathar => AccountId20(hex!("3Cd0A705a2DC65e5b1E1205896BaA2be8A07c6e0")),
			Keyring::Charleth => AccountId20(hex!("798d4Ba9baf0064Ec19eB4F0a1a45785ae9D6DFc")),
			Keyring::Dorothy => AccountId20(hex!("773539d4Ac0e786233D90A233654ccEE26a613D9")),
			Keyring::Ethan => AccountId20(hex!("Ff64d3F6efE2317EE2807d223a0Bdc4c0c49dfDB")),
			Keyring::Faith => AccountId20(hex!("C0F0f4ab324C46e55D02D0033343B4Be8A55532d")),
		}
	}

	/// Substrate sr25519 keyring identity bound to this H160 — used for BABE and
	/// ImOnline session keys.
	pub const fn sr25519(self) -> Sr25519Keyring {
		match self {
			Keyring::Alith => Sr25519Keyring::Alice,
			Keyring::Baltathar => Sr25519Keyring::Bob,
			Keyring::Charleth => Sr25519Keyring::Charlie,
			Keyring::Dorothy => Sr25519Keyring::Dave,
			Keyring::Ethan => Sr25519Keyring::Eve,
			Keyring::Faith => Sr25519Keyring::Ferdie,
		}
	}

	/// Substrate ed25519 keyring identity bound to this H160 — used for GRANDPA
	/// session keys.
	pub const fn ed25519(self) -> Ed25519Keyring {
		match self {
			Keyring::Alith => Ed25519Keyring::Alice,
			Keyring::Baltathar => Ed25519Keyring::Bob,
			Keyring::Charleth => Ed25519Keyring::Charlie,
			Keyring::Dorothy => Ed25519Keyring::Dave,
			Keyring::Ethan => Ed25519Keyring::Eve,
			Keyring::Faith => Ed25519Keyring::Ferdie,
		}
	}

	/// sr25519 public key for the session-key family (BABE / ImOnline).
	pub fn sr25519_public(self) -> sr25519::Public {
		self.sr25519().public()
	}

	/// ed25519 public key for GRANDPA.
	pub fn ed25519_public(self) -> ed25519::Public {
		self.ed25519().public()
	}

	/// Iterator over all six identities.
	pub fn iter() -> impl Iterator<Item = Keyring> {
		[
			Keyring::Alith,
			Keyring::Baltathar,
			Keyring::Charleth,
			Keyring::Dorothy,
			Keyring::Ethan,
			Keyring::Faith,
		]
		.into_iter()
	}
}

impl From<Keyring> for AccountId20 {
	fn from(k: Keyring) -> Self {
		k.to_account_id()
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn account_ids_distinct() {
		let ids: Vec<_> = Keyring::iter().map(|k| k.to_account_id()).collect();
		for (i, a) in ids.iter().enumerate() {
			for (j, b) in ids.iter().enumerate() {
				if i != j {
					assert_ne!(a, b);
				}
			}
		}
	}
}
