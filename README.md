<div align="center">

# Emulators in Rust, from scratch

Two Nintendo consoles rebuilt in Rust, line by line, with the code and its comments in Portuguese.

<a href="rustnes/"><img src="rustnes/docs/img/shelf.png" alt="The rustnes cartridge shelf" width="560"></a>

**[English](#english)** · **[Português](#português)**

</div>

---

## English

### [rustnes](rustnes/): Nintendo Entertainment System (NES)

The main project: a complete, playable NES emulator.
- a 6502 CPU checked against nestest, PPU, APU and 10 mappers (450 of the 481 ROMs in my collection boot);
- a cartridge shelf that uses each game's title screen as its label;
- a per-game play timer;
- **native RetroAchievements**, with unlock pop-ups and a jingle;
- USB gamepads read straight from HID;
- a UI in English, Portuguese and Spanish.

**[→ Read the rustnes README](rustnes/README.md)** for screenshots, controls, how to build it and why
Rust.

`rustnes/expl/` also has two visual explainers in HTML (in Portuguese), to open in a browser:
- *How rustnes works* (`index.html`);
- *Visual Rust* (`rust.html`).

### [rustboy](rustboy/): Game Boy

A **hands-on course** on emulation and low-level programming, in Portuguese. It starts at "what is an
emulator, anyway?" and ends with Tetris, Dr. Mario and Pokémon Red running in a window you wrote
yourself. It doesn't assume you know Rust or what a register is. Each chapter adds one piece and ends
with a checkpoint you can verify.

- [`rustboy/TUTORIAL.md`](rustboy/TUTORIAL.md): the course outline;
- [`rustboy/RUST.md`](rustboy/RUST.md): just the Rust this project needs;
- [`rustboy/REFERENCIA.md`](rustboy/REFERENCIA.md): the Game Boy hardware.

### License

[MIT](LICENSE). Nintendo, NES and Game Boy are trademarks of Nintendo, which has no connection to this
project. No commercial ROMs are included.

---

## Português

### [rustnes](rustnes/): Nintendinho (NES)

O projeto principal: um emulador de NES completo e jogável.
- CPU 6502 conferida contra o nestest, PPU, APU e 10 mappers (450 das 481 ROMs da minha coleção abrem);
- uma estante de fitas com as telas de título como etiqueta;
- relógio de jogo por fita;
- **RetroAchievements nativo**, com notificação e som;
- controle USB lido direto pelo HID;
- interface em português, inglês e espanhol.

**[→ Leia o README do rustnes](rustnes/README.md#português)**, com fotos, controles, como compilar e o
porquê do Rust.

Junto com ele, `rustnes/expl/` tem dois explicadores visuais em HTML, para abrir no navegador:
- *Como o rustnes funciona* (`index.html`);
- *Rust visual* (`rust.html`).

### [rustboy](rustboy/): Game Boy

Um **curso prático** de emulação e programação de baixo nível. Começa em "o que é um emulador, afinal?"
e termina com Tetris, Dr. Mario e Pokémon Red rodando numa janela que você mesmo escreveu. Não assume
que você saiba Rust nem o que é um registrador. Cada capítulo acrescenta uma peça e termina num
checkpoint verificável.

- [`rustboy/TUTORIAL.md`](rustboy/TUTORIAL.md): o roteiro do curso;
- [`rustboy/RUST.md`](rustboy/RUST.md): o Rust do tamanho exato do projeto;
- [`rustboy/REFERENCIA.md`](rustboy/REFERENCIA.md): o hardware do Game Boy.

### Licença

Licença [MIT](LICENSE). Nintendo, NES e Game Boy são marcas da Nintendo, sem relação com este
projeto. Nenhuma ROM comercial vem junto.
