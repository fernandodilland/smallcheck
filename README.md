# smallcheck

**English** · [Español](docs/README.es.md) · [Português](docs/README.pt-BR.md) · [Français](docs/README.fr.md) · [Deutsch](docs/README.de.md) · [日本語](docs/README.ja.md) · [简体中文](docs/README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](LICENSE)
[![crates.io version](https://img.shields.io/crates/v/smallcheck?style=social&logo=rust)](https://crates.io/crates/smallcheck)
[![crates.io downloads](https://img.shields.io/crates/d/smallcheck?style=social&logo=rust)](https://crates.io/crates/smallcheck)
[![docs.rs](https://img.shields.io/docsrs/smallcheck?style=social&logo=docsdotrs)](https://docs.rs/smallcheck)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/smallcheck/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/smallcheck/actions/workflows/ci.yml)

Tests a property with every case within the limits you set, and never passes if any was
left out.

It is an independent implementation of the idea of
[SmallCheck](https://hackage.haskell.org/package/smallcheck) for Haskell: many mistakes
already show up with small values, so try all of them instead of some at random.

## Usage

```sh
cargo add --dev smallcheck
```

```rust
fn average(a: u8, b: u8) -> u8 {
    a / 2 + b / 2
}

#[test]
fn the_average_is_right() {
    smallcheck::all(|g| {
        let (a, b): (u8, u8) = g.any();
        assert_eq!(average(a, b), a.midpoint(b));
    });
}
```

```text
this is the smallest case that fails:
  tests/average.rs:8: (1, 1)
panicked at tests/average.rs:9:9:
assertion `left == right` failed
  left: 0
 right: 1
to repeat it: smallcheck::replay("1.1", property)
```

The property runs once for each combination of what it asks for:

| `g.` | Gives |
|---|---|
| `any()` | Every value of a type: integers, `bool`, `char`, `f32`, tuples, arrays, `Option`… |
| `range(0..=9)` | Every integer in a range |
| `pick(&items)` | Every item |
| `list(0..=4, \|g\| …)` | Every list with a length in the range |
| `subset(&items)`, `order(&items)` | Every subset, every order |
| `unordered(0..=4, &items)` | Every list, if the order does not matter: far fewer cases |

What it asks for can depend on the previous values. For your own types, implement `Value`.

## What a pass means

```rust
use smallcheck::Check;
use std::collections::VecDeque;

let report = Check::new().must_reach("both empty").assert(|g| {
    let mut stack = Vec::new();
    let mut queue = VecDeque::new();
    for push in g.list(0..=8, |g| g.any::<bool>()) {
        if push {
            stack.push(());
            queue.push_back(());
        } else if stack.pop().is_none() {
            g.reached("both empty");
            assert!(queue.pop_front().is_none());
        } else {
            assert!(queue.pop_front().is_some());
        }
    }
});
assert_eq!(report.cases(), 511);
println!("{report}");
```

```text
every case within these limits passed: 511 cases
  tests/queue.rs:7: lists of 0 to 8
  "both empty" in 363 cases
```

It is an error, and the test fails, if

- **it did not finish**: there are more cases than `at_most`, 20 million unless you change it;
- **it tested nothing**: the property skipped all the cases;
- **it did not get where it had to**: no case reached a label of `must_reach`;
- **the property changes**: it asked for something else with the same values, or a case
  that failed passed when it was repeated.

The report lists what the test left out, with its line: ranges, lengths and skipped cases.
Read it, because a mistake can be beyond those limits: `cargo test` hides what a test prints
if it passes, and `cargo test -- --show-output` shows it. If there are too many cases,
`Check::new().sample(10_000, seed)` tries some at random, and the report says that it was
a sample.

The counterexample is the smallest one: the smallest sum of numbers, lengths and positions.
If the search could not finish, it says that there may be smaller ones.

## Speed

Two million cases of three bytes, on a busy machine with 4 threads:

| | Time |
|---|---|
| Three loops | 2.4 ms |
| `smallcheck`, one thread | 32 ms |
| `smallcheck`, all the threads | 16 ms |

That is about 15 ns for each case, so it matters only if the property is very fast. The
example `round` tries the 4,294,967,296 values of `f32` in 20 to 36 seconds, and finds that
`(x + 0.5).floor()` rounds 0.49999997 to 1. Use `--release` for tests that large.

## What it does not do

It runs your code; it does not prove anything about it. "Every case" is every case that
the test asks for.

| If you need | Use |
|---|---|
| All the values of two `u64`, without going through them | [Kani](https://github.com/model-checking/kani) |
| Large or realistic inputs | [proptest](https://docs.rs/proptest) |
| One property for fuzzing, random tests and Kani | [bolero](https://docs.rs/bolero) |
| Every order between threads | [loom](https://docs.rs/loom) |
| Models with many states that repeat | [stateright](https://docs.rs/stateright) |
| Undefined behaviour in `unsafe` code | [Miri](https://github.com/rust-lang/miri) |

Each case runs once. If the result also depends on the time, on random numbers or on what
other cases left, a mistake can go unnoticed.

It does not stop a property that never ends, and it needs panics that unwind, which is the
default.

## How it is tested

The number of cases is compared with known formulas, and the order and the smallest
counterexample with a plain recursion, over 1,800 random trees of choices and with one to
five threads. The test suite also has common mistakes made on purpose, each with its
smallest case.

## Inspiration

Two new languages take this problem further. This library is independent: neither of them
endorses it, and it contains none of their code.

- [Blood](https://github.com/anomalyco/blood), by Anomaly, the creators of OpenCode. Its
  library for models says whether it went through everything, stopped before or only took a
  sample, and only the first one counts as complete. That is the idea behind the errors
  above. Blood also checks which services each function uses, and this library does not.
- [Rattle](https://github.com/anthropics/rattle), by Anthropic. It proves contracts for all
  the inputs, down to the executable. It prints the assumptions of each proof, and its
  documentation warns that a contract can say less than it seems to. That is why the report
  lists its limits. This library proves nothing.

## Minimum supported Rust version

Rust 1.88. It has no dependencies.

## Contributing

Bug reports, ideas and pull requests are welcome. Read
[CONTRIBUTING.md](CONTRIBUTING.md) first, and use
[Discussions](https://github.com/fernandodilland/smallcheck/discussions) for questions.

## License

[smallcheck](https://github.com/fernandodilland/smallcheck) is released under the [MIT license](LICENSE).
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).
