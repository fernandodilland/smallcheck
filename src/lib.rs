//! Tests a property with every case within the limits you set, and never passes if any was
//! left out.
//!
//! ```
//! fn average(a: u8, b: u8) -> u8 {
//!     (a & b) + (a ^ b) / 2
//! }
//!
//! let report = smallcheck::all(|g| {
//!     let (a, b): (u8, u8) = g.any();
//!     assert_eq!(u16::from(average(a, b)), (u16::from(a) + u16::from(b)) / 2);
//! });
//! assert_eq!(report.to_string(), "every case passed: 65,536 cases");
//! ```
#![cfg_attr(docsrs, feature(doc_cfg))]

mod cases;
mod check;
mod error;
mod limit;
mod quiet;
mod random;
mod report;
mod search;
mod value;

pub use cases::Gen;
pub use check::{Check, replay};
pub use error::{Counterexample, Error};
pub use limit::Limit;
pub use report::{Coverage, Report};
pub use value::{Integer, Value};

/// Tests a property with every case, and fails if it was not possible. It is
/// [`Check::new().assert(property)`](Check::assert).
///
/// # Panics
///
/// If a case panics, and also if not every case was tried. See [`Error`].
#[track_caller]
pub fn all(property: impl Fn(&mut Gen) + Sync) -> Report {
    Check::new().assert(property)
}

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
