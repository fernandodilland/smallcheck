use crate::cases::Draw;
use crate::limit::count;
use std::fmt;

/// Why a property did not pass.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Error {
    /// A case panicked.
    Failed(Counterexample),
    /// There were more cases than [`at_most`](crate::Check::at_most) allows. The ones that
    /// were tried passed.
    Incomplete {
        /// How many were tried, with the skipped ones.
        cases: u64,
        /// About which part of all of them it is, from 0 to 1. It would be exact if the
        /// number of options did not depend on the previous choices.
        progress: f64,
    },
    /// The property left out all the cases, so nothing was tested.
    NoCases {
        /// How many it left out.
        skipped: u64,
    },
    /// No case got to a label that [`must_reach`](crate::Check::must_reach) asks for.
    NotReached {
        /// The label.
        label: &'static str,
        /// How many cases passed.
        cases: u64,
    },
    /// The property asked for something else with the same values, or a case that failed
    /// passed when it was repeated, so trying each case once is not enough. The usual reasons are
    /// the time, random numbers, the order of a `HashMap`, or something that one case leaves for
    /// the next one.
    NotRepeatable,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Failed(counterexample) => counterexample.fmt(f),
            Self::Incomplete { cases, progress } => {
                write!(
                    f,
                    "not every case was tried: it stopped after {}",
                    count(*cases)
                )?;
                let percentage = progress * 100.0;
                if percentage < 0.01 {
                    write!(f, ", less than 0.01% of them")?;
                } else {
                    write!(f, ", about {percentage:.2}% of them")?;
                }
                write!(
                    f,
                    ". Set smaller limits, raise `at_most` or ask for a `sample`"
                )
            }
            Self::NoCases { skipped } => write!(
                f,
                "nothing was tested: the property skipped {}, which is all of them",
                count(*skipped)
            ),
            Self::NotReached { label, cases } => write!(
                f,
                "none of the {} that passed reached \"{label}\"",
                count(*cases)
            ),
            Self::NotRepeatable => write!(
                f,
                "the property does not always do the same with the same values, so trying each case once proves nothing"
            ),
        }
    }
}

impl std::error::Error for Error {}

/// A case that fails.
///
/// The smallest one is the one that takes the first options: the numbers nearest to zero,
/// the shortest lists and the first items. What counts is the sum of all of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Counterexample {
    pub(crate) message: String,
    pub(crate) values: Vec<(String, String)>,
    pub(crate) replay: String,
    pub(crate) smallest: bool,
}

impl Counterexample {
    pub(crate) fn new(message: String, draws: Vec<Draw>, path: &[u64], smallest: bool) -> Self {
        let values = draws.into_iter().map(|draw| {
            let (file, line) = (draw.location.file(), draw.location.line());
            (format!("{file}:{line}"), draw.text)
        });
        let path: Vec<_> = path.iter().map(ToString::to_string).collect();
        Self {
            message,
            values: values.collect(),
            replay: path.join("."),
            smallest,
        }
    }

    /// The message of the panic, with the line where it was.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// The line that asked for each value and the value, in order.
    #[must_use]
    pub fn values(&self) -> &[(String, String)] {
        &self.values
    }

    /// What [`replay`](crate::replay()) needs to repeat only this case.
    #[must_use]
    pub fn replay(&self) -> &str {
        &self.replay
    }

    /// Whether it is certain that no smaller case fails, because all of them were tried.
    #[must_use]
    pub fn is_smallest(&self) -> bool {
        self.smallest
    }
}

impl fmt::Display for Counterexample {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.smallest {
            "this is the smallest case that fails:"
        } else {
            "this case fails, and there may be smaller ones:"
        })?;
        for (location, value) in &self.values {
            write!(f, "\n  {location}: {value}")?;
        }
        write!(f, "\n{}", self.message)?;
        write!(
            f,
            "\nto repeat it: smallcheck::replay(\"{}\", property)",
            self.replay
        )
    }
}
