//! Mistakes that people really make, on purpose. Each one has to be found, with its smallest
//! case, and the correct version has to pass.

use smallcheck::{Check, Error, Gen, all};
use std::collections::VecDeque;

/// The replay of the smallest case that fails.
fn smallest(property: impl Fn(&mut Gen) + Sync) -> String {
    match Check::new().run(property) {
        Err(Error::Failed(found)) if found.is_smallest() => found.replay().to_owned(),
        other => panic!("{other:?}"),
    }
}

fn average(g: &mut Gen, average: impl Fn(u8, u8) -> u8) {
    let (a, b): (u8, u8) = g.any();
    assert_eq!(u16::from(average(a, b)), u16::midpoint(a.into(), b.into()));
}

/// The one of the binary searches of the nineties: the sum does not fit.
#[test]
fn an_average_that_overflows() {
    let wraps = |a: u8, b: u8| a.wrapping_add(b) / 2;
    assert_eq!(smallest(|g| average(g, wraps)), "1.255");
    // It only fails with two odd numbers.
    assert_eq!(smallest(|g| average(g, |a, b| a / 2 + b / 2)), "1.1");
    assert_eq!(
        all(|g| average(g, |a, b| (a & b) + (a ^ b) / 2)).cases(),
        1 << 16
    );
}

/// There is one more negative number than positive ones.
#[test]
fn an_absolute_value_without_a_result() {
    let found = smallest(|g| assert!(g.any::<i16>().wrapping_abs() >= 0));
    assert_eq!(found, u16::MAX.to_string());
}

/// A queue in a ring of fixed size.
struct Ring<const N: usize> {
    items: [u8; N],
    first: usize,
    length: usize,
    mistake: Mistake,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mistake {
    None,
    FullTooLate,
    ForgetsToWrap,
    MovesWhenEmpty,
}

impl<const N: usize> Ring<N> {
    fn new(mistake: Mistake) -> Self {
        Self {
            items: [0; N],
            first: 0,
            length: 0,
            mistake,
        }
    }

    fn push(&mut self, item: u8) -> bool {
        let most = N + usize::from(self.mistake == Mistake::FullTooLate);
        if self.length == most {
            return false;
        }
        let mut last = self.first + self.length;
        if last >= N {
            last -= N;
            if self.mistake == Mistake::ForgetsToWrap {
                last = N - 1;
            }
        }
        self.items[last] = item;
        self.length += 1;
        true
    }

    fn pop(&mut self) -> Option<u8> {
        if self.length == 0 {
            return None;
        }
        let item = self.items[self.first];
        self.length -= 1;
        self.first = (self.first + 1) % N;
        if self.length == 0 && self.mistake == Mistake::MovesWhenEmpty {
            self.first = 1;
        }
        Some(item)
    }
}

/// Every sequence of operations, compared with the queue of the standard library.
fn like_a_queue(g: &mut Gen, mistake: Mistake) {
    let mut ring = Ring::<3>::new(mistake);
    let mut queue = VecDeque::new();
    let operations = g.list(0..=8, |g| g.pick(&["pop", "push"]));
    for (number, operation) in (1..).zip(operations) {
        if *operation == "push" {
            let fits = queue.len() < 3;
            if fits {
                queue.push_back(number);
            } else {
                g.reached("full");
            }
            assert_eq!(ring.push(number), fits);
        } else {
            assert_eq!(ring.pop(), queue.pop_front());
        }
    }
}

#[test]
fn sequences_of_operations() {
    let check = Check::new().must_reach("full");
    let report = check.assert(|g| like_a_queue(g, Mistake::None));
    // 1 + 2 + 4 + … + 256
    assert_eq!(report.cases(), 511);
    // The fourth one does not fit.
    let found = smallest(|g| like_a_queue(g, Mistake::FullTooLate));
    assert_eq!(found, "4.1.1.1.1");
    // It needs seven: push and pop twice to get to the last place, and then two pushes, the
    // second one past the end, and a pop to see it.
    let found = smallest(|g| like_a_queue(g, Mistake::ForgetsToWrap));
    assert_eq!(found, "7.1.0.1.0.1.1.0");
    // Going on from another place is not a mistake: nobody can see it.
    assert_eq!(
        all(|g| like_a_queue(g, Mistake::MovesWhenEmpty)).cases(),
        511
    );
}

/// A sort that forgets that there can be two equal ones.
#[test]
fn a_sort_that_loses_repeated_items() {
    let sort = |list: &[u8]| {
        let mut sorted: Vec<u8> = Vec::new();
        for item in list {
            if let Err(place) = sorted.binary_search(item) {
                sorted.insert(place, *item);
            }
        }
        sorted
    };
    let found = smallest(|g| {
        let list = g.list(0..=5, |g| g.range(0..=5_u8));
        let mut expected = list.clone();
        expected.sort_unstable();
        assert_eq!(sort(&list), expected);
    });
    assert_eq!(found, "2.0.0");
}

/// Rounding by adding one half fails with the number just below one half.
#[test]
fn rounding_by_adding_one_half() {
    let below = 0.5_f32.to_bits() - 1000;
    let found = smallest(|g| {
        let x = f32::from_bits(below + g.range(0..=2000_u32));
        #[allow(clippy::float_cmp)]
        let same = (x + 0.5).floor() == x.round();
        assert!(same, "{x}");
    });
    assert_eq!(found, "999");
}
