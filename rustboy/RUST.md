# Rust para este emulador

Guia da linguagem recortado no tamanho exato deste projeto. Não é um curso de Rust:
é a lista do que o [TUTORIAL.md](TUTORIAL.md) realmente usa, na ordem em que você
vai precisar, com exemplos tirados do próprio emulador.

Se um assunto não está aqui, é porque o emulador não precisa dele. Traits genéricas,
lifetimes explícitas, `async`, `unsafe`, `Rc<RefCell<>>` — nada disso aparece. Um
emulador de Game Boy é um amontoado de `struct`, `match` e aritmética de 8 bits.

- **Edição:** 2024 (veja o `Cargo.toml`)
- **Pré-requisito:** saber programar em alguma linguagem. Não precisa ser Rust.

---

## Índice

| #   | Assunto                                                      | Onde pesa no emulador          |
| --- | ------------------------------------------------------------ | ------------------------------ |
| 1   | [Cargo e o ciclo de trabalho](#1-cargo-e-o-ciclo-de-trabalho) | Todo dia                       |
| 2   | [Inteiros e o `as`](#2-inteiros-e-o-as)                       | CPU, bus, PPU — em tudo        |
| 3   | [Aritmética que não entra em pânico](#3-aritmética-que-não-entra-em-pânico) | ALU, PC, SP      |
| 4   | [Bits](#4-bits)                                               | Flags, registradores de I/O    |
| 5   | [Variáveis, `mut`, `const`](#5-variáveis-mut-const)           | Em tudo                        |
| 6   | [Funções e expressões](#6-funções-e-expressões)               | Em tudo                        |
| 7   | [`struct` e `impl`](#7-struct-e-impl)                         | Cpu, Bus, Ppu, Cartridge       |
| 8   | [`enum` e `match`](#8-enum-e-match)                           | Decode, mapa de memória        |
| 9   | [Arrays, `Vec` e slices](#9-arrays-vec-e-slices)              | ROM, WRAM, VRAM, framebuffer   |
| 10  | [`Option` e `Result`](#10-option-e-result)                    | Carregar ROM, `main`           |
| 11  | [Ownership e borrow checker](#11-ownership-e-borrow-checker)  | Onde você vai travar           |
| 12  | [Módulos](#12-módulos)                                        | `src/` inteiro                 |
| 13  | [Iteradores e closures](#13-iteradores-e-closures)            | Título da ROM, blit, sprites   |
| 14  | [Strings e formatação](#14-strings-e-formatação)              | Porta serial, logs de debug    |
| 15  | [Derives e traits](#15-derives-e-traits)                      | `Registers`, `Botao`, `main`   |
| 16  | [Threads: `Arc` e `Mutex`](#16-threads-arc-e-mutex)           | APU                            |
| 17  | [`macro_rules!`](#17-macro_rules)                             | Pares de registradores         |
| 18  | [Testes e depuração](#18-testes-e-depuração)                  | Todos os checkpoints           |
| 19  | [Performance](#19-performance)                                | Rodar a 60 fps                 |
| 20  | [Erros do compilador, traduzidos](#20-erros-do-compilador-traduzidos) | Quando travar          |
| 21  | [Cheatsheet](#21-cheatsheet)                                  | Consulta rápida                |

---

## 1. Cargo e o ciclo de trabalho

O `cargo` é compilador, gerenciador de dependências, test runner e build system
num comando só.

```bash
cargo check                 # só checa tipos — 5x mais rápido, use o tempo todo
cargo build                 # compila em debug (target/debug/gb)
cargo run -- tetris.gb      # compila e roda; tudo depois de `--` vai pro programa
cargo run --release -- tetris.gb   # otimizado; use quando medir velocidade
cargo test                  # roda os #[test]
cargo test half_carry       # roda só os testes cujo nome contém "half_carry"
cargo fmt                   # formata tudo (não discuta com ele)
cargo clippy                # lint: pega bugo de verdade, não só estilo
```

O `--` em `cargo run -- tetris.gb` separa os argumentos do cargo dos argumentos do
seu programa. Sem ele, o cargo tenta interpretar `tetris.gb` como opção dele.

### `Cargo.toml`

```toml
[package]
name = "gb"
version = "0.1.0"
edition = "2024"

[dependencies]
minifb = "0.27"   # janela + framebuffer + teclado

# Sem isto, o emulador roda a 5 fps em modo debug.
[profile.dev]
opt-level = 1

[profile.dev.package."*"]
opt-level = 3
```

Aquele bloco `[profile.dev]` é específico deste projeto e vale ouro: em debug
puro, o Rust não otimiza nada e um emulador — que executa milhões de instruções
por segundo — fica injogável. `opt-level = 1` no seu código mantém os panics de
overflow e os asserts (que você quer) e devolve a velocidade. `opt-level = 3` nas
dependências otimiza `minifb`/`cpal` ao máximo, já que você não vai depurar dentro
deles.

`"0.27"` significa "0.27.x, qualquer patch" — o `Cargo.lock` fixa a versão exata
que você está usando. Commite o `Cargo.lock` em projetos binários como este.

---

## 2. Inteiros e o `as`

Um emulador é essencialmente aritmética de inteiros com largura fixa. Escolher o
tipo errado é o bug número um.

| Tipo    | Largura  | Uso no emulador                                          |
| ------- | -------- | -------------------------------------------------------- |
| `u8`    | 8 bits   | Registradores A/B/C/D/E/H/L/F, todo byte de memória, opcode |
| `u16`   | 16 bits  | Endereços, `PC`, `SP`, pares `BC`/`DE`/`HL`               |
| `u32`   | 32 bits  | Contadores de ciclos, pixels ARGB do framebuffer          |
| `usize` | 64 bits* | **Só** para indexar arrays e slices                       |
| `i8`    | 8 bits   | O deslocamento com sinal do `JR` e do `ADD SP, e8`        |
| `f32`   | 32 bits  | Amostras de áudio                                         |

\* No seu Mac. `usize` tem o tamanho de um ponteiro da máquina.

**Regra prática:** o valor é um dado do Game Boy? `u8`/`u16`. É um endereço de
memória do Game Boy? `u16`. Vai entrar dentro de `[]`? `usize`.

### Conversão: `as`

Rust **não** converte inteiros implicitamente. `u8 + u16` não compila. Você
converte com `as`, e precisa saber exatamente o que `as` faz:

```rust
let b: u8 = 0xAB;

b as u16        // 0x00AB — alarga com zeros
b as usize      // 0x00000000000000AB — idem

let w: u16 = 0x1234;
w as u8         // 0x34 — TRUNCA, fica só o byte de baixo. Sem aviso.

let n: u8 = 0xFF;
n as i8         // -1 — reinterpreta os mesmos bits com sinal

let d: i8 = -2;
d as u16        // 0xFFFE — estende o SINAL e depois reinterpreta
```

Essas quatro linhas resolvem quase tudo no emulador:

```rust
// Montar um par de 16 bits a partir de dois registradores de 8:
((self.h as u16) << 8) | self.l as u16

// Quebrar de volta:
self.h = (v >> 8) as u8;   // byte alto
self.l = v as u8;          // byte baixo — o `as u8` trunca de graça

// Indexar a WRAM (addr é u16, o índice tem de ser usize):
self.wram[addr as usize - 0xC000]

// JR e8: salto relativo com sinal
let off = self.fetch8(bus) as i8;              // byte -> deslocamento com sinal
self.regs.pc = self.regs.pc.wrapping_add(off as u16);  // i8 -> u16 estende o sinal
```

Essa última linha é a que todo mundo erra. `off as u16` num `-2` dá `0xFFFE`, e
`pc.wrapping_add(0xFFFE)` é exatamente `pc - 2` em aritmética de 16 bits. Se você
escrever `off as u16` sem passar por `i8` primeiro, saltos para trás quebram e o
jogo trava num loop.

**Cuidado com a ordem: converta primeiro, opere depois.** A operação acontece no
tipo dos operandos, não no tipo do resultado.

```rust
(self.h as u16) << 8      // certo
(self.h << 8) as u16      // nem compila: deslocar um u8 por 8 é shift overflow

a as u16 + v as u16 > 0xFF   // certo: detecta o carry
(a + v) as u16 > 0xFF        // nunca é verdade: a soma já deu a volta em u8
```

A segunda dupla é pior que a primeira, porque compila e mente calado: `a + v`
soma em `u8`, perde o carry, e só depois alarga. O compilador só te salva do
caso do shift.

### Literais

```rust
0xFF          // hex — use para bytes e endereços
0b1000_0000   // binário — use para máscaras de bit
70_224        // decimal com separador
0xFFu8        // com sufixo de tipo, quando o compilador não adivinha
```

Os `_` são só para os seus olhos; o compilador ignora.

---

## 3. Aritmética que não entra em pânico

Em Rust, `255u8 + 1` **derruba o programa** em modo debug (`attempt to add with
overflow`) e silenciosamente dá a volta em release. Nenhum dos dois é o que o
SM83 faz: ele sempre dá a volta, e você precisa saber *que* deu.

Por isso, **toda** aritmética do emulador usa métodos explícitos:

```rust
a.wrapping_add(v)       // dá a volta: 255u8.wrapping_add(1) == 0
a.wrapping_sub(v)       // 0u8.wrapping_sub(1) == 255
a.overflowing_add(v)    // (resultado, deu_overflow: bool)
a.checked_add(v)        // Option: None se estourar
a.saturating_add(v)     // trava no limite: 255u8.saturating_add(10) == 255
```

No emulador:

```rust
pub fn add(&mut self, v: u8) {
    let a = self.regs.a;
    let r = a.wrapping_add(v);                                 // nunca entra em pânico
    self.regs.set_flag(FLAG_Z, r == 0);
    self.regs.set_flag(FLAG_N, false);
    self.regs.set_flag(FLAG_H, (a & 0xF) + (v & 0xF) > 0xF);   // soma em u8 cabe: 0xF+0xF=0x1E
    self.regs.set_flag(FLAG_C, a as u16 + v as u16 > 0xFF);    // alarga pra detectar o carry
    self.regs.a = r;
}
```

Repare nas duas técnicas de detecção de carry:

- **Half-carry:** mascara os nibbles baixos e soma. `0xF + 0xF = 0x1E` cabe num
  `u8`, então não estoura.
- **Carry:** converte os dois para `u16` e compara com `0xFF`. É mais legível que
  `overflowing_add` e gera o mesmo código.

`self.regs.pc = self.regs.pc.wrapping_add(1)` — o `PC` também dá a volta. `SP`
também. Se você vir um panic de overflow rodando um jogo, faltou um `wrapping_`
em algum lugar; o backtrace aponta a linha exata.

> **Por que não desligar a checagem?** Porque o panic é seu amigo: em `opt-level = 1`
> ele continua ligado e cada panic é um bug de emulação que você ainda não conhece.

---

## 4. Bits

```rust
a & b     // AND        — mascarar, testar
a | b     // OR         — ligar bits
a ^ b     // XOR        — inverter bits específicos
!a        // NOT        — em inteiros inverte os bits; em bool é "não"
a << n    // shift à esquerda  (multiplica por 2^n)
a >> n    // shift à direita
a.rotate_left(n) / a.rotate_right(n)   // rotação de verdade, o bit volta pelo outro lado
```

Os idiomas que você vai repetir mil vezes:

```rust
const FLAG_Z: u8 = 0b1000_0000;

v & FLAG_Z != 0          // o bit está ligado?
v |= FLAG_Z;             // ligar
v &= !FLAG_Z;            // desligar (NOT da máscara, depois AND)
v ^= FLAG_Z;             // inverter

v & 0x0F                 // nibble baixo
v >> 4                   // nibble alto
(v >> bit) & 1           // extrair um bit específico como 0 ou 1
v & 0xF0                 // zerar o nibble baixo (exatamente o que o registrador F faz)

(hi as u16) << 8 | lo as u16      // juntar dois bytes
```

Do emulador:

```rust
#[inline]
pub fn set_flag(&mut self, f: u8, ligada: bool) {
    if ligada { self.f |= f } else { self.f &= !f }
}

// Duas linhas de tile da VRAM viram um índice de cor de 2 bits por pixel:
let lo = (b0 >> (7 - x)) & 1;
let hi = (b1 >> (7 - x)) & 1;
let cor = (hi << 1) | lo;
```

### Três armadilhas

**1. Deslocar mais que a largura do tipo é erro, não zero.** `1u8 << 8` nem
compila (o compilador detecta com literal); com deslocamento variável, entra em
pânico em debug. Se o deslocamento vem de um cálculo, garanta que fica em faixa —
é comum ao decodificar `BIT n, r` do conjunto CB.

**2. `>>` em `u8` é lógico (entra zero); em `i8` é aritmético (repete o sinal).**
É assim que se implementa o `SRA` do conjunto CB:

```rust
let r = ((v as i8) >> 1) as u8;    // SRA: preserva o bit 7
let r = v >> 1;                    // SRL: entra 0
```

**3. `bool as u8` dá 0 ou 1.** Idioma útil e usado direto na ALU:

```rust
let c = self.regs.flag(FLAG_C) as u8;   // o carry como 0 ou 1, pra somar no ADC
```

---

## 5. Variáveis, `mut`, `const`

```rust
let x = 5;              // imutável por padrão
let mut y = 5;          // mutável
y += 1;

let x = x as u16;       // shadowing: nome reaproveitado, variável nova
```

Shadowing é idiomático e aparece muito ao converter tipos. Não é atribuição: é
uma variável nova, que pode até ter outro tipo.

```rust
const CICLOS_POR_FRAME: u32 = 70_224;
const PALETA_DMG: [u32; 4] = [0x9BBC0F, 0x8BAC0F, 0x306230, 0x0F380F];
```

`const` precisa de anotação de tipo, é `SCREAMING_SNAKE_CASE` e é inlined em cada
uso — custo zero. Use para tudo que é constante do hardware: máscaras de flag,
endereços de registradores, ciclos por frame, a paleta.

`static` também existe, mas você não vai precisar dele aqui.

**Anotar tipo:** só quando o compilador não deduz, ou quando a intenção importa.

```rust
let mut ciclos = 0u32;              // sufixo
let mut ciclos: u32 = 0;            // ou anotação — mesma coisa
let mut visiveis: Vec<Sprite> = Vec::with_capacity(10);
```

---

## 6. Funções e expressões

```rust
fn soma(a: u8, b: u8) -> u8 {
    a.wrapping_add(b)      // sem ponto e vírgula = é o valor de retorno
}
```

A última expressão sem `;` é o retorno. `return` existe para saídas antecipadas.
Tipos dos parâmetros e do retorno são sempre obrigatórios.

**Quase tudo em Rust é expressão** e devolve valor — `if`, `match`, blocos:

```rust
let ram_bytes = match rom[0x0149] {
    0x02 => 8 * 1024,
    0x03 => 32 * 1024,
    _ => 0,
};

let r = if ligada { v | f } else { v & !f };

let cor = {
    let lo = (b0 >> (7 - x)) & 1;
    let hi = (b1 >> (7 - x)) & 1;
    (hi << 1) | lo          // o bloco vale isto
};
```

Função sem `->` devolve `()`, o "unit" — o `void` do Rust.

---

## 7. `struct` e `impl`

O emulador inteiro é um punhado de structs com estado mutável.

```rust
pub struct Cartridge {
    rom: Vec<u8>,            // privado: só este módulo vê
    ram: Vec<u8>,
    pub titulo: String,      // público
    tipo: u8,
    rom_bank: usize,
    ram_ligada: bool,
}
```

Campos são privados por padrão. `pub` expõe. `rom` fica privado porque ninguém de
fora deve mexer no vetor direto — o acesso passa por `read`/`write`, que aplicam o
banking.

### `impl`: os métodos

```rust
impl Cartridge {
    // Sem `self` = função associada. É o construtor (Rust não tem `new` mágico).
    pub fn carregar(caminho: &Path) -> std::io::Result<Self> {
        // ...
        Ok(Self { rom, ram: vec![0; ram_bytes], titulo, tipo, rom_bank: 1, ram_ligada: false })
    }

    // &self = empresta pra ler. Pode haver muitos ao mesmo tempo.
    pub fn read(&self, addr: u16) -> u8 { /* ... */ }

    // &mut self = empresta pra escrever. Só pode existir um, e mais nenhum &self.
    pub fn write(&mut self, addr: u16, valor: u8) { /* ... */ }

    // self por valor = consome. Raro aqui; usado quando o objeto vira outra coisa.
    pub fn em_pedacos(self) -> (Vec<u8>, Vec<u8>) { (self.rom, self.ram) }
}
```

`Self` (maiúsculo) é açúcar para o tipo; `self` (minúsculo) é a instância.

**Escolher entre `&self` e `&mut self` é 90% do borrow checker.** Peça `&mut`
só quando realmente escrever. `Bus::read` é `&self` porque só lê — e é por isso
que o `dma_oam` (que lê *e* escreve) dá trabalho; veja a seção 11.

### Construir instâncias

```rust
Self {
    rom,                  // atalho: campo `rom` = variável `rom` de mesmo nome
    ram: vec![0; ram_bytes],
    rom_bank: 1,
    ..Default::default()  // preenche o resto com o padrão
}

// Sintaxe de atualização, usada no main.rs com as opções da janela:
WindowOptions { scale: minifb::Scale::X1, ..WindowOptions::default() }
```

### Padrão do projeto

Cada periférico é uma struct com um construtor `novo()`, um `step(ciclos)` e
`read`/`write` de registradores. O `Bus` possui todos eles e é dono da memória:

```rust
pub struct Bus {
    pub cart: Cartridge,
    pub ppu: Ppu,
    pub timer: Timer,
    pub joypad: Joypad,
    pub apu: Apu,
    wram: [u8; 0x2000],
    hram: [u8; 0x7F],
    pub iflag: u8,
    ie: u8,
    pub serial: String,
}
```

Não há ponteiros, nem `Rc`, nem grafo de objetos: uma árvore de ownership, em que
o `Bus` é dono de tudo e a `Cpu` recebe `&mut Bus` a cada instrução. É por isso
que este emulador não precisa de `unsafe` nem de contagem de referências.

---

## 8. `enum` e `match`

### `enum`

```rust
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Botao { Direita, Esquerda, Cima, Baixo, A, B, Select, Start }

pub enum Mbc { Nenhum, Mbc1, Mbc3, Mbc5 }
```

Enums do Rust também carregam dados (`Option`, `Result` são enums), mas neste
projeto eles são só conjuntos fechados de nomes — que é exatamente o que evita o
`if botao == 3` incompreensível.

### `match`

O `match` é a ferramenta central do emulador: decodifica opcodes e desenha o mapa
de memória. Ele é **exaustivo** — se você esquecer um caso, não compila. Isso é
uma vantagem enorme num decoder de 256 opcodes.

```rust
pub fn read(&self, addr: u16) -> u8 {
    match addr {
        0x0000..=0x7FFF => self.cart.read(addr),
        0x8000..=0x9FFF => self.ppu.read_vram(addr),
        0xC000..=0xDFFF => self.wram[addr as usize - 0xC000],
        0xE000..=0xFDFF => self.wram[addr as usize - 0xE000],   // echo RAM
        0xFEA0..=0xFEFF => 0xFF,                                // zona proibida
        0xFF00          => self.joypad.read(),
        0xFF04..=0xFF07 => self.timer.read(addr),
        0xFFFF          => self.ie,
        _               => 0xFF,                                // o resto
    }
}
```

Padrões que você vai usar:

```rust
0x40..=0x7F  => ...          // faixa inclusiva (a forma canônica de mapa de memória)
0x00 | 0x10  => ...          // alternativas
_            => ...          // curinga: qualquer coisa
x if x > 0x80 => ...         // guard: condição extra
(a, b)       => ...          // tupla, para decodificar dois valores de uma vez
```

**A ordem importa.** O primeiro braço que casa vence. No `write` do bus,
`0xFF46 => self.dma_oam(v)` aparece *antes* de `0xFF40..=0xFF4B => ...` justamente
porque `0xFF46` cai dentro daquela faixa e o caso especial precisa ganhar.

Braço que não faz nada precisa de corpo vazio:

```rust
0xFEA0..=0xFEFF => {}        // ignorar escrita, explicitamente
```

### `if let` e `let else`

Quando só um caso interessa, `match` é verborrágico:

```rust
if let Ok(dados) = std::fs::read(&self.caminho_save) {
    self.ram.copy_from_slice(&dados);
}

if let Some(sobra) = duracao_frame.checked_sub(inicio.elapsed()) {
    std::thread::sleep(sobra);
}
```

E para sair cedo quando *falta* o valor:

```rust
let Some(caminho) = std::env::args().nth(1) else {
    eprintln!("uso: gb <rom.gb>");
    return;
};
// daqui pra baixo, `caminho` existe
```

---

## 9. Arrays, `Vec` e slices

| Forma      | Sintaxe            | Quando                                         |
| ---------- | ------------------ | ---------------------------------------------- |
| Array      | `[u8; 0x2000]`     | Tamanho fixo conhecido em compilação: WRAM, HRAM, OAM, VRAM |
| `Vec<T>`   | `Vec<u8>`          | Tamanho só conhecido em execução: ROM, RAM externa, framebuffer |
| Slice      | `&[u8]`, `&mut [u8]` | Emprestar uma parte sem copiar               |

```rust
wram: [0; 0x2000],                      // array zerado, no stack/struct
let mut rom: Vec<u8> = vec![0; 32768];  // vec! zera um vetor no heap
let rom = std::fs::read(caminho)?;      // Vec<u8> vindo do disco

let mut v: Vec<Sprite> = Vec::with_capacity(10);  // reserva espaço, evita realocar
v.push(s);
v.len();  v.is_empty();  v.clear();
```

### Indexar

```rust
self.wram[addr as usize - 0xC000]          // pânico se sair da faixa
self.wram[addr as usize - 0xC000] = v;

*self.rom.get(off).unwrap_or(&0xFF)        // sem pânico: fora da faixa vira 0xFF
```

Essa última linha merece atenção porque aparece no `Cartridge::read` e junta três
coisas: `get` devolve `Option<&u8>`; `unwrap_or(&0xFF)` escolhe um `&u8` padrão; o
`*` na frente desreferencia para `u8`. É exatamente o comportamento do hardware —
ler um banco que não existe devolve `0xFF`, não trava o console.

Regra do projeto: **indexação direta onde o `match` já garantiu a faixa** (o bus),
**`get`/`unwrap_or` onde o cálculo pode estourar** (banking do MBC).

### Fatiar

```rust
&rom[0x0134..=0x0143]        // faixa inclusiva — os 16 bytes do título
&rom[0x0100..0x0104]         // exclusiva no fim
&buffer[..]                  // o vetor inteiro como slice
```

Uma função que só lê bytes deve receber `&[u8]`, não `&Vec<u8>`: aceita array,
`Vec` e fatia, sem copiar nada.

```rust
fn checksum(bytes: &[u8]) -> u8 { /* ... */ }

checksum(&rom);                 // Vec<u8> vira &[u8] sozinho
checksum(&self.wram);           // array também
checksum(&rom[0x134..=0x14C]);  // fatia
```

### Copiar em bloco

```rust
self.ram.copy_from_slice(&dados);     // tamanhos TÊM de bater, senão pânico
self.ram[..n].copy_from_slice(&dados[..n]);
```

---

## 10. `Option` e `Result`

Rust não tem `null` nem exceções. Ausência e erro são valores.

```rust
enum Option<T> { Some(T), None }
enum Result<T, E> { Ok(T), Err(E) }
```

### Consumir

```rust
let x = op.unwrap();                 // pega o valor, entra em pânico se não tiver
let x = op.expect("mensagem");       // igual, com mensagem sua — prefira este
let x = op.unwrap_or(0xFF);          // valor padrão
let x = op.unwrap_or_else(|| calc()); // padrão calculado sob demanda
let x = res.ok();                    // Result -> Option, descarta o erro
let x = op.ok_or("faltou o caminho")?; // Option -> Result, e propaga
```

No emulador, `unwrap`/`expect` é aceitável para *invariantes do programa* ("a
janela tem de abrir") e inaceitável para *dados do usuário* ("a ROM pode não
existir"). Compare:

```rust
.expect("não consegui abrir a janela");   // ok: se falhou, o programa não faz sentido
let rom = std::fs::read(caminho)?;        // ok: caminho errado é erro do usuário, propaga
```

### O operador `?`

`?` é "se deu erro, retorna o erro daqui; senão, me dá o valor".

```rust
pub fn carregar(caminho: &Path) -> std::io::Result<Self> {
    let rom = std::fs::read(caminho)?;    // Err -> sai da função com esse Err
    // ...
    Ok(Self { rom, /* ... */ })           // o Ok final é explícito
}
```

`std::io::Result<T>` é só um apelido para `Result<T, std::io::Error>`.

### `Box<dyn Error>` no `main`

A `main` pode devolver `Result`, e aí o `?` funciona nela também:

```rust
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let caminho = std::env::args().nth(1).ok_or("uso: gb <rom.gb>")?;
    let cart = Cartridge::carregar(std::path::Path::new(&caminho))?;
    let mut window = Window::new(/* ... */)?;
    // ...
    Ok(())
}
```

`Box<dyn Error>` é a caixa-preta de erros: engole `io::Error`, erro do `minifb`,
`&str` — qualquer coisa que implemente `Error`. Cada `?` converte sozinho. Para um
emulador pessoal isso basta; bibliotecas sérias definem um enum de erro próprio.

Se a `main` retornar `Err`, o Rust imprime o erro com `Debug` e sai com código 1.

---

## 11. Ownership e borrow checker

A parte que assusta. Em um emulador, felizmente, ela se resume a três regras e
três situações concretas.

**As regras:**

1. Todo valor tem exatamente um dono.
2. Você pode ter **muitos** `&T` (leitura) **ou** **um** `&mut T` (escrita).
   Nunca os dois ao mesmo tempo.
3. Empréstimo não pode sobreviver ao dono.

Tipos `Copy` (todos os inteiros, `bool`, `char`, arrays de `Copy`, structs que
derivam `Copy`) escapam da regra 1: eles são copiados em vez de movidos. É por
isso que você passa `u8` e `u16` à vontade e nunca pensa nisso.

### Situação 1: `Cpu` e `Bus` separados

```rust
let mut bus = Bus::novo(cart);
let mut cpu = Cpu::nova();

let c = cpu.step(&mut bus);     // a CPU pega o bus emprestado por uma instrução
bus.tick(c);                    // devolveu; agora o bus se resolve sozinho
```

A CPU **não** é dona do bus. Ela recebe `&mut Bus` em cada `step` e devolve no fim.
É por isso que a assinatura é `fn step(&mut self, bus: &mut Bus) -> u32` — dois
empréstimos mutáveis de coisas *diferentes*, o que é perfeitamente legal.

Se você tivesse colocado o `Bus` dentro da `Cpu` (ou vice-versa), toda leitura de
memória viraria uma briga com o borrow checker. **A arquitetura do emulador é do
jeito que é por causa dessa regra.**

### Situação 2: campos diferentes da mesma struct

Isto compila:

```rust
pub fn tick(&mut self, ciclos: u32) {
    self.timer.step(ciclos, &mut self.iflag);   // &mut self.timer + &mut self.iflag
    self.ppu.step(ciclos, &mut self.iflag);
    self.apu.step(ciclos);
}
```

O compilador enxerga que `self.timer` e `self.iflag` são campos **distintos** e
permite emprestar os dois ao mesmo tempo. Isso se chama *split borrow* e só
funciona com acesso direto a campo — se você trocar `self.iflag` por um método
`self.pedir_interrupcao()`, aí sim ele reclama, porque o método empresta `self`
inteiro.

### Situação 3: um empréstimo mutável vivo enquanto você lê

Este é o E0502 que você vai encontrar de verdade. O padrão: um `&mut` de um campo
continua vivo enquanto você chama um método `&self`.

```rust
// NÃO COMPILA — E0502
for px in self.ppu.framebuffer.iter_mut() {
    *px = self.paleta(*px);        // `self.ppu` já está emprestado mutável pelo iterador
}

// NÃO COMPILA — E0502
let ppu = &mut self.ppu;           // o alias mantém `*self` emprestado
ppu.lcdc = self.read(0xFF40);      // e aqui você precisa de `&self`
```

O iterador de `iter_mut()` segura o empréstimo mutável durante **todo** o laço, e
`self.paleta()` quer emprestar `*self` inteiro. Os dois não cabem juntos.

As duas saídas, ambas de uma linha:

```rust
// 1. Calcule antes, com o empréstimo ainda não aberto.
let p = self.paleta_atual();                      // termina o empréstimo aqui
for px in self.ppu.framebuffer.iter_mut() {
    *px = p[*px as usize];
}

// 2. Ou empreste só os campos que precisa (split borrow da situação 2).
let (ppu, cart) = (&mut self.ppu, &self.cart);
```

**Guarde o padrão:** leia para uma variável local, deixe o empréstimo morrer,
depois escreva. É a saída de quase todo E0502 neste projeto.

### O que *não* é problema (mas parece)

Isto compila, apesar de ler e escrever `self` na mesma expressão:

```rust
self.ppu.write_oam(0xFE00 + i, self.read(base + i));
self.ppu.lcdc = self.read(0xFF40);
```

O compilador usa *two-phase borrows*: o empréstimo mutável do receptor fica
"reservado" enquanto os argumentos são avaliados e só vira exclusivo na hora da
chamada. Como `self.read(...)` termina antes disso, não há conflito.

Ainda assim, o `dma_oam` do capítulo 3 escreve em duas linhas:

```rust
let b = self.read(base + i);
self.ppu.write_oam(0xFE00 + i, b);
```

Não por obrigação do compilador — por legibilidade, e porque a versão de duas
linhas continua compilando quando o corpo crescer (ficar um `if`, virar um laço,
passar a precisar de `&mut self` na leitura). Two-phase borrow resolve o caso
simples; não conte com ele para te salvar do caso complicado.

### Move vs empréstimo

```rust
let bus = Bus::novo(cart);   // `cart` foi MOVIDO para dentro do bus; não use mais
```

Depois dessa linha, usar `cart` é erro E0382 ("value moved"). `Cartridge` contém
`Vec`s, não é `Copy`. Se precisar mesmo do valor em dois lugares, `.clone()` —
mas no emulador isso quase nunca é a resposta certa; geralmente é sinal de que o
dono devia ser outro.

---

## 12. Módulos

Um arquivo `.rs` é um módulo. Uma pasta com `mod.rs` também.

```
src/
├── main.rs        ← crate raiz (binário)
├── bus.rs         ← módulo `bus`
├── cartridge.rs   ← módulo `cartridge`
├── ppu.rs
├── timer.rs
├── joypad.rs
├── apu.rs
└── cpu/
    ├── mod.rs        ← módulo `cpu`
    ├── alu.rs        ← módulo `cpu::alu`
    └── registers.rs  ← módulo `cpu::registers`
```

Declarar (no `main.rs`) e importar:

```rust
mod apu; mod bus; mod cartridge; mod cpu; mod joypad; mod ppu; mod timer;

use bus::Bus;
use cartridge::Cartridge;
use minifb::{Key, Window, WindowOptions};
use ppu::{ALTURA, LARGURA};
use std::time::{Duration, Instant};
```

Um módulo só existe se alguém o declarar com `mod`. Criar `src/ppu.rs` e esquecer
o `mod ppu;` no `main.rs` faz o arquivo ser ignorado — o compilador nem olha para
ele. É a confusão nº 1 de quem vem de outras linguagens.

Dentro do `cpu/mod.rs`:

```rust
mod alu;             // privado: `alu` só é visto de dentro de `cpu`
pub mod registers;   // público: o resto do crate pode usar `cpu::registers`
```

Caminhos:

```rust
use super::registers::*;   // super = módulo pai
use crate::bus::Bus;       // crate = raiz do projeto
use self::alu::*;          // self = este módulo
```

O `impl` de um tipo pode ficar em outro arquivo, desde que dentro do mesmo crate.
É assim que a ALU vive separada:

```rust
// src/cpu/alu.rs
use super::registers::*;

impl super::Cpu {          // continua implementando a Cpu declarada no mod.rs
    pub fn add(&mut self, v: u8) { /* ... */ }
}
```

Isso deixa você quebrar as centenas de métodos da CPU em arquivos temáticos sem
inventar tipos novos.

### Visibilidade

```rust
pub fn   // público para quem puder ver o módulo
fn       // privado ao módulo (e aos filhos dele)
pub(crate) fn   // público dentro do projeto, invisível de fora
```

Regra prática aqui: `pub` no que o bus/main precisa chamar, privado no resto. Não
tem biblioteca publicada, então não gaste tempo afinando isso.

---

## 13. Iteradores e closures

Você usa uma fração pequena dos iteradores, mas essa fração aparece em pontos
quentes.

```rust
for i in 0..0xA0u16 { }        // 0 até 0x9F
for i in 0..=255 { }           // inclusive
for b in bytes { }             // consome
for b in bytes.iter() { }      // empresta, `b` é &u8
for b in bytes.iter_mut() { }  // empresta mutável, `b` é &mut u8
```

Os três combinadores que o emulador usa:

```rust
// enumerate: índice + valor
for (i, &tom) in bus.ppu.framebuffer.iter().enumerate() {
    pixels[i] = PALETA_DMG[tom as usize];
}

// zip: dois de uma vez (o blit do frame)
for (px, &tom) in pixels.iter_mut().zip(bus.ppu.framebuffer.iter()) {
    *px = PALETA_DMG[tom as usize];
}

// rev: de trás para a frente (prioridade de sprites)
for s in visiveis.iter().rev() { /* ... */ }
```

E a cadeia que extrai o título do cartucho, que vale dissecar:

```rust
let titulo = rom[0x0134..=0x0143]     // fatia de 16 bytes
    .iter()                            // Iterator<Item = &u8>
    .take_while(|&&b| b != 0)          // para no primeiro byte nulo
    .map(|&b| b as char)               // &u8 -> char
    .collect::<String>()               // junta numa String
    .trim()                            // tira espaços das pontas
    .to_string();                      // &str -> String
```

### Closures

Closure é função anônima: `|args| corpo`.

```rust
|&&b| b != 0          // recebe &&u8, desestrutura os dois níveis, `b` é u8
|&b| b as char        // recebe &u8, `b` é u8
|e| eprintln!("erro de áudio: {e}")
move |saida: &mut [f32], _| { /* ... */ }   // `move`: toma posse do que captura
```

Aquele `|&&b|` confunde todo mundo. É simples: `.iter()` de uma slice de `u8` dá
`&u8`; `take_while` passa uma referência ao item, então chega `&&u8`; o padrão
`&&b` desfaz os dois níveis e te dá o `u8`. Alternativa igualmente válida:
`.take_while(|b| **b != 0)`.

O `move` importa quando a closure vai para outra thread (o callback do áudio, na
seção 16): sem ele, a closure tentaria emprestar variáveis locais que morrem
quando a função retorna.

### Quando não usar iterador

Nos laços de pixel da PPU, índice direto costuma ser mais claro:

```rust
for x in 0..160usize {
    let cor = /* ... */;
    self.framebuffer[linha * 160 + x] = cor;
}
```

Iterador não é mais rápido nem mais lento aqui — os dois compilam para a mesma
coisa em release. Escolha o que lê melhor.

---

## 14. Strings e formatação

Dois tipos, e a diferença importa:

- `String` — dona, no heap, cresce. Use para guardar.
- `&str` — emprestada, tamanho fixo. Use para passar por parâmetro.

```rust
pub titulo: String,              // o cartucho é dono do título
fn log(msg: &str) { }            // só lê, aceita String e literal
log(&self.titulo);               // String vira &str sozinha
"CPU_INSTRS".to_string()         // &str -> String
String::new()                    // vazia
self.serial.push(v as char);     // acrescenta um char
self.serial.clear();             // esvazia, mantém a capacidade
```

### Formatação

```rust
println!("Título: {titulo}");                   // captura a variável pelo nome
println!("Tipo:   ${tipo:02X}");                // hex maiúsculo, 2 dígitos, com zero
println!("ROM:    {} KiB", rom.len() / 1024);   // posicional
print!("{}", bus.serial);                       // sem quebra de linha
eprintln!("erro: {e}");                         // vai para stderr
let s = format!("gb — {}", bus.cart.titulo);    // devolve String em vez de imprimir
```

Os especificadores que você vai usar o tempo todo depurando:

```rust
{:02X}    // FF   — hex maiúsculo, 2 dígitos
{:04X}    // 00FF — endereços de 16 bits
{:08b}    // 10101010 — binário, 8 dígitos (ótimo pra flags)
{:?}      // Debug — structs e enums que derivam Debug
{:#?}     // Debug bonito, multilinha
```

Um log de rastreio de CPU sai assim:

```rust
println!("{:04X}: {:02X}  A={:02X} F={:08b} SP={:04X}",
         pc, opcode, self.regs.a, self.regs.f, self.regs.sp);
```

`print!` bufferiza; se estiver depurando um travamento e a saída sumir, force:

```rust
use std::io::Write;
std::io::stdout().flush().ok();
```

---

## 15. Derives e traits

Trait é interface. Você quase não vai escrever traits neste projeto — vai *derivar*
as da biblioteca padrão.

```rust
#[derive(Default, Clone, Copy, Debug)]
pub struct Registers { /* ... */ }
```

| Derive        | O que ganha                                                     |
| ------------- | --------------------------------------------------------------- |
| `Debug`       | imprimir com `{:?}` — ponha em tudo, custa nada                  |
| `Clone`       | `.clone()` explícito                                             |
| `Copy`        | copiado em vez de movido (exige `Clone`; só para structs pequenas de campos `Copy`) |
| `Default`     | `Registers::default()` com tudo zerado                           |
| `PartialEq`   | comparar com `==` — necessário em `assert_eq!`                   |

`Copy` em `Registers` é deliberado: permite `let antes = cpu.regs;` para tirar um
retrato dos registradores num teste sem se preocupar com move. Não coloque `Copy`
em nada que tenha `Vec` ou `String` — nem compila.

### Traits que aparecem de relance

```rust
Box<dyn std::error::Error>   // "algum tipo que implementa Error" — seção 10
```

`dyn` é despacho dinâmico (vtable, como método virtual em C++). É a única vez que
ele aparece no projeto.

### `Drop`: o detalhe do áudio

Quando um valor sai de escopo, Rust chama `Drop` e libera tudo — sem GC e sem
`free`. Isso causa uma pegadinha real no capítulo 10:

```rust
let _stream = apu::iniciar_audio(bus.apu.buffer.clone());
```

Se você escrever `let _ = apu::iniciar_audio(...)`, a stream é destruída **na
mesma hora** e o áudio nunca toca, sem nenhum erro. `_` sozinho descarta
imediatamente; `_stream` é um nome de verdade (só com aviso de "não usado"
silenciado) e mantém o valor vivo até o fim da `main`.

---

## 16. Threads: `Arc` e `Mutex`

O único lugar com concorrência é o áudio: o `cpal` chama seu callback de outra
thread, enquanto o emulador produz amostras na thread principal.

```rust
pub buffer: std::sync::Arc<std::sync::Mutex<std::collections::VecDeque<f32>>>,
```

Lendo de dentro para fora:

- `VecDeque<f32>` — fila de amostras: produz no fim, consome do começo.
- `Mutex<...>` — só uma thread por vez acessa o conteúdo.
- `Arc<...>` — contagem de referências atômica: **vários donos**, entre threads.

`Arc::clone` (ou `.clone()`) não copia a fila; só incrementa o contador e devolve
outro punho para o mesmo dado:

```rust
let _stream = apu::iniciar_audio(bus.apu.buffer.clone());   // o APU e a stream apontam pro mesmo buffer
```

Usar:

```rust
let mut b = buffer.lock().unwrap();     // trava; devolve MutexGuard
b.push_back(amostra);                   // usa como se fosse o VecDeque
// destrava sozinho quando `b` sai de escopo (Drop de novo)
```

O `.unwrap()` no `lock()` trata o caso de outra thread ter entrado em pânico
segurando o mutex. Num emulador, deixar entrar em pânico é a resposta certa.

**Segure o lock o mínimo possível.** No callback de áudio você tem microssegundos:
trave, mova as amostras, solte. Nunca faça I/O nem emulação com o lock na mão.

```rust
move |saida: &mut [f32], _| {
    let mut b = buffer.lock().unwrap();
    for amostra in saida.iter_mut() {
        *amostra = b.pop_front().unwrap_or(0.0);   // sem dados? silêncio
    }
}
```

O `move` faz a closure tomar posse do `Arc` clonado — obrigatório, porque ela vai
viver em outra thread por tempo indeterminado. O compilador te obriga a acertar
isso: é literalmente impossível compartilhar dado mutável entre threads sem
sincronização em Rust seguro.

---

## 17. `macro_rules!`

Macro por padrões: gera código repetitivo em tempo de compilação. Aparece uma vez
no projeto, para os três pares de registradores idênticos:

```rust
macro_rules! par {
    ($get:ident, $set:ident, $hi:ident, $lo:ident) => {
        #[inline]
        pub fn $get(&self) -> u16 {
            ((self.$hi as u16) << 8) | self.$lo as u16
        }
        #[inline]
        pub fn $set(&mut self, v: u16) {
            self.$hi = (v >> 8) as u8;
            self.$lo = v as u8;
        }
    };
}

impl Registers {
    par!(bc, set_bc, b, c);
    par!(de, set_de, d, e);
    par!(hl, set_hl, h, l);
    // AF é escrito à mão: o nibble baixo de F é sempre zero.
}
```

O que você precisa saber:

- `$nome:ident` captura um identificador. Outros fragmentos úteis: `:expr`, `:ty`,
  `:literal`, `:tt`.
- A macro precisa ser **definida antes do uso** no arquivo (não é como função).
- Use só quando o padrão é literalmente idêntico 3+ vezes. `AF` ficou de fora
  justamente porque tem uma regra própria — forçá-la na macro seria pior.

Não invente macro para o decoder de opcodes na primeira versão. Escreva o `match`
gigante à mão: ele é chato, mas é depurável, e o compilador te avisa do que falta.

---

## 18. Testes e depuração

### Testes no mesmo arquivo

```rust
#[cfg(test)]          // só compila em `cargo test`
mod testes {
    use super::*;     // traz tudo do módulo pai

    #[test]
    fn nibble_baixo_de_f_e_sempre_zero() {
        let mut r = Registers::default();
        r.set_af(0xFFFF);
        assert_eq!(r.af(), 0xFFF0);
    }

    #[test]
    fn half_carry_no_add() {
        let mut cpu = crate::cpu::Cpu::nova();
        cpu.regs.a = 0x0F;
        cpu.add(0x01);
        assert_eq!(cpu.regs.a, 0x10);
        assert!(cpu.regs.flag(FLAG_H));
        assert!(!cpu.regs.flag(FLAG_C));
    }
}
```

O teste mora ao lado do código que testa e **enxerga os campos privados** — por
isso `mod testes` dentro do arquivo, não uma pasta `tests/`.

```rust
assert!(cond)                        // verdadeiro?
assert!(cond, "msg com {valor}")     // com mensagem
assert_eq!(a, b)                     // iguais? imprime os dois lados ao falhar
assert_ne!(a, b)
```

`assert_eq!` exige `PartialEq` e `Debug` nos tipos — mais um motivo para derivar
`Debug` em tudo.

```bash
cargo test                  # tudo
cargo test half_carry       # filtro por nome
cargo test -- --nocapture   # mostra os println! dos testes
```

### Depuração

```rust
assert!(rom.len() >= 0x8000, "ROM pequena demais: {} bytes", rom.len());
debug_assert!(addr < 0x10000);     // some em release — bom para checagem cara
dbg!(&self.regs);                  // imprime arquivo:linha + valor e devolve o valor
```

```bash
RUST_BACKTRACE=1 cargo run -- tetris.gb    # pilha completa no panic
```

Quando um jogo trava e você não sabe onde, o instrumento certo não é o depurador —
é um log de rastreio da CPU (seção 14) comparado com o de um emulador que
funciona. O capítulo 12 do TUTORIAL.md detalha o procedimento.

---

## 19. Performance

Quatro coisas dão conta de rodar a 60 fps:

**1. Perfil de debug otimizado.** Já está no `Cargo.toml`. Sem ele, 5 fps.

**2. `#[inline]` nos acessores minúsculos.** `flag`, `set_flag`, `bc`, `set_bc`,
`read`/`write` do bus — funções chamadas milhões de vezes por segundo cujo corpo
é uma linha.

```rust
#[inline]
pub fn flag(&self, f: u8) -> bool { self.f & f != 0 }
```

Não saia salpicando `#[inline]` em tudo: em função grande ele incha o binário e
pode deixar mais lento.

**3. Medir em `--release`.** Número de fps em debug não significa nada.

**4. Não alocar dentro do laço.** `Vec::new()` a cada frame ou a cada linha da PPU
é morte por mil cortes. Aloque uma vez, reaproveite:

```rust
let mut pixels = vec![0u32; LARGURA * ALTURA];   // fora do laço
while window.is_open() {
    for (px, &tom) in pixels.iter_mut().zip(bus.ppu.framebuffer.iter()) {
        *px = PALETA_DMG[tom as usize];
    }
    window.update_with_buffer(&pixels, LARGURA, ALTURA)?;
}
```

O que **não** fazer: trocar `match` por tabela de ponteiros de função "porque é
mais rápido", usar `unsafe` para pular a checagem de limites, microtunar a ALU. O
gargalo de um emulador de Game Boy em Rust nunca é a CPU emulada — é alocação e
sincronização. O SM83 roda a 4 MHz; seu Mac faz isso dormindo.

---

## 20. Erros do compilador, traduzidos

**`attempt to add with overflow`** (em execução, não compilação)
Faltou um `wrapping_add`. O backtrace aponta a linha. Ver seção 3.

**E0308 `mismatched types: expected u16, found u8`**
Faltou um `as`. Cuidado com a ordem: converta antes de deslocar. Ver seção 2.

**E0502 `cannot borrow *self as immutable because it is also borrowed as mutable`**
Um `&mut` de um campo (um `iter_mut()`, um alias `let p = &mut self.x`) ainda está
vivo e você chamou um método `&self`. Calcule o valor antes do empréstimo, numa
variável local. Ver seção 11, situação 3.

**E0499 `cannot borrow as mutable more than once`**
Dois `&mut` do mesmo dado vivos ao mesmo tempo. Ou separe em campos distintos
(split borrow) ou termine um antes de começar o outro.

**E0382 `borrow of moved value`**
Você usou um valor depois de passá-lo por valor para outro lugar. Ou passe `&`/
`&mut`, ou `.clone()`, ou repense quem é o dono.

**E0425 `cannot find function ... in this scope`**
Esqueceu o `mod nome;` no `main.rs` ou o `use`. Ver seção 12.

**E0596 `cannot borrow as mutable` / `consider changing this to be mutable`**
Faltou `mut` na declaração da variável, ou o método pede `&mut self` e você o
declarou com `&self`.

**`unused variable: x`** (aviso)
Prefixe com `_` (`_addr`) para dizer "é de propósito". Não apague o parâmetro: a
assinatura pode ser exigida por um trait ou pelo capítulo seguinte.

**`value assigned to x is never read`** (aviso)
Geralmente é bug de verdade — você calculou uma flag e sobrescreveu antes de usar.

> Leia os erros do Rust inteiros. Eles incluem a linha, o motivo e, quase sempre,
> a correção literal em `help:`. É a melhor mensagem de erro de qualquer compilador
> em uso hoje; ignorá-la e sair tentando coisas é desperdiçar a maior vantagem da
> linguagem.

---

## 21. Cheatsheet

```rust
// ---------- tipos e conversão ----------
u8 u16 u32 usize i8 f32 bool char
b as u16                      // alarga com zeros
w as u8                       // trunca
n as i8                       // reinterpreta com sinal
d as u16   // (de i8)         // estende o sinal
(hi as u16) << 8 | lo as u16  // juntar; converter ANTES de deslocar

// ---------- aritmética ----------
a.wrapping_add(v)  a.wrapping_sub(v)
a.overflowing_add(v)  a.checked_sub(v)  a.saturating_add(v)

// ---------- bits ----------
v & M != 0      // testar          v |= M;         // ligar
v &= !M;        // desligar        v ^= M;         // inverter
v & 0x0F        // nibble baixo    v >> 4          // nibble alto
v.rotate_left(1)                   ((v as i8) >> 1) as u8   // shift aritmético
flag as u8      // bool -> 0 ou 1

// ---------- estrutura ----------
struct S { pub a: u8, b: u8 }
impl S {
    pub fn nova() -> Self { Self { a: 0, b: 0 } }
    pub fn ler(&self) -> u8 { self.a }
    pub fn escrever(&mut self, v: u8) { self.a = v }
}
#[derive(Default, Clone, Copy, Debug, PartialEq)]

// ---------- controle ----------
match x {
    0x00..=0x7F => ...,
    0x80 | 0x90 => ...,
    n if n > 0xF0 => ...,
    _ => {}
}
if let Some(v) = op { }        let Some(v) = op else { return };

// ---------- coleções ----------
[0u8; 0x2000]    vec![0u8; n]    Vec::with_capacity(10)
v[i as usize]    *v.get(i).unwrap_or(&0xFF)    &v[a..=b]    &[u8]
v.len()  v.is_empty()  v.push(x)  v.clear()  v.copy_from_slice(&o)

// ---------- Option / Result ----------
op.unwrap_or(0xFF)   op.expect("msg")   op.ok_or("msg")?
res?                 Ok(x)              fn main() -> Result<(), Box<dyn Error>>

// ---------- iteração ----------
for i in 0..n {}                     for (i, &x) in v.iter().enumerate() {}
for (d, &s) in a.iter_mut().zip(b.iter()) { *d = s }
for x in v.iter().rev() {}
v.iter().take_while(|&&b| b != 0).map(|&b| b as char).collect::<String>()

// ---------- formatação ----------
println!("{nome} {v:02X} {a:04X} {f:08b} {s:?}");
format!("...")   eprintln!("...")   print!("...")

// ---------- módulos ----------
mod ppu;  pub mod registers;  use crate::bus::Bus;  use super::*;

// ---------- threads ----------
Arc<Mutex<VecDeque<f32>>>    buf.clone()    buf.lock().unwrap()    move |..| {}

// ---------- testes ----------
#[cfg(test)] mod testes { use super::*; #[test] fn t() { assert_eq!(a, b) } }
```

```bash
cargo check          # o comando que você mais vai rodar
cargo clippy         # roda antes de cada commit
cargo fmt
cargo test -- --nocapture
cargo run --release -- tetris.gb
RUST_BACKTRACE=1 cargo run -- tetris.gb
```

---

## Para onde ir depois

Nada disto precisa ser lido para fazer o emulador funcionar. Quando algo aqui
ficar apertado:

- **[The Rust Book](https://doc.rust-lang.org/book/)** — capítulos 4 (ownership),
  6 (enums e match) e 8 (coleções) cobrem a espinha dorsal do que está acima.
- **[Rust by Example](https://doc.rust-lang.org/rust-by-example/)** — bom para
  consultar um idioma solto.
- **[std docs](https://doc.rust-lang.org/std/)** — `u8`, `u16`, `slice`, `Vec`,
  `Option`, `Result`. A página do `u8` lista todos os `wrapping_*`/`rotate_*`.
- **`cargo clippy`** — o melhor professor de Rust idiomático que existe, e já está
  instalado.

Agora volte para o [TUTORIAL.md](TUTORIAL.md) e escreva o capítulo 1.
