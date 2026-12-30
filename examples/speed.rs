//! What each case costs, next to a plain loop. `cargo run --release --example speed`
use evenbench::Comparison;
use smallcheck::Check;
use std::hint::black_box;
use std::num::NonZero;

fn average(a: u8, b: u8) -> u8 {
    (a & b) + (a ^ b) / 2
}

fn test(a: u8, b: u8, c: u8) {
    assert!(average(black_box(a), b) >= a.min(b));
    assert!(average(b, c) <= b.max(c));
}

fn main() {
    let one = Check::new().threads(NonZero::<usize>::MIN);
    let all = Check::new();
    let report = Comparison::new("two million cases", |_| ())
        .arm("loops", |()| {
            for a in 0..32 {
                for b in 0..=255 {
                    for c in 0..=255 {
                        test(a, b, c);
                    }
                }
            }
        })
        .arm("one thread", |()| {
            one.assert(|g| test(g.range(0..32), g.any(), g.any()));
        })
        .arm("all the threads", |()| {
            all.assert(|g| test(g.range(0..32), g.any(), g.any()));
        })
        .time_limit(std::time::Duration::from_secs(20))
        .run();
    println!("{report}");
}
