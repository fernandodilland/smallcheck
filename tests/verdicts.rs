//! It never passes without having tried everything, and it says what it did.

use smallcheck::{Check, Counterexample, Coverage, Error, Gen, Integer, all, replay};
use std::collections::HashSet;
use std::num::NonZero;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

type Property<'a> = &'a (dyn Fn(&mut Gen) + Sync);

fn ignore<T>(_: T) {}

fn failed(error: Error) -> Counterexample {
    match error {
        Error::Failed(counterexample) => counterexample,
        other => panic!("{other}"),
    }
}

fn message(run: impl FnOnce() + std::panic::UnwindSafe) -> String {
    let payload = std::panic::catch_unwind(run).unwrap_err();
    match payload.downcast::<String>() {
        Ok(text) => *text,
        Err(payload) => (*payload.downcast::<&str>().unwrap()).to_owned(),
    }
}

#[test]
fn stopping_before_the_end_is_an_error() {
    let ran = AtomicU64::new(0);
    let check = Check::new().at_most(1 << 14);
    let error = check.run(|g| {
        let _: u16 = g.any();
        ran.fetch_add(1, Relaxed);
    });
    assert_eq!(
        error,
        Err(Error::Incomplete {
            cases: 1 << 14,
            progress: 0.25
        })
    );
    assert_eq!(ran.into_inner(), 1 << 14);
    assert_eq!(
        error.unwrap_err().to_string(),
        "not every case was tried: it stopped after 16,384 cases, about 25.00% of them. \
         Set smaller limits, raise `at_most` or ask for a `sample`"
    );
    // The last one that fits.
    let property = |g: &mut Gen| ignore(g.any::<u16>());
    assert!(Check::new().at_most(1 << 16).run(property).is_ok());
    assert!(Check::new().at_most((1 << 16) - 1).run(property).is_err());
    let none = Check::new().at_most(0).run(|_| {}).unwrap_err();
    assert_eq!(
        none,
        Error::Incomplete {
            cases: 0,
            progress: 0.0
        }
    );
    let few = Check::new().at_most(9).run(|g| ignore(g.any::<u64>()));
    assert!(
        few.unwrap_err()
            .to_string()
            .contains("9 cases, less than 0.01%")
    );
}

#[test]
fn testing_nothing_is_an_error() {
    let error = Check::new().run(|g| {
        let _: u8 = g.any();
        g.skip();
    });
    assert_eq!(error, Err(Error::NoCases { skipped: 256 }));
    let error = Check::new().sample(50, 1).run(Gen::skip).unwrap_err();
    assert_eq!(error, Error::NoCases { skipped: 50 });
    assert!(Check::new().sample(0, 1).run(|_| {}).is_err());
}

/// Even without `return`, what comes after skipping does not count.
#[test]
fn a_skipped_case_cannot_fail() {
    let property = |g: &mut Gen| {
        let a: u8 = g.any();
        if a > 9 {
            g.reached("skipped");
            g.skip();
            g.skip();
        }
        assert!(a < 10);
    };
    let report = all(property);
    assert_eq!((report.cases(), report.skipped()), (10, 246));
    assert_eq!(report.reached(), [("skipped", 0)]);
    let error = Check::new().must_reach("skipped").run(property);
    let (label, cases) = ("skipped", 10);
    assert_eq!(error, Err(Error::NotReached { label, cases }));
}

#[test]
fn a_label_that_nobody_reaches_is_an_error() {
    let property = |g: &mut Gen| {
        let a: u8 = g.any();
        if a == 7 {
            g.reached("seven");
            g.reached("seven");
        }
        if a > 255 - 1 {
            g.reached("last");
        }
    };
    let report = Check::new()
        .must_reach("seven")
        .must_reach("last")
        .assert(property);
    assert_eq!(report.reached(), [("last", 1), ("seven", 1)]);
    let error = Check::new().must_reach("eight").run(property).unwrap_err();
    assert_eq!(
        error.to_string(),
        "none of the 256 cases that passed reached \"eight\""
    );
}

#[test]
fn a_property_that_changes_is_an_error() {
    let calls = AtomicU64::new(0);
    let error = Check::new().run(|g| {
        let extra = calls.fetch_add(1, Relaxed) % 3;
        for _ in 0..=extra {
            let _: bool = g.any();
        }
    });
    assert_eq!(error, Err(Error::NotRepeatable));
    // The number of options changes.
    let calls = AtomicU64::new(0);
    let error = Check::new().run(|g| {
        let _: u64 = g.range(0..=5 + calls.fetch_add(1, Relaxed) % 2);
    });
    assert_eq!(error, Err(Error::NotRepeatable));
    // It fails, but not twice.
    let calls = AtomicU64::new(0);
    let error = Check::new().run(|g| {
        let _: u8 = g.any();
        assert_ne!(calls.fetch_add(1, Relaxed), 100);
    });
    assert_eq!(error, Err(Error::NotRepeatable));
}

#[test]
fn the_report_shows_the_limits() {
    let report = all(|g| {
        let list = g.list(0..=2, |g| g.range(-1..=1_i8));
        let _: u8 = g.range(..);
        if list.len() == 1 {
            g.skip();
        }
    });
    let line = line!() - 7;
    assert_eq!(report.coverage(), Coverage::Every);
    assert_eq!(
        report.to_string(),
        format!(
            "every case within these limits passed: 2,560 cases\n  \
             tests/verdicts.rs:{0}: lists of 0 to 2\n  \
             tests/verdicts.rs:{0}: i8 from -1 to 1\n  \
             tests/verdicts.rs:{1}: 768 cases skipped",
            line + 1,
            line + 4
        )
    );
    assert_eq!(report.limits()[2].location().line(), line + 4);
    // The widest one of each line, whichever thread finds it.
    let wide = all(|g| {
        let most: u8 = g.any();
        let _: u16 = g.range(0..=u16::from(most));
        g.unordered(0..=usize::from(most % 3), &[1, 2]);
    });
    let text = wide.to_string();
    assert!(
        text.contains("u16 from 0 to 255, or less in some cases")
            && text.contains("lists of 0 to 2, or less in some cases"),
        "{text}"
    );
}

/// The place is the same, but they are not the same limit.
#[test]
fn a_limit_does_not_hide_another_one() {
    fn up_to<T: Integer>(g: &mut Gen, most: T) -> T {
        g.range(..=most)
    }
    macro_rules! both {
        ($g:expr) => {
            ($g.range(0..=1_u8), $g.list(0..=2, |_| ()))
        };
    }
    for threads in [1, 4] {
        let check = Check::new().threads(NonZero::new(threads).unwrap());
        let report = check.assert(|g| {
            ignore((up_to(g, 3_u8), up_to(g, 200_u8), up_to(g, 5_u16)));
            ignore(both!(g));
        });
        let limits: Vec<_> = report.limits().iter().map(ToString::to_string).collect();
        let ends = [
            ": u8 from 0 to 200, or less in some cases",
            ": u16 from 0 to 5",
            ": u8 from 0 to 1",
            ": lists of 0 to 2",
        ];
        assert_eq!(limits.len(), ends.len(), "{limits:?}");
        for end in ends {
            assert!(
                limits.iter().any(|limit| limit.ends_with(end)),
                "{limits:?}"
            );
        }
    }
}

#[test]
fn the_smallest_counterexample_and_its_values() {
    let property = |g: &mut Gen| {
        let a: u8 = g.any();
        let list = g.list(0..=3, |g| *g.pick(&["x", "y"]));
        assert!(a < 3 || list.len() < 2 || list[1] == "x", "message {a}");
    };
    let line = line!() - 4;
    let found = failed(Check::new().run(property).unwrap_err());
    assert!(found.is_smallest());
    assert_eq!(
        found.values(),
        [
            (format!("tests/verdicts.rs:{line}"), "3".to_owned()),
            (
                format!("tests/verdicts.rs:{}", line + 1),
                "[\"x\", \"y\"]".to_owned()
            )
        ]
    );
    assert!(
        found
            .message()
            .starts_with("panicked at tests/verdicts.rs:")
    );
    assert!(found.message().ends_with("message 3"));
    assert_eq!(found.replay(), "3.2.0.1");
    let text = found.to_string();
    assert!(text.starts_with("this is the smallest case that fails:\n  tests/verdicts.rs:"));
    assert!(text.ends_with("to repeat it: smallcheck::replay(\"3.2.0.1\", property)"));
    assert_eq!(message(|| replay("3.2.0.1", property)), "message 3");
    replay("3.1.0", property);
}

/// The sum decides, and then the order: 0 + 100 and 50 + 50 cost the same.
#[test]
fn it_does_not_depend_on_the_threads() {
    for threads in 1..=8 {
        let check = Check::new().threads(NonZero::new(threads).unwrap());
        let found = failed(
            check
                .run(|g| {
                    let (a, b, c): (u8, u8, bool) = g.any();
                    assert!(u16::from(a) + u16::from(b) < 100 || b % 7 != 0 || !c);
                })
                .unwrap_err(),
        );
        assert_eq!((found.replay(), found.is_smallest()), ("2.98.1", true));
    }
}

/// If it could not try them all, it does not say that it is the smallest.
#[test]
fn a_counterexample_of_an_incomplete_search() {
    let check = Check::new().at_most(70_000);
    let found = failed(
        check
            .run(|g| {
                let (a, _): (u16, u16) = g.any();
                assert!(a < 1);
            })
            .unwrap_err(),
    );
    assert_eq!(found.replay(), "1.0");
    assert!(found.is_smallest());
    let check = Check::new().at_most(70_000).threads(NonZero::<usize>::MIN);
    let found = failed(
        check
            .run(|g| {
                let (a, b): (u16, u16) = g.any();
                assert!(a < 1 || b < 1_000);
            })
            .unwrap_err(),
    );
    assert_eq!((found.replay(), found.is_smallest()), ("1.1000", false));
    assert!(
        found
            .to_string()
            .starts_with("this case fails, and there may be smaller ones:")
    );
}

#[test]
fn samples() {
    let check = Check::new().sample(5_000, 7);
    let seen = std::sync::Mutex::new(Vec::new());
    let report = check.assert(|g| seen.lock().unwrap().push(g.any::<u64>()));
    assert_eq!(report.coverage(), Coverage::Sample { seed: 7 });
    assert_eq!(
        report.to_string(),
        "a sample passed, not every case: 5,000 cases, with the seed 7"
    );
    let again = std::sync::Mutex::new(Vec::new());
    check.assert(|g| again.lock().unwrap().push(g.any::<u64>()));
    let (seen, again) = (seen.into_inner().unwrap(), again.into_inner().unwrap());
    assert_eq!(seen, again);
    assert!(seen.contains(&0) && seen.contains(&u64::MAX));
    assert!(seen.iter().any(|x| (1..100).contains(x)));
    assert!(seen.iter().collect::<HashSet<_>>().len() > 4_000);
    let other = std::sync::Mutex::new(Vec::new());
    let check = Check::new().sample(5_000, 8);
    check.assert(|g| other.lock().unwrap().push(g.any::<u64>()));
    assert_ne!(seen, other.into_inner().unwrap());
}

/// A sample does not know if there is a smaller one, but it looks for it.
#[test]
fn a_random_counterexample_gets_smaller() {
    let property = |g: &mut Gen| {
        let list: Vec<u64> = g.list(0..=20, Gen::any);
        assert!(!list.iter().any(|x| *x >= 1_000));
    };
    let found = failed(Check::new().sample(100, 3).run(property).unwrap_err());
    assert!(!found.is_smallest());
    assert_eq!(found.values()[0].1, "[1000]");
    assert_eq!(found.replay(), "1.1000");
    assert!(std::panic::catch_unwind(|| replay(found.replay(), property)).is_err());
}

#[test]
fn what_is_not_a_replay() {
    let property = |g: &mut Gen| ignore(g.any::<(bool, bool)>());
    replay("1.0", property);
    assert!(message(|| replay("1.x", property)).contains("is not the replay"));
    for other in ["", "1", "2.0", "1.0.0"] {
        let text = message(move || replay(other, property));
        assert!(
            text.contains("the replay of another property"),
            "{other}: {text}"
        );
    }
    replay("", |_| {});
}

#[test]
fn mistakes_in_the_test() {
    let empty: &'static [u8] = &[];
    let line = line!() + 1;
    let found = failed(Check::new().run(|g| ignore(g.pick(empty))).unwrap_err());
    assert!(
        found.message().contains(&format!("verdicts.rs:{line}:")),
        "{}",
        found.message()
    );
    #[allow(clippy::reversed_empty_ranges)]
    let mistakes: [(&str, Property); 4] = [
        ("the range is empty", &|g| ignore(g.range(3..=2_u8))),
        ("the range is empty", &|g| ignore(g.range(..0_u8))),
        ("lengths is empty", &|g| ignore(g.list(2..=1, |_| ()))),
        ("there are no items", &|g| {
            ignore(g.unordered(0..=1, empty));
        }),
    ];
    for (text, mistake) in mistakes {
        let found = failed(Check::new().run(mistake).unwrap_err());
        assert!(found.message().contains(text), "{}", found.message());
        assert!(
            found.message().contains("tests/verdicts.rs:"),
            "{}",
            found.message()
        );
    }
}

#[test]
fn a_property_inside_another() {
    let report = all(|g| {
        let most: u8 = g.range(1..=3);
        let inner = Check::new()
            .run(|g| assert!(g.range(0..=5_u8) < most))
            .unwrap_err();
        assert_eq!(failed(inner).replay(), most.to_string());
    });
    assert_eq!(report.cases(), 3);
}

#[test]
#[should_panic = "this is the smallest case that fails"]
fn all_panics() {
    all(|g| assert!(g.any::<u16>() < 400));
}
