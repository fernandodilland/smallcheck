//! Two ways of rounding, with every `f32` that exists. `cargo run --release --example round`
use smallcheck::{Check, Gen};
use std::time::Instant;

fn add_one_half(x: f32) -> f32 {
    (x.abs() + 0.5).floor().copysign(x)
}

fn look_at_the_rest(x: f32) -> f32 {
    let whole = x.trunc();
    if (x - whole).abs() < 0.5 {
        whole
    } else {
        whole + 1_f32.copysign(x)
    }
}

fn main() {
    let like_std = |round: fn(f32) -> f32| {
        move |g: &mut Gen| {
            let x: f32 = g.any();
            let (ours, theirs) = (round(x), x.round());
            assert!(
                ours.to_bits() == theirs.to_bits() || x.is_nan() && ours.is_nan(),
                "{ours} instead of {theirs}"
            );
        }
    };
    let check = Check::new().at_most(1 << 32);
    for (name, round) in [
        ("add one half", add_one_half as fn(f32) -> f32),
        ("look at the rest", look_at_the_rest),
    ] {
        let start = Instant::now();
        match check.run(like_std(round)) {
            Ok(report) => println!("{name}: {report}"),
            Err(error) => println!("{name}: {error}"),
        }
        println!("  {:.1?}\n", start.elapsed());
    }
}
