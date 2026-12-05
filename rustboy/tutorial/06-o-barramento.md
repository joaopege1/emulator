# Capítulo 6 — O barramento

> **Neste capítulo:** o mapa de memória de 64 KiB, funcionando. É a peça que
> todas as outras vão atravessar, e a que dá à CPU um mundo para ler e escrever.
> No fim, o emulador tem um **console de depuração** — texto saindo na tela,
> antes de existir um único pixel.
>
> **Rust novo:** propriedade (*ownership*), `&self` vs `&mut self`, empréstimo
> dividido de campos, constantes de módulo.

---

## 6.1 O problema

A CPU do Game Boy sabe fazer duas coisas com memória: *ler o byte no endereço N*
e *escrever o byte no endereço N*. Ela não sabe o que é VRAM, não sabe o que é um
cartucho, não sabe que existe uma tela.

Do outro lado, os endereços não são todos iguais:

- `0x0100` é um byte de ROM, gravado num chip de plástico. Ler é normal;
  escrever fala com o chip de banking.
- `0xC000` é RAM comum. Escreve, lê de volta, igual a qualquer memória.
- `0xE000` é o *mesmo byte* que `0xC000`, por um acidente de fiação.
- `0xFF44` não é memória nenhuma: ler pergunta à PPU em que linha ela está.
  Escrever não faz nada.
- `0xFF46` é ainda mais estranho: escrever ali dispara uma cópia de 160 bytes.
- `0xFEA0` não existe. Ler devolve `0xFF`.

**O barramento é a peça que olha o endereço e decide de quem é aquilo.** Uma
função `read(addr) -> u8` e uma `write(addr, valor)`, e dentro delas um `match`
com o mapa de memória inteiro.

É provavelmente o arquivo mais simples do emulador, e o mais central: tudo passa
por aqui.

---

## 6.2 Antes: esqueletos

O barramento precisa falar com PPU, timer, joypad e APU — que só ganham conteúdo
nos capítulos 12 a 18. Para o código compilar agora, criamos **esqueletos**: as
structs com a memória certa e métodos que guardam bytes sem fazer nada
inteligente.

Isso não é gambiarra, é estratégia. Cada esqueleto tem a assinatura final, então
quando o capítulo correspondente chegar, você preenche o corpo e nada mais muda.

`src/ppu.rs`:

```rust
//! Esqueleto. Ganha conteúdo nos capítulos 13, 14 e 15.

pub const LARGURA: usize = 160;
pub const ALTURA: usize = 144;

pub struct Ppu {
    vram: [u8; 0x2000],
    oam: [u8; 0xA0],
    regs: [u8; 0x0C], // FF40..FF4B
    pub framebuffer: Vec<u8>,
    pub frame_pronto: bool,
}

impl Ppu {
    pub fn nova() -> Self {
        Self {
            vram: [0; 0x2000],
            oam: [0; 0xA0],
            regs: [0; 0x0C],
            framebuffer: vec![0; LARGURA * ALTURA],
            frame_pronto: false,
        }
    }

    pub fn read_vram(&self, addr: u16) -> u8 { self.vram[addr as usize - 0x8000] }
    pub fn write_vram(&mut self, addr: u16, v: u8) { self.vram[addr as usize - 0x8000] = v; }
    pub fn read_oam(&self, addr: u16) -> u8 { self.oam[addr as usize - 0xFE00] }
    pub fn write_oam(&mut self, addr: u16, v: u8) { self.oam[addr as usize - 0xFE00] = v; }
    pub fn read_reg(&self, addr: u16) -> u8 { self.regs[addr as usize - 0xFF40] }
    pub fn write_reg(&mut self, addr: u16, v: u8) { self.regs[addr as usize - 0xFF40] = v; }

    pub fn step(&mut self, _ciclos: u32, _iflag: &mut u8) {
        // Capítulo 13.
    }
}
```

Repare no padrão `addr as usize - 0x8000`: o endereço que a CPU usa é global
(`0x8000`–`0x9FFF`), mas o vetor interno começa em zero. **Subtrair a base é o
gesto mais repetido do emulador inteiro**, e trocar a base é um bug de
deslocamento que produz gráficos embaralhados.

Os outros três esqueletos seguem a mesma forma — veja
[`src/timer.rs`](../src/timer.rs), [`src/joypad.rs`](../src/joypad.rs) e
[`src/apu.rs`](../src/apu.rs) no repositório. O do joypad já devolve o valor
correto para "nenhum botão pressionado":

```rust
pub fn read(&self) -> u8 {
    self.selecao | 0xCF   // bits de baixo em 1 = nada pressionado
}
```

> 🦀 **Rust — parâmetros com `_`.** Em `step(&mut self, _ciclos: u32, ...)`, o
> underscore diz ao compilador "sei que não estou usando, é de propósito". Sem
> ele você levaria um aviso. **Não apague o parâmetro** — a assinatura já é a
> final, e o capítulo 12 vai preenchê-la.

---

## 6.3 A struct do barramento

`src/bus.rs`:

```rust
use crate::apu::Apu;
use crate::cartridge::Cartridge;
use crate::joypad::Joypad;
use crate::ppu::Ppu;
use crate::timer::Timer;

/// Bits do registrador IF (0xFF0F) e IE (0xFFFF).
pub const IRQ_VBLANK: u8 = 0b0000_0001;
pub const IRQ_STAT:   u8 = 0b0000_0010;
pub const IRQ_TIMER:  u8 = 0b0000_0100;
pub const IRQ_SERIAL: u8 = 0b0000_1000;
pub const IRQ_JOYPAD: u8 = 0b0001_0000;

pub struct Bus {
    pub cart: Cartridge,
    pub ppu: Ppu,
    pub timer: Timer,
    pub joypad: Joypad,
    pub apu: Apu,

    wram: [u8; 0x2000],
    hram: [u8; 0x7F],

    pub iflag: u8,   // 0xFF0F — interrupções pendentes
    pub ie: u8,      // 0xFFFF — interrupções habilitadas

    /// Tudo que o jogo escreveu na porta serial. O nosso console de depuração.
    pub serial: String,
}
```

> 🦀 **Rust — propriedade, e por que a arquitetura é esta.**
>
> Esta struct é a decisão de projeto mais importante do emulador inteiro, e vale
> entender o porquê.
>
> Em Rust, **todo valor tem exatamente um dono**. Quando o dono some, o valor
> some. Isso substitui tanto o coletor de lixo quanto o `free()` manual.
>
> O `Bus` é dono de tudo: do cartucho, da PPU, do timer, do joypad, da APU, da
> WRAM e da HRAM. Não é uma escolha estética — é o que faz o emulador inteiro
> caber numa **árvore** de propriedade em vez de um grafo.
>
> E a CPU? A CPU **não** está aqui dentro. Ela vive separada e recebe
> `&mut Bus` emprestado a cada instrução:
>
> ```rust
> let ciclos = cpu.step(&mut bus);
> ```
>
> Se você colocasse o `Bus` dentro da `Cpu`, toda leitura de memória viraria uma
> briga com o compilador — a CPU precisaria emprestar a si mesma duas vezes ao
> mesmo tempo. Com eles separados, são dois empréstimos de coisas diferentes, e
> isso é sempre legal.
>
> **Esse é o padrão que faz emuladores darem certo em Rust**, e é por isso que
> este projeto não precisa de `Rc`, `RefCell` nem `unsafe`. Voltamos a isso na
> seção 6.9.

---

## 6.4 Ler

```rust
pub fn read(&self, addr: u16) -> u8 {
    match addr {
        0x0000..=0x7FFF => self.cart.read(addr),
        0x8000..=0x9FFF => self.ppu.read_vram(addr),
        0xA000..=0xBFFF => self.cart.read(addr),
        0xC000..=0xDFFF => self.wram[addr as usize - 0xC000],
        0xE000..=0xFDFF => self.wram[addr as usize - 0xE000], // echo RAM
        0xFE00..=0xFE9F => self.ppu.read_oam(addr),
        0xFEA0..=0xFEFF => 0xFF,                              // zona proibida
        0xFF00          => self.joypad.read(),
        0xFF01          => 0x00,                              // SB
        0xFF02          => 0x7E,                              // SC
        0xFF04..=0xFF07 => self.timer.read(addr),
        0xFF0F          => self.iflag | 0xE0,                 // bits 5-7 leem 1
        0xFF10..=0xFF3F => self.apu.read(addr),
        0xFF40..=0xFF4B => self.ppu.read_reg(addr),
        0xFF80..=0xFFFE => self.hram[addr as usize - 0xFF80],
        0xFFFF          => self.ie,
        _               => 0xFF,
    }
}
```

**Este `match` é o mapa de memória do capítulo 2, em código.** Compare os dois
lado a lado — é uma tradução literal.

Quatro detalhes que não são óbvios:

**A ECHO RAM é uma linha.** `0xE000..=0xFDFF => self.wram[addr as usize - 0xE000]`
— subtrai `0xE000` em vez de `0xC000`, e o mesmo vetor responde pelos dois. Não
existe um segundo vetor, não existe cópia. É exatamente o que o hardware faz:
o mesmo chip respondendo a duas faixas de endereço porque um fio não foi ligado.

**`0xFF0F` lê com `| 0xE0`.** O registrador IF só tem 5 bits úteis; os três de
cima não existem fisicamente e leem sempre 1. Um jogo que faça
`ler IF; ligar um bit; escrever de volta` precisa ver `0xE0` ali, senão zera bits
que deveriam permanecer. Isso é testado pelo Blargg.

**`0xFF02` lê `0x7E`.** Mesma ideia: o registrador de controle serial tem bits
que não existem e leem 1. Estamos devolvendo uma constante porque ainda não
emulamos a serial de verdade — e no capítulo 20 isso não vai atrapalhar.

**O `_ => 0xFF` final.** Cobre as faixas não mapeadas (`0xFF03`, `0xFF08`–`0xFF0E`,
`0xFF4C`–`0xFF7F`). `0xFF` é o que o hardware devolve quando ninguém responde: o
barramento fica flutuando em nível alto.

---

## 6.5 Escrever

```rust
pub fn write(&mut self, addr: u16, v: u8) {
    match addr {
        0x0000..=0x7FFF => self.cart.write(addr, v),   // fala com o MBC
        0x8000..=0x9FFF => self.ppu.write_vram(addr, v),
        0xA000..=0xBFFF => self.cart.write(addr, v),
        0xC000..=0xDFFF => self.wram[addr as usize - 0xC000] = v,
        0xE000..=0xFDFF => self.wram[addr as usize - 0xE000] = v,
        0xFE00..=0xFE9F => self.ppu.write_oam(addr, v),
        0xFEA0..=0xFEFF => {}
        0xFF00          => self.joypad.write(v),
        0xFF01          => self.serial.push(v as char),   // o truque do console
        0xFF04..=0xFF07 => self.timer.write(addr, v),
        0xFF0F          => self.iflag = v & 0x1F,
        0xFF10..=0xFF3F => self.apu.write(addr, v),
        0xFF46          => self.dma_oam(v),               // ANTES da faixa da PPU!
        0xFF40..=0xFF4B => self.ppu.write_reg(addr, v),
        0xFF80..=0xFFFE => self.hram[addr as usize - 0xFF80] = v,
        0xFFFF          => self.ie = v,
        _               => {}
    }
}
```

> ⚠️ **Armadilha: a ordem dos braços importa.**
>
> `0xFF46` está **dentro** da faixa `0xFF40..=0xFF4B`. Num `match`, o primeiro
> braço que casa vence — então o caso especial precisa vir **antes** da faixa
> geral.
>
> Se você trocar a ordem, a escrita em `0xFF46` cai no `write_reg` genérico, o
> DMA nunca acontece, e **nenhum sprite aparece na tela**. Um sintoma grave, num
> capítulo bem distante daqui, causado por duas linhas na ordem errada.
>
> O teste `dma_copia_para_a_oam` da seção 6.8 pega isso.

---

## 6.6 Dezesseis bits

A CPU lê endereços e valores de 16 bits o tempo todo: `JP nn`, `CALL nn`,
`LD BC, nn`, `PUSH`, `POP`. Como o barramento é de 8 bits, isso são duas
operações — e a ordem é **little-endian**, como estabelecido no capítulo 4.

```rust
/// Lê 16 bits em little-endian: byte baixo primeiro.
pub fn read16(&self, addr: u16) -> u16 {
    let baixo = self.read(addr) as u16;
    let alto = self.read(addr.wrapping_add(1)) as u16;
    (alto << 8) | baixo
}

/// Escreve 16 bits em little-endian.
pub fn write16(&mut self, addr: u16, v: u16) {
    self.write(addr, v as u8);
    self.write(addr.wrapping_add(1), (v >> 8) as u8);
}
```

O `wrapping_add(1)` em vez de `+ 1` não é paranoia: se `addr` for `0xFFFF`, o
`+1` derruba o programa em modo debug. No hardware o endereço dá a volta para
`0x0000` e a leitura funciona. É exatamente o tipo de caso raro que um jogo
esquisito exercita e que quebra um emulador ingênuo.

---

## 6.7 O truque que vale o capítulo

```rust
0xFF01 => self.serial.push(v as char),
```

Uma linha. Vale o capítulo inteiro. Deixe-me explicar por quê.

`0xFF01` é o registrador de dados da porta serial — o cabo link que ligava dois
Game Boys. Emular a serial **de verdade** é trabalhoso: tem clock interno e
externo, sincronização, interrupção de transferência completa.

Mas as **ROMs de teste do Blargg** usam a porta serial como saída de texto. Elas
escrevem o relatório ali, byte a byte, assumindo que do outro lado tem alguém
lendo. Então se você simplesmente **acumular** os bytes numa `String`, ganha:

```
01:ok  02:ok  03:ok  04:ok  05:ok  06:ok  07:ok
Passed all tests
```

**Você tem saída de texto do programa emulado, antes de ter um único pixel.**

Isso reordena o projeto inteiro. Sem esse truque, você precisaria de uma PPU
funcionando para ler qualquer resultado de teste — o que significa depurar CPU e
PPU ao mesmo tempo, sem saber qual das duas está errada. Com ele, você valida a
CPU inteira no capítulo 10 e só então começa a PPU, sabendo que o chão é firme.

> 🦀 **Rust — `String` e `push`.** `String` é um texto que cresce, dono dos seus
> bytes. `.push(c)` acrescenta um caractere. `v as char` converte um `u8` num
> caractere pela tabela ASCII — o que está tecnicamente errado para bytes acima
> de 127, mas é exatamente o que queremos aqui, porque o Blargg só emite ASCII.

---

## 6.8 O DMA

```rust
/// DMA de OAM: escrever X em 0xFF46 copia 0xA0 bytes de 0xXX00 para 0xFE00.
fn dma_oam(&mut self, alto: u8) {
    let base = (alto as u16) << 8;
    for i in 0..0xA0u16 {
        let b = self.read(base + i);
        self.ppu.write_oam(0xFE00 + i, b);
    }
}
```

DMA é *Direct Memory Access*: uma cópia feita pelo hardware, sem a CPU no meio.

Atualizar os 40 sprites byte a byte custaria centenas de ciclos — e o orçamento
do VBlank é curto. Então o Game Boy oferece um atalho: escreva o byte alto de um
endereço em `0xFF46` e o hardware copia 160 bytes dali para a OAM.

Escrever `0xC0` copia de `0xC000`–`0xC09F`. O byte baixo é sempre zero, o que
significa que a origem tem que estar alinhada em 256 bytes.

**O que estamos simplificando:** no hardware real o DMA leva 160 M-cycles e
durante esse tempo a CPU só consegue acessar a HRAM. É por isso que a rotina que
dispara o DMA sempre é copiada para a HRAM antes de rodar. Nós copiamos tudo de
uma vez e seguimos. Em vinte e poucos anos de emuladores, nunca vi um jogo
comercial perceber a diferença.

> 🦀 **Rust — a variável local no meio do laço.** Repare que o corpo tem duas
> linhas em vez de uma:
>
> ```rust
> let b = self.read(base + i);
> self.ppu.write_oam(0xFE00 + i, b);
> ```
>
> A versão de uma linha compila (o compilador tem uma regra chamada *two-phase
> borrow* que cobre exatamente esse caso), mas a de duas linhas é mais clara e
> continua compilando quando o corpo crescer.
>
> **Guarde este padrão — leia para uma variável local, depois escreva.** Ele é a
> saída para a maior parte dos erros de empréstimo que você vai encontrar no
> projeto. [RUST.md §11](../RUST.md#11-ownership-e-borrow-checker) tem os casos
> que realmente falham e por quê.

---

## 6.9 O `tick`, e o empréstimo dividido

```rust
/// Avança todos os periféricos pelos ciclos que a CPU acabou de gastar.
pub fn tick(&mut self, ciclos: u32) {
    self.timer.step(ciclos, &mut self.iflag);
    self.ppu.step(ciclos, &mut self.iflag);
    self.apu.step(ciclos);
}
```

**Estas quatro linhas são o coração da sincronização do emulador**, e são as
mesmas quatro linhas que apareceram no capítulo 1, seção 1.8.

A CPU executa uma instrução e diz quantos T-cycles gastou. O `tick` distribui
esse número para todo mundo. Quem precisa de tempo, recebe tempo.

> 🦀 **Rust — empréstimo dividido de campos.** Esta linha merece atenção:
>
> ```rust
> self.timer.step(ciclos, &mut self.iflag);
> ```
>
> Parece ilegal: estamos emprestando `self.timer` de forma mutável (para chamar
> `step`) **e** `self.iflag` de forma mutável (como argumento), ao mesmo tempo.
>
> Mas compila, porque o compilador enxerga que são **campos distintos** da mesma
> struct. Isso se chama *split borrow*, e é o que permite que periféricos
> escrevam no registrador de interrupções sem cerimônia.
>
> A restrição: só funciona com acesso **direto ao campo**. Se você trocar
> `&mut self.iflag` por um método `self.pedir_interrupcao()`, o compilador
> recusa — porque o método empresta `self` inteiro, incluindo o `timer` que já
> está emprestado.
>
> É por isso que `step` recebe `&mut u8` em vez de `&mut Bus`: dar o barramento
> inteiro ao timer criaria um ciclo de empréstimos. Dar só o byte que ele precisa
> escrever resolve. **Passe a menor coisa possível** — é uma boa regra geral, e
> em Rust ela é frequentemente obrigatória.

---

## 6.10 Ligar no `main`

```rust
mod apu;
mod bus;
mod cartridge;
mod joypad;
mod ppu;
mod timer;

use bus::Bus;
use cartridge::Cartridge;
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let caminho = std::env::args().nth(1).ok_or("uso: cargo run -- <rom.gb>")?;

    let cart = Cartridge::carregar(Path::new(&caminho))?;
    let mut bus = Bus::novo(cart);

    // A ROM ainda é visível através do barramento?
    print!("Em 0x0100:");
    for i in 0..8 {
        print!(" {:02X}", bus.read(0x0100 + i));
    }
    println!();

    // O primeiro salto da ROM, lido como 16 bits little-endian.
    println!("JP para 0x{:04X}", bus.read16(0x0102));

    // A WRAM funciona? E o espelho dela?
    bus.write(0xC000, 0x42);
    println!("0xC000 = 0x{:02X}   0xE000 = 0x{:02X} (echo)",
             bus.read(0xC000), bus.read(0xE000));

    Ok(())
}
```

Repare em `Bus::novo(cart)`: o cartucho é **movido** para dentro do barramento.
Depois dessa linha, usar `cart` é erro de compilação — `Cartridge` contém `Vec`s,
não é copiável, e agora o dono é outro. Se você tentar, o compilador diz
`borrow of moved value` e aponta as duas linhas.

---

## Checkpoint 6

```bash
cargo run -- teste.gb
```

```
┌─ Cartucho ────────────────────────
│ Título:   TESTE
│ Tipo:     $00 (ROM only)
│ ROM:      32 KiB (2 bancos)
│ RAM:      0 KiB
│ Checksum: $62 ✓
└───────────────────────────────────
Em 0x0100: 00 C3 50 01 CE ED 66 66
JP para 0x0150
0xC000 = 0x42   0xE000 = 0x42 (echo)
```

E a bateria de testes — nove novos, doze no total:

```bash
cargo test
```
```
running 12 tests
............
test result: ok. 12 passed; 0 failed
```

Os testes do barramento estão no fim de `src/bus.rs`. Vale ler o que cada um
verifica, porque eles codificam as esquisitices do hardware:

```rust
#[test]
fn echo_ram_espelha_a_wram() {
    let mut bus = bus_de_teste();
    bus.write(0xC000, 0x42);
    assert_eq!(bus.read(0xE000), 0x42, "ler o echo deve ver a wram");

    bus.write(0xE123, 0x99);
    assert_eq!(bus.read(0xC123), 0x99, "escrever no echo deve mudar a wram");
}

#[test]
fn escrita_de_16_bits_e_little_endian() {
    let mut bus = bus_de_teste();
    bus.write16(0xC000, 0x1234);
    assert_eq!(bus.read(0xC000), 0x34, "byte baixo primeiro");
    assert_eq!(bus.read(0xC001), 0x12);
}

#[test]
fn dma_copia_para_a_oam() {
    let mut bus = bus_de_teste();
    for i in 0..0xA0u16 {
        bus.write(0xC000 + i, i as u8);
    }
    bus.write(0xFF46, 0xC0); // copia de 0xC000
    assert_eq!(bus.read(0xFE00), 0x00);
    assert_eq!(bus.read(0xFE9F), 0x9F);
}
```

> 🦀 **Rust — o terceiro argumento do `assert_eq!`.** Uma mensagem que aparece
> quando o teste falha. Vale o esforço: seis meses depois, `"byte baixo
> primeiro"` te diz o que o teste queria em dois segundos.

> 💀 **Quebre de propósito.** Faça os três, um de cada vez, rode `cargo test`, e
> veja **qual** teste pega:
>
> 1. Troque `0xE000` por `0xC000` na linha do echo no `read`.
> 2. Inverta as duas linhas do `write16`.
> 3. Mova o braço `0xFF46` para **depois** de `0xFF40..=0xFF4B`.
>
> A terceira é a mais instrutiva: nenhum erro de compilação, nenhum aviso, e o
> `dma_copia_para_a_oam` falha. Esse é exatamente o tipo de bug que você teria
> descoberto no capítulo 15 como "sprites não aparecem" — e que o teste pega
> agora, nove capítulos antes.

---

## Exercícios

### 6.1 — A zona proibida, direito

Ler `0xFEA0`–`0xFEFF` devolve `0xFF` no nosso código. No DMG real o
comportamento depende do modo da PPU. Não implemente isso — mas responda: por
que devolver uma constante é seguro aqui?

<details><summary><b>Resposta</b></summary>

Porque **nenhum jogo comercial lê essa região de propósito.** Ela é oficialmente
proibida na documentação da Nintendo, e um jogo que dependa do que tem ali estava
se comportando mal desde 1989.

Quando você chega numa dessas regiões cinzentas, a pergunta certa é sempre
"algum software real depende disto?". Se a resposta for não, uma constante
plausível é a escolha certa — o esforço vai para onde importa.

Os casos em que a resposta é *sim* são justamente os que emuladores de alta
precisão perseguem, e é por isso que a suíte Mooneye testa coisas assim.
</details>

### 6.2 — Um visualizador de memória

Escreva uma função que imprima uma região de memória no formato de um
visualizador hexadecimal: 16 bytes por linha, com o endereço na frente e o ASCII
do lado.

<details><summary><b>Resposta</b></summary>

```rust
pub fn despejo(&self, inicio: u16, bytes: u16) {
    for linha in 0..bytes.div_ceil(16) {
        let base = inicio + linha * 16;
        print!("{base:04X}: ");

        for i in 0..16 {
            print!("{:02X} ", self.read(base + i));
        }

        print!(" |");
        for i in 0..16 {
            let b = self.read(base + i);
            // imprimível? senão, ponto.
            print!("{}", if (0x20..0x7F).contains(&b) { b as char } else { '.' });
        }
        println!("|");
    }
}
```

Chamando `bus.despejo(0x0100, 32)`:

```
0100: 00 C3 50 01 CE ED 66 66 CC 0D 00 0B 03 73 00 83  |..P...ff.....s..|
0110: 00 0C 00 0D 00 08 11 1F 88 89 00 0E DC CC 6E E6  |..............n.|
```

Esta função vai ser útil de verdade nos capítulos 13 e 14, quando você quiser
olhar a VRAM e entender por que os tiles estão errados. Guarde.

`div_ceil` arredonda a divisão para cima — está na biblioteca padrão desde a
versão 1.73.
</details>

### 6.3 — Quantas escritas na VRAM?

Acrescente um contador ao barramento que conte escritas na VRAM, e imprima ao
final. Por que esse número vai ser zero agora, e o que isso te diz?

<details><summary><b>Resposta</b></summary>

```rust
// no struct:
pub escritas_vram: u32,

// no write, no braço da VRAM:
0x8000..=0x9FFF => {
    self.escritas_vram += 1;
    self.ppu.write_vram(addr, v);
}
```

Vai dar **zero**, porque nada está executando o programa ainda. O barramento
existe, mas ninguém o está usando: a CPU só chega no capítulo 9.

O que isso te diz é sobre a forma do projeto. Até agora você construiu
**infraestrutura** — coisas que respondem quando perguntadas, mas não fazem nada
sozinhas. A partir do capítulo 7 começa o **motor**, que é a parte que age.

Esse contador vira útil de verdade no capítulo 14: se a tela está preta e as
escritas na VRAM são zero, o problema é a CPU (ela não está chegando lá). Se são
milhares, o problema é a PPU (ela não está desenhando o que recebeu). Em dez
segundos você divide o espaço de busca ao meio.
</details>

### 6.4 — A serial, um pouco mais correta

Nosso `0xFF01` acumula bytes, mas ignora `0xFF02` (o registrador de controle).
De verdade, o byte só deve ser transmitido quando o jogo escreve `0x81` em
`0xFF02`. Implemente.

<details><summary><b>Resposta</b></summary>

```rust
// no struct:
sb: u8,   // o byte esperando para ser transmitido

// no read:
0xFF01 => self.sb,

// no write:
0xFF01 => self.sb = v,
0xFF02 => {
    if v & 0x81 == 0x81 {
        // bit 7 = iniciar, bit 0 = usar clock interno
        self.serial.push(self.sb as char);
        self.pedir_interrupcao(IRQ_SERIAL);
    }
}
```

Isto é mais fiel e funciona igualmente bem com as ROMs do Blargg — elas seguem o
protocolo direito.

A versão simples do capítulo funciona porque o Blargg escreve em `0xFF01` e em
seguida em `0xFF02`, sempre. Mas se você algum dia rodar uma ROM que escreve em
`0xFF01` sem transmitir, a versão simples duplica caracteres. Vale trocar.

Repare no `IRQ_SERIAL` — aquelas constantes que declaramos no topo do arquivo e
ainda não usamos. Elas entram em serviço no capítulo 11.
</details>

---

**← [Capítulo 5](05-o-cartucho.md) · [Índice](../TUTORIAL.md) · [Capítulo 7: A CPU — registradores e flags →](07-cpu-registradores.md)**
