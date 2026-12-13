/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */

#[macro_use]
extern crate approx;
mod almanac;
mod astro;
mod ephemerides;
mod frames;
#[cfg(feature = "analysis")]
mod instrument;
mod orientations;
mod structure;

/// Single query for timing purposes
#[test]
fn flamegraph() {
    use anise::constants::celestial_objects::SUN;
    use anise::constants::frames::MOON_ICRS;
    use anise::prelude::Almanac;
    use hifitime::{Epoch, TimeSeries, Unit};
    let almanac = Almanac::new("../data/de440s.bsp").unwrap();
    let epoch = Epoch::from_gregorian_utc_at_noon(2024, 2, 29);
    for epoch in TimeSeries::inclusive(epoch, epoch + Unit::Hour * 1, Unit::Second * 1) {
        let orbit = almanac.state_of(SUN, MOON_ICRS, epoch, None).unwrap();
        println!("{orbit}")
    }
}
