use anise::{constants::frames::EARTH_ICRS, prelude::*};
use criterion::{Criterion, criterion_group, criterion_main};
use rand::SeedableRng;
use rand::seq::SliceRandom;
use rand_pcg::Pcg64;
use std::hint::black_box;

const NUM_QUERIES: f64 = 1000.0;
const RNG_SEED: u64 = 1234567890;

fn benchmark_spice_single_hop_type13_hermite(time_vec: &[Epoch]) {
    // SPICE load
    spice::furnsh("../data/de440s.bsp");
    spice::furnsh("../data/lro.bsp");

    for epoch in time_vec {
        black_box(spice::spkezr(
            "-85",
            epoch.to_et_seconds(),
            "J2000",
            "NONE",
            "EARTH",
        ));
    }

    spice::unload("../data/lro.bsp");
    spice::unload("../data/de440s.bsp");
}

fn benchmark_anise_single_hop_type13_hermite(ctx: &Almanac, time_vec: &[Epoch]) {
    for epoch in time_vec.iter().copied() {
        black_box(ctx.state_of(-85, EARTH_ICRS, epoch, None).unwrap());
    }
}

fn benchmark_spice_single_hop_type9_lagrange(time_vec: &[Epoch]) {
    for epoch in time_vec {
        black_box(spice::spkezr(
            "-10000001",
            epoch.to_et_seconds(),
            "J2000",
            "NONE",
            "EARTH",
        ));
    }
}

fn benchmark_anise_single_hop_type9_lagrange(ctx: &Almanac, time_vec: &[Epoch]) {
    for epoch in time_vec.iter().copied() {
        black_box(ctx.state_of(-10000001, EARTH_ICRS, epoch, None).unwrap());
    }
}

pub fn criterion_benchmark(c: &mut Criterion) {
    let start_epoch = Epoch::from_gregorian_at_noon(2023, 12, 15, TimeScale::UTC);
    let end_epoch = Epoch::from_gregorian_at_midnight(2024, 1, 9, TimeScale::UTC);
    let time_step = ((end_epoch - start_epoch).to_seconds() / NUM_QUERIES).seconds();
    let time_it = TimeSeries::exclusive(start_epoch, end_epoch - time_step, time_step);
    // Shuffle the time iterator
    let mut rng = Pcg64::seed_from_u64(RNG_SEED);
    let mut time_vec: Vec<Epoch> = time_it.collect();
    time_vec.shuffle(&mut rng);

    let path = "../data/de440s.bsp";
    let buf = std::fs::read(path).unwrap();
    let spk = SPK::parse(buf.into()).unwrap();

    let buf = std::fs::read("../data/lro.bsp").unwrap();
    let spacecraft = SPK::parse(buf.into()).unwrap();

    let ctx = Almanac::from_spk(spk.clone()).with_spk(spacecraft);

    c.bench_function("ANISE hermite", |b| {
        b.iter(|| benchmark_anise_single_hop_type13_hermite(&ctx, &time_vec))
    });

    c.bench_function("SPICE hermite", |b| {
        b.iter(|| benchmark_spice_single_hop_type13_hermite(&time_vec))
    });

    // Type 9 Lagrange spacecraft ephemeris benchmark (GMAT kernel)
    let lag_start = Epoch::from_gregorian_hms(2000, 1, 1, 12, 1, 0, TimeScale::ET);
    let lag_end = Epoch::from_gregorian_hms(2000, 1, 1, 15, 20, 0, TimeScale::ET);
    let lag_step = ((lag_end - lag_start).to_seconds() / NUM_QUERIES).seconds();
    let mut lag_time_vec: Vec<Epoch> =
        TimeSeries::exclusive(lag_start, lag_end - lag_step, lag_step).collect();
    lag_time_vec.shuffle(&mut rng);

    let buf = std::fs::read("../data/gmat-lagrange.bsp").unwrap();
    let lag_spacecraft = SPK::parse(buf.into()).unwrap();
    let lag_ctx = Almanac::from_spk(spk).with_spk(lag_spacecraft);

    c.bench_function("ANISE lagrange", |b| {
        b.iter(|| benchmark_anise_single_hop_type9_lagrange(&lag_ctx, &lag_time_vec))
    });

    spice::furnsh("../data/de440s.bsp");
    spice::furnsh("../data/gmat-lagrange.bsp");
    c.bench_function("SPICE lagrange", |b| {
        b.iter(|| benchmark_spice_single_hop_type9_lagrange(&lag_time_vec))
    });
    spice::unload("../data/gmat-lagrange.bsp");
    spice::unload("../data/de440s.bsp");
}

criterion_group!(hermite, criterion_benchmark);
criterion_main!(hermite);
