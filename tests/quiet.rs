//! It is the only test of this file because the hook of the panics belongs to the process.

use smallcheck::{Check, Gen, all};
use std::panic::{catch_unwind, set_hook};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

#[test]
fn only_the_panics_of_others_are_printed() {
    static PRINTED: AtomicU64 = AtomicU64::new(0);
    set_hook(Box::new(|_| {
        PRINTED.fetch_add(1, Relaxed);
    }));
    let fails = |g: &mut Gen| assert!(g.any::<u16>() % 9 < 8);
    assert!(Check::new().run(fails).is_err());
    assert!(Check::new().sample(1000, 1).run(fails).is_err());
    // One inside another one, that goes on panicking after it.
    let nested = Check::new().run(|g| {
        assert!(Check::new().run(fails).is_err());
        assert!(g.any::<bool>() && g.any::<bool>());
    });
    assert!(nested.is_err());
    assert_eq!(PRINTED.load(Relaxed), 0);
    assert!(catch_unwind(|| panic!("this one is not ours")).is_err());
    assert_eq!(PRINTED.load(Relaxed), 1);
    assert!(catch_unwind(|| all(fails)).is_err());
    assert_eq!(PRINTED.load(Relaxed), 2);
}
