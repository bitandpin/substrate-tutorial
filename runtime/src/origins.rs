// Custom origins for OpenGov tracks.
//
// Each variant of `Origin` is a track-specific origin produced by an approved referendum.
// The runtime exposes these as callable origins via the `pallet_custom_origins` pallet.

pub use pallet_custom_origins::*;

#[frame_support::pallet]
pub mod pallet_custom_origins {
	use crate::{Balance, UNIT};
	use frame_support::pallet_prelude::*;

	#[pallet::config]
	pub trait Config: frame_system::Config {}

	#[pallet::pallet]
	pub struct Pallet<T>(_);

	#[derive(
		PartialEq, Eq, Clone, MaxEncodedLen, Encode, Decode, DecodeWithMemTracking, TypeInfo, Debug,
	)]
	#[pallet::origin]
	pub enum Origin {
		/// Origin for staking admin actions (force_new_era, cancel_deferred_slash, etc.).
		StakingAdmin,
		/// Origin for general runtime parameter changes.
		GeneralAdmin,
		/// Origin able to cancel referenda (refunds deposits).
		ReferendumCanceller,
		/// Origin able to kill referenda (forfeits deposit).
		ReferendumKiller,
		/// Origin able to spend up to 1,000,000 UNIT from the treasury.
		BigSpender,
		/// Origin able to spend any amount from the treasury.
		Treasurer,
	}

	macro_rules! decl_unit_ensures {
		( $name:ident: $success_type:ty = $success:expr ) => {
			pub struct $name;
			impl<O: OriginTrait + From<Origin>> EnsureOrigin<O> for $name
			where
				for<'a> &'a O::PalletsOrigin: TryInto<&'a Origin>,
			{
				type Success = $success_type;
				fn try_origin(o: O) -> Result<Self::Success, O> {
					match o.caller().try_into() {
						Ok(Origin::$name) => return Ok($success),
						_ => (),
					}

					Err(o)
				}
			}
		};
		( $name:ident ) => { decl_unit_ensures! { $name : () = () } };
		( $name:ident: $success_type:ty = $success:expr, $( $rest:tt )* ) => {
			decl_unit_ensures! { $name: $success_type = $success }
			decl_unit_ensures! { $( $rest )* }
		};
		( $name:ident, $( $rest:tt )* ) => {
			decl_unit_ensures! { $name }
			decl_unit_ensures! { $( $rest )* }
		};
		() => {}
	}
	decl_unit_ensures!(
		StakingAdmin,
		GeneralAdmin,
		ReferendumCanceller,
		ReferendumKiller,
		Treasurer,
	);

	// `Spender`: graduated treasury-spend origin. The track that produced the origin
	// determines the max balance the spend extrinsic may pay out. `Treasurer` has no
	// cap; `BigSpender` is capped at 1,000,000 UNIT.
	macro_rules! decl_ensure {
		(
			$vis:vis type $name:ident: EnsureOrigin<Success = $success_type:ty> {
				$( $item:ident = $success:expr, )*
			}
		) => {
			$vis struct $name;
			impl<O: OriginTrait + From<Origin>> EnsureOrigin<O> for $name
			where
				for<'a> &'a O::PalletsOrigin: TryInto<&'a Origin>,
			{
				type Success = $success_type;
				fn try_origin(o: O) -> Result<Self::Success, O> {
					match o.caller().try_into() {
						$(
							Ok(Origin::$item) => return Ok($success),
						)*
						_ => (),
					}
					Err(o)
				}
			}
		}
	}

	decl_ensure! {
		pub type Spender: EnsureOrigin<Success = Balance> {
			BigSpender = 1_000_000 * UNIT,
			Treasurer = Balance::MAX,
		}
	}
}
