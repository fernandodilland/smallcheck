//! Goes through all the cases, among several threads.
//!
//! The cases are the leaves of a tree of choices, and each worker goes through a part of it,
//! depth first. A worker without work takes half of what another one has left, as in Rao and
//! Kumar, "Parallel depth first search" (1987). To find the smallest counterexample, it goes
//! on after the first one, without the cases that cost more than the best one so far.

use crate::cases::{Ended, Gen, Label, Part};
use crate::limit::Limit;
use crate::quiet::Quiet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// How long a worker goes on without looking at the others. Shorter ones cost more, and
/// longer ones leave the others waiting.
const TURN: Duration = Duration::from_micros(if cfg!(test) { 20 } else { 1000 });
/// Starting the threads is not worth it for less.
const ALONE: Duration = Duration::from_millis(if cfg!(test) { 0 } else { 4 });

#[derive(Clone, Debug)]
pub(crate) struct Found {
    pub cost: u128,
    pub path: Vec<u64>,
}

impl Found {
    pub fn new(g: &Gen) -> Self {
        Self {
            cost: g.cost(),
            path: g.path(),
        }
    }

    /// The first one in order if they cost the same, so that it does not depend on which
    /// worker was faster.
    fn keep_smallest(best: &mut Option<Self>, other: Self) {
        if best
            .as_ref()
            .is_none_or(|best| (other.cost, &other.path) < (best.cost, &best.path))
        {
            *best = Some(other);
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct Outcome {
    pub passed: u64,
    pub skipped: u64,
    pub best: Option<Found>,
    /// The property did not ask for the same with the same values.
    pub changed: bool,
    /// The parts that nobody went through.
    pub left: Vec<Part>,
    pub limits: Vec<Limit>,
    pub labels: Vec<Label>,
}

#[derive(Default)]
struct State {
    /// The parts that nobody has are in `left`.
    outcome: Outcome,
    /// How many cases can still run.
    permits: u64,
    active: usize,
    waiting: usize,
}

struct Search<'a, F> {
    property: &'a F,
    state: Mutex<State>,
    news: Condvar,
}

/// What a worker did in a turn.
struct Turn {
    used: u64,
    passed: u64,
    skipped: u64,
    /// There is nothing left in its part.
    finished: bool,
    changed: bool,
}

pub(crate) fn search<F: Fn(&mut Gen) + Sync>(property: &F, most: u64, threads: usize) -> Outcome {
    let search = Search {
        property,
        state: Mutex::new(State {
            permits: most,
            outcome: Outcome {
                left: vec![Part::default()],
                ..Outcome::default()
            },
            ..State::default()
        }),
        news: Condvar::new(),
    };
    search.work((threads > 1).then_some(ALONE));
    if threads > 1 && search.lock().goes_on() {
        thread::scope(|scope| {
            for _ in 1..threads {
                // With fewer threads it takes longer, but the result is the same.
                let _ = thread::Builder::new().spawn_scoped(scope, || search.work(None));
            }
            search.work(None);
        });
    }
    let state = search.state.into_inner();
    state.unwrap_or_else(PoisonError::into_inner).outcome
}

impl State {
    fn goes_on(&self) -> bool {
        self.permits > 0 && !self.outcome.left.is_empty() && !self.outcome.changed
    }
}

impl<F: Fn(&mut Gen) + Sync> Search<'_, F> {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Works until there is nothing left to do, or for some time.
    fn work(&self, time: Option<Duration>) {
        let _quiet = Quiet::new();
        let mut g = Gen::walk();
        let mut best = None;
        let mut size = 1;
        let begin = Instant::now();
        while let Some(permits) = self.next(&mut g, &mut best, size) {
            let start = Instant::now();
            let turn = self.turn(&mut g, &mut best, permits);
            let took = start.elapsed();
            if took < TURN {
                size = size.saturating_mul(2);
            } else if took > TURN * 4 {
                size = (size / 2).max(1);
            }
            let stop = time.is_some_and(|time| begin.elapsed() > time);
            if !self.share(&mut g, best.as_ref(), permits, &turn, stop) {
                break;
            }
        }
        let (limits, labels) = g.into_notes();
        let mut state = self.lock();
        Limit::join(&mut state.outcome.limits, limits);
        Label::join(&mut state.outcome.labels, labels);
    }

    /// Waits until it has a part and permits to go on with it. `None` if everything is done.
    fn next(&self, g: &mut Gen, best: &mut Option<Found>, size: u64) -> Option<u64> {
        let mut state = self.lock();
        loop {
            if state.goes_on() {
                g.take(state.outcome.left.pop()?);
                state.active += 1;
                let permits = size.min(state.permits);
                state.permits -= permits;
                best.clone_from(&state.outcome.best);
                return Some(permits);
            }
            if state.active == 0 || state.outcome.changed {
                return None;
            }
            state.waiting += 1;
            state = self
                .news
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
            state.waiting -= 1;
        }
    }

    /// Tells the others what it did, and leaves what remains for whoever comes first.
    fn share(
        &self,
        g: &mut Gen,
        best: Option<&Found>,
        permits: u64,
        turn: &Turn,
        stop: bool,
    ) -> bool {
        let mut state = self.lock();
        state.active -= 1;
        state.permits += permits - turn.used;
        let outcome = &mut state.outcome;
        outcome.passed += turn.passed;
        outcome.skipped += turn.skipped;
        outcome.changed |= turn.changed;
        if let Some(best) = best {
            Found::keep_smallest(&mut outcome.best, best.clone());
        }
        if !turn.finished {
            // Only if someone needs it, so that the parts stay large.
            if state.waiting > 0 && state.outcome.left.is_empty() {
                state.outcome.left.extend(g.split());
            }
            state.outcome.left.push(g.give());
        }
        if state.waiting > 0 {
            self.news.notify_all();
        }
        !stop
    }

    fn turn(&self, g: &mut Gen, best: &mut Option<Found>, permits: u64) -> Turn {
        let mut turn = Turn {
            used: 0,
            passed: 0,
            skipped: 0,
            finished: false,
            changed: false,
        };
        while turn.used < permits && !turn.finished && !turn.changed {
            let most = best.as_ref().map_or(u128::MAX, |best| best.cost);
            // It is outside the loop because it is not free.
            let result = catch_unwind(AssertUnwindSafe(|| {
                while turn.used < permits && !turn.finished {
                    turn.used += 1;
                    g.start();
                    (self.property)(g);
                    match g.end() {
                        Ended::Whole => turn.passed += 1,
                        Ended::Skipped => turn.skipped += 1,
                        Ended::Changed => {
                            turn.changed = true;
                            return;
                        }
                    }
                    turn.finished = !g.advance(most);
                }
            }));
            if result.is_err() {
                let skipped = g.has_skipped();
                turn.changed = g.end() == Ended::Changed;
                if skipped {
                    turn.skipped += 1;
                    turn.finished = !g.advance(most);
                } else {
                    let found = Found::new(g);
                    let most = found.cost.min(most);
                    Found::keep_smallest(best, found);
                    turn.finished = !g.advance(most);
                }
            }
        }
        turn
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use std::collections::BTreeSet;
    use std::hash::{DefaultHasher, Hash, Hasher};

    /// A property with any shape: what it asks for depends on all the previous choices.
    #[derive(Clone, Copy, Debug)]
    struct Tree {
        seed: u64,
        depth: usize,
        options: u64,
        fails: u64,
        skips: u64,
    }

    impl Tree {
        fn dice(self, path: &[u64], what: &str) -> u64 {
            let mut hasher = DefaultHasher::new();
            (self.seed, path, what).hash(&mut hasher);
            hasher.finish()
        }

        /// The number of options after these choices. `None` if the case ends there.
        fn next(self, path: &[u64]) -> Option<u64> {
            let ends = path.len() >= self.depth || self.dice(path, "ends").is_multiple_of(8);
            (!ends).then(|| 1 + self.dice(path, "options") % self.options)
        }

        fn fails(self, path: &[u64]) -> bool {
            self.fails > 0 && self.dice(path, "fails").is_multiple_of(self.fails)
        }

        fn skips(self, path: &[u64]) -> bool {
            self.dice(path, "skips").is_multiple_of(self.skips)
        }

        fn run(self, g: &mut Gen, seen: &Mutex<Vec<Vec<u64>>>) {
            let mut path = Vec::new();
            while let Some(options) = self.next(&path) {
                path.push(g.choose(options - 1));
            }
            seen.lock().unwrap().push(path.clone());
            if self.skips(&path) {
                g.skip();
            }
            // Also after skipping, where it does not matter.
            assert!(!self.fails(&path));
        }

        /// All the cases, by plain recursion.
        fn cases(self, path: &mut Vec<u64>, all: &mut Vec<Vec<u64>>) {
            let Some(options) = self.next(path) else {
                all.push(path.clone());
                return;
            };
            for option in 0..options {
                path.push(option);
                self.cases(path, all);
                path.pop();
            }
        }
    }

    fn tree(fails: impl Strategy<Value = u64>) -> impl Strategy<Value = Tree> {
        (any::<u64>(), 0..8_usize, 1..6_u64, fails, 2..9_u64).prop_map(
            |(seed, depth, options, fails, skips)| Tree {
                seed,
                depth,
                options,
                fails,
                skips,
            },
        )
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: 600, failure_persistence: None, ..ProptestConfig::default() })]

        #[test]
        fn every_case_runs_once(tree in tree(Just(0)), threads in 1..6_usize) {
            let mut all = Vec::new();
            tree.cases(&mut Vec::new(), &mut all);
            let seen = Mutex::default();
            let outcome = search(&|g: &mut Gen| tree.run(g, &seen), u64::MAX, threads);
            let mut seen = seen.into_inner().unwrap();
            seen.sort();
            let skipped = all.iter().filter(|path| tree.skips(path)).count() as u64;
            prop_assert_eq!(&seen, &all);
            prop_assert_eq!(outcome.skipped, skipped);
            prop_assert_eq!(outcome.passed, all.len() as u64 - skipped);
            prop_assert!(outcome.left.is_empty() && outcome.best.is_none() && !outcome.changed);
        }

        #[test]
        fn the_smallest_counterexample(tree in tree(1..400_u64), threads in 1..6_usize) {
            let mut all = Vec::new();
            tree.cases(&mut Vec::new(), &mut all);
            let fail = all.iter().filter(|path| tree.fails(path) && !tree.skips(path));
            let smallest = fail.min_by_key(|path| (path.iter().sum::<u64>(), {
                // The choices with only one option are not choices.
                (0..path.len()).filter(|at| tree.next(&path[..*at]) != Some(1)).map(|at| path[at]).collect::<Vec<_>>()
            }));
            let seen = Mutex::default();
            let outcome = search(&|g: &mut Gen| tree.run(g, &seen), u64::MAX, threads);
            prop_assert_eq!(outcome.best.is_some(), smallest.is_some());
            prop_assert!(outcome.left.is_empty() && !outcome.changed);
            if let (Some(best), Some(smallest)) = (outcome.best, smallest) {
                prop_assert_eq!(best.cost, u128::from(smallest.iter().sum::<u64>()));
                let choices: Vec<_> = (0..smallest.len())
                    .filter(|at| tree.next(&smallest[..*at]) != Some(1))
                    .map(|at| smallest[at])
                    .collect();
                prop_assert_eq!(best.path, choices);
            }
        }

        /// It stops exactly at the limit, and what is left is what did not run.
        #[test]
        fn the_limit_is_exact(tree in tree(Just(0)), threads in 1..6_usize, part in 0.0..1.2_f64) {
            let mut all = Vec::new();
            tree.cases(&mut Vec::new(), &mut all);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss)]
            let most = (all.len() as f64 * part).round() as u64;
            let seen = Mutex::default();
            let outcome = search(&|g: &mut Gen| tree.run(g, &seen), most, threads);
            let seen = seen.into_inner().unwrap();
            prop_assert_eq!(seen.len() as u64, most.min(all.len() as u64));
            prop_assert_eq!(outcome.passed + outcome.skipped, seen.len() as u64);
            prop_assert_eq!(outcome.left.is_empty(), most >= all.len() as u64);
            let different: BTreeSet<_> = seen.iter().collect();
            prop_assert_eq!(different.len(), seen.len());
            let left: f64 = outcome.left.iter().map(Part::weight).sum();
            #[allow(clippy::cast_precision_loss)]
            let weight = |path: &Vec<u64>| (0..path.len())
                .map(|at| 1.0 / tree.next(&path[..at]).unwrap() as f64)
                .product::<f64>();
            let expected: f64 = all.iter().filter(|path| !different.contains(path)).map(weight).sum();
            prop_assert!((left - expected).abs() < 1e-9, "{left} {expected}");
        }
    }

    /// Several cost the same, and the first one in order is not the first one to be found:
    /// the other threads start with larger numbers.
    #[test]
    fn a_tie_does_not_depend_on_the_threads() {
        for threads in [1, 2, 4, 4, 4, 4] {
            let property = |g: &mut Gen| {
                let (a, b) = (g.choose(1023), g.choose(1023));
                assert!(a + b != 1000 || a < 400);
            };
            let best = search(&property, u64::MAX, threads).best.unwrap();
            assert_eq!((best.cost, best.path), (1000, vec![400, 600]));
        }
    }

    /// With enough cases for all the threads to work at once.
    #[test]
    fn many_threads() {
        let seen: Vec<_> = (0..1 << 21)
            .map(|_| std::sync::atomic::AtomicU8::new(0))
            .collect();
        let relaxed = std::sync::atomic::Ordering::Relaxed;
        let ids = Mutex::new(std::collections::HashSet::new());
        let property = |g: &mut Gen| {
            let (a, b) = (g.choose(127), g.choose(16_383));
            if b == 0 {
                ids.lock().unwrap().insert(thread::current().id());
            }
            seen[usize::try_from(a << 14 | b).unwrap()].fetch_add(1, relaxed);
        };
        let outcome = search(&property, u64::MAX, 4);
        assert_eq!(outcome.passed, 1 << 21);
        assert!(seen.iter().all(|times| times.load(relaxed) == 1));
        assert!(ids.into_inner().unwrap().len() > 1);
    }
}
