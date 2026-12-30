//! The number of cases against known formulas, and the values against plain loops.

use smallcheck::{Check, Gen, Report, Value, all};
use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::sync::Mutex;

/// All the values, in the order in which one thread takes them.
fn values<T: Send>(property: impl Fn(&mut Gen) -> T + Sync) -> Vec<T> {
    let seen = Mutex::new(Vec::new());
    let one = std::num::NonZero::<usize>::MIN;
    let report = Check::new().threads(one).assert(|g| {
        let value = property(g);
        seen.lock().unwrap().push(value);
    });
    let seen = seen.into_inner().unwrap();
    assert_eq!(report.cases(), seen.len() as u64);
    seen
}

fn every<T: Value + Ord + Send + Clone>() -> Vec<T> {
    let seen = values(|g| g.any::<T>());
    let different: BTreeSet<_> = seen.iter().cloned().collect();
    assert_eq!(different.len(), seen.len());
    seen
}

fn total(property: impl Fn(&mut Gen) + Sync) -> u64 {
    all(property).cases()
}

fn ignore<T>(_: T) {}

#[test]
fn whole_types() {
    assert_eq!(every::<bool>(), [false, true]);
    assert_eq!(every::<u8>(), (0..=255).collect::<Vec<_>>());
    assert_eq!(every::<u16>().len(), 1 << 16);
    assert_eq!(every::<i16>().len(), 1 << 16);
    assert_eq!(&every::<i8>()[..5], [0, 1, -1, 2, -2]);
    assert_eq!(every::<i8>()[253..], [127, -127, -128]);
    assert_eq!(every::<()>(), [()]);
    assert_eq!(
        every::<Ordering>(),
        [Ordering::Equal, Ordering::Less, Ordering::Greater]
    );
    assert_eq!(every::<Option<bool>>(), [None, Some(false), Some(true)]);
    assert_eq!(every::<Result<bool, ()>>(), [Ok(false), Ok(true), Err(())]);
    assert_eq!(every::<[bool; 0]>().len(), 1);
    assert_eq!(every::<[bool; 10]>().len(), 1 << 10);
    assert_eq!(every::<(bool, u8, Option<()>)>().len(), 2 * 256 * 2);
    assert_eq!(every::<(bool, (), bool, bool, bool, bool)>().len(), 32);
}

#[test]
fn every_character() {
    let characters: Vec<char> = ('\0'..=char::MAX).collect();
    assert_eq!(every::<char>(), characters);
    assert_eq!(characters.len(), 0x11_0000 - 0x800);
}

/// The first million of each, because all of them take too long without optimisations. The
/// example `round` goes through the four thousand million.
#[test]
fn floating_point_numbers() {
    let first = values(|g| {
        let index: u32 = g.range(..1 << 20);
        // `any` has to give the same as this, in the same order.
        f32::from_bits(index / 2 + if index % 2 == 1 { 1 << 31 } else { 0 })
    });
    assert!(first[0].is_sign_positive() && first[1].is_sign_negative());
    assert!(first.windows(2).all(|pair| pair[0].abs() <= pair[1].abs()));
    let seen = Mutex::new(Vec::new());
    let one = std::num::NonZero::<usize>::MIN;
    let few = Check::new().threads(one).at_most(1 << 20);
    few.run(|g| seen.lock().unwrap().push(g.any::<f32>()))
        .unwrap_err();
    let bits = |list: &[f32]| list.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
    assert_eq!(bits(&seen.into_inner().unwrap()), bits(&first));
    // The last ones are not numbers.
    let last = |g: &mut Gen| assert!(!g.any::<f64>().is_nan());
    let text = ((0x7ff0_0000_0000_0000_u64 << 1) + 2).to_string();
    let failed = std::panic::catch_unwind(|| smallcheck::replay(&text, last));
    assert!(failed.is_err());
    smallcheck::replay(&((0x7ff0_0000_0000_0000_u64 << 1) + 1).to_string(), last);
}

#[test]
fn ranges() {
    assert_eq!(values(|g| g.range(3..=6_u8)), [3, 4, 5, 6]);
    assert_eq!(values(|g| g.range(..3_u64)), [0, 1, 2]);
    assert_eq!(values(|g| g.range(253_u8..)), [253, 254, 255]);
    assert_eq!(values(|g| g.range(-6..=-3_i64)), [-3, -4, -5, -6]);
    assert_eq!(values(|g| g.range(-2..=4)), [0, 1, -1, 2, -2, 3, 4]);
    assert_eq!(values(|g| g.range(-4..2)), [0, 1, -1, -2, -3, -4]);
    assert_eq!(values(|g| g.range(-3..=0)), [0, -1, -2, -3]);
    assert_eq!(values(|g| g.range(7..=7)), [7]);
    assert_eq!(
        values(|g| g.range(i64::MAX - 1..)),
        [i64::MAX - 1, i64::MAX]
    );
    assert_eq!(
        values(|g| g.range(..=i64::MIN + 1)),
        [i64::MIN + 1, i64::MIN]
    );
    let largest = |g: &mut Gen| assert_ne!(g.any::<u64>(), u64::MAX);
    let text = u64::MAX.to_string();
    assert!(std::panic::catch_unwind(|| smallcheck::replay(&text, largest)).is_err());
    let least = |g: &mut Gen| assert_ne!(g.any::<i64>(), i64::MIN);
    assert!(std::panic::catch_unwind(|| smallcheck::replay(&text, least)).is_err());
}

#[test]
fn every_range_of_a_type() {
    for low in i8::MIN..=i8::MAX {
        for high in [low, low.saturating_add(1), 0, 5, i8::MAX] {
            if low <= high {
                let mut seen = values(|g| g.range(low..=high));
                assert!(seen.windows(2).all(|pair| {
                    let (a, b) = (pair[0].unsigned_abs(), pair[1].unsigned_abs());
                    a <= b || (low > 0 && high > 0 && a < b)
                }));
                seen.sort_unstable();
                assert_eq!(seen, (low..=high).collect::<Vec<_>>());
            }
        }
    }
}

#[test]
fn collections() {
    // 1 + 3 + 9 + 27 + 81
    assert_eq!(
        total(|g| ignore(g.list(0..=4, |g| *g.pick(&[1, 2, 3])))),
        121
    );
    assert_eq!(total(|g| ignore(g.list(3..=3, |g| g.any::<bool>()))), 8);
    assert_eq!(total(|g| ignore(g.list(0..=0, |g| g.any::<u64>()))), 1);
    for n in 0..9_u32 {
        let items: Vec<u32> = (0..n).collect();
        let subsets = values(|g| g.subset(&items).into_iter().copied().collect::<Vec<_>>());
        assert_eq!(subsets.len(), 1 << n);
        assert!(subsets.iter().all(|subset| subset.is_sorted()));
        assert_eq!(subsets.iter().collect::<BTreeSet<_>>().len(), 1 << n);
    }
    for n in 0..8_u32 {
        let items: Vec<u32> = (0..n).collect();
        let orders = values(|g| g.order(&items).into_iter().copied().collect::<Vec<_>>());
        assert_eq!(orders.len(), (1..=n as usize).product::<usize>());
        assert_eq!(orders[0], items);
        assert_eq!(orders.iter().collect::<BTreeSet<_>>().len(), orders.len());
        for order in &orders {
            assert_eq!(
                order.iter().copied().collect::<BTreeSet<_>>().len(),
                items.len()
            );
        }
    }
}

/// The unordered lists are the ordered ones after sorting them.
#[test]
fn without_order() {
    for items in 1..6_u8 {
        for length in 0..6 {
            let list: Vec<u8> = (0..items).collect();
            let unordered = values(|g| {
                let list = g.unordered(0..=length, &list);
                list.into_iter().copied().collect::<Vec<_>>()
            });
            let sorted: BTreeSet<_> = values(|g| {
                let mut all = g.list(0..=length, |g| *g.pick(&list));
                all.sort_unstable();
                all
            })
            .into_iter()
            .collect();
            assert_eq!(unordered.len(), sorted.len());
            assert_eq!(unordered.into_iter().collect::<BTreeSet<_>>(), sorted);
        }
    }
    let ten: Vec<u8> = (0..10).collect();
    assert_eq!(total(|g| ignore(g.unordered(6..=6, &ten))), 5005);
    assert_eq!(total(|g| ignore(g.unordered::<u8>(0..=0, &[]))), 1);
}

/// What is asked for depends on the previous values.
#[test]
fn nested() {
    let triangle = values(|g| {
        let a = g.range(0..=20_u32);
        (a, g.range(0..=a))
    });
    let expected: Vec<_> = (0..=20)
        .flat_map(|a| (0..=a).map(move |b| (a, b)))
        .collect();
    assert_eq!(triangle, expected);
}

#[test]
fn a_property_that_asks_for_nothing() {
    let report: Report = all(|_| {});
    assert_eq!(report.cases(), 1);
}
