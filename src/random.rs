/// `SplitMix64`, by Steele, Lea and Flood (2014).
#[derive(Clone, Debug)]
pub(crate) struct Random(u64);

impl Random {
    /// A generator for each case, so that each one is the same whatever the others do.
    pub fn new(seed: u64, case: u64) -> Self {
        let start = Self(seed).next();
        Self(Self(start ^ case).next())
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A number up to `last`. One in eight is the first or the last one, and another one in
    /// eight is of any size, so that there are small ones.
    pub fn up_to(&mut self, last: u64) -> u64 {
        let kind = self.next();
        match kind % 16 {
            0 => 0,
            1 => last,
            2 | 3 => self.even(last) >> (kind >> 58),
            _ => self.even(last),
        }
    }

    /// All the numbers up to `last` are equally likely.
    fn even(&mut self, last: u64) -> u64 {
        let mask = u64::MAX >> last.leading_zeros().min(63);
        loop {
            let number = self.next() & mask;
            if number <= last {
                return number;
            }
        }
    }
}
