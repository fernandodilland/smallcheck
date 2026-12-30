# smallcheck

[English](../README.md) · [Español](README.es.md) · [Português](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · **日本語** · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/smallcheck?style=social&logo=rust)](https://crates.io/crates/smallcheck)
[![crates.io downloads](https://img.shields.io/crates/d/smallcheck?style=social&logo=rust)](https://crates.io/crates/smallcheck)
[![docs.rs](https://img.shields.io/docsrs/smallcheck?style=social&logo=docsdotrs)](https://docs.rs/smallcheck)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/smallcheck/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/smallcheck/actions/workflows/ci.yml)

設定した範囲内のすべてのケースで性質をテストします。一つでも試していないケースがあれば、決して合格になりません。

Haskell の [SmallCheck](https://hackage.haskell.org/package/smallcheck) の考え方を独自に実装したものです。多くのバグは小さな値だけでも現れるので、ランダムにいくつか選ぶのではなく、すべて試します。

## 使い方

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

性質は、要求した値の組み合わせごとに一回ずつ実行されます。

| `g.` | 得られるもの |
|---|---|
| `any()` | ある型のすべての値：整数、`bool`、`char`、`f32`、タプル、配列、`Option` など |
| `range(0..=9)` | 範囲内のすべての整数 |
| `pick(&items)` | すべての要素 |
| `list(0..=4, \|g\| …)` | 長さが範囲内のすべてのリスト |
| `subset(&items)`、`order(&items)` | すべての部分集合、すべての並び順 |
| `unordered(0..=4, &items)` | 順序を問わない場合のすべてのリスト。ケース数がずっと少なくなります |

何を要求するかは、それまでに得た値によって変えられます。独自の型には `Value` を実装してください。

## 合格の意味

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

次の場合はエラーになり、テストは失敗します。

- **最後まで終わらなかった**：ケース数が `at_most` を超えています。変更しなければ 2,000 万件です。
- **何もテストしなかった**：性質がすべてのケースをスキップしました。
- **到達すべき場所に到達しなかった**：`must_reach` のラベルに到達したケースがありません。
- **性質の動作が変わる**：同じ値なのに別のものを要求した、または失敗したケースが再実行では成功しました。

レポートには、テストの対象外になったもの（範囲、長さ、スキップしたケース）が行番号付きで並びます。その範囲の外にバグがあるかもしれないので、必ず目を通してください。`cargo test` は合格したテストの出力を表示しませんが、`cargo test -- --show-output` なら表示されます。ケースが多すぎるときは、`Check::new().sample(10_000, seed)` でランダムに選んだ一部だけを試せます。その場合、レポートにはサンプルであることが明記されます。

反例として示されるのは最小のもの、つまり数値、長さ、位置の合計が最も小さいものです。探索を最後まで終えられなかった場合は、さらに小さい反例があるかもしれないと表示されます。

## 速度

三つのバイトからなる二百万件のケースを、ほかの処理で負荷のかかった 4 スレッドのマシンで実行した結果です。

| | 時間 |
|---|---|
| 三重ループ | 2.4 ms |
| `smallcheck`、シングルスレッド | 32 ms |
| `smallcheck`、全スレッド | 16 ms |

一件あたり約 15 ns なので、問題になるのは性質そのものが非常に速い場合だけです。サンプルの `round` は `f32` の 4,294,967,296 個の値を 20～36 秒ですべて試し、`(x + 0.5).floor()` が 0.49999997 を 1 に丸めてしまうことを見つけます。これほど大きなテストでは `--release` を使ってください。

## できないこと

このクレートはコードを実行するだけで、コードについて何かを証明するものではありません。「すべてのケース」とは、テストが要求するすべてのケースのことです。

| 必要なもの | 使うもの |
|---|---|
| 二つの `u64` のすべての値を、一つずつ列挙せずに調べる | [Kani](https://github.com/model-checking/kani) |
| 大きな入力や現実的な入力 | [proptest](https://docs.rs/proptest) |
| 一つの性質をファジング、ランダムテスト、Kani で使い回す | [bolero](https://docs.rs/bolero) |
| スレッド間のすべての実行順序 | [loom](https://docs.rs/loom) |
| 同じ状態が繰り返し現れる、状態数の多いモデル | [stateright](https://docs.rs/stateright) |
| `unsafe` コードの未定義動作 | [Miri](https://github.com/rust-lang/miri) |

各ケースは一回しか実行されません。結果が時刻や乱数、ほかのケースが残した状態にも左右される場合、バグを見逃すことがあります。

終わらない性質を止めることはできません。また、パニック時にアンワインドすること（既定の動作）が前提です。

## このクレート自体のテスト

ケース数は既知の公式と比較しています。順序と最小の反例は、ランダムに作った 1,800 個の選択木を使い、一～五スレッドで、単純な再帰による結果と比較しています。テストスイートには、よくあるバグをわざと入れたものもあり、それぞれに最小のケースを添えています。

## 着想の元

この問題をさらに掘り下げている新しい言語が二つあります。このライブラリは独立したもので、どちらの言語からも公認されておらず、そのコードも含んでいません。

- [Blood](https://github.com/anomalyco/blood)：OpenCode の開発元である Anomaly の言語です。モデル用のライブラリは、すべて調べ終えたのか、途中で止まったのか、サンプルを取っただけなのかを報告し、完全とみなすのは最初の場合だけです。上に挙げたエラーはこの考え方から来ています。Blood は各関数がどのサービスを使うかも検査しますが、このライブラリにその機能はありません。
- [Rattle](https://github.com/anthropics/rattle)：Anthropic の言語です。すべての入力に対する契約を、実行ファイルのレベルまで証明します。各証明の前提を出力し、契約が見かけほど多くを述べていない場合があるとドキュメントで注意しています。このライブラリのレポートが限界を列挙するのはそのためです。このライブラリは何も証明しません。

## サポートする最小の Rust バージョン

Rust 1.88 です。依存クレートはありません。

## コントリビューション

バグ報告、アイデア、プルリクエストを歓迎します。まず [CONTRIBUTING.md](../CONTRIBUTING.md) をお読みください。質問には [Discussions](https://github.com/fernandodilland/smallcheck/discussions) をご利用ください。

## ライセンス

[smallcheck](https://github.com/fernandodilland/smallcheck) は [MIT ライセンス](../LICENSE)の下で公開されています。Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).
