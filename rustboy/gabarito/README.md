# Gabarito

O emulador do livro, pronto e testado. **Não leia antes de tentar.**

Este é um projeto Cargo separado e completo. Ele existe por dois motivos:

1. **Provar que o código do livro funciona.** Cada trecho publicado no
   `tutorial/` foi compilado e testado a partir daqui. Se o livro mostra uma
   saída de terminal, ela é real.
2. **Te desencalhar.** Quando um capítulo não fechar e você já tiver tentado,
   compare com o arquivo correspondente.

```bash
cd gabarito
cargo run --example 03-fazer-rom   # gera teste.gb
cargo test                          # 73 testes
cargo run -- teste.gb --rastrear
```

## Onde está cada capítulo

| Capítulo | Arquivo                    |
| -------- | -------------------------- |
| 5        | `src/cartridge.rs`         |
| 6        | `src/bus.rs`               |
| 7        | `src/cpu/registers.rs`     |
| 8        | `src/cpu/alu.rs`           |
| 9, 10, 11 | `src/cpu/mod.rs`          |
| 12       | `src/timer.rs`             |

Os arquivos `ppu.rs`, `joypad.rs` e `apu.rs` ainda são os esqueletos do
capítulo 6 — ganham conteúdo nos capítulos 13 a 18.

## Como usar sem estragar o aprendizado

Olhe o **teste** antes de olhar a implementação. Os testes dizem qual é o
comportamento esperado sem entregar como chegar lá, e na maioria das vezes é
o suficiente para você achar o próprio bug.
