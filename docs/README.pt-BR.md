# smallcheck

[English](../README.md) · [Español](README.es.md) · **Português** · [Français](README.fr.md) · [Deutsch](README.de.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/smallcheck?style=social&logo=rust)](https://crates.io/crates/smallcheck)
[![crates.io downloads](https://img.shields.io/crates/d/smallcheck?style=social&logo=rust)](https://crates.io/crates/smallcheck)
[![docs.rs](https://img.shields.io/docsrs/smallcheck?style=social&logo=docsdotrs)](https://docs.rs/smallcheck)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/smallcheck/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/smallcheck/actions/workflows/ci.yml)

Testa uma propriedade com todos os casos dentro dos limites que você definir, e nunca passa se
algum ficou de fora.

É uma implementação independente da ideia do
[SmallCheck](https://hackage.haskell.org/package/smallcheck) para Haskell: muitos erros já
aparecem com valores pequenos, então vale testar todos eles em vez de alguns ao acaso.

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

A propriedade roda uma vez para cada combinação do que ela pede:

| `g.` | Fornece |
|---|---|
| `any()` | Todos os valores de um tipo: inteiros, `bool`, `char`, `f32`, tuplas, arrays, `Option`… |
| `range(0..=9)` | Todos os inteiros de um intervalo |
| `pick(&items)` | Todos os elementos |
| `list(0..=4, \|g\| …)` | Todas as listas com tamanho dentro do intervalo |
| `subset(&items)`, `order(&items)` | Todos os subconjuntos, todas as ordens |
| `unordered(0..=4, &items)` | Todas as listas, se a ordem não importa: muito menos casos |

O que ela pede pode depender dos valores anteriores. Para os seus próprios tipos, implemente
`Value`.

## O que significa passar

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

É um erro, e o teste falha, se

- **não terminou**: há mais casos do que `at_most`, 20 milhões se você não mudar;
- **não testou nada**: a propriedade pulou todos os casos;
- **não chegou aonde devia**: nenhum caso alcançou um rótulo de `must_reach`;
- **a propriedade muda**: ela pediu outra coisa com os mesmos valores, ou um caso que falhou
  passou ao ser repetido.

O relatório lista o que o teste deixou de fora, com a linha correspondente: intervalos, tamanhos
e casos pulados. Leia-o, porque um erro pode estar além desses limites: `cargo test` esconde o
que um teste imprime quando passa, e `cargo test -- --show-output` mostra. Se houver casos
demais, `Check::new().sample(10_000, seed)` testa alguns ao acaso, e o relatório avisa que foi
uma amostra.

O contraexemplo é o menor de todos: o de menor soma de números, tamanhos e posições. Se a busca
não conseguiu terminar, ele avisa que pode haver outros menores.

## Velocidade

Dois milhões de casos de três bytes, em uma máquina ocupada, com 4 threads:

| | Tempo |
|---|---|
| Três laços | 2,4 ms |
| `smallcheck`, uma thread | 32 ms |
| `smallcheck`, todas as threads | 16 ms |

São cerca de 15 ns por caso, então isso só importa se a propriedade for muito rápida. O exemplo
`round` testa os 4.294.967.296 valores de `f32` em 20 a 36 segundos, e descobre que
`(x + 0.5).floor()` arredonda 0,49999997 para 1. Use `--release` em testes desse tamanho.

## O que ela não faz

Ela executa o seu código; não prova nada sobre ele. “Todos os casos” são todos os casos que o
teste pede.

| Se você precisa de | Use |
|---|---|
| Todos os valores de dois `u64`, sem percorrê-los | [Kani](https://github.com/model-checking/kani) |
| Entradas grandes ou realistas | [proptest](https://docs.rs/proptest) |
| Uma só propriedade para fuzzing, testes aleatórios e Kani | [bolero](https://docs.rs/bolero) |
| Todas as ordens de execução entre threads | [loom](https://docs.rs/loom) |
| Modelos com muitos estados que se repetem | [stateright](https://docs.rs/stateright) |
| Comportamento indefinido em código `unsafe` | [Miri](https://github.com/rust-lang/miri) |

Cada caso roda uma vez. Se o resultado também depende da hora, de números aleatórios ou do que
outros casos deixaram, um erro pode passar despercebido.

Ela não interrompe uma propriedade que nunca termina, e precisa que os panics façam unwinding,
que é o padrão.

## Como ela é testada

A quantidade de casos é comparada com fórmulas conhecidas, e a ordem e o menor contraexemplo,
com uma recursão simples, em 1.800 árvores de escolhas aleatórias e com uma a cinco threads. A
suíte de testes também tem erros comuns cometidos de propósito, cada um com o seu menor caso.

## Inspiração

Duas linguagens novas levam esse problema mais longe. Esta biblioteca é independente: nenhuma
delas a endossa, e ela não contém código delas.

- [Blood](https://github.com/anomalyco/blood), da Anomaly, os criadores do OpenCode. A
  biblioteca de modelos dela diz se percorreu tudo, se parou antes ou se só pegou uma amostra,
  e apenas o primeiro caso conta como completo. É essa a ideia por trás dos erros acima. Blood
  também verifica quais serviços cada função usa, e esta biblioteca não.
- [Rattle](https://github.com/anthropics/rattle), da Anthropic. Ela prova contratos para todas
  as entradas, até o executável. Imprime as suposições de cada prova, e a documentação avisa que
  um contrato pode dizer menos do que parece. É por isso que o relatório lista os seus limites.
  Esta biblioteca não prova nada.

## Versão mínima de Rust suportada

Rust 1.88. O crate não tem dependências.

## Como contribuir

Relatos de bugs, ideias e pull requests são bem-vindos. Leia primeiro o
[CONTRIBUTING.md](../CONTRIBUTING.md) e use as
[Discussions](https://github.com/fernandodilland/smallcheck/discussions) para
perguntas.

## Licença

O [smallcheck](https://github.com/fernandodilland/smallcheck) é distribuído
sob a [licença MIT](../LICENSE).
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).
