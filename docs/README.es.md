# smallcheck

[English](../README.md) · **Español** · [Português](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/smallcheck?style=social&logo=rust)](https://crates.io/crates/smallcheck)
[![crates.io downloads](https://img.shields.io/crates/d/smallcheck?style=social&logo=rust)](https://crates.io/crates/smallcheck)
[![docs.rs](https://img.shields.io/docsrs/smallcheck?style=social&logo=docsdotrs)](https://docs.rs/smallcheck)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/smallcheck/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/smallcheck/actions/workflows/ci.yml)

Prueba una propiedad con todos los casos dentro de los límites que pongas, y nunca pasa si
dejó alguno fuera.

Es una implementación independiente de la idea de
[SmallCheck](https://hackage.haskell.org/package/smallcheck) para Haskell: muchos errores
ya aparecen con valores chicos, así que conviene probarlos todos en vez de algunos al azar.

## Uso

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

La propiedad corre una vez por cada combinación de lo que pide:

| `g.` | Da |
|---|---|
| `any()` | Todos los valores de un tipo: enteros, `bool`, `char`, `f32`, tuplas, arreglos, `Option`… |
| `range(0..=9)` | Todos los enteros de un rango |
| `pick(&items)` | Todos los elementos |
| `list(0..=4, \|g\| …)` | Todas las listas con un largo dentro del rango |
| `subset(&items)`, `order(&items)` | Todos los subconjuntos, todos los órdenes |
| `unordered(0..=4, &items)` | Todas las listas, si el orden no importa: muchos menos casos |

Lo que pide puede depender de los valores anteriores. Para tus propios tipos, implementa
`Value`.

## Qué significa que pase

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

Es un error, y la prueba falla, si

- **no terminó**: hay más casos que `at_most`, 20 millones si no lo cambias;
- **no probó nada**: la propiedad se saltó todos los casos;
- **no llegó a donde debía**: ningún caso alcanzó una etiqueta de `must_reach`;
- **la propiedad cambia**: pidió otra cosa con los mismos valores, o un caso que falló pasó al
  repetirlo.

El reporte enseña lo que la prueba dejó fuera, con su renglón: rangos, largos y casos
saltados. Léelo, porque un error puede estar más allá de esos límites: `cargo test` esconde lo
que imprime una prueba que pasa, y `cargo test -- --show-output` lo enseña. Si son demasiados
casos, `Check::new().sample(10_000, seed)` prueba algunos al azar, y el reporte dice que fue
una muestra.

El contraejemplo es el más chico: el de menor suma de números, largos y posiciones. Si la
búsqueda no pudo terminar, dice que puede haber otros menores.

## Rapidez

Dos millones de casos de tres bytes, en una máquina ocupada con 4 hilos:

| | Tiempo |
|---|---|
| Tres ciclos | 2.4 ms |
| `smallcheck`, un hilo | 32 ms |
| `smallcheck`, todos los hilos | 16 ms |

Son unos 15 ns por caso, así que solo importa si la propiedad es muy rápida. El ejemplo
`round` prueba los 4,294,967,296 valores de `f32` en 20 a 36 segundos, y encuentra que
`(x + 0.5).floor()` redondea 0.49999997 a 1. Para pruebas así de grandes usa `--release`.

## Qué no hace

Corre tu código; no demuestra nada sobre él. «Todos los casos» son todos los que la prueba
pide.

| Si necesitas | Usa |
|---|---|
| Todos los valores de dos `u64`, sin recorrerlos | [Kani](https://github.com/model-checking/kani) |
| Entradas grandes o realistas | [proptest](https://docs.rs/proptest) |
| Una propiedad para fuzzing, azar y Kani | [bolero](https://docs.rs/bolero) |
| Todos los órdenes entre hilos | [loom](https://docs.rs/loom) |
| Modelos con muchos estados que se repiten | [stateright](https://docs.rs/stateright) |
| Comportamiento indefinido en código `unsafe` | [Miri](https://github.com/rust-lang/miri) |

Cada caso corre una vez. Si el resultado también depende de la hora, del azar o de lo que
dejaron otros casos, un error puede pasar sin que se note.

No detiene una propiedad que nunca termina, y necesita que los pánicos se puedan atrapar, que
es lo normal.

## Cómo se prueba

La cantidad de casos se compara con fórmulas conocidas, y el orden y el contraejemplo más
chico con una recursión sencilla, sobre 1,800 árboles de decisiones al azar y con uno a
cinco hilos. Las pruebas también incluyen errores comunes hechos a propósito, cada uno con su
caso más chico.

## Inspiración

Dos lenguajes nuevos llevan este problema más lejos. Esta librería es independiente: ninguno
la respalda, y no contiene código suyo.

- [Blood](https://github.com/anomalyco/blood), de Anomaly, los creadores de OpenCode. Su
  librería para modelos dice si llegó hasta el final, si se detuvo antes o si solo tomó una
  muestra, y solo lo primero cuenta como completo. De ahí salen los errores de arriba. Blood
  también revisa qué servicios usa cada función, y esta librería no.
- [Rattle](https://github.com/anthropics/rattle), de Anthropic. Demuestra contratos para todas
  las entradas, hasta el ejecutable. Imprime los supuestos de cada demostración, y su
  documentación advierte que un contrato puede decir menos de lo que parece. Por eso el reporte
  enseña sus límites. Esta librería no demuestra nada.

## Versión mínima de Rust

Rust 1.88. No tiene dependencias.

## Contribuir

Los reportes, ideas y cambios son bienvenidos. Lee primero
[CONTRIBUTING.md](../CONTRIBUTING.md), y usa
[Discussions](https://github.com/fernandodilland/smallcheck/discussions) para preguntas.

## Licencia

[smallcheck](https://github.com/fernandodilland/smallcheck) se publica con la [licencia MIT](../LICENSE).
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).
