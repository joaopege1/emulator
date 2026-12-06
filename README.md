<div align="center">

# Emuladores em Rust, do zero

Dois consoles da Nintendo reimplementados em Rust, linha por linha, com o código e os comentários em
português.

<a href="rustnes/"><img src="rustnes/docs/img/fitas.png" alt="A estante de fitas do rustnes" width="560"></a>

</div>

## [rustnes](rustnes/): Nintendinho (NES)

O projeto principal: um emulador de NES completo e jogável.
- CPU 6502 conferida contra o nestest, PPU, APU e 10 mappers (450 das 481 ROMs da minha coleção abrem);
- uma estante de fitas com as telas de título como etiqueta;
- relógio de jogo por fita;
- **RetroAchievements nativo**, com notificação e som;
- controle USB lido direto pelo HID;
- interface em português, inglês e espanhol.

**[→ Leia o README do rustnes](rustnes/README.md)**, com fotos, controles, como compilar e o porquê
do Rust.

Junto com ele, `rustnes/expl/` tem dois explicadores visuais em HTML, para abrir no navegador:
- *Como o rustnes funciona* (`index.html`);
- *Rust visual* (`rust.html`).

## [rustboy](rustboy/): Game Boy

Um **curso prático** de emulação e programação de baixo nível. Começa em "o que é um emulador, afinal?"
e termina com Tetris, Dr. Mario e Pokémon Red rodando numa janela que você mesmo escreveu. Não assume
que você saiba Rust nem o que é um registrador. Cada capítulo acrescenta uma peça e termina num
checkpoint verificável.

- [`rustboy/TUTORIAL.md`](rustboy/TUTORIAL.md): o roteiro do curso;
- [`rustboy/RUST.md`](rustboy/RUST.md): o Rust do tamanho exato do projeto;
- [`rustboy/REFERENCIA.md`](rustboy/REFERENCIA.md): o hardware do Game Boy.

---

Licença [MIT](LICENSE). Nintendo, NES e Game Boy são marcas da Nintendo, sem relação com este
projeto. Nenhuma ROM comercial vem junto.
