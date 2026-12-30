# smallcheck

[English](../README.md) · [Español](README.es.md) · [Português](README.pt-BR.md) · **Français** · [Deutsch](README.de.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/smallcheck?style=social&logo=rust)](https://crates.io/crates/smallcheck)
[![crates.io downloads](https://img.shields.io/crates/d/smallcheck?style=social&logo=rust)](https://crates.io/crates/smallcheck)
[![docs.rs](https://img.shields.io/docsrs/smallcheck?style=social&logo=docsdotrs)](https://docs.rs/smallcheck)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/smallcheck/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/smallcheck/actions/workflows/ci.yml)

Teste une propriété avec tous les cas compris dans les limites que vous fixez, et ne réussit jamais
si l'un d'eux a été laissé de côté.

C'est une implémentation indépendante de l'idée de
[SmallCheck](https://hackage.haskell.org/package/smallcheck) pour Haskell : beaucoup d'erreurs
apparaissent déjà avec de petites valeurs, alors autant les essayer toutes plutôt que
quelques-unes au hasard.

## Utilisation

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

La propriété s'exécute une fois pour chaque combinaison de ce qu'elle demande :

| `g.` | Donne |
|---|---|
| `any()` | Toutes les valeurs d'un type : entiers, `bool`, `char`, `f32`, tuples, tableaux, `Option`… |
| `range(0..=9)` | Tous les entiers d'un intervalle |
| `pick(&items)` | Tous les éléments |
| `list(0..=4, \|g\| …)` | Toutes les listes dont la longueur est dans l'intervalle |
| `subset(&items)`, `order(&items)` | Tous les sous-ensembles, tous les ordres |
| `unordered(0..=4, &items)` | Toutes les listes, si l'ordre n'importe pas : beaucoup moins de cas |

Ce qu'elle demande peut dépendre des valeurs précédentes. Pour vos propres types, implémentez
`Value`.

## Ce que signifie un test réussi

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

C'est une erreur, et le test échoue, si

- **il n'a pas terminé** : il y a plus de cas que `at_most`, 20 millions sauf si vous le changez ;
- **il n'a rien testé** : la propriété a ignoré tous les cas ;
- **il n'est pas arrivé où il devait** : aucun cas n'a atteint une étiquette de `must_reach` ;
- **la propriété change** : elle a demandé autre chose avec les mêmes valeurs, ou un cas qui avait
  échoué a réussi quand il a été répété.

Le rapport indique ce que le test a laissé de côté, avec la ligne concernée : intervalles, longueurs
et cas ignorés. Lisez-le, car une erreur peut se trouver au-delà de ces limites : `cargo test` masque
ce qu'affiche un test réussi, et `cargo test -- --show-output` le montre. S'il y a trop de cas,
`Check::new().sample(10_000, seed)` en essaie quelques-uns au hasard, et le rapport précise qu'il
s'agissait d'un échantillon.

Le contre-exemple est le plus petit : celui dont la somme des nombres, des longueurs et des positions
est la plus faible. Si la recherche n'a pas pu aller au bout, il est précisé qu'il peut en exister de
plus petits.

## Vitesse

Deux millions de cas de trois octets, sur une machine occupée, avec 4 threads :

| | Temps |
|---|---|
| Trois boucles | 2,4 ms |
| `smallcheck`, un thread | 32 ms |
| `smallcheck`, tous les threads | 16 ms |

Cela fait environ 15 ns par cas, donc cela ne compte que si la propriété est très rapide. L'exemple
`round` essaie les 4 294 967 296 valeurs de `f32` en 20 à 36 secondes, et découvre que
`(x + 0.5).floor()` arrondit 0,49999997 à 1. Utilisez `--release` pour des tests de cette taille.

## Ce qu'elle ne fait pas

Elle exécute votre code ; elle ne prouve rien à son sujet. « Tous les cas », ce sont tous les cas que
le test demande.

| S'il vous faut | Utilisez |
|---|---|
| Toutes les valeurs de deux `u64`, sans les parcourir | [Kani](https://github.com/model-checking/kani) |
| Des entrées grandes ou réalistes | [proptest](https://docs.rs/proptest) |
| Une seule propriété pour le fuzzing, les tests aléatoires et Kani | [bolero](https://docs.rs/bolero) |
| Tous les ordres d'exécution entre threads | [loom](https://docs.rs/loom) |
| Des modèles avec beaucoup d'états qui se répètent | [stateright](https://docs.rs/stateright) |
| Les comportements indéfinis dans du code `unsafe` | [Miri](https://github.com/rust-lang/miri) |

Chaque cas s'exécute une fois. Si le résultat dépend aussi de l'heure, de nombres aléatoires ou de ce
que d'autres cas ont laissé, une erreur peut passer inaperçue.

Elle n'arrête pas une propriété qui ne se termine jamais, et elle a besoin que les panics déroulent
la pile (unwinding), ce qui est le comportement par défaut.

## Comment elle est testée

Le nombre de cas est comparé à des formules connues, et l'ordre ainsi que le plus petit
contre-exemple à une simple récursion, sur 1 800 arbres de choix aléatoires et avec un à cinq
threads. La suite de tests contient aussi des erreurs courantes faites exprès, chacune avec son plus
petit cas.

## Inspiration

Deux nouveaux langages poussent ce problème plus loin. Cette bibliothèque est indépendante : aucun
des deux ne la cautionne, et elle ne contient pas de code venant d'eux.

- [Blood](https://github.com/anomalyco/blood), d'Anomaly, les créateurs d'OpenCode. Sa bibliothèque
  pour les modèles dit si elle a tout parcouru, si elle s'est arrêtée avant ou si elle n'a pris qu'un
  échantillon, et seul le premier cas compte comme complet. C'est l'idée derrière les erreurs
  ci-dessus. Blood contrôle aussi quels services chaque fonction utilise, ce que cette bibliothèque ne
  fait pas.
- [Rattle](https://github.com/anthropics/rattle), d'Anthropic. Il prouve des contrats pour toutes les
  entrées, jusqu'à l'exécutable. Il affiche les hypothèses de chaque preuve, et sa documentation
  avertit qu'un contrat peut en dire moins qu'il n'y paraît. C'est pour cela que le rapport indique ses
  limites. Cette bibliothèque ne prouve rien.

## Version minimale de Rust prise en charge

Rust 1.88. Le crate n'a aucune dépendance.

## Contribuer

Les signalements de bugs, les idées et les pull requests sont les bienvenus.
Lisez d'abord [CONTRIBUTING.md](../CONTRIBUTING.md), et utilisez les
[Discussions](https://github.com/fernandodilland/smallcheck/discussions) pour
vos questions.

## Licence

[smallcheck](https://github.com/fernandodilland/smallcheck) est distribué
sous la [licence MIT](../LICENSE).
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).
