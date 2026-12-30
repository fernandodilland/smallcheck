# smallcheck

[English](../README.md) · [Español](README.es.md) · [Português](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [日本語](README.ja.md) · **简体中文**

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/smallcheck?style=social&logo=rust)](https://crates.io/crates/smallcheck)
[![crates.io downloads](https://img.shields.io/crates/d/smallcheck?style=social&logo=rust)](https://crates.io/crates/smallcheck)
[![docs.rs](https://img.shields.io/docsrs/smallcheck?style=social&logo=docsdotrs)](https://docs.rs/smallcheck)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/smallcheck/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/smallcheck/actions/workflows/ci.yml)

在你设定的范围内，用所有情况测试一条性质；只要漏掉任何一种情况，就绝不会通过。

它独立实现了 Haskell 库 [SmallCheck](https://hackage.haskell.org/package/smallcheck) 的思路：很多错误用很小的值就能暴露出来，所以不如把小值全部试一遍，而不是随机挑几个。

## 用法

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

性质所请求的值有多少种组合，它就运行多少次：

| `g.` | 给出 |
|---|---|
| `any()` | 某个类型的所有值：整数、`bool`、`char`、`f32`、元组、数组、`Option` 等 |
| `range(0..=9)` | 范围内的所有整数 |
| `pick(&items)` | 每一个元素 |
| `list(0..=4, \|g\| …)` | 长度在范围内的所有列表 |
| `subset(&items)`、`order(&items)` | 所有子集、所有排列 |
| `unordered(0..=4, &items)` | 不考虑顺序时的所有列表：情况要少得多 |

请求什么值可以取决于前面得到的值。对于自定义类型，请实现 `Value`。

## 通过意味着什么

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

出现以下情况时会报错，测试失败：

- **没有跑完**：情况数超过了 `at_most`，不修改的话是 2,000 万；
- **什么都没测**：性质跳过了所有情况；
- **没有到达该到的地方**：没有任何情况到达 `must_reach` 的标签；
- **性质前后不一致**：值相同，请求的内容却变了；或者某个失败的情况在重跑时通过了。

报告会列出测试没有覆盖的内容及其所在行：范围、长度和跳过的情况。请务必看一看，因为错误可能就在这些范围之外：测试通过时，`cargo test` 会隐藏它的输出，用 `cargo test -- --show-output` 才能看到。如果情况太多，`Check::new().sample(10_000, seed)` 会随机抽取一部分来测，报告也会注明这只是抽样。

给出的反例是最小的那个，也就是数值、长度和位置之和最小的。如果搜索没能完成，它会说明可能还有更小的反例。

## 速度

两百万种情况，每种三个字节，在一台有其他负载的 4 线程机器上测得：

| | 时间 |
|---|---|
| 三重循环 | 2.4 ms |
| `smallcheck`，单线程 | 32 ms |
| `smallcheck`，全部线程 | 16 ms |

每种情况大约 15 ns，所以只有当性质本身非常快时才需要在意。示例 `round` 用 20 到 36 秒试完 `f32` 的全部 4,294,967,296 个值，发现 `(x + 0.5).floor()` 会把 0.49999997 舍入为 1。这么大的测试请使用 `--release`。

## 它不做什么

它只是运行你的代码，并不证明代码的任何性质。“所有情况”指的是测试所请求的所有情况。

| 如果你需要 | 请用 |
|---|---|
| 覆盖两个 `u64` 的所有值，又不逐个遍历 | [Kani](https://github.com/model-checking/kani) |
| 大型或贴近真实的输入 | [proptest](https://docs.rs/proptest) |
| 一条性质同时用于模糊测试、随机测试和 Kani | [bolero](https://docs.rs/bolero) |
| 线程之间的所有执行顺序 | [loom](https://docs.rs/loom) |
| 状态很多且会重复出现的模型 | [stateright](https://docs.rs/stateright) |
| `unsafe` 代码中的未定义行为 | [Miri](https://github.com/rust-lang/miri) |

每种情况只运行一次。如果结果还取决于时间、随机数或其他情况留下的状态，错误就可能被漏掉。

它无法中止一条永不结束的性质，并且要求 panic 时进行栈展开（unwind），这也是默认行为。

## 它自身如何测试

情况的数量与已知公式对照；顺序和最小反例则与一个简单的递归实现对照，使用 1,800 棵随机生成的选择树，线程数从一到五。测试套件里还有一些故意写出的常见错误，每个都附有对应的最小情况。

## 灵感来源

有两门新语言在这个问题上走得更远。本库是独立的：它们都没有为本库背书，本库也不包含它们的任何代码。

- [Blood](https://github.com/anomalyco/blood)，出自 OpenCode 的开发者 Anomaly。它的模型库会说明自己是全部走完了、中途停下了，还是只抽了样，而且只有第一种才算完整。上面那些错误的思路就来自这里。Blood 还会检查每个函数使用了哪些服务，本库则不会。
- [Rattle](https://github.com/anthropics/rattle)，出自 Anthropic。它针对所有输入证明契约，一直到可执行文件这一层。它会打印每个证明所依赖的假设，文档也提醒：契约实际说明的内容可能比看上去要少。正因如此，本库的报告才会列出自己的局限。本库不证明任何东西。

## 最低支持的 Rust 版本

Rust 1.88。本 crate 没有任何依赖。

## 参与贡献

欢迎提交 bug 报告、想法和 pull request。请先阅读 [CONTRIBUTING.md](../CONTRIBUTING.md)，有问题请到 [Discussions](https://github.com/fernandodilland/smallcheck/discussions) 提问。

## 许可证

[smallcheck](https://github.com/fernandodilland/smallcheck) 基于 [MIT 许可证](../LICENSE)发布。Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland)。
