<div align="center">

# rustnes

**A Nintendo Entertainment System (NES) emulator written from scratch in Rust.**

Cartridge shelf · play timer · native RetroAchievements · USB gamepads · English, português, español

<img src="docs/img/shelf.png" alt="The rustnes cartridge shelf, with Metroid selected and 1 of 25 achievements" width="640">

**[English](#english)** · **[Português](#português)**

</div>

---

## English

### What it does

#### Emulation

- **6502 (2A03) CPU**, table-driven, with all 13 addressing modes and every official instruction,
  checked line by line against the [nestest](https://www.qmtpro.com/~nes/misc/nestest.txt) log. Every
  bus access advances the PPU and the APU before the read or write happens, just like the real chip.
- **Scanline PPU:** scrolling (*loopy* registers), sprite 0 hit, OAM DMA, NMI and the shorter odd
  frame. The top and bottom 8 lines, which TVs used to hide, stay off screen like back then.
- **Full APU:** 2 pulse channels, triangle, noise and DMC, with the console's non-linear mixer and a
  high-pass filter. The tests check that it is tuned to A 440.
- **10 mappers:** NROM, MMC1 (including 512 KB SUROM), UxROM, CNROM, MMC3 (with the scanline IRQ),
  AxROM, Color Dreams, GxROM, Camerica and NINA. **450 of the 481 ROMs in my collection boot.**
- **Battery saves**, written automatically while you play.
- **Fast:** without a window it runs at about **1,400 frames per second** on a single thread, roughly
  24× the speed of a real NES.

#### The cartridge shelf

- A carousel of cartridges where **each label is the game's own title screen**. rustnes runs every
  game without a window, on background threads, and picks the most colorful frame of the first 15
  seconds.
- Jump by letter (↑ ↓) and see how long you have played each cartridge.
- A **trophy sticker** on cartridges that have RetroAchievements and, on the selected one, how many
  you have unlocked, with a progress bar.

#### Play timer

- Every game has a timer at the top of the screen, saved along with your progress. It picks up where
  it stopped and **stops when you beat the game**: from the menu ("I beat it!") or on its own, when
  RetroAchievements awards the game's win-condition achievement.

#### Native RetroAchievements

- The official RA library, [`rcheevos`](https://github.com/RetroAchievements/rcheevos) (written in C),
  is compiled into the emulator and called directly from Rust. No RetroArch needed.
- Log in from the Settings screen. Your password is never stored: only the token, in a file that only
  your user can read.
- An **unlock pop-up** slides in from the corner, along with an **achievement jingle** synthesized on
  the same pulse wave as the NES.
- Before you even open a game, the shelf knows whether RA recognizes the ROM (with the same hash
  `rcheevos` uses) and how many achievements you have. That takes two requests for the whole NES
  library, and the answers are cached.
- Softcore mode. RA only allows hardcore on approved emulators.

#### USB gamepads

- Generic gamepads are read **straight from HID**, using the calibration from
  [universalgamepad](https://github.com/joaopege1/controllerTranslator). No macOS Accessibility
  permission is needed, and it supports 2 players and automatic reconnection.
- Menus ignore the accidental diagonal of a worn-out D-pad.
- `--testar-controle` logs every button with its timing in milliseconds and points out bad contacts.

#### Three languages

- English, Português and Español, switched instantly from Settings. On first launch, rustnes follows
  your macOS language.

#### Window

- Resizable without distorting the image, native full screen (F key), and it remembers the size you
  left it at.
- Volume control at any time, even mid-game.

---

### Screenshots

<table>
<tr>
<td width="50%"><img src="docs/img/achievement.png" alt="Metroid with the Ballin' achievement pop-up"></td>
<td width="50%"><img src="docs/img/settings.png" alt="The settings screen in English"></td>
</tr>
<tr>
<td align="center">An achievement just popped: pop-up, jingle and <code>RA 1/25</code> on the bar.</td>
<td align="center">Settings: volume, language, full screen and your RetroAchievements account.</td>
</tr>
<tr>
<td width="50%"><img src="docs/img/pause.png" alt="The pause menu over Castlevania"></td>
<td width="50%"><img src="docs/img/collection.png" alt="Twelve games with different mappers running on rustnes"></td>
</tr>
<tr>
<td align="center">The pause menu. The whole UI also speaks Portuguese and Spanish.</td>
<td align="center">MMC1, MMC3, UxROM, NROM… rustnes captured every one of these labels itself.</td>
</tr>
</table>

---

### Why Rust?

An emulator is a demanding program. It has to deliver 60 frames per second, never let the sound
stutter, and simulate 1983 hardware without getting a single bit wrong. Here it also has to talk to a
C library, to USB and to the internet, all at once. This is what Rust brought to this project, with
examples from the code itself:

**1. No garbage collector, no hiccups.** Memory is freed the moment it stops being used. There is no
GC pause in the middle of a frame and no audio pop caused by one. Performance is on par with C: 24×
the console's speed on a single thread.

**2. Fearless concurrency.** rustnes runs several threads at once:
- emulation and the window;
- the sound card (cpal);
- two cover factories;
- the RetroAchievements catalog;
- the HTTP calls.

The compiler **refuses** to let two threads touch the same data without protection. The audio queue
is an `Arc<Mutex<VecDeque<f32>>>`, and the volume is an `AtomicU32` that the audio thread reads
without ever waiting. A data race here is not a bug that shows up once in a while: it is a
compilation error.

**3. Exhaustive `enum` + `match`.** Each cartridge's RetroAchievements status is a 6-case `enum`
(`Carregando`, `NaoReconhecida`, `Conquistas { feitas, total }`…). Add a new case and every `match`
that does not handle it stops compiling. The translations work the same way: each language is a
complete `struct Textos`, so **forgetting to translate a single Spanish string does not compile**.

**4. Traits for hardware that varies.** Every NES cartridge has different circuitry (the *mapper*). In
rustnes, each circuit is a type that implements the same trait:

```rust
pub trait Mapper {
    fn cpu_read(&self, addr: u16) -> u8;
    fn cpu_write(&mut self, addr: u16, val: u8); // "switch the bank"
    fn chr_read(&self, addr: u16) -> u8;
    fn espelhamento(&self) -> Espelhamento;      // mirroring
    fn irq(&self) -> bool { false }              // only the MMC3 uses it
    // ...
}
```

The bus talks to a `Box<dyn Mapper>` without knowing which one it is. Adding a mapper means adding a
file.

**5. Honest arithmetic.** The 6502 is 8-bit and wraps around: 255 + 1 = 0. In Rust, you have to ask
for that wrap explicitly (`self.x.wrapping_add(1)`). An *accidental* overflow stops the program
immediately in debug mode instead of silently producing a wrong value, and that is how a real bug
surfaced in this project's tests.

**6. Talking straight to C.** `rcheevos` is compiled by `build.rs` (with the `cc` crate) and called
through `extern "C"`. A test checks each struct's layout against C's `offsetof`, and macOS full screen
comes from the Objective-C runtime the same way.

**7. Tests for free.** `cargo test` runs **169 tests in 0.03 s**, including:
- the CPU against the nestest log;
- the tuning of the sound channels;
- the MMC3 IRQ firing on the right scanline;
- the achievement jingle starting and ending without a click;
- the font having every letter of the three languages;
- the RetroAchievements ROM hash.

**8. A single binary.** It weighs 1.6 MB, with no virtual machine or runtime to install.
`./empacotar.sh` builds the `.app` and the `.dmg`.

---

### Running it

You need:
- **macOS** (where rustnes is built and tested);
- **Rust 1.88 or newer**, for edition 2024 and `if let … && let` chains ([rustup.rs](https://rustup.rs));
- the **Xcode Command Line Tools** (`xcode-select --install`), which bring the C compiler for
  `rcheevos`.

```sh
git clone https://github.com/joaopege1/emulator
cd emulator/rustnes
cargo run --release                  # opens the cartridge shelf
cargo run --release -- game.nes      # opens a game directly
./empacotar.sh                       # builds dist/rustnes.app and dist/rustnes-0.1.0.dmg
```

**No ROMs are included.** Use dumps of your own cartridges. rustnes looks in
`~/Documents/RetroArch/NES`. To change the folder, edit the `pasta_roms` line in
`~/.rustnes/config.txt`. RetroAchievements only recognizes copies identical to the official dumps
(the [No-Intro](https://no-intro.org) ones).

Everything rustnes stores lives in `~/.rustnes/`:
- your preferences;
- the saves and the play time of each cartridge;
- the covers;
- the RetroAchievements cache.

### Controls

| | Keyboard | USB gamepad |
|---|---|---|
| D-pad | arrow keys | D-pad |
| A / B | X / Z | A / B |
| Start / Select | Enter / right Shift | Start / Select |
| Pause menu | P (or Esc in game) | Start + Select (on the shelf, just Select) |
| Volume | `-` and `=` | L and R |
| Full screen | F | |
| Show the game's tiles | Tab | |

### For the curious: command line

```sh
rustnes game.nes --capturar shot.bmp --quadros 600 --roteiro "START*5,-*60,A+DIREITA*30"
rustnes game.nes --capturar shot.bmp --gravar-som sound.wav  # record the audio to a WAV
rustnes --capturar-hub shelf.bmp --cursor Metroid            # draw the shelf without a window
rustnes game.nes --ra-testar        # what RetroAchievements answers for this ROM
rustnes --testar-controle           # every USB gamepad button, with timing in ms
rustnes --ouvir-conquista           # play the achievement jingle
rustnes --idioma en                 # pt, en or es
```

The screenshots in this README were made with these options.

### Inside

| Folder / file | What's in it |
|---|---|
| `src/cpu/` | the 6502: addressing modes, instruction table, nestest test |
| `src/ppu/` | the picture: background, sprites, tiles and palette |
| `src/apu/` | the sound: pulse, triangle, noise, DMC and the frame counter |
| `src/mapper/` | the 10 cartridge circuits, one per file |
| `src/bus.rs`, `src/nes.rs` | the bus and the assembled console |
| `src/hub.rs`, `src/menu.rs`, `src/configuracoes.rs` | the shelf, the pause menu and the settings |
| `src/ra.rs`, `src/catalogo.rs`, `src/notificacoes.rs` | RetroAchievements |
| `src/gamepad.rs`, `src/entrada.rs` | USB gamepads and keyboard |
| `src/idioma.rs` | the English, Portuguese and Spanish strings |
| `vendor/rcheevos/` | the official RetroAchievements library (C, MIT) |

The code and its comments are in Portuguese, and they explain the *why*, not just the *what*: you can
read it like a book about the NES.

### Credits

- [RetroAchievements](https://retroachievements.org) and [`rcheevos`](https://github.com/RetroAchievements/rcheevos) (MIT), bundled in `vendor/`.
- The [NESdev Wiki](https://www.nesdev.org/wiki/), the reference for everything the hardware does.
- [nestest](https://www.qmtpro.com/~nes/misc/nestest.txt) by kevtris, the CPU's answer key.
- Crates: [minifb](https://crates.io/crates/minifb) (window), [cpal](https://crates.io/crates/cpal) (audio), [hidapi](https://crates.io/crates/hidapi) (USB), [font8x8](https://crates.io/crates/font8x8) (font), [serde_json](https://crates.io/crates/serde_json).

### License

[MIT](../LICENSE). Nintendo and NES are trademarks of Nintendo. This project is not affiliated with
Nintendo.

---

## Português

### O que ele faz

#### Emulação

- **CPU 6502 (2A03)** guiada por tabela, com as 13 formas de endereçamento e todas as instruções
  oficiais, conferidas linha a linha contra o log do [nestest](https://www.qmtpro.com/~nes/misc/nestest.txt).
  Cada acesso ao barramento avança a PPU e a APU antes de ler ou escrever, como no chip de verdade.
- **PPU** por scanline: rolagem (registradores *loopy*), sprite 0, OAM DMA, NMI e o quadro ímpar mais
  curto. As 8 linhas de cima e de baixo, que a TV escondia, ficam fora da tela, como na época.
- **APU** completa: 2 pulsos, triângulo, ruído e DMC, com o mixer não linear do console e um filtro
  passa-alta. Os testes conferem a afinação no Lá 440.
- **10 mappers:** NROM, MMC1 (inclusive SUROM de 512 KB), UxROM, CNROM, MMC3 (com a IRQ por linha),
  AxROM, Color Dreams, GxROM, Camerica e NINA. Na minha coleção, **450 das 481 ROMs abrem**.
- **Saves com bateria**, gravados sozinhos durante o jogo.
- **Rápido:** sem janela, roda a cerca de **1.400 quadros por segundo** numa thread só, uns 24× a
  velocidade de um NES de verdade.

#### A estante de fitas

- Um carrossel de fitas em que a **etiqueta é a tela de título do próprio jogo**. O rustnes roda cada
  jogo sem janela, em threads de fundo, e escolhe o quadro mais colorido dos primeiros 15 segundos.
- Pulo por letra (↑ ↓) e o tempo jogado de cada fita.
- **Selo de troféu** nas fitas que têm conquistas no RetroAchievements e, na fita escolhida, quantas
  você já tem, com barra de progresso.

#### Relógio de jogo

- Cada jogo tem um contador no topo da tela, guardado junto com o save. Ele volta a correr de onde
  parou e **para quando você zera**: pelo menu ("Zerei!") ou sozinho, quando sai a conquista de vitória
  do RetroAchievements.

#### RetroAchievements nativo

- A biblioteca oficial do RA, o [`rcheevos`](https://github.com/RetroAchievements/rcheevos), em C, é
  compilada junto com o emulador e chamada direto do Rust. Não precisa de RetroArch.
- Login pela tela de Configurações. A senha nunca é guardada: só o token, num arquivo que só o seu
  usuário consegue ler.
- **Notificação no canto da tela**, que entra deslizando, e um **som de conquista** sintetizado na
  mesma onda de pulso do NES.
- A estante sabe, antes de você abrir o jogo, se o RA reconhece a ROM (usando o mesmo hash do
  `rcheevos`) e quantas conquistas você tem. São duas consultas para o NES inteiro, guardadas em cache.
- Modo softcore. O hardcore só é liberado pelo RA para emuladores aprovados.

#### Controle USB

- Controles genéricos são lidos **direto pelo HID**, com a calibração do
  [universalgamepad](https://github.com/joaopege1/controllerTranslator). Não precisa da permissão de
  Acessibilidade do macOS, e aceita 2 jogadores e reconexão automática.
- Nos menus, o rustnes ignora o "escorregão" de direcional gasto para a diagonal.
- `--testar-controle` registra cada botão com o tempo em milissegundos e aponta mau contato.

#### Três idiomas

- Português, English e Español, trocados na hora pelas Configurações. Na primeira vez, o rustnes segue
  o idioma do macOS.

#### Janela

- Redimensionável sem distorcer a imagem, com tela cheia nativa (tecla F), e lembra o tamanho em que
  você deixou.
- Volume a qualquer hora, inclusive no meio do jogo.

---

### Fotos

<table>
<tr>
<td width="50%"><img src="docs/img/achievement.png" alt="Metroid com a notificação de conquista Ballin'"></td>
<td width="50%"><img src="docs/img/settings.png" alt="A tela de configurações em inglês"></td>
</tr>
<tr>
<td align="center">Uma conquista acabou de sair: notificação, som e <code>RA 1/25</code> na barra.</td>
<td align="center">Configurações: volume, idioma, tela cheia e a conta do RetroAchievements.</td>
</tr>
<tr>
<td width="50%"><img src="docs/img/pause.png" alt="O menu de pausa sobre Castlevania"></td>
<td width="50%"><img src="docs/img/collection.png" alt="Doze jogos de mappers diferentes rodando no rustnes"></td>
</tr>
<tr>
<td align="center">O menu de pausa. As fotos estão em inglês, mas a tela inteira também fala português e espanhol.</td>
<td align="center">MMC1, MMC3, UxROM, NROM… Todas essas etiquetas foram tiradas pelo próprio rustnes.</td>
</tr>
</table>

---

### Por que Rust?

Um emulador é um programa exigente. Ele precisa entregar 60 quadros por segundo, nunca deixar o som
engasgar, simular hardware de 1983 sem errar um bit e, aqui, ainda conversar com uma biblioteca em C,
com o USB e com a internet ao mesmo tempo. Veja o que o Rust ajudou neste projeto, com exemplos do
próprio código:

**1. Sem coletor de lixo, sem engasgos.** A memória é devolvida no instante exato em que deixa de ser
usada. Não existe uma pausa de GC no meio de um quadro nem um estalo no áudio por causa dela. O
desempenho é de C: 24× a velocidade do console numa thread só.

**2. Concorrência sem medo.** O rustnes tem várias threads ao mesmo tempo:
- a emulação e a janela;
- a placa de som (cpal);
- duas fábricas de capas;
- o catálogo do RetroAchievements;
- as chamadas HTTP.

O compilador **não deixa** duas threads mexerem no mesmo dado sem proteção. A fila de áudio é um
`Arc<Mutex<VecDeque<f32>>>`, e o volume é um `AtomicU32` que a thread do som lê sem nunca esperar. Uma
condição de corrida aqui não é um bug que aparece de vez em quando: é um erro de compilação.

**3. `enum` + `match` exaustivo.** O estado de cada fita no RetroAchievements é um `enum` de 6 casos
(`Carregando`, `NaoReconhecida`, `Conquistas { feitas, total }`…). Se aparece um caso novo, todo
`match` que não trata dele deixa de compilar. As traduções seguem a mesma ideia: cada idioma é uma
`struct Textos` completa, e **esquecer de traduzir um texto em espanhol não compila**.

**4. Traits para o hardware que muda.** Cada cartucho de NES tem um circuito diferente (o *mapper*). No
rustnes, cada circuito é um tipo que implementa o mesmo trait:

```rust
pub trait Mapper {
    fn cpu_read(&self, addr: u16) -> u8;
    fn cpu_write(&mut self, addr: u16, val: u8); // "troque o banco"
    fn chr_read(&self, addr: u16) -> u8;
    fn espelhamento(&self) -> Espelhamento;
    fn irq(&self) -> bool { false }             // só o MMC3 usa
    // ...
}
```

O barramento conversa com um `Box<dyn Mapper>`, sem saber qual é. Adicionar um mapper é adicionar
um arquivo.

**5. Aritmética honesta.** O 6502 é de 8 bits e dá a volta: 255 + 1 = 0. Em Rust, essa volta precisa
ser pedida por escrito (`self.x.wrapping_add(1)`). Uma volta *sem querer* é uma parada imediata no
modo debug, em vez de um valor errado silencioso, e foi assim que um bug de verdade apareceu nos testes
deste projeto.

**6. Conversa direta com C.** O `rcheevos` é compilado pelo `build.rs` (crate `cc`) e chamado com
`extern "C"`. Um teste confere o layout de cada struct contra o `offsetof` do C, e a tela cheia do
macOS sai da runtime do Objective-C pelo mesmo caminho.

**7. Testes de graça.** `cargo test` roda **169 testes em 0,03 s**, entre eles:
- a CPU contra o log do nestest;
- a afinação dos canais de som;
- a IRQ do MMC3 caindo na linha certa;
- o som de conquista começando e terminando sem estalo;
- a fonte tendo todas as letras dos três idiomas;
- o hash de ROM do RetroAchievements.

**8. Um binário só.** São 1,6 MB, sem máquina virtual nem runtime para instalar. `./empacotar.sh`
gera o `.app` e o `.dmg`.

---

### Como rodar

Você precisa de:
- **macOS** (é onde o rustnes é feito e testado);
- **Rust 1.88 ou mais novo**, por causa da edição 2024 e dos `if let … && let` ([rustup.rs](https://rustup.rs));
- as **Ferramentas de Linha de Comando do Xcode** (`xcode-select --install`), que trazem o compilador
  C para o `rcheevos`.

```sh
git clone https://github.com/joaopege1/emulator
cd emulator/rustnes
cargo run --release                  # abre a estante de fitas
cargo run --release -- jogo.nes      # abre um jogo direto
./empacotar.sh                       # gera dist/rustnes.app e dist/rustnes-0.1.0.dmg
```

**As ROMs não vêm junto.** Use cópias dos seus próprios cartuchos. O rustnes procura em
`~/Documents/RetroArch/NES`. Para mudar a pasta, troque a linha `pasta_roms` em `~/.rustnes/config.txt`.
O RetroAchievements só reconhece cópias idênticas às oficiais (as do [No-Intro](https://no-intro.org)).

Tudo o que o rustnes guarda fica em `~/.rustnes/`:
- as preferências;
- os saves e o tempo de jogo de cada fita;
- as capas;
- o cache do RetroAchievements.

### Controles

| | Teclado | Controle USB |
|---|---|---|
| Direcional | setas | direcional |
| A / B | X / Z | A / B |
| Start / Select | Enter / Shift direito | Start / Select |
| Menu de pausa | P (ou Esc no jogo) | Start + Select (nas fitas, só Select) |
| Volume | `-` e `=` | L e R |
| Tela cheia | F | |
| Ver os tiles do jogo | Tab | |

### Para curiosos: linha de comando

```sh
rustnes jogo.nes --capturar tela.bmp --quadros 600 --roteiro "START*5,-*60,A+DIREITA*30"
rustnes jogo.nes --capturar tela.bmp --gravar-som som.wav   # grava o som num WAV
rustnes --capturar-hub fitas.bmp --cursor Metroid           # desenha a estante sem janela
rustnes jogo.nes --ra-testar        # o que o RetroAchievements responde para esta ROM
rustnes --testar-controle           # cada botão do controle USB, com o tempo em ms
rustnes --ouvir-conquista           # toca o som de conquista
rustnes --idioma en                 # pt, en ou es
```

Foi com essas opções que as fotos deste README foram feitas.

### Por dentro

| Pasta / arquivo | O que tem |
|---|---|
| `src/cpu/` | o 6502: modos de endereçamento, tabela de instruções, teste do nestest |
| `src/ppu/` | a imagem: fundo, sprites, tiles e paleta |
| `src/apu/` | o som: pulso, triângulo, ruído, DMC e o contador de quadros |
| `src/mapper/` | os 10 circuitos de cartucho, um por arquivo |
| `src/bus.rs`, `src/nes.rs` | o barramento e o console montado |
| `src/hub.rs`, `src/menu.rs`, `src/configuracoes.rs` | a estante, a pausa e as configurações |
| `src/ra.rs`, `src/catalogo.rs`, `src/notificacoes.rs` | o RetroAchievements |
| `src/gamepad.rs`, `src/entrada.rs` | controle USB e teclado |
| `src/idioma.rs` | os textos em português, inglês e espanhol |
| `vendor/rcheevos/` | a biblioteca oficial do RetroAchievements (C, MIT) |

O código e os comentários estão em português e explicam o *porquê*, não só o *o quê*: dá para ler
como um livro sobre o NES.

### Créditos

- [RetroAchievements](https://retroachievements.org) e o [`rcheevos`](https://github.com/RetroAchievements/rcheevos) (MIT), que vai junto em `vendor/`.
- [NESdev Wiki](https://www.nesdev.org/wiki/), a referência de tudo o que o hardware faz.
- [nestest](https://www.qmtpro.com/~nes/misc/nestest.txt), de kevtris, o gabarito da CPU.
- Crates: [minifb](https://crates.io/crates/minifb) (janela), [cpal](https://crates.io/crates/cpal) (som), [hidapi](https://crates.io/crates/hidapi) (USB), [font8x8](https://crates.io/crates/font8x8) (letras), [serde_json](https://crates.io/crates/serde_json).

### Licença

[MIT](../LICENSE). Nintendo e NES são marcas da Nintendo. Este projeto não tem relação com ela.
