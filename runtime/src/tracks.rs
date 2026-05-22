// OpenGov track configurations.
//
// Each track represents an Origin with its own thresholds. Approval and Support curves
// are functions of (time within decision period) → (% required), evaluated continuously.
// Both curves must be satisfied simultaneously for a referendum to confirm.

use crate::{Balance, BlockNumber, RuntimeOrigin, DAYS, HOURS, MINUTES, UNIT};
use alloc::borrow::Cow;
use sp_runtime::{str_array as s, FixedI64};

const fn percent(x: i32) -> FixedI64 {
	FixedI64::from_rational(x as u128, 100)
}

use pallet_referenda::Curve;

// Root: requires high approval (50% → 100%) and high support (50% throughout).
const APP_ROOT: Curve = Curve::make_reciprocal(4, 28, percent(80), percent(50), percent(100));
const SUP_ROOT: Curve = Curve::make_linear(28, 28, percent(0), percent(50));

// StakingAdmin / GeneralAdmin / ReferendumCanceller / ReferendumKiller: shared mid-tier curves.
const APP_ADMIN: Curve = Curve::make_linear(17, 28, percent(50), percent(100));
const SUP_ADMIN: Curve = Curve::make_reciprocal(12, 28, percent(1), percent(0), percent(50));

// Treasurer: high approval (Root-like), held for the duration. Used for very large spends or
// administrative treasury actions (cancel spend, reject).
const APP_TREASURER: Curve = Curve::make_reciprocal(4, 28, percent(80), percent(50), percent(100));
const SUP_TREASURER: Curve = Curve::make_linear(28, 28, percent(0), percent(50));

// BigSpender: medium-strict thresholds, longer support tail than admin tracks.
const APP_BIG_SPENDER: Curve = Curve::make_linear(28, 28, percent(50), percent(100));
const SUP_BIG_SPENDER: Curve = Curve::make_reciprocal(20, 28, percent(1), percent(0), percent(50));

const TRACKS_DATA: [pallet_referenda::Track<u16, Balance, BlockNumber>; 7] = [
	pallet_referenda::Track {
		id: 0,
		info: pallet_referenda::TrackInfo {
			name: s("root"),
			max_deciding: 1,
			decision_deposit: 100 * UNIT,
			prepare_period: 2 * HOURS,
			decision_period: 28 * DAYS,
			confirm_period: 24 * HOURS,
			min_enactment_period: 24 * HOURS,
			min_approval: APP_ROOT,
			min_support: SUP_ROOT,
		},
	},
	pallet_referenda::Track {
		id: 1,
		info: pallet_referenda::TrackInfo {
			name: s("staking_admin"),
			max_deciding: 10,
			decision_deposit: 10 * UNIT,
			prepare_period: 2 * HOURS,
			decision_period: 14 * DAYS,
			confirm_period: 4 * HOURS,
			min_enactment_period: 1 * HOURS,
			min_approval: APP_ADMIN,
			min_support: SUP_ADMIN,
		},
	},
	pallet_referenda::Track {
		id: 2,
		info: pallet_referenda::TrackInfo {
			name: s("general_admin"),
			max_deciding: 10,
			decision_deposit: 10 * UNIT,
			prepare_period: 2 * HOURS,
			decision_period: 14 * DAYS,
			confirm_period: 4 * HOURS,
			min_enactment_period: 1 * HOURS,
			min_approval: APP_ADMIN,
			min_support: SUP_ADMIN,
		},
	},
	pallet_referenda::Track {
		id: 3,
		info: pallet_referenda::TrackInfo {
			name: s("referendum_canceller"),
			max_deciding: 20,
			decision_deposit: 20 * UNIT,
			prepare_period: 1 * HOURS,
			decision_period: 7 * DAYS,
			confirm_period: 4 * HOURS,
			min_enactment_period: 10 * MINUTES,
			min_approval: APP_ADMIN,
			min_support: SUP_ADMIN,
		},
	},
	pallet_referenda::Track {
		id: 4,
		info: pallet_referenda::TrackInfo {
			name: s("referendum_killer"),
			max_deciding: 20,
			decision_deposit: 50 * UNIT,
			prepare_period: 1 * HOURS,
			decision_period: 28 * DAYS,
			confirm_period: 4 * HOURS,
			min_enactment_period: 10 * MINUTES,
			min_approval: APP_ADMIN,
			min_support: SUP_ADMIN,
		},
	},
	pallet_referenda::Track {
		id: 5,
		info: pallet_referenda::TrackInfo {
			name: s("treasurer"),
			max_deciding: 10,
			decision_deposit: 100 * UNIT,
			prepare_period: 2 * HOURS,
			decision_period: 28 * DAYS,
			confirm_period: 12 * HOURS,
			min_enactment_period: 24 * HOURS,
			min_approval: APP_TREASURER,
			min_support: SUP_TREASURER,
		},
	},
	pallet_referenda::Track {
		id: 6,
		info: pallet_referenda::TrackInfo {
			name: s("big_spender"),
			max_deciding: 50,
			decision_deposit: 50 * UNIT,
			prepare_period: 4 * HOURS,
			decision_period: 28 * DAYS,
			confirm_period: 7 * DAYS,
			min_enactment_period: 24 * HOURS,
			min_approval: APP_BIG_SPENDER,
			min_support: SUP_BIG_SPENDER,
		},
	},
];

pub struct TracksInfo;
impl pallet_referenda::TracksInfo<Balance, BlockNumber> for TracksInfo {
	type Id = u16;
	type RuntimeOrigin = <RuntimeOrigin as frame_support::traits::OriginTrait>::PalletsOrigin;

	fn tracks(
	) -> impl Iterator<Item = Cow<'static, pallet_referenda::Track<Self::Id, Balance, BlockNumber>>>
	{
		TRACKS_DATA.iter().map(Cow::Borrowed)
	}

	fn track_for(id: &Self::RuntimeOrigin) -> Result<Self::Id, ()> {
		if let Ok(system_origin) = frame_system::RawOrigin::try_from(id.clone()) {
			match system_origin {
				frame_system::RawOrigin::Root => Ok(0),
				_ => Err(()),
			}
		} else if let Ok(custom_origin) = crate::origins::Origin::try_from(id.clone()) {
			match custom_origin {
				crate::origins::Origin::StakingAdmin => Ok(1),
				crate::origins::Origin::GeneralAdmin => Ok(2),
				crate::origins::Origin::ReferendumCanceller => Ok(3),
				crate::origins::Origin::ReferendumKiller => Ok(4),
				crate::origins::Origin::Treasurer => Ok(5),
				crate::origins::Origin::BigSpender => Ok(6),
			}
		} else {
			Err(())
		}
	}
}
