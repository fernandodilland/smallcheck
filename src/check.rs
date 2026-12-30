use crate::cases::{Ended, Gen, Label};
use crate::error::{Counterexample, Error};
use crate::quiet;
use crate::random::Random;
use crate::report::{Coverage, Report};
use crate::search::{Found, Outcome, search};
use std::num::NonZero;
use std::thread::available_parallelism;

/// Enough for three bytes, and a few seconds without optimisations.
const MOST: u64 = 20_000_000;
/// How many cases it tries to make a random counterexample smaller.
const TRIES: u32 = 100_000;

/// How to test a property, if [`all`](crate::all) is not enough.
///
/// ```
/// use smallcheck::Check;
///
/// // Every pair of lists of up to four bits.
/// let report = Check::new().must_reach("equal").assert(|g| {
///     let a: Vec<bool> = g.list(0..=4, |g| g.any());
///     let b: Vec<bool> = g.list(0..=4, |g| g.any());
///     if a == b {
///         g.reached("equal");
///     }
///     assert_eq!(a.cmp(&b), b.cmp(&a).reverse());
/// });
/// assert_eq!(report.cases(), 31 * 31);
/// assert_eq!(report.reached(), [("equal", 31)]);
/// ```
#[derive(Clone, Debug)]
#[must_use = "it does nothing until `assert` or `run`"]
pub struct Check {
    most: u64,
    threads: Option<usize>,
    sample: Option<(u64, u64)>,
    labels: Vec<&'static str>,
}

impl Default for Check {
    fn default() -> Self {
        Self::new()
    }
}

impl Check {
    /// Every case, up to 20 million, with all the processors.
    pub const fn new() -> Self {
        Self {
            most: MOST,
            threads: None,
            sample: None,
            labels: Vec::new(),
        }
    }

    /// If there are more cases than this one, with the skipped ones, it stops with
    /// [`Error::Incomplete`]. It never passes without having tried them all.
    pub const fn at_most(mut self, cases: u64) -> Self {
        self.most = cases;
        self
    }

    /// How many cases run at the same time. The result does not depend on it.
    pub const fn threads(mut self, threads: NonZero<usize>) -> Self {
        self.threads = Some(threads.get());
        self
    }

    /// It is an error if no case gets to [`Gen::reached`] with this label. It can be used
    /// more than once.
    pub fn must_reach(mut self, label: &'static str) -> Self {
        self.labels.push(label);
        self
    }

    /// Tries this many random cases instead of all of them, for when there are too many. The
    /// same seed gives the same cases. The [`Report`] says that it was a sample.
    ///
    /// For more than a quick look, [`proptest`](https://docs.rs/proptest) chooses better
    /// cases.
    pub const fn sample(mut self, cases: u64, seed: u64) -> Self {
        self.sample = Some((cases, seed));
        self
    }

    /// Tests a property, which fails if it panics.
    ///
    /// # Errors
    ///
    /// If a case fails, and also if not every case was tried. See [`Error`].
    pub fn run(&self, property: impl Fn(&mut Gen) + Sync) -> Result<Report, Error> {
        let (outcome, coverage) = if let Some((cases, seed)) = self.sample {
            (sample(&property, cases, seed), Coverage::Sample { seed })
        } else {
            let threads = self
                .threads
                .or_else(|| Some(available_parallelism().ok()?.get()));
            let outcome = search(&property, self.most, threads.unwrap_or(1));
            (outcome, Coverage::Every)
        };
        let complete = outcome.left.is_empty() && !outcome.changed;
        if let Some(found) = outcome.best {
            let smallest = complete && coverage == Coverage::Every;
            return Err(explain(&property, &found.path, smallest));
        }
        if outcome.changed {
            return Err(Error::NotRepeatable);
        }
        if !complete {
            let left: f64 = outcome.left.iter().map(crate::cases::Part::weight).sum();
            return Err(Error::Incomplete {
                cases: outcome.passed + outcome.skipped,
                progress: (1.0 - left).clamp(0.0, 1.0),
            });
        }
        if outcome.passed == 0 {
            return Err(Error::NoCases {
                skipped: outcome.skipped,
            });
        }
        let labels: Vec<_> = outcome.labels.iter().map(|l| (l.name, l.cases)).collect();
        for label in &self.labels {
            if !labels
                .iter()
                .any(|(name, cases)| name == label && *cases > 0)
            {
                return Err(Error::NotReached {
                    label,
                    cases: outcome.passed,
                });
            }
        }
        Ok(Report {
            coverage,
            cases: outcome.passed,
            skipped: outcome.skipped,
            limits: outcome.limits,
            labels,
        })
    }

    /// The same as [`run`](Self::run), for a test.
    ///
    /// # Panics
    ///
    /// With the [`Error`], if there is one.
    #[track_caller]
    pub fn assert(&self, property: impl Fn(&mut Gen) + Sync) -> Report {
        match self.run(property) {
            Ok(report) => report,
            Err(error) => panic!("{error}"),
        }
    }
}

/// Runs the case again to show what is in it.
fn explain(property: &impl Fn(&mut Gen), path: &[u64], smallest: bool) -> Error {
    let mut g = Gen::script(path.to_vec(), true);
    match quiet::message(|| property(&mut g)) {
        Some(message) => {
            let draws = g.into_draws();
            Error::Failed(Counterexample::new(message, draws, path, smallest))
        }
        None => Error::NotRepeatable,
    }
}

fn sample(property: &impl Fn(&mut Gen), cases: u64, seed: u64) -> Outcome {
    let mut outcome = Outcome::default();
    let mut g = Gen::random(Random::new(seed, 0));
    for case in 0..cases {
        g.renew(Random::new(seed, case));
        g.start();
        let failed = quiet::fails(|| property(&mut g));
        let skipped = g.has_skipped();
        let _ = g.end();
        if skipped {
            outcome.skipped += 1;
        } else if failed {
            outcome.best = Some(reduce(property, Found::new(&g)));
            break;
        } else {
            outcome.passed += 1;
        }
    }
    let (limits, labels) = g.into_notes();
    crate::Limit::join(&mut outcome.limits, limits);
    Label::join(&mut outcome.labels, labels);
    outcome
}

/// Makes the choices of a random counterexample smaller, one by one, while it still fails.
fn reduce(property: &impl Fn(&mut Gen), mut best: Found) -> Found {
    let mut tries = 0;
    let mut place = 0;
    let mut since = 0;
    // Until no place can be made smaller.
    while since < best.path.len() {
        place %= best.path.len();
        let index = best.path[place];
        let less = index.saturating_sub(1);
        let options = [0, index / 2, less].map(|option| (option, None));
        // If it is the length of a list, one of the choices after it is no longer needed.
        let shorter = (place + 1..best.path.len()).map(|extra| (less, Some(extra)));
        let smaller = options
            .into_iter()
            .chain(shorter)
            .find_map(|(option, extra)| {
                let mut path = best.path.clone();
                path[place] = option;
                if let Some(extra) = extra {
                    path.remove(extra);
                }
                tries += 1;
                // The property may ask for other things now, so the path is the one that it took.
                let mut g = Gen::script(path, false);
                let failed = quiet::fails(|| property(&mut g));
                let found = Found::new(&g);
                let is_smaller = (found.cost, &found.path) < (best.cost, &best.path);
                (failed && !g.has_skipped() && is_smaller).then_some(found)
            });
        if let Some(smaller) = smaller {
            best = smaller;
            since = 0;
        } else {
            place += 1;
            since += 1;
        }
        if tries > TRIES {
            break;
        }
    }
    best
}

/// Repeats the case of a [`Counterexample`], without catching its panic: for a debugger, or
/// to keep it as a test.
///
/// # Panics
///
/// If the property does, and if the text is not of this property.
#[track_caller]
pub fn replay(text: &str, property: impl FnOnce(&mut Gen)) {
    let choices = text.split('.').filter(|choice| !choice.is_empty());
    let path: Result<Vec<u64>, _> = choices.map(str::parse).collect();
    let Ok(path) = path else {
        panic!("\"{text}\" is not the replay of a counterexample");
    };
    let mut g = Gen::script(path, false);
    property(&mut g);
    assert!(
        g.end() != Ended::Changed,
        "\"{text}\" is the replay of another property, or of this one before it changed"
    );
}
