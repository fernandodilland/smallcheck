use crate::limit::{Limit, count};
use std::fmt;

/// How much was tried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Coverage {
    /// Every case within the limits of the test.
    Every,
    /// Some of them, at random, because the test asked for it.
    Sample {
        /// What they were chosen with.
        seed: u64,
    },
}

/// What was tried, if everything passed.
///
/// It only exists if every case was tried, or if the test asked for a sample. Its text says
/// which one, and what the test left out:
///
/// ```text
/// every case within these limits passed: 9,840 cases
///   tests/queue.rs:21: lists of 0 to 8
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub(crate) coverage: Coverage,
    pub(crate) cases: u64,
    pub(crate) skipped: u64,
    pub(crate) limits: Vec<Limit>,
    pub(crate) labels: Vec<(&'static str, u64)>,
}

impl Report {
    /// Whether it was every case or a sample.
    #[must_use]
    pub fn coverage(&self) -> Coverage {
        self.coverage
    }

    /// How many cases passed, without the skipped ones. If it can be calculated in another
    /// way, comparing them tells whether the test tries what it seems to try.
    #[must_use]
    pub fn cases(&self) -> u64 {
        self.cases
    }

    /// How many were left out with [`Gen::skip`](crate::Gen::skip).
    #[must_use]
    pub fn skipped(&self) -> u64 {
        self.skipped
    }

    /// What the test left out, in the order of its code.
    #[must_use]
    pub fn limits(&self) -> &[Limit] {
        &self.limits
    }

    /// How many cases got to each [`Gen::reached`](crate::Gen::reached), in alphabetical
    /// order.
    #[must_use]
    pub fn reached(&self) -> &[(&'static str, u64)] {
        &self.labels
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let cases = count(self.cases);
        match self.coverage {
            Coverage::Every if self.limits.is_empty() => write!(f, "every case passed: {cases}"),
            Coverage::Every => write!(f, "every case within these limits passed: {cases}"),
            Coverage::Sample { seed } => write!(
                f,
                "a sample passed, not every case: {cases}, with the seed {seed}"
            ),
        }?;
        for limit in &self.limits {
            write!(f, "\n  {limit}")?;
        }
        for (label, cases) in &self.labels {
            write!(f, "\n  \"{label}\" in {}", count(*cases))?;
        }
        Ok(())
    }
}
