use crate::Gen;
use std::cmp::Ordering;
use std::fmt::Debug;

/// A type with a limited number of values, for [`Gen::any`].
///
/// ```
/// use smallcheck::{Gen, Value};
///
/// #[derive(Debug)]
/// enum Shape {
///     Point,
///     Circle { radius: u8 },
/// }
///
/// impl Value for Shape {
///     fn any(g: &mut Gen) -> Self {
///         if g.any() { Self::Circle { radius: g.any() } } else { Self::Point }
///     }
/// }
///
/// let report = smallcheck::all(|g| {
///     let _: Shape = g.any();
/// });
/// assert_eq!(report.cases(), 257);
/// ```
pub trait Value: Debug + Sized {
    /// One of the values, with what `g` gives. The simplest ones go first, because the
    /// smallest counterexample is the one with the first options.
    fn any(g: &mut Gen) -> Self;
}

mod sealed {
    pub trait Sealed {}
}

/// The integers of up to 64 bits, for [`Gen::range`].
pub trait Integer: Value + Copy + sealed::Sealed {
    #[doc(hidden)]
    const LOW: i128;
    #[doc(hidden)]
    const HIGH: i128;
    #[doc(hidden)]
    fn widen(self) -> i128;
    #[doc(hidden)]
    fn narrow(wide: i128) -> Self;
}

/// An integer between two, which are at most `u64::MAX` apart. The nearest to zero go first,
/// and the positive one before the negative one.
#[inline]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(crate) fn nearest(g: &mut Gen, low: i128, high: i128) -> i128 {
    let index = i128::from(g.choose((high - low) as u64));
    if low >= 0 {
        return low + index;
    }
    if high <= 0 {
        return high - index;
    }
    // 0, 1, -1, 2, -2… until one of the sides ends.
    let both = high.min(-low);
    if index > 2 * both {
        let size = index - both;
        return if high > both { size } else { -size };
    }
    let size = (index + 1) / 2;
    if index % 2 == 1 { size } else { -size }
}

macro_rules! integers {
    ($($type:ty)*) => {$(
        impl sealed::Sealed for $type {}

        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_lossless)]
        impl Integer for $type {
            const LOW: i128 = <$type>::MIN as i128;
            const HIGH: i128 = <$type>::MAX as i128;

            #[inline]
            fn widen(self) -> i128 {
                self as i128
            }

            #[inline]
            fn narrow(wide: i128) -> Self {
                wide as Self
            }
        }

        impl Value for $type {
            #[inline]
            fn any(g: &mut Gen) -> Self {
                Self::narrow(nearest(g, Self::LOW, Self::HIGH))
            }
        }
    )*};
}

integers!(u8 u16 u32 u64 usize i8 i16 i32 i64 isize);

macro_rules! floats {
    ($($type:ty, $bits:ty;)*) => {$(
        /// Every pattern of bits, from zero to the infinities and then all the `NaN`s.
        impl Value for $type {
            #[inline]
            fn any(g: &mut Gen) -> Self {
                // The sign is the lowest bit, so that they are in order of size.
                Self::from_bits(<$bits>::any(g).rotate_right(1))
            }
        }
    )*};
}

floats!(f32, u32; f64, u64;);

impl Value for bool {
    #[inline]
    fn any(g: &mut Gen) -> Self {
        g.choose(1) == 1
    }
}

impl Value for char {
    #[inline]
    fn any(g: &mut Gen) -> Self {
        const GAP: u32 = 0xe000 - 0xd800;
        let index = nearest(g, 0, i128::from(u32::from(Self::MAX) - GAP));
        let index = u32::narrow(index);
        let code = if index < 0xd800 { index } else { index + GAP };
        Self::from_u32(code).unwrap_or_default()
    }
}

impl Value for Ordering {
    #[inline]
    fn any(g: &mut Gen) -> Self {
        [Self::Equal, Self::Less, Self::Greater][usize::narrow(nearest(g, 0, 2))]
    }
}

impl<T: Value> Value for Option<T> {
    #[inline]
    fn any(g: &mut Gen) -> Self {
        bool::any(g).then(|| T::any(g))
    }
}

impl<T: Value, E: Value> Value for Result<T, E> {
    #[inline]
    fn any(g: &mut Gen) -> Self {
        if bool::any(g) {
            Err(E::any(g))
        } else {
            Ok(T::any(g))
        }
    }
}

impl<T: Value, const N: usize> Value for [T; N] {
    fn any(g: &mut Gen) -> Self {
        std::array::from_fn(|_| T::any(g))
    }
}

macro_rules! tuples {
    ($($($name:ident)*;)*) => {$(
        impl<$($name: Value),*> Value for ($($name,)*) {
            #[inline]
            #[allow(unused_variables, clippy::unused_unit)]
            fn any(g: &mut Gen) -> Self {
                ($($name::any(g),)*)
            }
        }
    )*};
}

tuples!(; A; A B; A B C; A B C D; A B C D E; A B C D E F;);
