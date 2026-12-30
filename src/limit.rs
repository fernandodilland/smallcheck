use std::fmt;
use std::mem::discriminant;
use std::panic::Location;

/// Something that the test left out on purpose, and the line that says so.
///
/// Every case was tried *within these limits*, so they are worth reading.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limit {
    location: &'static Location<'static>,
    /// The widest one.
    kind: Kind,
    /// If some cases had less.
    varies: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Kind {
    Range {
        low: i128,
        high: i128,
        name: &'static str,
    },
    Length {
        low: usize,
        high: usize,
    },
    Skipped(u64),
}

impl Limit {
    pub(crate) fn new(location: &'static Location<'static>, kind: Kind) -> Self {
        Self {
            location,
            kind,
            varies: false,
        }
    }

    /// Where the test sets it.
    #[must_use]
    pub fn location(&self) -> &'static Location<'static> {
        self.location
    }

    /// If it is the same limit. A macro or a generic function can have the ranges of several
    /// types in the same place.
    pub(crate) fn is(&self, location: &'static Location<'static>, kind: Kind) -> bool {
        // Almost always it is the same reference, which is much faster to compare.
        let is_here = std::ptr::eq(self.location, location) || self.location == location;
        is_here
            && match (self.kind, kind) {
                (Kind::Range { name, .. }, Kind::Range { name: other, .. }) => name == other,
                (this, other) => discriminant(&this) == discriminant(&other),
            }
    }

    /// The same line can have other limits in another case. It keeps the widest, and that they
    /// were not all the same.
    pub(crate) fn widen(&mut self, other: Kind) {
        self.varies |= !matches!(other, Kind::Skipped(_)) && self.kind != other;
        match (&mut self.kind, other) {
            (
                Kind::Range { low, high, .. },
                Kind::Range {
                    low: l, high: h, ..
                },
            ) => {
                *low = l.min(*low);
                *high = h.max(*high);
            }
            (Kind::Length { low, high }, Kind::Length { low: l, high: h }) => {
                *low = l.min(*low);
                *high = h.max(*high);
            }
            (Kind::Skipped(cases), Kind::Skipped(more)) => *cases += more,
            _ => {}
        }
    }

    /// Joins the ones that each worker found, in the order of the code.
    pub(crate) fn join(all: &mut Vec<Self>, more: Vec<Self>) {
        for limit in more {
            match all
                .iter_mut()
                .find(|known| known.is(limit.location, limit.kind))
            {
                Some(known) => {
                    known.varies |= limit.varies;
                    known.widen(limit.kind);
                }
                None => all.push(limit),
            }
        }
        all.sort_by_key(|limit| {
            let at = limit.location;
            (at.file(), at.line(), at.column(), limit.kind)
        });
    }
}

impl fmt::Display for Limit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: ", self.location.file(), self.location.line())?;
        match self.kind {
            Kind::Range { low, high, name } => write!(f, "{name} from {low} to {high}"),
            Kind::Length { low, high } => write!(f, "lists of {low} to {high}"),
            Kind::Skipped(cases) => write!(f, "{} skipped", count(cases)),
        }?;
        f.write_str(if self.varies {
            ", or less in some cases"
        } else {
            ""
        })
    }
}

/// "1 case", "65,536 cases".
pub(crate) fn count(cases: u64) -> String {
    let digits = cases.to_string();
    let mut text = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text.push_str(if cases == 1 { " case" } else { " cases" });
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each worker sees a part of the cases, and the report can not depend on which one.
    #[test]
    fn joined_in_any_order() {
        let here = Location::caller();
        let length = |high| Kind::Length { low: 0, high };
        let same = Limit::new(here, length(5));
        let mut varied = Limit::new(here, length(2));
        varied.widen(length(5));
        let skipped = Limit::new(here, Kind::Skipped(2));
        for parts in [[&same, &varied], [&varied, &same]] {
            let mut all = Vec::new();
            for part in parts {
                Limit::join(&mut all, vec![skipped.clone(), part.clone()]);
            }
            assert_eq!(all.len(), 2);
            assert!(
                all[0]
                    .to_string()
                    .ends_with("lists of 0 to 5, or less in some cases")
            );
            assert!(all[1].to_string().ends_with("4 cases skipped"));
        }
    }
}
