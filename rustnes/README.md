<div align="center">

# rustnes

**Um emulador de Nintendinho (NES) escrito do zero em Rust.**

Estante de fitas · relógio de jogo · RetroAchievements nativo · controle USB · português, English, español

<img src="docs/img/fitas.png" alt="A estante de fitas do rustnes, com Metroid escolhido e 1 de 25 conquistas" width="640">

</div>

> **In English:** rustnes is a NES emulator written from scratch in Rust. It has a 6502 CPU checked
> line by line against nestest, a scanline PPU, the full APU and 10 mappers (450 of the 481 ROMs in my
> collection boot). On top of that: a cartridge-shelf launcher whose labels are the games' own title
> screens, a per-game play timer, native RetroAchievements (through the official `rcheevos` C library)
> with unlock pop-ups and sound, USB gamepads read straight from HID, and a UI in Portuguese, English
> and Spanish. The source code and its comments are in Portuguese, written to be read and learned
> from. macOS for now.

---

## O que ele faz

### Emulação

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

### A estante de fitas

- Um carrossel de fitas em que a **etiqueta é a tela de título do próprio jogo**. O rustnes roda cada
  jogo sem janela, em threads de fundo, e escolhe o quadro mais colorido dos primeiros 15 segundos.
- Pulo por letra (↑ ↓) e o tempo jogado de cada fita.
- **Selo de troféu** nas fitas que têm conquistas no RetroAchievements e, na fita escolhida, quantas
  você já tem, com barra de progresso.

### Relógio de jogo

- Cada jogo tem um contador no topo da tela, guardado junto com o save. Ele volta a correr de onde
  parou e **para quando você zera**: pelo menu ("Zerei!") ou sozinho, quando sai a conquista de vitória
  do RetroAchievements.

### RetroAchievements nativo

- A biblioteca oficial do RA, o [`rcheevos`](https://github.com/RetroAchievements/rcheevos), em C, é
  compilada junto com o emulador e chamada direto do Rust. Não precisa de RetroArch.
- Login pela tela de Configurações. A senha nunca é guardada: só o token, num arquivo que só o seu
  usuário consegue ler.
- **Notificação no canto da tela**, que entra deslizando, e um **som de conquista** sintetizado na
  mesma onda de pulso do NES.
- A estante sabe, antes de você abrir o jogo, se o RA reconhece a ROM (usando o mesmo hash do
  `rcheevos`) e quantas conquistas você tem. São duas consultas para o NES inteiro, guardadas em cache.
- Modo softcore. O hardcore só é liberado pelo RA para emuladores aprovados.

### Controle USB

- Controles genéricos são lidos **direto pelo HID**, com a calibração do
  [universalgamepad](https://github.com/joaopege1/controllerTranslator). Não precisa da permissão de Acessibilidade do
  macOS, e aceita 2 jogadores e reconexão automática.
- Nos menus, o rustnes ignora o "escorregão" de direcional gasto para a diagonal.
- `--testar-controle` registra cada botão com o tempo em milissegundos e aponta mau contato.

### Três idiomas

- Português, English e Español, trocados na hora pelas Configurações. Na primeira vez, o rustnes segue
  o idioma do macOS.

### Janela

- Redimensionável sem distorcer a imagem, com tela cheia nativa (tecla F), e lembra o tamanho em que
  você deixou.
- Volume a qualquer hora, inclusive no meio do jogo.

---

## Fotos

<table>
<tr>
<td width="50%"><img src="docs/img/conquista.png" alt="Metroid com a notificação de conquista Ballin'"></td>
<td width="50%"><img src="docs/img/configuracoes-en.png" alt="A tela de configurações em inglês"></td>
</tr>
<tr>
<td align="center">Uma conquista acabou de sair: notificação, som e <code>RA 1/25</code> na barra.</td>
<td align="center">Configurações: volume, idioma, tela cheia e a conta do RetroAchievements.</td>
</tr>
<tr>
<td width="50%"><img src="docs/img/pausa-es.png" alt="O menu de pausa em espanhol, sobre Castlevania"></td>
<td width="50%"><img src="docs/img/colecao.png" alt="Doze jogos de mappers diferentes rodando no rustnes"></td>
</tr>
<tr>
<td align="center">O menu de pausa, aqui em espanhol.</td>
<td align="center">MMC1, MMC3, UxROM, NROM… Todas essas etiquetas foram tiradas pelo próprio rustnes.</td>
</tr>
</table>

---

## Por que Rust?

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

## Como rodar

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

## Controles

| | Teclado | Controle USB |
|---|---|---|
| Direcional | setas | direcional |
| A / B | X / Z | A / B |
| Start / Select | Enter / Shift direito | Start / Select |
| Menu de pausa | P (ou Esc no jogo) | Start + Select (nas fitas, só Select) |
| Volume | `-` e `=` | L e R |
| Tela cheia | F | |
| Ver os tiles do jogo | Tab | |

## Para curiosos: linha de comando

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

## Por dentro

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

## Créditos

- [RetroAchievements](https://retroachievements.org) e o [`rcheevos`](https://github.com/RetroAchievements/rcheevos) (MIT), que vai junto em `vendor/`.
- [NESdev Wiki](https://www.nesdev.org/wiki/), a referência de tudo o que o hardware faz.
- [nestest](https://www.qmtpro.com/~nes/misc/nestest.txt), de kevtris, o gabarito da CPU.
- Crates: [minifb](https://crates.io/crates/minifb) (janela), [cpal](https://crates.io/crates/cpal) (som), [hidapi](https://crates.io/crates/hidapi) (USB), [font8x8](https://crates.io/crates/font8x8) (letras), [serde_json](https://crates.io/crates/serde_json).

## Licença

[MIT](../LICENSE). Nintendo e NES são marcas da Nintendo. Este projeto não tem relação com ela.
