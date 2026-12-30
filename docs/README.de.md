# smallcheck

[English](../README.md) · [Español](README.es.md) · [Português](README.pt-BR.md) · [Français](README.fr.md) · **Deutsch** · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/smallcheck?style=social&logo=rust)](https://crates.io/crates/smallcheck)
[![crates.io downloads](https://img.shields.io/crates/d/smallcheck?style=social&logo=rust)](https://crates.io/crates/smallcheck)
[![docs.rs](https://img.shields.io/docsrs/smallcheck?style=social&logo=docsdotrs)](https://docs.rs/smallcheck)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/smallcheck/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/smallcheck/actions/workflows/ci.yml)

Testet eine Eigenschaft mit allen Fällen innerhalb der Grenzen, die du setzt, und besteht nie, wenn
ein Fall ausgelassen wurde.

Dies ist eine unabhängige Implementierung der Idee von
[SmallCheck](https://hackage.haskell.org/package/smallcheck) für Haskell: Viele Fehler zeigen sich
schon bei kleinen Werten. Also probierst du besser alle davon aus als ein paar zufällige.

## Verwendung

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

Die Eigenschaft läuft einmal für jede Kombination dessen, was sie anfordert:

| `g.` | Liefert |
|---|---|
| `any()` | Jeden Wert eines Typs: Ganzzahlen, `bool`, `char`, `f32`, Tupel, Arrays, `Option`… |
| `range(0..=9)` | Jede Ganzzahl in einem Bereich |
| `pick(&items)` | Jedes Element |
| `list(0..=4, \|g\| …)` | Jede Liste, deren Länge im Bereich liegt |
| `subset(&items)`, `order(&items)` | Jede Teilmenge, jede Reihenfolge |
| `unordered(0..=4, &items)` | Jede Liste, wenn die Reihenfolge egal ist: weit weniger Fälle |

Was sie anfordert, darf von den vorherigen Werten abhängen. Für eigene Typen implementierst du
`Value`.

## Was ein bestandener Test bedeutet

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

Es ist ein Fehler, und der Test schlägt fehl, wenn

- **er nicht fertig wurde**: Es gibt mehr Fälle als `at_most`, also 20 Millionen, sofern du das
  nicht änderst;
- **er nichts getestet hat**: Die Eigenschaft hat alle Fälle übersprungen;
- **er nicht dort ankam, wo er hinmusste**: Kein Fall hat ein Label von `must_reach` erreicht;
- **die Eigenschaft sich ändert**: Sie hat bei gleichen Werten etwas anderes angefordert, oder ein
  fehlgeschlagener Fall war beim Wiederholen erfolgreich.

Der Bericht führt mit Zeilenangabe auf, was der Test ausgelassen hat: Bereiche, Längen und
übersprungene Fälle. Lies ihn, denn ein Fehler kann jenseits dieser Grenzen liegen: `cargo test`
verbirgt die Ausgabe bestandener Tests, `cargo test -- --show-output` zeigt sie an. Sind es zu viele
Fälle, probiert `Check::new().sample(10_000, seed)` einige zufällige aus, und der Bericht weist
darauf hin, dass es eine Stichprobe war.

Das Gegenbeispiel ist das kleinste: das mit der kleinsten Summe aus Zahlen, Längen und Positionen.
Konnte die Suche nicht abgeschlossen werden, steht dabei, dass es noch kleinere geben kann.

## Geschwindigkeit

Zwei Millionen Fälle mit je drei Bytes, auf einem ausgelasteten Rechner mit 4 Threads:

| | Zeit |
|---|---|
| Drei Schleifen | 2,4 ms |
| `smallcheck`, ein Thread | 32 ms |
| `smallcheck`, alle Threads | 16 ms |

Das sind etwa 15 ns pro Fall und fällt daher nur ins Gewicht, wenn die Eigenschaft sehr schnell ist.
Das Beispiel `round` probiert die 4.294.967.296 Werte von `f32` in 20 bis 36 Sekunden durch und
findet heraus, dass `(x + 0.5).floor()` die Zahl 0,49999997 auf 1 rundet. Nimm für so große Tests
`--release`.

## Was es nicht leistet

Es führt deinen Code aus; es beweist nichts über ihn. „Alle Fälle“ sind alle Fälle, die der Test
anfordert.

| Wenn du das brauchst | Nimm |
|---|---|
| Alle Werte von zwei `u64`, ohne sie durchzugehen | [Kani](https://github.com/model-checking/kani) |
| Große oder realistische Eingaben | [proptest](https://docs.rs/proptest) |
| Eine Eigenschaft für Fuzzing, Zufallstests und Kani | [bolero](https://docs.rs/bolero) |
| Jede Reihenfolge zwischen Threads | [loom](https://docs.rs/loom) |
| Modelle mit vielen Zuständen, die sich wiederholen | [stateright](https://docs.rs/stateright) |
| Undefiniertes Verhalten in `unsafe`-Code | [Miri](https://github.com/rust-lang/miri) |

Jeder Fall läuft einmal. Hängt das Ergebnis auch von der Uhrzeit, von Zufallszahlen oder von dem ab,
was andere Fälle hinterlassen haben, kann ein Fehler unbemerkt bleiben.

Eine Eigenschaft, die nie endet, wird nicht abgebrochen. Außerdem müssen Panics den Stack abwickeln
(Unwinding), was die Voreinstellung ist.

## Wie es getestet wird

Die Anzahl der Fälle wird mit bekannten Formeln verglichen, die Reihenfolge und das kleinste
Gegenbeispiel mit einer einfachen Rekursion, und zwar über 1.800 zufällige Entscheidungsbäume und
mit einem bis fünf Threads. Die Testsuite enthält außerdem typische, absichtlich eingebaute Fehler,
jeweils mit ihrem kleinsten Fall.

## Inspiration

Zwei neue Sprachen gehen bei diesem Problem noch weiter. Diese Bibliothek ist unabhängig:
Keine der beiden steht hinter ihr, und sie enthält keinen Code von ihnen.

- [Blood](https://github.com/anomalyco/blood) von Anomaly, den Machern von OpenCode. Die
  Modellbibliothek von Blood gibt an, ob sie alles durchlaufen, vorher aufgehört oder nur eine
  Stichprobe genommen hat, und nur Ersteres gilt als vollständig. Daher stammt die Idee für die oben
  genannten Fehler. Blood prüft auch, welche Dienste jede Funktion nutzt; diese Bibliothek tut das
  nicht.
- [Rattle](https://github.com/anthropics/rattle) von Anthropic. Es beweist Verträge für alle
  Eingaben, bis hinunter zur ausführbaren Datei. Es gibt die Annahmen jedes Beweises aus, und die
  Dokumentation warnt, dass ein Vertrag weniger aussagen kann, als es scheint. Deshalb führt der
  Bericht hier seine Grenzen auf. Diese Bibliothek beweist nichts.

## Minimal unterstützte Rust-Version

Rust 1.88. Das Crate hat keine Abhängigkeiten.

## Mitwirken

Fehlerberichte, Ideen und Pull Requests sind willkommen. Lies zuerst
[CONTRIBUTING.md](../CONTRIBUTING.md) und nutze die
[Discussions](https://github.com/fernandodilland/smallcheck/discussions) für
Fragen.

## Lizenz

[smallcheck](https://github.com/fernandodilland/smallcheck) wird unter der
[MIT-Lizenz](../LICENSE) veröffentlicht.
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).
