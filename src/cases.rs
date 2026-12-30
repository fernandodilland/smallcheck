use crate::limit::{Kind, Limit};
use crate::random::Random;
use crate::value::{Integer, Value, nearest};
use std::fmt::Debug;
use std::ops::{Bound, RangeBounds, RangeInclusive};
use std::panic::Location;

/// One of the choices that lead to a case: which of the options `0..=last` it took.
#[derive(Clone, Copy, Debug)]
struct Choice {
    index: u64,
    last: u64,
    /// The last option that this worker has to try. The others belong to another one.
    until: u64,
}

/// Where the choices that are not made yet come from.
#[derive(Clone, Debug)]
enum Source {
    /// The first option, to go through all of them in order.
    First,
    Random(Random),
    Script(Vec<u64>),
}

/// A value taken in the case that is shown to the user.
#[derive(Clone, Debug)]
pub(crate) struct Draw {
    pub location: &'static Location<'static>,
    pub text: String,
}

/// A part of the cases, that any worker can go through.
#[derive(Clone, Debug, Default)]
pub(crate) struct Part {
    choices: Vec<Choice>,
    /// The choices before this one are fixed.
    floor: usize,
}

impl Part {
    /// How much of the total it is, if all the options of a choice weigh the same.
    #[allow(clippy::cast_precision_loss)]
    pub fn weight(&self) -> f64 {
        let (mut each, mut total) = (1.0, 0.0);
        for (depth, choice) in self.choices.iter().enumerate() {
            each /= choice.last as f64 + 1.0;
            if depth >= self.floor {
                total += each * (choice.until - choice.index) as f64;
            }
        }
        total + each
    }
}

/// Gives the values of each case. The property receives one, and asks it for everything
/// that varies.
///
/// The property is called once for every combination of what it asks for, so it has to ask
/// for the same things if it receives the same values.
#[derive(Debug)]
pub struct Gen {
    choices: Vec<Choice>,
    floor: usize,
    /// The sum of the indexes. It tells which counterexample is smaller.
    cost: u128,
    at: usize,
    source: Source,
    skipped: bool,
    /// The property did not ask for the same as before, or the script does not fit.
    changed: bool,
    limits: Vec<Limit>,
    labels: Vec<Label>,
    shown: Option<Vec<Draw>>,
    nested: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct Label {
    pub name: &'static str,
    pub cases: u64,
    now: bool,
}

impl Label {
    /// Adds the ones that another worker found.
    pub fn join(all: &mut Vec<Self>, more: Vec<Self>) {
        for label in more {
            match all.iter_mut().find(|known| known.name == label.name) {
                Some(known) => known.cases += label.cases,
                None => all.push(label),
            }
        }
        all.sort_by_key(|label| label.name);
    }
}

/// How a case ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ended {
    Whole,
    Skipped,
    /// It did not ask for the same as before.
    Changed,
}

impl Gen {
    fn new(source: Source) -> Self {
        Self {
            choices: Vec::new(),
            floor: 0,
            cost: 0,
            at: 0,
            source,
            skipped: false,
            changed: false,
            limits: Vec::new(),
            labels: Vec::new(),
            shown: None,
            nested: false,
        }
    }

    pub(crate) fn walk() -> Self {
        Self::new(Source::First)
    }

    pub(crate) fn random(random: Random) -> Self {
        Self::new(Source::Random(random))
    }

    /// Repeats a case, and remembers its values if they are going to be shown.
    pub(crate) fn script(path: Vec<u64>, show: bool) -> Self {
        let mut gen_ = Self::new(Source::Script(path));
        gen_.shown = show.then(Vec::new);
        gen_
    }

    /// Prepares the next random case.
    pub(crate) fn renew(&mut self, random: Random) {
        self.choices.clear();
        self.source = Source::Random(random);
    }

    pub(crate) fn take(&mut self, part: Part) {
        self.choices = part.choices;
        self.cost = self.cost();
        self.floor = part.floor;
    }

    pub(crate) fn give(&mut self) -> Part {
        Part {
            choices: std::mem::take(&mut self.choices),
            floor: self.floor,
        }
    }

    /// Gives away half of the options left in the first choice that has more than one.
    pub(crate) fn split(&mut self) -> Option<Part> {
        let depth = (self.floor..self.choices.len())
            .find(|depth| self.choices[*depth].index < self.choices[*depth].until)?;
        let mut choices = self.choices[..=depth].to_vec();
        let mine = &mut self.choices[depth];
        let half = mine.index + (mine.until - mine.index) / 2;
        choices[depth].index = half + 1;
        mine.until = half;
        Some(Part {
            choices,
            floor: depth,
        })
    }

    #[inline]
    pub(crate) fn start(&mut self) {
        self.at = 0;
        self.skipped = false;
    }

    #[inline]
    pub(crate) fn end(&mut self) -> Ended {
        let whole = !self.skipped;
        for label in &mut self.labels {
            label.cases += u64::from(label.now && whole);
            label.now = false;
        }
        let unused = match &self.source {
            Source::Script(path) => self.at < path.len(),
            _ => self.at < self.choices.len(),
        };
        if self.changed || unused {
            Ended::Changed
        } else if whole {
            Ended::Whole
        } else {
            Ended::Skipped
        }
    }

    /// Goes to the next case that does not cost more than `most`. It returns `false` if
    /// there are no more in this part.
    #[inline]
    pub(crate) fn advance(&mut self, most: u128) -> bool {
        while self.choices.len() > self.floor {
            let depth = self.choices.len() - 1;
            let choice = &mut self.choices[depth];
            if choice.index < choice.until && self.cost < most {
                choice.index += 1;
                self.cost += 1;
                return true;
            }
            self.cost -= u128::from(choice.index);
            self.choices.pop();
        }
        false
    }

    /// Whatever the source, the sum of the options taken.
    pub(crate) fn cost(&self) -> u128 {
        self.choices.iter().map(|c| u128::from(c.index)).sum()
    }

    pub(crate) fn path(&self) -> Vec<u64> {
        self.choices.iter().map(|choice| choice.index).collect()
    }

    pub(crate) fn into_draws(self) -> Vec<Draw> {
        self.shown.unwrap_or_default()
    }

    pub(crate) fn into_notes(self) -> (Vec<Limit>, Vec<Label>) {
        (self.limits, self.labels)
    }

    /// One of the options `0..=last`.
    #[inline]
    pub(crate) fn choose(&mut self, last: u64) -> u64 {
        // It does not change anything, so it is not a choice.
        if last == 0 {
            return 0;
        }
        let at = self.at;
        self.at += 1;
        if let Some(choice) = self.choices.get(at) {
            if choice.last == last {
                return choice.index;
            }
            self.changed = true;
            return choice.index.min(last);
        }
        let index = match &mut self.source {
            Source::First => 0,
            Source::Random(random) => random.up_to(last),
            Source::Script(path) => {
                let index = path.get(at).copied();
                self.changed |= index.is_none_or(|index| index > last);
                index.unwrap_or(0).min(last)
            }
        };
        self.choices.push(Choice {
            index,
            last,
            until: last,
        });
        index
    }

    /// If the next choice has not been made in a previous case. Only then there may be a
    /// limit to write down.
    fn is_new(&self) -> bool {
        self.at >= self.choices.len()
    }

    fn limit(&mut self, location: &'static Location<'static>, kind: Kind) {
        let known = self
            .limits
            .iter_mut()
            .find(|limit| limit.is(location, kind));
        match known {
            Some(limit) => limit.widen(kind),
            None => self.limits.push(Limit::new(location, kind)),
        }
    }

    fn draw<T: Debug>(
        &mut self,
        location: &'static Location<'static>,
        value: impl FnOnce(&mut Self) -> T,
    ) -> T {
        if self.shown.is_none() || self.nested {
            return value(self);
        }
        self.nested = true;
        let value = value(self);
        self.nested = false;
        let text = format!("{value:?}");
        self.shown
            .get_or_insert_default()
            .push(Draw { location, text });
        value
    }

    /// Every value of a type.
    ///
    /// Types without a last value, such as `String` and `Vec`, do not have it. Use
    /// [`list`](Self::list), which needs a limit.
    #[track_caller]
    pub fn any<T: Value>(&mut self) -> T {
        self.draw(Location::caller(), T::any)
    }

    /// Every integer in a range, from the nearest to zero. The [`Report`](crate::Report)
    /// shows the range, unless it is the whole type.
    ///
    /// # Panics
    ///
    /// If the range is empty.
    #[track_caller]
    pub fn range<T: Integer>(&mut self, range: impl RangeBounds<T>) -> T {
        let location = Location::caller();
        let low = match range.start_bound() {
            Bound::Included(low) => low.widen(),
            Bound::Excluded(low) => low.widen() + 1,
            Bound::Unbounded => T::LOW,
        };
        let high = match range.end_bound() {
            Bound::Included(high) => high.widen(),
            Bound::Excluded(high) => high.widen() - 1,
            Bound::Unbounded => T::HIGH,
        };
        assert!(low <= high, "the range is empty");
        if self.is_new() && (low, high) != (T::LOW, T::HIGH) {
            let name = std::any::type_name::<T>();
            self.limit(location, Kind::Range { low, high, name });
        }
        self.draw(location, |g| T::narrow(nearest(g, low, high)))
    }

    /// Every item.
    ///
    /// # Panics
    ///
    /// If there are none.
    #[track_caller]
    pub fn pick<'a, T: Debug>(&mut self, items: &'a [T]) -> &'a T {
        assert!(!items.is_empty(), "there is nothing to pick from");
        self.draw(Location::caller(), |g| &items[g.index(items.len())])
    }

    /// Every list with a length in the range, and every value of `item` in each place. The
    /// [`Report`](crate::Report) shows the range.
    ///
    /// # Panics
    ///
    /// If the range is empty.
    #[track_caller]
    pub fn list<T: Debug>(
        &mut self,
        lengths: RangeInclusive<usize>,
        mut item: impl FnMut(&mut Self) -> T,
    ) -> Vec<T> {
        let location = Location::caller();
        assert!(!lengths.is_empty(), "the range of lengths is empty");
        self.draw(location, |g| {
            let length = g.length(location, &lengths);
            (0..length).map(|_| item(g)).collect()
        })
    }

    /// Every list of items where the order does not matter, with a length in the range. The
    /// same item can be more than once, and the items keep the order that they had.
    ///
    /// With six places for ten items there are 5,005 of these, and a million of
    /// [`list`](Self::list). Only use it if the order really does not matter: the others are
    /// not tried. The [`Report`](crate::Report) shows it.
    ///
    /// # Panics
    ///
    /// If the range is empty, or if there are no items and it is not `0..=0`.
    #[track_caller]
    pub fn unordered<'a, T: Debug>(
        &mut self,
        lengths: RangeInclusive<usize>,
        items: &'a [T],
    ) -> Vec<&'a T> {
        let location = Location::caller();
        assert!(!lengths.is_empty(), "the range of lengths is empty");
        assert!(
            !items.is_empty() || lengths == (0..=0),
            "there are no items"
        );
        self.draw(location, |g| {
            let length = g.length(location, &lengths);
            let mut first = 0;
            (0..length)
                .map(|_| {
                    first += g.index(items.len() - first);
                    &items[first]
                })
                .collect()
        })
    }

    /// Every subset of the items, from none to all of them, in the order that they had.
    #[track_caller]
    pub fn subset<'a, T: Debug>(&mut self, items: &'a [T]) -> Vec<&'a T> {
        self.draw(Location::caller(), |g| {
            items.iter().filter(|_| g.choose(1) == 1).collect()
        })
    }

    /// Every order of the items, starting with the one that they had.
    #[track_caller]
    pub fn order<'a, T: Debug>(&mut self, items: &'a [T]) -> Vec<&'a T> {
        self.draw(Location::caller(), |g| {
            let mut left: Vec<&T> = items.iter().collect();
            items
                .iter()
                .map(|_| left.remove(g.index(left.len())))
                .collect()
        })
    }

    /// Leaves this case out, because the property is not about it. Whatever it does after
    /// this does not count, not even a panic, so it is best to `return`.
    ///
    /// The [`Report`](crate::Report) shows how many were left out, and it is an error if
    /// they were all.
    #[track_caller]
    pub fn skip(&mut self) {
        if !self.skipped {
            self.skipped = true;
            self.limit(Location::caller(), Kind::Skipped(1));
        }
    }

    /// Notes that this case got here. With [`must_reach`](crate::Check::must_reach), it is an
    /// error if none does.
    pub fn reached(&mut self, label: &'static str) {
        match self.labels.iter_mut().find(|known| known.name == label) {
            Some(known) => known.now = true,
            None => self.labels.push(Label {
                name: label,
                cases: 0,
                now: true,
            }),
        }
    }

    pub(crate) fn has_skipped(&self) -> bool {
        self.skipped
    }

    /// An index of something with this length, which is not zero.
    #[allow(clippy::cast_possible_truncation)]
    fn index(&mut self, length: usize) -> usize {
        self.choose(length as u64 - 1) as usize
    }

    fn length(
        &mut self,
        location: &'static Location<'static>,
        lengths: &RangeInclusive<usize>,
    ) -> usize {
        let (low, high) = (*lengths.start(), *lengths.end());
        if self.is_new() {
            self.limit(location, Kind::Length { low, high });
        }
        low + self.index(high - low + 1)
    }
}
