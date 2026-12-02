//! Yards (`vehicle-yards` design 8; the owner, 2026-12-02: "the exact
//! blueprint must be used for these structures"): the shipyard, the hangar
//! and the airship hangar, each one fixed blueprint set out as a site and
//! built piece by piece like a house, but never changed mid-build, and doing
//! its work only once every piece of it is built.

use super::site::{Progress, Refusal, SiteBody};
use crate::locale::{Localized, tr};
use serde::{Deserialize, Serialize};

/// Which yard a site is. Saved in the site's record, so a variant is never
/// renamed once shipped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
pub enum YardKind {
    /// The drydock where ships are built (design 3, 7).
    Shipyard,
    /// Where aircraft are built (design 4).
    Hangar,
    /// A taller, longer bay where airships are built (design 7).
    AirshipHangar,
}

impl YardKind {
    pub const ALL: [YardKind; 3] = [
        YardKind::Shipyard,
        YardKind::Hangar,
        YardKind::AirshipHangar,
    ];

    pub fn name(self) -> Localized {
        tr(match self {
            YardKind::Shipyard => "yard.shipyard",
            YardKind::Hangar => "yard.hangar",
            YardKind::AirshipHangar => "yard.airship_hangar",
        })
    }

    /// Whether its site must stand beside the ocean (design 7).
    pub fn needs_ocean(self) -> bool {
        self == YardKind::Shipyard
    }
}

/// Whether a site may be changed mid-build: never a yard's.
pub fn may_change(site: &SiteBody) -> Result<(), Refusal> {
    if site.yard.is_some() {
        Err(Refusal::Fixed)
    } else {
        Ok(())
    }
}

/// The yard a site makes, once it works: every piece of its blueprint built
/// and nothing marked, and not given up. A part-built yard does nothing.
pub fn working(site: &SiteBody, progress: &Progress) -> Option<YardKind> {
    let kind = site.yard?;
    (progress.finished && !site.cleared).then_some(kind)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::building::plan::Plan;
    use crate::building::site::SiteChart;

    fn site(yard: Option<YardKind>) -> SiteBody {
        SiteBody {
            name: "yard.shipyard".into(),
            preset: None,
            plan: Plan::new("stone"),
            chart: SiteChart {
                origin: 1,
                turn: 0,
                base: 200,
            },
            marked: Default::default(),
            scaffold: Default::default(),
            cleared: false,
            wall: None,
            well: None,
            aqueduct: None,
            yard,
            bill: 0,
        }
    }

    fn progress(built: usize, total: usize) -> Progress {
        Progress {
            built,
            total,
            finished: built == total,
        }
    }

    #[test]
    fn a_yards_blueprint_cannot_be_changed_and_a_houses_can() {
        for kind in YardKind::ALL {
            assert_eq!(may_change(&site(Some(kind))), Err(Refusal::Fixed));
        }
        assert_eq!(may_change(&site(None)), Ok(()));
        assert_eq!(Refusal::Fixed.key(), "site.refused.fixed");
    }

    #[test]
    fn a_part_built_yard_does_nothing() {
        let yard = site(Some(YardKind::Shipyard));
        assert_eq!(working(&yard, &progress(37, 38)), None);
        assert_eq!(working(&yard, &progress(38, 38)), Some(YardKind::Shipyard));
        let mut given_up = yard.clone();
        given_up.cleared = true;
        assert_eq!(working(&given_up, &progress(38, 38)), None);
        assert_eq!(
            working(&site(None), &progress(5, 5)),
            None,
            "a house is no yard"
        );
    }

    #[test]
    fn a_site_from_before_yards_reads_with_none_and_writes_none() {
        let old = site(None);
        let text = ron::to_string(&old).unwrap();
        assert!(!text.contains("yard:"), "{text}");
        let back: SiteBody = ron::from_str(&text).unwrap();
        assert_eq!(back.yard, None);
        let yard = site(Some(YardKind::AirshipHangar));
        let back: SiteBody = ron::from_str(&ron::to_string(&yard).unwrap()).unwrap();
        assert_eq!(back.yard, Some(YardKind::AirshipHangar));
    }

    #[test]
    fn only_the_shipyard_needs_the_ocean() {
        assert!(YardKind::Shipyard.needs_ocean());
        assert!(!YardKind::Hangar.needs_ocean() && !YardKind::AirshipHangar.needs_ocean());
        for kind in YardKind::ALL {
            assert!(!kind.name().to_string().is_empty());
        }
    }
}
