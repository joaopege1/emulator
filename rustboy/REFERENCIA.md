# Emulador de Game Boy (DMG) em Rust

Tutorial prático, do zero até um emulador que roda Tetris, Dr. Mario e Pokémon Red.
Cada capítulo acrescenta uma peça e termina num **checkpoint** verificável — se o
checkpoint passa, pode avançar; se não passa, o bug está no capítulo atual e não
espalhado por todo o projeto.

- **Linguagem:** Rust (edition 2021)
- **Alvo:** DMG-01, a Game Boy original a preto e branco (sem Color, sem Super)
- **Âmbito:** CPU, memória, PPU, timers, interrupções, input, MBC1 com saves, APU básico
- **Pré-requisitos:** Rust instalado (`rustup`), familiaridade com `match`, `struct` e inteiros sem sinal

> **Sobre ROMs:** o tutorial nunca pede ROMs para você comerciais. Para testes usamos as
> _test ROMs_ livres (Blargg, dmg-acid2) e, se quiser, homebrew. O que fizer com
> cartuchos que possui é problema seu.

---

## Índice

| #   | Capítulo                                                             | O que fica a funcionar           |
| --- | -------------------------------------------------------------------- | -------------------------------- |
| 0   | [O que vamos construir](#0-o-que-vamos-construir)                    | Projeto compila, janela abre     |
| 1   | [O cartucho e o mapa de memória](#1-o-cartucho-e-o-mapa-de-memória)  | ROM carregada, header lido       |
| 2   | [A CPU SM83: registos e flags](#2-a-cpu-sm83-registos-e-flags)       | Registos e flags testados        |
| 3   | [O barramento (bus)](#3-o-barramento-bus)                            | Leitura/escrita em todo o espaço |
| 4   | [Fetch–decode–execute](#4-fetchdecodeexecute)                        | CPU executa instruções           |
| 5   | [Timer e interrupções](#5-timer-e-interrupções)                      | Blargg `cpu_instrs` passa        |
| 6   | [PPU I: fundo e janela](#6-ppu-i-fundo-e-janela)                     | Logo da Nintendo na tela         |
| 7   | [PPU II: sprites](#7-ppu-ii-sprites)                                 | dmg-acid2 desenha a cara         |
| 8   | [Input: o joypad](#8-input-o-joypad)                                 | Menus respondem ao teclado       |
| 9   | [MBC1: bancos e saves](#9-mbc1-bancos-e-saves)                       | Jogos > 32 KiB, `.sav`           |
| 10  | [APU: som](#10-apu-som)                                              | Música e efeitos                 |
| 11  | [Loop principal e sincronização](#11-loop-principal-e-sincronização) | 59,7 fps estáveis                |
| 12  | [Testar e depurar](#12-testar-e-depurar)                             | Suites de teste verdes           |
| 13  | [Erros clássicos](#13-erros-clássicos)                               | —                                |
| 14  | [Próximos passos](#14-próximos-passos)                               | —                                |
| 15  | [Referências](#15-referências)                                       | —                                |

---

## 0. O que vamos construir

### O hardware, em cinco linhas

| Peça    | Detalhe                                                          |
| ------- | ---------------------------------------------------------------- |
| CPU     | Sharp **SM83** — parecido com um Z80 podado, com extras próprios |
| Relógio | **4 194 304 Hz** (4,19 MHz). 1 _M-cycle_ = 4 _T-cycles_          |
| Memória | 8 KiB WRAM, 8 KiB VRAM, 127 bytes HRAM, 160 bytes OAM            |
| Tela    | **160 × 144** pixels, 4 tons de cinza, ~**59,73 fps**            |
| Som     | 4 canais: 2 ondas quadradas, 1 wave de 32 amostras, 1 ruído      |

Um frame demora **70 224 T-cycles**. Essa constante vai aparecer o tempo todo.

### A ideia central

Um emulador é um relógio a que estão pendurados vários componentes:

```
loop {
    let ciclos = cpu.step(&mut bus);   // executa 1 instrução, devolve T-cycles
    bus.timer.step(ciclos);            // avança o timer
    bus.ppu.step(ciclos);              // avança o desenho da tela
    bus.apu.step(ciclos);              // avança o som
}
```

A CPU manda; tudo o resto é arrastado atrás pelo número de ciclos que ela gastou.
Este modelo — _instruction-stepped_ — é o mais simples e chega para correr
praticamente todos os jogos comerciais. O modelo rigoroso (_cycle-stepped_, avançar
o bus a cada M-cycle **dentro** da instrução) fica para o capítulo 13.

### Criar o projeto

```bash
cargo new gb
cd gb
```

`Cargo.toml`:

```toml
[package]
name = "gb"
version = "0.1.0"
edition = "2021"

[dependencies]
minifb = "0.27"   # janela + framebuffer + teclado, sem dores de cabeça
cpal = "0.15"     # áudio (só necessário no capítulo 10)

# Sem isto, o emulador roda a 5 fps em modo debug.
[profile.dev]
opt-level = 1

[profile.dev.package."*"]
opt-level = 3
```

> Confirme as versões em crates.io — as APIs do `minifb` e do `cpal` mudam entre
> versões maiores, e o seu compilador vai te dizer depressa se algo saiu do lugar.

### Estrutura de arquivos

Crie já os módulos todos, mesmo vazios. Evita refactors a meio.

```
src/
├── main.rs         # janela, loop principal, teclado
├── bus.rs          # mapa de memória, liga tudo
├── cartridge.rs    # ROM, header, MBC
├── cpu/
│   ├── mod.rs      # estado, fetch-decode-execute, interrupções
│   ├── registers.rs
│   └── alu.rs      # add/sub/rot/DAA com as flags certas
├── ppu.rs          # desenho da tela
├── timer.rs        # DIV/TIMA
├── joypad.rs       # FF00
└── apu.rs          # som
```

`src/main.rs` mínimo, só para confirmar que a janela abre:

```rust
use minifb::{Key, Window, WindowOptions};

const W: usize = 160;
const H: usize = 144;
const ESCALA: usize = 4;

fn main() {
    let mut buffer = vec![0x009BBC0Fu32; W * H];

    let mut window = Window::new(
        "gb",
        W * ESCALA,
        H * ESCALA,
        WindowOptions { scale: minifb::Scale::X1, ..WindowOptions::default() },
    )
    .expect("não consegui abrir a janela");

    window.set_target_fps(60);

    while window.is_open() && !window.is_key_down(Key::Escape) {
        window.update_with_buffer(&buffer, W, H).unwrap();
        buffer[0] = 0x000F380F; // prova de vida: um pixel escuro no canto
    }
}
```

**Checkpoint 0** — `cargo run` abre uma janela verde-alface de 640×576.

---

## 1. O cartucho e o mapa de memória

### O mapa completo

A CPU vê 64 KiB de espaço de endereçamento. Nem tudo é RAM — a maior parte são
janelas para outros chips.

| Intervalo     | Tamanho | Quem responde                           |
| ------------- | ------- | --------------------------------------- |
| `$0000–$3FFF` | 16 KiB  | ROM banco 0 (fixo)                      |
| `$4000–$7FFF` | 16 KiB  | ROM banco 1..N (comutável pelo MBC)     |
| `$8000–$9FFF` | 8 KiB   | **VRAM** — tiles e mapas                |
| `$A000–$BFFF` | 8 KiB   | RAM externa do cartucho (saves)         |
| `$C000–$CFFF` | 4 KiB   | WRAM banco 0                            |
| `$D000–$DFFF` | 4 KiB   | WRAM banco 1                            |
| `$E000–$FDFF` | 7,5 KiB | **Echo RAM** — espelho de `$C000–$DDFF` |
| `$FE00–$FE9F` | 160 B   | **OAM** — 40 sprites                    |
| `$FEA0–$FEFF` | 96 B    | Proibido — devolve `$FF`                |
| `$FF00–$FF7F` | 128 B   | Registos de I/O                         |
| `$FF80–$FFFE` | 127 B   | **HRAM** — RAM rápida na própria CPU    |
| `$FFFF`       | 1 B     | `IE` — interrupt enable                 |

Dois detalhes que mordem mais tarde:

- A **Echo RAM** não é um erro de documentação. Alguns jogos escrevem lá por engano
  e contam com o espelho. Implemente-a.
- A **HRAM** é o único lugar acessível durante o DMA de OAM. É por isso que as
  rotinas de DMA dos jogos são copiadas para lá antes de correrem.

### O header do cartucho

Vive em `$0100–$014F`, dentro do banco 0.

| Endereço      | Conteúdo                                          |
| ------------- | ------------------------------------------------- |
| `$0100–$0103` | Ponto de entrada (normalmente `NOP; JP $0150`)    |
| `$0104–$0133` | Logo da Nintendo — a boot ROM compara byte a byte |
| `$0134–$0143` | Título em ASCII                                   |
| `$0147`       | Tipo de cartucho (qual o MBC)                     |
| `$0148`       | Tamanho da ROM: `32 KiB << valor`                 |
| `$0149`       | Tamanho da RAM externa                            |
| `$014D`       | Checksum do header                                |

`src/cartridge.rs`:

```rust
use std::path::Path;

pub struct Cartridge {
    rom: Vec<u8>,
    ram: Vec<u8>,
    pub titulo: String,
    tipo: u8,
    // Estado do MBC — preenchido a sério no capítulo 9.
    rom_bank: usize,
    ram_bank: usize,
    ram_ligada: bool,
    modo_banking: bool,
}

impl Cartridge {
    pub fn carregar(caminho: &Path) -> std::io::Result<Self> {
        let rom = std::fs::read(caminho)?;
        assert!(rom.len() >= 0x8000, "ROM demasiado pequena: {} bytes", rom.len());

        let titulo = rom[0x0134..=0x0143]
            .iter()
            .take_while(|&&b| b != 0)
            .map(|&b| b as char)
            .collect::<String>()
            .trim()
            .to_string();

        let tipo = rom[0x0147];
        let ram_bytes = match rom[0x0149] {
            0x02 => 8 * 1024,
            0x03 => 32 * 1024,
            0x04 => 128 * 1024,
            0x05 => 64 * 1024,
            _ => 0,
        };

        println!("Título: {titulo}");
        println!("Tipo:   ${tipo:02X}");
        println!("ROM:    {} KiB ({} bancos)", rom.len() / 1024, rom.len() / 0x4000);
        println!("RAM:    {} KiB", ram_bytes / 1024);

        Ok(Self {
            rom,
            ram: vec![0; ram_bytes],
            titulo,
            tipo,
            rom_bank: 1,
            ram_bank: 0,
            ram_ligada: false,
            modo_banking: false,
        })
    }

    // Versão "ROM only" (32 KiB, sem MBC). O capítulo 9 substitui isto.
    pub fn read(&self, addr: u16) -> u8 {
        match addr {
            0x0000..=0x3FFF => self.rom[addr as usize],
            0x4000..=0x7FFF => {
                let off = self.rom_bank * 0x4000 + (addr as usize - 0x4000);
                *self.rom.get(off).unwrap_or(&0xFF)
            }
            0xA000..=0xBFFF => {
                if self.ram_ligada && !self.ram.is_empty() {
                    let off = self.ram_bank * 0x2000 + (addr as usize - 0xA000);
                    *self.ram.get(off).unwrap_or(&0xFF)
                } else {
                    0xFF
                }
            }
            _ => 0xFF,
        }
    }

    pub fn write(&mut self, _addr: u16, _valor: u8) {
        // Escrever na ROM não escreve nada — fala com o MBC. Capítulo 9.
    }
}
```

**Checkpoint 1** — `cargo run -- caminho/para/tetris.gb` imprime título, tipo e
tamanhos coerentes. Numa ROM de teste da Blargg você deve ver algo como
`Título: CPU_INSTRS`, `Tipo: $01`, `ROM: 64 KiB`.

---

## 2. A CPU SM83: registos e flags

### Os registos

Oito registos de 8 bits que se emparelham em quatro de 16 bits, mais `SP` e `PC`:

```
  A  F        AF     ← A é o acumulador; F são as flags
  B  C        BC
  D  E        DE
  H  L        HL     ← o par "ponteiro": (HL) aparece em metade das instruções
     SP              ← stack pointer
     PC              ← program counter
```

O registo `F` só usa os 4 bits de cima:

```
  bit:  7     6     5     4     3  2  1  0
        Z     N     H     C     0  0  0  0
        │     │     │     └── Carry: vai-um / vem-um em 8 ou 16 bits
        │     │     └──────── Half-carry: vai-um do bit 3 para o 4 (só serve ao DAA)
        │     └────────────── Negative: a última operação foi uma subtracção
        └──────────────────── Zero: o resultado deu 0
```

**Os 4 bits de baixo são sempre 0.** Escrever `$FF` em `F` (via `POP AF`) tem de
resultar em `$F0`. É um teste que a Blargg faz e que pega todo mundo.

`src/cpu/registers.rs`:

```rust
pub const FLAG_Z: u8 = 0b1000_0000;
pub const FLAG_N: u8 = 0b0100_0000;
pub const FLAG_H: u8 = 0b0010_0000;
pub const FLAG_C: u8 = 0b0001_0000;

#[derive(Default, Clone, Copy, Debug)]
pub struct Registers {
    pub a: u8, pub f: u8,
    pub b: u8, pub c: u8,
    pub d: u8, pub e: u8,
    pub h: u8, pub l: u8,
    pub sp: u16,
    pub pc: u16,
}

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

    #[inline]
    pub fn af(&self) -> u16 {
        ((self.a as u16) << 8) | self.f as u16
    }

    #[inline]
    pub fn set_af(&mut self, v: u16) {
        self.a = (v >> 8) as u8;
        self.f = (v as u8) & 0xF0; // <- o nibble de baixo NUNCA guarda nada
    }

    #[inline]
    pub fn flag(&self, f: u8) -> bool {
        self.f & f != 0
    }

    #[inline]
    pub fn set_flag(&mut self, f: u8, ligada: bool) {
        if ligada { self.f |= f } else { self.f &= !f }
    }

    /// Estado dos registos imediatamente após a boot ROM da DMG.
    /// Use isto para pular a boot ROM e arrancar já no cartucho.
    pub fn pos_boot() -> Self {
        Self {
            a: 0x01, f: 0xB0,
            b: 0x00, c: 0x13,
            d: 0x00, e: 0xD8,
            h: 0x01, l: 0x4D,
            sp: 0xFFFE,
            pc: 0x0100,
        }
    }
}
```

### Aritmética que não entra em pânico

Em Rust, `255u8 + 1` faz _panic_ em modo debug. O SM83 dá a volta ao contador sem
se queixar. **Todas** as operações aritméticas do emulador usam `wrapping_add`,
`wrapping_sub`, `wrapping_mul`. Se vir um panic de _overflow_, você esqueceu de um.

`src/cpu/alu.rs` — o núcleo aritmético. Repare em como cada flag é calculada
_antes_ de o resultado ser guardado:

```rust
use super::registers::*;

impl super::Cpu {
    pub fn add(&mut self, v: u8) {
        let a = self.regs.a;
        let r = a.wrapping_add(v);
        self.regs.set_flag(FLAG_Z, r == 0);
        self.regs.set_flag(FLAG_N, false);
        self.regs.set_flag(FLAG_H, (a & 0xF) + (v & 0xF) > 0xF);
        self.regs.set_flag(FLAG_C, a as u16 + v as u16 > 0xFF);
        self.regs.a = r;
    }

    pub fn adc(&mut self, v: u8) {
        let a = self.regs.a;
        let c = self.regs.flag(FLAG_C) as u8;
        let r = a.wrapping_add(v).wrapping_add(c);
        self.regs.set_flag(FLAG_Z, r == 0);
        self.regs.set_flag(FLAG_N, false);
        self.regs.set_flag(FLAG_H, (a & 0xF) + (v & 0xF) + c > 0xF);
        self.regs.set_flag(FLAG_C, a as u16 + v as u16 + c as u16 > 0xFF);
        self.regs.a = r;
    }

    pub fn sub(&mut self, v: u8) {
        let a = self.regs.a;
        let r = a.wrapping_sub(v);
        self.regs.set_flag(FLAG_Z, r == 0);
        self.regs.set_flag(FLAG_N, true);
        self.regs.set_flag(FLAG_H, (a & 0xF) < (v & 0xF));
        self.regs.set_flag(FLAG_C, (a as u16) < (v as u16));
        self.regs.a = r;
    }

    pub fn sbc(&mut self, v: u8) {
        let a = self.regs.a;
        let c = self.regs.flag(FLAG_C) as u8;
        let r = a.wrapping_sub(v).wrapping_sub(c);
        self.regs.set_flag(FLAG_Z, r == 0);
        self.regs.set_flag(FLAG_N, true);
        self.regs.set_flag(FLAG_H, (a & 0xF) < (v & 0xF) + c);
        self.regs.set_flag(FLAG_C, (a as u16) < v as u16 + c as u16);
        self.regs.a = r;
    }

    pub fn and(&mut self, v: u8) {
        self.regs.a &= v;
        self.regs.f = FLAG_H;
        self.regs.set_flag(FLAG_Z, self.regs.a == 0);
    }

    pub fn or(&mut self, v: u8) {
        self.regs.a |= v;
        self.regs.f = 0;
        self.regs.set_flag(FLAG_Z, self.regs.a == 0);
    }

    pub fn xor(&mut self, v: u8) {
        self.regs.a ^= v;
        self.regs.f = 0;
        self.regs.set_flag(FLAG_Z, self.regs.a == 0);
    }

    /// CP é um SUB que deita o resultado fora — só interessam as flags.
    pub fn cp(&mut self, v: u8) {
        let a = self.regs.a;
        self.sub(v);
        self.regs.a = a;
    }

    /// INC/DEC de 8 bits NÃO mexem na flag C. Erro clássico.
    pub fn inc8(&mut self, v: u8) -> u8 {
        let r = v.wrapping_add(1);
        self.regs.set_flag(FLAG_Z, r == 0);
        self.regs.set_flag(FLAG_N, false);
        self.regs.set_flag(FLAG_H, v & 0xF == 0xF);
        r
    }

    pub fn dec8(&mut self, v: u8) -> u8 {
        let r = v.wrapping_sub(1);
        self.regs.set_flag(FLAG_Z, r == 0);
        self.regs.set_flag(FLAG_N, true);
        self.regs.set_flag(FLAG_H, v & 0xF == 0);
        r
    }

    /// ADD HL,rr: half-carry vem do bit 11, carry do bit 15. Z não é tocada.
    pub fn add_hl(&mut self, v: u16) {
        let hl = self.regs.hl();
        let r = hl.wrapping_add(v);
        self.regs.set_flag(FLAG_N, false);
        self.regs.set_flag(FLAG_H, (hl & 0x0FFF) + (v & 0x0FFF) > 0x0FFF);
        self.regs.set_flag(FLAG_C, hl as u32 + v as u32 > 0xFFFF);
        self.regs.set_hl(r);
    }

    /// ADD SP,e8 e LD HL,SP+e8: as flags saem da soma dos BYTES DE BAIXO,
    /// como se fosse aritmética de 8 bits. Z e N ficam a 0.
    pub fn add_sp_e8(&mut self, e: i8) -> u16 {
        let sp = self.regs.sp;
        let v = e as i16 as u16;
        self.regs.set_flag(FLAG_Z, false);
        self.regs.set_flag(FLAG_N, false);
        self.regs.set_flag(FLAG_H, (sp & 0x0F) + (v & 0x0F) > 0x0F);
        self.regs.set_flag(FLAG_C, (sp & 0xFF) + (v & 0xFF) > 0xFF);
        sp.wrapping_add(v)
    }

    /// DAA: corrige A para BCD depois de um ADD/SUB. É a instrução que mais
    /// gente implementa mal — copie esta versão e segue em frente.
    pub fn daa(&mut self) {
        let mut ajuste = 0u8;
        let mut carry = self.regs.flag(FLAG_C);
        let n = self.regs.flag(FLAG_N);

        if self.regs.flag(FLAG_H) || (!n && self.regs.a & 0x0F > 9) {
            ajuste |= 0x06;
        }
        if carry || (!n && self.regs.a > 0x99) {
            ajuste |= 0x60;
            carry = true;
        }

        self.regs.a = if n {
            self.regs.a.wrapping_sub(ajuste)
        } else {
            self.regs.a.wrapping_add(ajuste)
        };

        self.regs.set_flag(FLAG_Z, self.regs.a == 0);
        self.regs.set_flag(FLAG_H, false);
        self.regs.set_flag(FLAG_C, carry);
    }
}
```

**Checkpoint 2** — este teste tem de passar:

```rust
#[cfg(test)]
mod testes {
    use super::*;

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

---

## 3. O barramento (bus)

O `Bus` é o árbitro: recebe um endereço de 16 bits e decide quem responde. Toda a
gente — CPU, DMA, debugger — passa por aqui.

`src/bus.rs`:

```rust
use crate::apu::Apu;
use crate::cartridge::Cartridge;
use crate::joypad::Joypad;
use crate::ppu::Ppu;
use crate::timer::Timer;

// Bits do IF ($FF0F) e do IE ($FFFF), por ordem de prioridade.
pub const INT_VBLANK: u8 = 1 << 0;
pub const INT_STAT:   u8 = 1 << 1;
pub const INT_TIMER:  u8 = 1 << 2;
pub const INT_SERIAL: u8 = 1 << 3;
pub const INT_JOYPAD: u8 = 1 << 4;

pub struct Bus {
    pub cart: Cartridge,
    pub ppu: Ppu,
    pub timer: Timer,
    pub joypad: Joypad,
    pub apu: Apu,
    wram: [u8; 0x2000],
    hram: [u8; 0x7F],
    pub iflag: u8, // $FF0F — pedidos de interrupção pendentes
    pub ie: u8,    // $FFFF — quais é que estão autorizados
    /// Buffer da porta serial. As test ROMs da Blargg escrevem aqui os resultados.
    pub serial: String,
}

impl Bus {
    pub fn novo(cart: Cartridge) -> Self {
        Self {
            cart,
            ppu: Ppu::novo(),
            timer: Timer::novo(),
            joypad: Joypad::novo(),
            apu: Apu::novo(),
            wram: [0; 0x2000],
            hram: [0; 0x7F],
            iflag: 0,
            ie: 0,
            serial: String::new(),
        }
    }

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
            0xFF0F          => self.iflag | 0xE0,                 // bits 5-7 lidos a 1
            0xFF10..=0xFF3F => self.apu.read(addr),
            0xFF40..=0xFF4B => self.ppu.read_reg(addr),
            0xFF80..=0xFFFE => self.hram[addr as usize - 0xFF80],
            0xFFFF          => self.ie,
            _               => 0xFF,
        }
    }

    pub fn write(&mut self, addr: u16, v: u8) {
        match addr {
            0x0000..=0x7FFF => self.cart.write(addr, v),          // fala com o MBC
            0x8000..=0x9FFF => self.ppu.write_vram(addr, v),
            0xA000..=0xBFFF => self.cart.write(addr, v),
            0xC000..=0xDFFF => self.wram[addr as usize - 0xC000] = v,
            0xE000..=0xFDFF => self.wram[addr as usize - 0xE000] = v,
            0xFE00..=0xFE9F => self.ppu.write_oam(addr, v),
            0xFEA0..=0xFEFF => {}
            0xFF00          => self.joypad.write(v),
            0xFF01          => self.serial.push(v as char),       // truque para a Blargg
            0xFF04..=0xFF07 => self.timer.write(addr, v),
            0xFF0F          => self.iflag = v & 0x1F,
            0xFF10..=0xFF3F => self.apu.write(addr, v),
            0xFF46          => self.dma_oam(v),
            0xFF40..=0xFF4B => self.ppu.write_reg(addr, v),
            0xFF80..=0xFFFE => self.hram[addr as usize - 0xFF80] = v,
            0xFFFF          => self.ie = v,
            _               => {}
        }
    }

    /// DMA de OAM: escrever X em $FF46 copia $A0 bytes de $XX00 para $FE00.
    /// No console real demora 160 M-cycles e bloqueia quase tudo; aqui copiamos
    /// de uma vez. Nunca vi um jogo comercial dar por isso.
    fn dma_oam(&mut self, alto: u8) {
        let base = (alto as u16) << 8;
        for i in 0..0xA0u16 {
            let b = self.read(base + i);
            self.ppu.write_oam(0xFE00 + i, b);
        }
    }

    #[inline]
    pub fn pedir_interrupcao(&mut self, bit: u8) {
        self.iflag |= bit;
    }

    /// Avança todos os periféricos pelos ciclos que a CPU acabou de gastar.
    pub fn tick(&mut self, ciclos: u32) {
        self.timer.step(ciclos, &mut self.iflag);
        self.ppu.step(ciclos, &mut self.iflag);
        self.apu.step(ciclos);
    }
}
```

> **Porque é que `read` recebe `&self` e `dma_oam` precisa de `&mut self`?**
> Porque o DMA lê e escreve na mesma chamada. Se o _borrow checker_ te incomodar
> em código seu, o padrão mais simples é ler para uma variável local primeiro e
> só depois escrever — foi o que fizemos no `for` acima.

### Escrever em `$FF01`: a porta serial como console

O `self.serial.push(...)` acima não é hardware a sério, é um atalho deliberado.
As test ROMs da Blargg imprimem os resultados pela porta serial. Recolher os bytes
numa `String` te dá um console de depuração antes de ter um único pixel na tela
— e é assim que vai validar toda a CPU no capítulo 5.

**Checkpoint 3** — escreva um teste que grava em `$C000`, lê de `$E000` e recebe o
mesmo valor (echo RAM), e que ler de `$FEA0` devolve `$FF`.

---

## 4. Fetch–decode–execute

### A forma do opcode

Os 256 opcodes não são aleatórios. Vê-los como campos de bits te economiza centenas
de linhas. Escrevendo o opcode como `xxyyyzzz`:

```
   7   6   5   4   3   2   1   0
 ┌───────┬───────────┬───────────┐
 │   x   │     y     │     z     │
 └───────┴───────────┴───────────┘
     2 bits    3 bits     3 bits
```

Os campos `y` e `z` indexam quase sempre esta tabela de registos:

| índice  | 0   | 1   | 2   | 3   | 4   | 5   | 6        | 7   |
| ------- | --- | --- | --- | --- | --- | --- | -------- | --- |
| registo | B   | C   | D   | E   | H   | L   | **(HL)** | A   |

Com isso, dois blocos inteiros caem de uma vez:

- `x = 1` (`$40–$7F`) → **`LD y, z`** — 64 opcodes. A excepção é `$76`, que seria
  `LD (HL),(HL)` e é na verdade `HALT`.
- `x = 2` (`$80–$BF`) → **`ALU[y] A, z`**, onde `ALU` é
  `[ADD, ADC, SUB, SBC, AND, XOR, OR, CP]` — mais 64 opcodes.

Metade da tabela resolvida em vinte linhas.

### O esqueleto da CPU

`src/cpu/mod.rs`:

```rust
mod alu;
pub mod registers;

use crate::bus::*;
use registers::*;

pub struct Cpu {
    pub regs: Registers,
    pub ime: bool,          // interrupt master enable
    ime_pendente: bool,     // o EI só faz efeito DEPOIS da instrução seguinte
    pub halted: bool,
    halt_bug: bool,
}

impl Cpu {
    pub fn nova() -> Self {
        Self {
            regs: Registers::pos_boot(),
            ime: false,
            ime_pendente: false,
            halted: false,
            halt_bug: false,
        }
    }

    // ── acesso a memória ──────────────────────────────────────────────

    fn fetch8(&mut self, bus: &mut Bus) -> u8 {
        let b = bus.read(self.regs.pc);
        if self.halt_bug {
            // Bug do HALT: o PC não avança, o byte seguinte é lido duas vezes.
            self.halt_bug = false;
        } else {
            self.regs.pc = self.regs.pc.wrapping_add(1);
        }
        b
    }

    fn fetch16(&mut self, bus: &mut Bus) -> u16 {
        let lo = self.fetch8(bus) as u16;
        let hi = self.fetch8(bus) as u16;
        (hi << 8) | lo // little-endian, sempre
    }

    fn push(&mut self, bus: &mut Bus, v: u16) {
        self.regs.sp = self.regs.sp.wrapping_sub(1);
        bus.write(self.regs.sp, (v >> 8) as u8);
        self.regs.sp = self.regs.sp.wrapping_sub(1);
        bus.write(self.regs.sp, v as u8);
    }

    fn pop(&mut self, bus: &mut Bus) -> u16 {
        let lo = bus.read(self.regs.sp) as u16;
        self.regs.sp = self.regs.sp.wrapping_add(1);
        let hi = bus.read(self.regs.sp) as u16;
        self.regs.sp = self.regs.sp.wrapping_add(1);
        (hi << 8) | lo
    }

    // ── o campo z/y de 3 bits ─────────────────────────────────────────

    fn r_get(&mut self, i: u8, bus: &mut Bus) -> u8 {
        match i {
            0 => self.regs.b, 1 => self.regs.c,
            2 => self.regs.d, 3 => self.regs.e,
            4 => self.regs.h, 5 => self.regs.l,
            6 => bus.read(self.regs.hl()),
            _ => self.regs.a,
        }
    }

    fn r_set(&mut self, i: u8, v: u8, bus: &mut Bus) {
        match i {
            0 => self.regs.b = v, 1 => self.regs.c = v,
            2 => self.regs.d = v, 3 => self.regs.e = v,
            4 => self.regs.h = v, 5 => self.regs.l = v,
            6 => bus.write(self.regs.hl(), v),
            _ => self.regs.a = v,
        }
    }

    /// Custo extra quando o operando é (HL): mais um acesso à memória.
    #[inline]
    fn custo_hl(i: u8) -> u32 { if i == 6 { 4 } else { 0 } }

    fn condicao(&self, y: u8) -> bool {
        match y & 3 {
            0 => !self.regs.flag(FLAG_Z), // NZ
            1 =>  self.regs.flag(FLAG_Z), // Z
            2 => !self.regs.flag(FLAG_C), // NC
            _ =>  self.regs.flag(FLAG_C), // C
        }
    }
}
```

### O passo

```rust
impl Cpu {
    /// Executa uma instrução (ou serve uma interrupção). Devolve T-cycles.
    pub fn step(&mut self, bus: &mut Bus) -> u32 {
        // 1. Interrupções primeiro.
        if let Some(c) = self.servir_interrupcao(bus) {
            return c;
        }

        // 2. HALT: parado até haver um pedido pendente.
        if self.halted {
            return 4;
        }

        // 3. O EI só liga o IME depois de executada a instrução seguinte.
        let ligar_ime = self.ime_pendente;

        let op = self.fetch8(bus);
        let ciclos = self.executar(op, bus);

        if ligar_ime {
            self.ime = true;
            self.ime_pendente = false;
        }

        ciclos
    }

    fn servir_interrupcao(&mut self, bus: &mut Bus) -> Option<u32> {
        let pendentes = bus.ie & bus.iflag & 0x1F;
        if pendentes == 0 {
            return None;
        }

        // Um pedido pendente acorda a CPU mesmo com o IME desligado.
        self.halted = false;
        if !self.ime {
            return None;
        }

        self.ime = false;
        let n = pendentes.trailing_zeros() as u16; // o bit mais baixo tem prioridade
        bus.iflag &= !(1 << n);
        self.push(bus, self.regs.pc);
        self.regs.pc = 0x40 + n * 8; // $40 $48 $50 $58 $60
        Some(20)
    }
}
```

Os cinco vectores, por ordem de prioridade:

| Bit | Fonte      | Vector  |
| --- | ---------- | ------- |
| 0   | VBlank     | `$0040` |
| 1   | STAT (LCD) | `$0048` |
| 2   | Timer      | `$0050` |
| 3   | Serial     | `$0058` |
| 4   | Joypad     | `$0060` |

### O decodificador

```rust
impl Cpu {
    fn executar(&mut self, op: u8, bus: &mut Bus) -> u32 {
        let y = (op >> 3) & 7;
        let z = op & 7;

        match op {
            // ── x=1: LD r, r' (64 opcodes numa linha) ──────────────────
            0x76 => { self.halt(bus); 4 }
            0x40..=0x7F => {
                let v = self.r_get(z, bus);
                self.r_set(y, v, bus);
                4 + Self::custo_hl(y) + Self::custo_hl(z)
            }

            // ── x=2: ALU A, r (mais 64) ────────────────────────────────
            0x80..=0xBF => {
                let v = self.r_get(z, bus);
                self.alu(y, v);
                4 + Self::custo_hl(z)
            }

            // ── ALU A, n8 ──────────────────────────────────────────────
            0xC6 | 0xCE | 0xD6 | 0xDE | 0xE6 | 0xEE | 0xF6 | 0xFE => {
                let v = self.fetch8(bus);
                self.alu(y, v);
                8
            }

            // ── INC/DEC r ──────────────────────────────────────────────
            0x04 | 0x0C | 0x14 | 0x1C | 0x24 | 0x2C | 0x34 | 0x3C => {
                let v = self.r_get(y, bus);
                let r = self.inc8(v);
                self.r_set(y, r, bus);
                4 + Self::custo_hl(y) * 2
            }
            0x05 | 0x0D | 0x15 | 0x1D | 0x25 | 0x2D | 0x35 | 0x3D => {
                let v = self.r_get(y, bus);
                let r = self.dec8(v);
                self.r_set(y, r, bus);
                4 + Self::custo_hl(y) * 2
            }

            // ── LD r, n8 ───────────────────────────────────────────────
            0x06 | 0x0E | 0x16 | 0x1E | 0x26 | 0x2E | 0x36 | 0x3E => {
                let v = self.fetch8(bus);
                self.r_set(y, v, bus);
                8 + Self::custo_hl(y)
            }

            // ── 16 bits ────────────────────────────────────────────────
            0x01 => { let v = self.fetch16(bus); self.regs.set_bc(v); 12 }
            0x11 => { let v = self.fetch16(bus); self.regs.set_de(v); 12 }
            0x21 => { let v = self.fetch16(bus); self.regs.set_hl(v); 12 }
            0x31 => { self.regs.sp = self.fetch16(bus); 12 }

            0x03 => { let v = self.regs.bc().wrapping_add(1); self.regs.set_bc(v); 8 }
            0x13 => { let v = self.regs.de().wrapping_add(1); self.regs.set_de(v); 8 }
            0x23 => { let v = self.regs.hl().wrapping_add(1); self.regs.set_hl(v); 8 }
            0x33 => { self.regs.sp = self.regs.sp.wrapping_add(1); 8 }

            0x09 => { self.add_hl(self.regs.bc()); 8 }
            0x19 => { self.add_hl(self.regs.de()); 8 }
            0x29 => { self.add_hl(self.regs.hl()); 8 }
            0x39 => { self.add_hl(self.regs.sp);   8 }

            // ── memória via par de registos ────────────────────────────
            0x02 => { bus.write(self.regs.bc(), self.regs.a); 8 }
            0x12 => { bus.write(self.regs.de(), self.regs.a); 8 }
            0x0A => { self.regs.a = bus.read(self.regs.bc()); 8 }
            0x1A => { self.regs.a = bus.read(self.regs.de()); 8 }

            // LD (HL+),A e companhia — o pós-incremento poupa um INC HL
            0x22 => {
                bus.write(self.regs.hl(), self.regs.a);
                let v = self.regs.hl().wrapping_add(1);
                self.regs.set_hl(v);
                8
            }
            0x32 => {
                bus.write(self.regs.hl(), self.regs.a);
                let v = self.regs.hl().wrapping_sub(1);
                self.regs.set_hl(v);
                8
            }

            // ── I/O de página alta ($FF00 + n) ─────────────────────────
            0xE0 => { let n = self.fetch8(bus) as u16; bus.write(0xFF00 + n, self.regs.a); 12 }
            0xF0 => { let n = self.fetch8(bus) as u16; self.regs.a = bus.read(0xFF00 + n); 12 }
            0xE2 => { bus.write(0xFF00 + self.regs.c as u16, self.regs.a); 8 }
            0xF2 => { self.regs.a = bus.read(0xFF00 + self.regs.c as u16); 8 }
            0xEA => { let a = self.fetch16(bus); bus.write(a, self.regs.a); 16 }
            0xFA => { let a = self.fetch16(bus); self.regs.a = bus.read(a); 16 }

            // ── saltos (repara nos dois custos: tomado / não tomado) ───
            0x18 => { let e = self.fetch8(bus) as i8; self.jr(e); 12 }
            0x20 | 0x28 | 0x30 | 0x38 => {
                let e = self.fetch8(bus) as i8;
                if self.condicao(y) { self.jr(e); 12 } else { 8 }
            }
            0xC3 => { self.regs.pc = self.fetch16(bus); 16 }
            0xC2 | 0xCA | 0xD2 | 0xDA => {
                let a = self.fetch16(bus);
                if self.condicao(y) { self.regs.pc = a; 16 } else { 12 }
            }
            0xE9 => { self.regs.pc = self.regs.hl(); 4 } // JP HL: 4 ciclos, não 16

            0xCD => { let a = self.fetch16(bus); self.push(bus, self.regs.pc); self.regs.pc = a; 24 }
            0xC4 | 0xCC | 0xD4 | 0xDC => {
                let a = self.fetch16(bus);
                if self.condicao(y) {
                    self.push(bus, self.regs.pc);
                    self.regs.pc = a;
                    24
                } else { 12 }
            }
            0xC9 => { self.regs.pc = self.pop(bus); 16 }
            0xC0 | 0xC8 | 0xD0 | 0xD8 => {
                if self.condicao(y) { self.regs.pc = self.pop(bus); 20 } else { 8 }
            }
            0xD9 => { self.regs.pc = self.pop(bus); self.ime = true; 16 } // RETI

            // RST: chamada barata para $00,$08,...,$38
            0xC7 | 0xCF | 0xD7 | 0xDF | 0xE7 | 0xEF | 0xF7 | 0xFF => {
                self.push(bus, self.regs.pc);
                self.regs.pc = (y as u16) * 8;
                16
            }

            // ── pilha ──────────────────────────────────────────────────
            0xC1 => { let v = self.pop(bus); self.regs.set_bc(v); 12 }
            0xD1 => { let v = self.pop(bus); self.regs.set_de(v); 12 }
            0xE1 => { let v = self.pop(bus); self.regs.set_hl(v); 12 }
            0xF1 => { let v = self.pop(bus); self.regs.set_af(v); 12 } // mascara F!
            0xC5 => { self.push(bus, self.regs.bc()); 16 }
            0xD5 => { self.push(bus, self.regs.de()); 16 }
            0xE5 => { self.push(bus, self.regs.hl()); 16 }
            0xF5 => { self.push(bus, self.regs.af()); 16 }

            // ── controlo ───────────────────────────────────────────────
            0x00 => 4,                                    // NOP
            0x27 => { self.daa(); 4 }
            0x2F => {                                     // CPL
                self.regs.a = !self.regs.a;
                self.regs.set_flag(FLAG_N, true);
                self.regs.set_flag(FLAG_H, true);
                4
            }
            0x37 => {                                     // SCF
                self.regs.set_flag(FLAG_N, false);
                self.regs.set_flag(FLAG_H, false);
                self.regs.set_flag(FLAG_C, true);
                4
            }
            0x3F => {                                     // CCF
                let c = self.regs.flag(FLAG_C);
                self.regs.set_flag(FLAG_N, false);
                self.regs.set_flag(FLAG_H, false);
                self.regs.set_flag(FLAG_C, !c);
                4
            }
            0xF3 => { self.ime = false; self.ime_pendente = false; 4 } // DI
            0xFB => { self.ime_pendente = true; 4 }                    // EI

            0xCB => self.executar_cb(bus),

            // Opcodes que o SM83 não tem. No console real trancam a CPU.
            0xD3 | 0xDB | 0xDD | 0xE3 | 0xE4 | 0xEB | 0xEC | 0xED
            | 0xF4 | 0xFC | 0xFD => panic!("opcode inválido ${op:02X} em ${:04X}", self.regs.pc),

            _ => panic!("opcode ${op:02X} ainda não implementado (PC=${:04X})", self.regs.pc),
        }
    }

    fn alu(&mut self, op: u8, v: u8) {
        match op {
            0 => self.add(v), 1 => self.adc(v),
            2 => self.sub(v), 3 => self.sbc(v),
            4 => self.and(v), 5 => self.xor(v),
            6 => self.or(v),  _ => self.cp(v),
        }
    }

    fn jr(&mut self, e: i8) {
        self.regs.pc = self.regs.pc.wrapping_add(e as i16 as u16);
    }

    fn halt(&mut self, bus: &Bus) {
        if self.ime {
            self.halted = true;
        } else if bus.ie & bus.iflag & 0x1F != 0 {
            // O "HALT bug": com IME=0 e um pedido já pendente, a CPU não pára
            // e o byte seguinte é lido duas vezes.
            self.halt_bug = true;
        } else {
            self.halted = true;
        }
    }
}
```

> Faltam aqui alguns opcodes (`0x07/0x0F/0x17/0x1F`, `0x08`, `0xE8`, `0xF8`,
> `0xF9`, os `DEC rr`). Deixei-os de fora de propósito — implementá-los com a
> tabela de opcodes do gbdev ao lado é o melhor exercício deste capítulo, e o
> `panic!` do final te diz exatamente qual falta.

### O prefixo `$CB`

Mais 256 instruções, mas com uma estrutura ainda mais regular que a tabela principal:

```rust
impl Cpu {
    fn executar_cb(&mut self, bus: &mut Bus) -> u32 {
        let op = self.fetch8(bus);
        let x = op >> 6;
        let y = (op >> 3) & 7;
        let z = op & 7;
        let v = self.r_get(z, bus);

        match x {
            // $00-$3F: rotações e deslocamentos
            0 => {
                let r = match y {
                    0 => self.rlc(v), 1 => self.rrc(v),
                    2 => self.rl(v),  3 => self.rr(v),
                    4 => self.sla(v), 5 => self.sra(v),
                    6 => self.swap(v), _ => self.srl(v),
                };
                self.r_set(z, r, bus);
                8 + Self::custo_hl(z) * 2
            }
            // $40-$7F: BIT y, r — só lê, por isso custa menos em (HL)
            1 => {
                self.regs.set_flag(FLAG_Z, v & (1 << y) == 0);
                self.regs.set_flag(FLAG_N, false);
                self.regs.set_flag(FLAG_H, true);
                8 + Self::custo_hl(z)
            }
            // $80-$BF: RES y, r
            2 => {
                self.r_set(z, v & !(1 << y), bus);
                8 + Self::custo_hl(z) * 2
            }
            // $C0-$FF: SET y, r
            _ => {
                self.r_set(z, v | (1 << y), bus);
                8 + Self::custo_hl(z) * 2
            }
        }
    }
}
```

As oito operações de rotação, em `alu.rs`. Todas põem `N=0`, `H=0` e `C` = bit que
saiu; todas põem `Z` conforme o resultado — **excepto** as versões sem prefixo
(`RLCA`, `RLA`, `RRCA`, `RRA`, opcodes `$07 $17 $0F $1F`), que forçam `Z=0`.

```rust
impl super::Cpu {
    fn set_rot_flags(&mut self, r: u8, carry: bool) {
        self.regs.f = 0;
        self.regs.set_flag(FLAG_Z, r == 0);
        self.regs.set_flag(FLAG_C, carry);
    }

    pub fn rlc(&mut self, v: u8) -> u8 {
        let r = v.rotate_left(1);
        self.set_rot_flags(r, v & 0x80 != 0);
        r
    }
    pub fn rrc(&mut self, v: u8) -> u8 {
        let r = v.rotate_right(1);
        self.set_rot_flags(r, v & 0x01 != 0);
        r
    }
    pub fn rl(&mut self, v: u8) -> u8 {          // roda ATRAVÉS do carry
        let r = (v << 1) | self.regs.flag(FLAG_C) as u8;
        self.set_rot_flags(r, v & 0x80 != 0);
        r
    }
    pub fn rr(&mut self, v: u8) -> u8 {
        let r = (v >> 1) | ((self.regs.flag(FLAG_C) as u8) << 7);
        self.set_rot_flags(r, v & 0x01 != 0);
        r
    }
    pub fn sla(&mut self, v: u8) -> u8 {
        let r = v << 1;
        self.set_rot_flags(r, v & 0x80 != 0);
        r
    }
    pub fn sra(&mut self, v: u8) -> u8 {         // aritmético: o bit 7 mantém-se
        let r = (v >> 1) | (v & 0x80);
        self.set_rot_flags(r, v & 0x01 != 0);
        r
    }
    pub fn srl(&mut self, v: u8) -> u8 {         // lógico: entra 0
        let r = v >> 1;
        self.set_rot_flags(r, v & 0x01 != 0);
        r
    }
    pub fn swap(&mut self, v: u8) -> u8 {        // troca os nibbles; C fica a 0
        let r = v.rotate_left(4);
        self.set_rot_flags(r, false);
        r
    }
}
```

**Checkpoint 4** — a CPU roda milhares de instruções de uma ROM de teste sem
`panic!`. Um `panic!` com um opcode concreto não é uma falha, é a sua lista de
tarefas.

---

## 5. Timer e interrupções

### Os quatro registos

| Endereço | Nome   | O que é                                                         |
| -------- | ------ | --------------------------------------------------------------- |
| `$FF04`  | `DIV`  | Contador que sobe a **16 384 Hz**. Escrever nele põe a **zero** |
| `$FF05`  | `TIMA` | Contador programável. Ao transbordar, dispara a interrupção     |
| `$FF06`  | `TMA`  | Valor com que o `TIMA` é recarregado depois de transbordar      |
| `$FF07`  | `TAC`  | Bit 2 = ligado; bits 1-0 = frequência                           |

O detalhe que faz a diferença entre "funciona" e "passa os testes": **`DIV` não é
um contador de 8 bits**. É a metade alta de um contador interno de 16 bits que sobe
a cada T-cycle. E o `TIMA` não conta de forma independente — sobe quando um **bit
específico** desse mesmo contador desce de 1 para 0.

| `TAC & 3` | Frequência | Bit observado no contador |
| --------- | ---------- | ------------------------- |
| `00`      | 4 096 Hz   | 9                         |
| `01`      | 262 144 Hz | 3                         |
| `10`      | 65 536 Hz  | 5                         |
| `11`      | 16 384 Hz  | 7                         |

É por isto que escrever em `$FF04` pode fazer o `TIMA` subir de repente: pôr o
contador a zero faz o bit observado descer, e essa descida conta como um tique.
Vários jogos dependem disto sem saber.

`src/timer.rs`:

```rust
use crate::bus::INT_TIMER;

pub struct Timer {
    contador: u16, // os 16 bits internos; DIV são os 8 de cima
    tima: u8,
    tma: u8,
    tac: u8,
}

impl Timer {
    pub fn novo() -> Self {
        Self { contador: 0xABCC, tima: 0, tma: 0, tac: 0xF8 }
    }

    pub fn read(&self, addr: u16) -> u8 {
        match addr {
            0xFF04 => (self.contador >> 8) as u8,
            0xFF05 => self.tima,
            0xFF06 => self.tma,
            0xFF07 => self.tac | 0xF8, // bits 3-7 lidos sempre a 1
            _ => 0xFF,
        }
    }

    pub fn write(&mut self, addr: u16, v: u8) {
        match addr {
            0xFF04 => self.contador = 0, // qualquer escrita limpa os 16 bits
            0xFF05 => self.tima = v,
            0xFF06 => self.tma = v,
            0xFF07 => self.tac = v & 0x07,
            _ => {}
        }
    }

    #[inline]
    fn bit_observado(&self) -> u16 {
        match self.tac & 3 {
            0 => 1 << 9,
            1 => 1 << 3,
            2 => 1 << 5,
            _ => 1 << 7,
        }
    }

    /// Avança T-cycle a T-cycle e procura o flanco descendente.
    pub fn step(&mut self, ciclos: u32, iflag: &mut u8) {
        for _ in 0..ciclos {
            let antes = self.sinal();
            self.contador = self.contador.wrapping_add(1);
            let depois = self.sinal();

            if antes && !depois {
                let (novo, transbordou) = self.tima.overflowing_add(1);
                if transbordou {
                    // No console real o TIMA fica a 0 durante 4 ciclos antes de
                    // receber o TMA. Só os testes de precisão notam a diferença.
                    self.tima = self.tma;
                    *iflag |= INT_TIMER;
                } else {
                    self.tima = novo;
                }
            }
        }
    }

    #[inline]
    fn sinal(&self) -> bool {
        self.tac & 0x04 != 0 && self.contador & self.bit_observado() != 0
    }
}
```

### Ligar o serial da Blargg no `main`

Antes de ter tela, esta é a sua janela para dentro do emulador:

```rust
// dentro do loop principal, depois de cada step
if !bus.serial.is_empty() {
    print!("{}", bus.serial);
    bus.serial.clear();
    use std::io::Write;
    std::io::stdout().flush().ok();
}
```

**Checkpoint 5** — este é o grande. Baixe
[`cpu_instrs.gb`](https://github.com/retrio/gb-test-roms) da Blargg e rode-o.
No terminal tem de aparecer, um teste de cada vez:

```
cpu_instrs

01:ok  02:ok  03:ok  04:ok  05:ok  06:ok  07:ok  08:ok  09:ok  10:ok  11:ok

Passed all tests
```

Se falhar o `01:special`, é `DAA` ou `HALT`. Se falhar o `02:interrupts`, é o
timer ou a ordem de prioridade dos vectores. Se falhar o `09:op r,r`, é uma flag
de half-carry. Cada teste aponta para um lugar concreto — rode-os um a um com os
arquivos `individual/*.gb`.

---

## 6. PPU I: fundo e janela

Esta é a parte que transforma um interpretador num emulador. Aqui vai ver imagem.

### Como um tile é guardado: 2 bits por pixel, em planos

Um tile são 8×8 pixels com 4 cores possíveis, arrumados em **16 bytes**. Cada
linha ocupa 2 bytes: o primeiro tem o **bit 0** de cada um dos 8 pixels, o segundo
tem o **bit 1**. Não são dois pixels por byte — são dois _planos de bits_.

```
    byte baixo = $3C   0 0 1 1 1 1 0 0
    byte alto  = $7E   0 1 1 1 1 1 1 0
                       │ │ │ │ │ │ │ │
    cor do pixel  →    0 2 3 3 3 3 2 0
                       ^
                       cor = (alto_bit << 1) | baixo_bit
```

O pixel mais à esquerda é o **bit 7**, não o bit 0. Inverter isto te dá tiles
espelhados — um bug bonito e fácil de diagnosticar.

```rust
#[inline]
fn cor_do_pixel(baixo: u8, alto: u8, x: u8) -> u8 {
    let bit = 7 - (x & 7);
    (((alto >> bit) & 1) << 1) | ((baixo >> bit) & 1)
}
```

### A VRAM

| Intervalo     | Conteúdo                             |
| ------------- | ------------------------------------ |
| `$8000–$97FF` | **Tile data** — 384 tiles × 16 bytes |
| `$9800–$9BFF` | **Tile map 0** — 32 × 32 índices     |
| `$9C00–$9FFF` | **Tile map 1** — 32 × 32 índices     |

O mapa é de 32×32 tiles = **256×256 pixels**; a tela é 160×144. `SCY`/`SCX`
dizem onde está a janela de visualização dentro desse mapa, e o mapa **dá a volta**
nas bordas — é assim que se faz scroll infinito com dois registos.

Há dois modos de endereçar os tiles, escolhidos pelo bit 4 do `LCDC`:

- **bit 4 = 1:** base `$8000`, índice **sem sinal** (`0–255`) → tiles `$8000–$8FFF`
- **bit 4 = 0:** base `$9000`, índice **com sinal** (`-128–127`) → tiles `$8800–$97FF`

Os sprites usam **sempre** o modo sem sinal a partir de `$8000`.

### Os registos

| Endereço | Nome   | Notas                                                                             |
| -------- | ------ | --------------------------------------------------------------------------------- |
| `$FF40`  | `LCDC` | Controlo. Ver bits abaixo                                                         |
| `$FF41`  | `STAT` | Bits 0-1 = modo (só leitura), bit 2 = `LY==LYC`, bits 3-6 = fontes de interrupção |
| `$FF42`  | `SCY`  | Scroll vertical do fundo                                                          |
| `$FF43`  | `SCX`  | Scroll horizontal do fundo                                                        |
| `$FF44`  | `LY`   | Linha atual, 0-153. **Só leitura**                                                |
| `$FF45`  | `LYC`  | Linha a comparar; dispara interrupção STAT                                        |
| `$FF47`  | `BGP`  | Paleta do fundo                                                                   |
| `$FF48`  | `OBP0` | Paleta 0 dos sprites                                                              |
| `$FF49`  | `OBP1` | Paleta 1 dos sprites                                                              |
| `$FF4A`  | `WY`   | Y da janela                                                                       |
| `$FF4B`  | `WX`   | X da janela **+ 7**                                                               |

Bits do `LCDC`:

| Bit | Significado                                       |
| --- | ------------------------------------------------- |
| 7   | LCD ligado                                        |
| 6   | Mapa da janela (`0` = `$9800`, `1` = `$9C00`)     |
| 5   | Janela visível                                    |
| 4   | Endereçamento dos tiles (`1` = `$8000` sem sinal) |
| 3   | Mapa do fundo (`0` = `$9800`, `1` = `$9C00`)      |
| 2   | Altura dos sprites (`0` = 8×8, `1` = 8×16)        |
| 1   | Sprites visíveis                                  |
| 0   | Fundo e janela visíveis                           |

As paletas mapeiam os 4 índices de cor em 4 tons, 2 bits cada:

```
BGP = $E4 = 11 10 01 00
             │  │  │  └── índice 0 → tom 0 (mais claro)
             │  │  └───── índice 1 → tom 1
             │  └──────── índice 2 → tom 2
             └─────────── índice 3 → tom 3 (mais escuro)
```

Os jogos animam coisas só mexendo na paleta — é assim que se faz um _fade to black_
sem tocar num único tile.

### O tempo de uma linha

Cada scanline dura **456 dots** (= T-cycles na DMG) e passa por três modos:

```
 dot 0                80                 ~252                        456
   ├──── Modo 2 ──────┼───── Modo 3 ──────┼────────── Modo 0 ──────────┤
   │   OAM scan       │     desenho       │          HBlank            │
   │   (80 dots)      │  (172-289 dots)   │      (o que sobra)         │

 linhas 0-143: os três modos acima
 linhas 144-153: Modo 1 (VBlank) — 10 linhas × 456 = 4560 dots

 total: 154 × 456 = 70 224 dots por frame → 59,73 fps
```

Em Modo 2 a CPU não pode tocar na OAM; em Modo 3 nem na OAM nem na VRAM. Por isso
os jogos fazem o grosso das atualizações gráficas durante o VBlank.

Vamos desenhar **uma linha inteira de uma vez**, no fim do modo 2. Não é como o
hardware funciona (a PPU cospe um pixel por dot através de um FIFO), mas é
indistinguível para praticamente todos os jogos comerciais e é dez vezes mais
simples de escrever.

`src/ppu.rs`:

```rust
use crate::bus::{INT_STAT, INT_VBLANK};

pub const LARGURA: usize = 160;
pub const ALTURA: usize = 144;

pub struct Ppu {
    vram: [u8; 0x2000],
    oam: [u8; 0xA0],

    pub lcdc: u8, pub stat: u8,
    pub scy: u8, pub scx: u8,
    pub ly: u8, pub lyc: u8,
    pub bgp: u8, pub obp0: u8, pub obp1: u8,
    pub wy: u8, pub wx: u8,

    dots: u32,
    /// Contador próprio da janela: só avança nas linhas em que a janela aparece.
    linha_janela: u8,

    /// Tons finais 0-3, com a paleta já aplicada.
    pub framebuffer: [u8; LARGURA * ALTURA],
    /// Prioridade do fundo por pixel, para os sprites consultarem (cap. 7).
    fundo_opaco: [bool; LARGURA],
    pub frame_pronto: bool,
}

impl Ppu {
    pub fn novo() -> Self {
        Self {
            vram: [0; 0x2000],
            oam: [0; 0xA0],
            lcdc: 0x91, stat: 0x85,
            scy: 0, scx: 0, ly: 0, lyc: 0,
            bgp: 0xFC, obp0: 0xFF, obp1: 0xFF,
            wy: 0, wx: 0,
            dots: 0,
            linha_janela: 0,
            framebuffer: [0; LARGURA * ALTURA],
            fundo_opaco: [false; LARGURA],
            frame_pronto: false,
        }
    }

    pub fn read_vram(&self, a: u16) -> u8 { self.vram[a as usize - 0x8000] }
    pub fn write_vram(&mut self, a: u16, v: u8) { self.vram[a as usize - 0x8000] = v }
    pub fn read_oam(&self, a: u16) -> u8 { self.oam[a as usize - 0xFE00] }
    pub fn write_oam(&mut self, a: u16, v: u8) { self.oam[a as usize - 0xFE00] = v }

    pub fn read_reg(&self, a: u16) -> u8 {
        match a {
            0xFF40 => self.lcdc,
            0xFF41 => self.stat | 0x80,
            0xFF42 => self.scy,
            0xFF43 => self.scx,
            0xFF44 => self.ly,
            0xFF45 => self.lyc,
            0xFF47 => self.bgp,
            0xFF48 => self.obp0,
            0xFF49 => self.obp1,
            0xFF4A => self.wy,
            0xFF4B => self.wx,
            _ => 0xFF,
        }
    }

    pub fn write_reg(&mut self, a: u16, v: u8) {
        match a {
            0xFF40 => {
                let estava_ligado = self.lcdc & 0x80 != 0;
                self.lcdc = v;
                if estava_ligado && v & 0x80 == 0 {
                    // Desligar o LCD repõe LY=0 e o modo 0.
                    self.ly = 0;
                    self.dots = 0;
                    self.stat &= !0x03;
                    self.linha_janela = 0;
                }
            }
            0xFF41 => self.stat = (self.stat & 0x07) | (v & 0x78), // bits 0-2 só leitura
            0xFF42 => self.scy = v,
            0xFF43 => self.scx = v,
            0xFF44 => {}                                           // LY é só leitura
            0xFF45 => self.lyc = v,
            0xFF47 => self.bgp = v,
            0xFF48 => self.obp0 = v,
            0xFF49 => self.obp1 = v,
            0xFF4A => self.wy = v,
            0xFF4B => self.wx = v,
            _ => {}
        }
    }
}
```

### A máquina de estados

```rust
impl Ppu {
    pub fn step(&mut self, ciclos: u32, iflag: &mut u8) {
        if self.lcdc & 0x80 == 0 {
            return; // LCD desligado: a PPU não conta dots
        }

        self.dots += ciclos;
        if self.dots < 456 {
            return;
        }
        self.dots -= 456;

        // Uma linha completa passou.
        if self.ly < ALTURA as u8 {
            self.desenhar_linha();
        }

        self.ly = (self.ly + 1) % 154;

        if self.ly == ALTURA as u8 {
            // Entrámos em VBlank.
            *iflag |= INT_VBLANK;
            self.frame_pronto = true;
            self.linha_janela = 0;
            if self.stat & 0x10 != 0 { *iflag |= INT_STAT; } // fonte: modo 1
        }

        // LY == LYC
        let coincide = self.ly == self.lyc;
        self.stat = (self.stat & !0x04) | ((coincide as u8) << 2);
        if coincide && self.stat & 0x40 != 0 {
            *iflag |= INT_STAT;
        }

        // Modo em STAT (aproximação: já estamos no fim da linha)
        let modo = if self.ly >= ALTURA as u8 { 1 } else { 0 };
        self.stat = (self.stat & !0x03) | modo;
    }
}
```

> Esta versão dispara a interrupção STAT uma vez por linha, no fim. Chega para
> os jogos que usam _raster effects_ simples (a barra de estado do Zelda, o
> split-screen do Pokémon). Quando quiser precisão, divida o `step` nos três
> modos e dispara a interrupção na transição correta.

### Desenhar a linha

```rust
impl Ppu {
    fn desenhar_linha(&mut self) {
        self.fundo_opaco = [false; LARGURA];

        if self.lcdc & 0x01 != 0 {
            self.desenhar_fundo();
            self.desenhar_janela();
        } else {
            // Bit 0 a 0: fundo e janela ficam brancos.
            let base = self.ly as usize * LARGURA;
            self.framebuffer[base..base + LARGURA].fill(0);
        }

        if self.lcdc & 0x02 != 0 {
            self.desenhar_sprites(); // capítulo 7
        }
    }

    /// Onde começa o tile `idx`, respeitando o modo de endereçamento do LCDC.
    #[inline]
    fn endereco_tile(&self, idx: u8) -> usize {
        if self.lcdc & 0x10 != 0 {
            idx as usize * 16                                  // base $8000, sem sinal
        } else {
            (0x1000 + (idx as i8 as i32) * 16) as usize        // base $9000, com sinal
        }
    }

    fn desenhar_fundo(&mut self) {
        let mapa = if self.lcdc & 0x08 != 0 { 0x1C00 } else { 0x1800 };
        let y = self.ly.wrapping_add(self.scy);       // dá a volta aos 256 px
        let linha_tile = (y / 8) as usize;
        let linha_dentro = (y % 8) as usize;

        for x in 0..LARGURA {
            let xx = (x as u8).wrapping_add(self.scx);
            let col = (xx / 8) as usize;

            let idx = self.vram[mapa + linha_tile * 32 + col];
            let end = self.endereco_tile(idx) + linha_dentro * 2;
            let cor = cor_do_pixel(self.vram[end], self.vram[end + 1], xx);

            self.framebuffer[self.ly as usize * LARGURA + x] = aplicar_paleta(self.bgp, cor);
            self.fundo_opaco[x] = cor != 0; // guarda o ÍNDICE, não o tom
        }
    }

    fn desenhar_janela(&mut self) {
        if self.lcdc & 0x20 == 0 || self.ly < self.wy || self.wx > 166 {
            return;
        }

        let mapa = if self.lcdc & 0x40 != 0 { 0x1C00 } else { 0x1800 };
        let y = self.linha_janela;
        let linha_tile = (y / 8) as usize;
        let linha_dentro = (y % 8) as usize;
        let inicio = self.wx.saturating_sub(7) as usize;
        let mut desenhou = false;

        for x in inicio..LARGURA {
            let xj = (x - inicio) as u8;
            let col = (xj / 8) as usize;

            let idx = self.vram[mapa + linha_tile * 32 + col];
            let end = self.endereco_tile(idx) + linha_dentro * 2;
            let cor = cor_do_pixel(self.vram[end], self.vram[end + 1], xj);

            self.framebuffer[self.ly as usize * LARGURA + x] = aplicar_paleta(self.bgp, cor);
            self.fundo_opaco[x] = cor != 0;
            desenhou = true;
        }

        // O contador da janela só avança nas linhas em que ela apareceu mesmo.
        // Ignorar isto parte o scroll de texto do Pokémon.
        if desenhou {
            self.linha_janela = self.linha_janela.wrapping_add(1);
        }
    }
}

#[inline]
fn aplicar_paleta(paleta: u8, cor: u8) -> u8 {
    (paleta >> (cor * 2)) & 0x03
}

#[inline]
fn cor_do_pixel(baixo: u8, alto: u8, x: u8) -> u8 {
    let bit = 7 - (x & 7);
    (((alto >> bit) & 1) << 1) | ((baixo >> bit) & 1)
}
```

### Pôr na tela

A paleta clássica da DMG, do tom 0 ao 3:

```rust
pub const PALETA_DMG: [u32; 4] = [0x9BBC0F, 0x8BAC0F, 0x306230, 0x0F380F];

// no loop principal, quando ppu.frame_pronto
for (i, &tom) in bus.ppu.framebuffer.iter().enumerate() {
    buffer[i] = PALETA_DMG[tom as usize];
}
window.update_with_buffer(&buffer, LARGURA, ALTURA)?;
bus.ppu.frame_pronto = false;
```

**Checkpoint 6** — rode uma ROM comercial qualquer. Você deve ver o logo da Nintendo,
a tela de título e o fundo do jogo — sem sprites, portanto sem peças de Tetris nem
personagens. Se vir tiles espelhados, o `7 - (x & 7)` está invertido. Se vir
lixo gráfico, o modo de endereçamento (bit 4 do `LCDC`) está trocado.

---

## 7. PPU II: sprites

### A OAM

160 bytes em `$FE00–$FE9F`: **40 sprites de 4 bytes** cada.

| Byte | Conteúdo       |
| ---- | -------------- |
| 0    | Y **+ 16**     |
| 1    | X **+ 8**      |
| 2    | Índice do tile |
| 3    | Flags          |

Os deslocamentos existem para que um sprite possa entrar e sair da tela pelas
bordas de cima e da esquerda. `Y = 16` é a linha 0; `Y = 0` esconde o sprite por
completo. No modo 8×16, o bit 0 do índice do tile é **ignorado** — o sprite ocupa
o par `idx & 0xFE` (topo) e `idx | 0x01` (fundo).

Flags:

| Bit | Significado                                                        |
| --- | ------------------------------------------------------------------ |
| 7   | `0` = sprite por cima de tudo; `1` = só por cima do tom 0 do fundo |
| 6   | Espelhar na vertical                                               |
| 5   | Espelhar na horizontal                                             |
| 4   | Paleta: `0` = `OBP0`, `1` = `OBP1`                                 |

### As duas regras que distinguem a DMG

1. **Máximo 10 sprites por linha.** Os que aparecem primeiro na OAM ganham; os
   restantes simplesmente não são desenhados. Jogos usam isto de propósito — se
   ignorar o limite, alguns efeitos deixam de funcionar.
2. **Prioridade: o `X` mais baixo ganha.** Em empate, ganha o índice mais baixo
   na OAM. (Na Game Boy Color a regra muda para só o índice da OAM.)

A cor 0 de um sprite é sempre **transparente** — não é "branco", é "não desenhe".

```rust
struct Sprite {
    y: i16,
    x: i16,
    tile: u8,
    flags: u8,
}

impl Ppu {
    fn desenhar_sprites(&mut self) {
        let altura: i16 = if self.lcdc & 0x04 != 0 { 16 } else { 8 };
        let ly = self.ly as i16;

        // 1. Varrer a OAM e ficar com os 10 primeiros que tocam nesta linha.
        let mut visiveis: Vec<Sprite> = Vec::with_capacity(10);
        for i in 0..40 {
            let b = i * 4;
            let y = self.oam[b] as i16 - 16;
            if ly < y || ly >= y + altura {
                continue;
            }
            visiveis.push(Sprite {
                y,
                x: self.oam[b + 1] as i16 - 8,
                tile: self.oam[b + 2],
                flags: self.oam[b + 3],
            });
            if visiveis.len() == 10 {
                break; // o limite do hardware
            }
        }

        // 2. Ordenar por prioridade. sort_by_key é estável, por isso empates de X
        //    mantêm a ordem da OAM — exatamente a regra da DMG.
        visiveis.sort_by_key(|s| s.x);

        // 3. Desenhar do menos prioritário para o mais prioritário, para que o
        //    mais prioritário fique por cima.
        for s in visiveis.iter().rev() {
            let mut linha = ly - s.y;
            if s.flags & 0x40 != 0 {
                linha = altura - 1 - linha; // espelho vertical
            }

            let tile = if altura == 16 { s.tile & 0xFE } else { s.tile };
            // Sprites usam SEMPRE a base $8000 com índice sem sinal.
            let end = tile as usize * 16 + linha as usize * 2;
            let baixo = self.vram[end];
            let alto = self.vram[end + 1];

            let paleta = if s.flags & 0x10 != 0 { self.obp1 } else { self.obp0 };

            for px in 0..8i16 {
                let x = s.x + px;
                if x < 0 || x >= LARGURA as i16 {
                    continue;
                }

                let bit_x = if s.flags & 0x20 != 0 { 7 - px } else { px };
                let cor = cor_do_pixel(baixo, alto, bit_x as u8);

                if cor == 0 {
                    continue; // transparente
                }
                if s.flags & 0x80 != 0 && self.fundo_opaco[x as usize] {
                    continue; // fundo tem prioridade sobre este sprite
                }

                self.framebuffer[self.ly as usize * LARGURA + x as usize] =
                    aplicar_paleta(paleta, cor);
            }
        }
    }
}
```

> **Alocação por linha.** O `Vec::with_capacity(10)` aloca 144 vezes por frame,
> 8600 vezes por segundo. Não se nota, mas quando quiser apertar, troque por um
> `[Sprite; 10]` mais um contador no `struct Ppu`.

**Checkpoint 7** — rode o
[**dmg-acid2**](https://github.com/mattcurrie/dmg-acid2). Desenha uma cara; a
imagem de referência está no repositório e cada feição corresponde a um
comportamento concreto (olhos = prioridade de sprites, boca = janela, etc.). Se a
cara sai certa, a sua PPU está boa para quase tudo. E o Tetris já deve ser
jogável — falta só reagir às teclas.

---

## 8. Input: o joypad

Um único registo, `$FF00`, e uma convenção que confunde todo mundo: **tudo é
ativo a zero**. `0` = seleccionado, `0` = pressionado.

```
  bit 7  6  5  4  3  2  1  0
         │  │  │  │  │  │  └── Direita / A
         │  │  │  │  │  └───── Esquerda / B
         │  │  │  │  └──────── Cima / Select
         │  │  │  └─────────── Baixo / Start
         │  │  └────────────── 0 = ler direções
         │  └───────────────── 0 = ler botões
```

A CPU escreve nos bits 4-5 para escolher a metade que quer ler, e os bits 0-3
passam a mostrar essa metade. Se escolher as duas ao mesmo tempo, as duas metades
aparecem misturadas por AND — um jogo que faça isso vê "Direita" e "A" como a
mesma coisa.

`src/joypad.rs`:

```rust
use crate::bus::INT_JOYPAD;

#[derive(Clone, Copy)]
pub enum Botao {
    Direita = 0, Esquerda = 1, Cima = 2, Baixo = 3,
    A = 4, B = 5, Select = 6, Start = 7,
}

pub struct Joypad {
    seleccao: u8, // bits 4-5 tal como escritos
    estado: u8,   // 1 = pressionado; bits 0-3 direções, 4-7 botões
}

impl Joypad {
    pub fn novo() -> Self {
        Self { seleccao: 0x30, estado: 0 }
    }

    pub fn write(&mut self, v: u8) {
        self.seleccao = v & 0x30;
    }

    pub fn read(&self) -> u8 {
        let mut nibble = 0x0F; // nada pressionado

        if self.seleccao & 0x10 == 0 {
            nibble &= !(self.estado & 0x0F);
        }
        if self.seleccao & 0x20 == 0 {
            nibble &= !(self.estado >> 4);
        }

        0xC0 | self.seleccao | nibble
    }

    pub fn definir(&mut self, b: Botao, pressionado: bool, iflag: &mut u8) {
        let bit = 1 << b as u8;
        let antes = self.estado;

        if pressionado { self.estado |= bit } else { self.estado &= !bit }

        // A interrupção dispara na transição de solto para pressionado.
        if pressionado && antes & bit == 0 {
            *iflag |= INT_JOYPAD;
        }
    }
}
```

No `main.rs`, uma vez por frame:

```rust
use minifb::Key;

const TECLAS: [(Key, Botao); 8] = [
    (Key::Right,     Botao::Direita),
    (Key::Left,      Botao::Esquerda),
    (Key::Up,        Botao::Cima),
    (Key::Down,      Botao::Baixo),
    (Key::X,         Botao::A),
    (Key::Z,         Botao::B),
    (Key::Backspace, Botao::Select),
    (Key::Enter,     Botao::Start),
];

for (tecla, botao) in TECLAS {
    let pressionado = window.is_key_down(tecla);
    bus.joypad.definir(botao, pressionado, &mut bus.iflag);
}
```

> A maior parte dos jogos não usa a interrupção do joypad — ficam consultando `$FF00` todos
> os frames. A interrupção serve sobretudo para acordar o console de um `STOP`.

**Checkpoint 8** — Tetris: o menu responde às setas, o Enter começa o jogo, as
peças caem e rodam. Já tem um emulador a sério.

---

## 9. MBC1: bancos e saves

Até aqui só rodam cartuchos de 32 KiB. Tudo que for maior usa um **MBC**, um
chip dentro do cartucho que comuta que pedaço da ROM aparece em `$4000–$7FFF`.

O MBC1 cobre a maioria dos jogos da primeira geração (Tetris é `ROM ONLY`, mas
Super Mario Land, Dr. Mario e os Zelda são MBC1).

### Como se fala com ele

Escrever na ROM não escreve nada — é assim que se enviam comandos ao MBC:

| Escrever em   | Efeito                                                          |
| ------------- | --------------------------------------------------------------- |
| `$0000–$1FFF` | RAM externa: `$0A` no nibble baixo liga, qualquer outro desliga |
| `$2000–$3FFF` | 5 bits de baixo do banco de ROM. **`0` é lido como `1`**        |
| `$4000–$5FFF` | 2 bits: banco de RAM **ou** bits 5-6 do banco de ROM            |
| `$6000–$7FFF` | Modo: `0` = ROM grande, `1` = RAM grande                        |

A regra do `0 → 1` tem uma consequência famosa: os bancos `$20`, `$40` e `$60`
não são acessíveis — pedi-los dá o banco seguinte. Jogos grandes contornam isto
deixando esses bancos vazios.

`src/cartridge.rs`, agora a sério:

```rust
#[derive(PartialEq, Clone, Copy)]
pub enum Mbc { Nenhum, Mbc1, Mbc3, Mbc5 }

impl Cartridge {
    fn banco_rom(&self) -> usize {
        match self.mbc {
            Mbc::Nenhum => 1,
            Mbc::Mbc1 => {
                let baixo = if self.rom_bank == 0 { 1 } else { self.rom_bank };
                let alto = if self.modo_banking { 0 } else { self.ram_bank << 5 };
                (alto | baixo) & (self.num_bancos_rom - 1) // máscara ao tamanho real
            }
            _ => self.rom_bank.max(1),
        }
    }

    fn banco_ram(&self) -> usize {
        if self.modo_banking { self.ram_bank } else { 0 }
    }

    pub fn read(&self, addr: u16) -> u8 {
        match addr {
            0x0000..=0x3FFF => self.rom[addr as usize],
            0x4000..=0x7FFF => {
                let off = self.banco_rom() * 0x4000 + (addr as usize - 0x4000);
                *self.rom.get(off).unwrap_or(&0xFF)
            }
            0xA000..=0xBFFF => {
                if !self.ram_ligada || self.ram.is_empty() {
                    return 0xFF;
                }
                let off = self.banco_ram() * 0x2000 + (addr as usize - 0xA000);
                *self.ram.get(off).unwrap_or(&0xFF)
            }
            _ => 0xFF,
        }
    }

    pub fn write(&mut self, addr: u16, v: u8) {
        match addr {
            0x0000..=0x1FFF => self.ram_ligada = v & 0x0F == 0x0A,
            0x2000..=0x3FFF => self.rom_bank = (v & 0x1F) as usize,
            0x4000..=0x5FFF => self.ram_bank = (v & 0x03) as usize,
            0x6000..=0x7FFF => self.modo_banking = v & 0x01 != 0,
            0xA000..=0xBFFF => {
                if self.ram_ligada && !self.ram.is_empty() {
                    let off = self.banco_ram() * 0x2000 + (addr as usize - 0xA000);
                    if let Some(b) = self.ram.get_mut(off) {
                        *b = v;
                        self.ram_suja = true; // marca para salvar o .sav
                    }
                }
            }
            _ => {}
        }
    }
}
```

Acrescente ao `struct Cartridge`: `mbc: Mbc`, `num_bancos_rom: usize`,
`ram_suja: bool`, `caminho_save: PathBuf`. No `carregar`, deduza o MBC do byte
`$0147`:

```rust
let mbc = match rom[0x0147] {
    0x00 | 0x08 | 0x09 => Mbc::Nenhum,
    0x01..=0x03 => Mbc::Mbc1,
    0x0F..=0x13 => Mbc::Mbc3,   // tem também relógio de tempo real
    0x19..=0x1E => Mbc::Mbc5,
    outro => panic!("MBC ${outro:02X} não suportado"),
};
let tem_bateria = matches!(rom[0x0147], 0x03 | 0x06 | 0x09 | 0x0D | 0x0F | 0x10 | 0x13 | 0x1B | 0x1E);
let num_bancos_rom = rom.len() / 0x4000;
```

### Saves

Cartuchos com bateria guardam a RAM externa. Um arquivo `.sav` ao lado da ROM
resolve, e é compatível com os outros emuladores:

```rust
impl Cartridge {
    fn carregar_save(&mut self) {
        if self.tem_bateria {
            if let Ok(dados) = std::fs::read(&self.caminho_save) {
                if dados.len() == self.ram.len() {
                    self.ram = dados;
                }
            }
        }
    }

    pub fn salvar(&mut self) {
        if self.tem_bateria && self.ram_suja && !self.ram.is_empty() {
            let _ = std::fs::write(&self.caminho_save, &self.ram);
            self.ram_suja = false;
        }
    }
}
```

Chame `salvar()` uma vez por segundo e à saída — não a cada escrita, ou
passas o tempo a escrever no disco.

**Checkpoint 9** — Super Mario Land arranca e a fase 1-1 roda. Num jogo com
bateria, salve, feche o emulador, reabra e o save está lá.

---

## 10. APU: som

O som é a parte com pior relação esforço/resultado: muitos detalhes, e um erro
nota-se logo no ouvido. A boa notícia é que dá para ter música reconhecível com
**um canal**, e os outros três encaixam depois no mesmo molde.

### Os quatro canais

| Canal | Registos      | O que faz                                    |
| ----- | ------------- | -------------------------------------------- |
| 1     | `$FF10–$FF14` | Onda quadrada **com sweep** de frequência    |
| 2     | `$FF16–$FF19` | Onda quadrada simples                        |
| 3     | `$FF1A–$FF1E` | Wave: 32 amostras de 4 bits em `$FF30–$FF3F` |
| 4     | `$FF20–$FF23` | Ruído, via LFSR                              |

Mais três registos globais: `$FF24` (volume), `$FF25` (que canal vai para que
coluna) e `$FF26` (ligar/desligar a APU e ver que canais estão ativos).

### O frame sequencer

Um relógio de **512 Hz** que distribui trabalho por 8 passos:

| Passo                | 0   | 1   | 2   | 3   | 4   | 5   | 6   | 7   |
| -------------------- | --- | --- | --- | --- | --- | --- | --- | --- |
| Comprimento (256 Hz) | ✓   |     | ✓   |     | ✓   |     | ✓   |     |
| Sweep (128 Hz)       |     |     | ✓   |     |     |     | ✓   |     |
| Envelope (64 Hz)     |     |     |     |     |     |     |     | ✓   |

512 Hz = um passo a cada 8192 T-cycles.

### O canal 2, do princípio ao fim

É o mais simples e o molde para o canal 1.

```rust
const DUTY: [u8; 4] = [
    0b0000_0001, // 12,5%
    0b1000_0001, // 25%
    0b1000_0111, // 50%
    0b0111_1110, // 75%
];

#[derive(Default)]
pub struct Quadrada {
    pub ligado: bool,
    duty: u8,
    passo_duty: u8,

    freq: u16,        // 0-2047; período = (2048 - freq) * 4 T-cycles
    timer: i32,

    comprimento: u8,
    comprimento_ligado: bool,

    volume: u8,       // 0-15
    vol_inicial: u8,
    envelope_sobe: bool,
    envelope_ritmo: u8,
    envelope_timer: u8,
}

impl Quadrada {
    /// Chamado a cada T-cycle (ou em lote, com um `for`).
    pub fn step(&mut self, ciclos: i32) {
        self.timer -= ciclos;
        while self.timer <= 0 {
            self.timer += (2048 - self.freq as i32) * 4;
            self.passo_duty = (self.passo_duty + 1) & 7;
        }
    }

    /// Amostra atual, 0.0 a 1.0.
    pub fn amostra(&self) -> f32 {
        if !self.ligado {
            return 0.0;
        }
        let bit = (DUTY[self.duty as usize] >> self.passo_duty) & 1;
        if bit != 0 { self.volume as f32 / 15.0 } else { 0.0 }
    }

    pub fn tick_comprimento(&mut self) {
        if self.comprimento_ligado && self.comprimento > 0 {
            self.comprimento -= 1;
            if self.comprimento == 0 {
                self.ligado = false;
            }
        }
    }

    pub fn tick_envelope(&mut self) {
        if self.envelope_ritmo == 0 {
            return;
        }
        self.envelope_timer = self.envelope_timer.saturating_sub(1);
        if self.envelope_timer == 0 {
            self.envelope_timer = self.envelope_ritmo;
            if self.envelope_sobe && self.volume < 15 {
                self.volume += 1;
            } else if !self.envelope_sobe && self.volume > 0 {
                self.volume -= 1;
            }
        }
    }

    /// Escrever com o bit 7 em NRx4 "dispara" o canal: recomeça tudo.
    pub fn trigger(&mut self) {
        self.ligado = true;
        if self.comprimento == 0 {
            self.comprimento = 64;
        }
        self.timer = (2048 - self.freq as i32) * 4;
        self.volume = self.vol_inicial;
        self.envelope_timer = self.envelope_ritmo;
    }

    pub fn write(&mut self, reg: u8, v: u8) {
        match reg {
            1 => { // NRx1: duty + comprimento
                self.duty = v >> 6;
                self.comprimento = 64 - (v & 0x3F);
            }
            2 => { // NRx2: envelope
                self.vol_inicial = v >> 4;
                self.envelope_sobe = v & 0x08 != 0;
                self.envelope_ritmo = v & 0x07;
                // Volume inicial 0 e envelope a descer = canal mudo (DAC desligado)
                if v & 0xF8 == 0 {
                    self.ligado = false;
                }
            }
            3 => self.freq = (self.freq & 0x0700) | v as u16,
            4 => {
                self.freq = (self.freq & 0x00FF) | (((v & 0x07) as u16) << 8);
                self.comprimento_ligado = v & 0x40 != 0;
                if v & 0x80 != 0 {
                    self.trigger();
                }
            }
            _ => {}
        }
    }
}
```

### Sair pela placa de som

O console produz amostras a 4,19 MHz; a placa de som quer 48 kHz. Um contador
simples faz a redução: emitir uma amostra a cada `4194304 / 48000 ≈ 87,4` ciclos.

```rust
const RITMO_SAIDA: f64 = 4_194_304.0 / 48_000.0;

pub struct Apu {
    pub ch2: Quadrada,
    ciclos_fs: u32,
    passo_fs: u8,
    contador_amostra: f64,
    pub buffer: std::sync::Arc<std::sync::Mutex<std::collections::VecDeque<f32>>>,
}

impl Apu {
    pub fn step(&mut self, ciclos: u32) {
        self.ch2.step(ciclos as i32);

        // frame sequencer: 512 Hz
        self.ciclos_fs += ciclos;
        while self.ciclos_fs >= 8192 {
            self.ciclos_fs -= 8192;
            match self.passo_fs {
                0 | 2 | 4 | 6 => self.ch2.tick_comprimento(),
                // os passos 2 e 6 tratam também do sweep do canal 1
                7 => self.ch2.tick_envelope(),
                _ => {}
            }
            self.passo_fs = (self.passo_fs + 1) & 7;
        }

        // amostragem para 48 kHz
        self.contador_amostra += ciclos as f64;
        while self.contador_amostra >= RITMO_SAIDA {
            self.contador_amostra -= RITMO_SAIDA;
            let s = self.ch2.amostra() * 0.25; // margem para os outros 3 canais
            let mut b = self.buffer.lock().unwrap();
            if b.len() < 8192 {
                b.push_back(s);
            }
        }
    }
}
```

E o lado do `cpal`, que roda em outra thread e vai buscar ao mesmo buffer:

```rust
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

pub fn iniciar_audio(
    buffer: std::sync::Arc<std::sync::Mutex<std::collections::VecDeque<f32>>>,
) -> cpal::Stream {
    let device = cpal::default_host().default_output_device().expect("sem saída de áudio");
    let config = cpal::StreamConfig {
        channels: 1,
        sample_rate: cpal::SampleRate(48_000),
        buffer_size: cpal::BufferSize::Default,
    };

    let stream = device
        .build_output_stream(
            &config,
            move |saida: &mut [f32], _| {
                let mut b = buffer.lock().unwrap();
                for amostra in saida.iter_mut() {
                    // Sem dados? Silêncio. Melhor um buraco do que um estalo.
                    *amostra = b.pop_front().unwrap_or(0.0);
                }
            },
            |e| eprintln!("erro de áudio: {e}"),
            None,
        )
        .expect("não consegui abrir a stream");

    stream.play().unwrap();
    stream
}
```

> **Guarde a `Stream` viva.** Se o `cpal::Stream` sair de âmbito, o áudio pára sem
> um único erro. Amarre-o a uma variável que viva tanto como o `main`.

Os outros três canais encaixam no mesmo molde: o canal 1 é este mais um sweep de
frequência; o 3 lê os 4 bits de uma tabela de 32 amostras em vez de uma onda de
duty; o 4 usa um LFSR de 15 bits em vez de um contador de duty.

**Checkpoint 10** — a música do menu do Tetris é reconhecível. Desafinada, sem
percussão, mas reconhecível.

---

## 11. Loop principal e sincronização

Duas constantes governam o ritmo:

```rust
pub const CICLOS_POR_FRAME: u32 = 70_224;   // 154 linhas × 456 dots
pub const FPS: f64 = 4_194_304.0 / 70_224.0; // 59,7275
```

`src/main.rs` completo:

```rust
mod apu; mod bus; mod cartridge; mod cpu; mod joypad; mod ppu; mod timer;

use bus::Bus;
use cartridge::Cartridge;
use cpu::Cpu;
use joypad::Botao;
use minifb::{Key, Window, WindowOptions};
use ppu::{ALTURA, LARGURA};
use std::time::{Duration, Instant};

const CICLOS_POR_FRAME: u32 = 70_224;
const PALETA_DMG: [u32; 4] = [0x9BBC0F, 0x8BAC0F, 0x306230, 0x0F380F];
const ESCALA: usize = 4;

const TECLAS: [(Key, Botao); 8] = [
    (Key::Right, Botao::Direita), (Key::Left, Botao::Esquerda),
    (Key::Up, Botao::Cima),       (Key::Down, Botao::Baixo),
    (Key::X, Botao::A),           (Key::Z, Botao::B),
    (Key::Backspace, Botao::Select), (Key::Enter, Botao::Start),
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let caminho = std::env::args().nth(1).ok_or("uso: gb <rom.gb>")?;
    let cart = Cartridge::carregar(std::path::Path::new(&caminho))?;

    let mut bus = Bus::novo(cart);
    let mut cpu = Cpu::nova();

    let _stream = apu::iniciar_audio(bus.apu.buffer.clone());

    let mut window = Window::new(
        &format!("gb — {}", bus.cart.titulo),
        LARGURA * ESCALA,
        ALTURA * ESCALA,
        WindowOptions::default(),
    )?;

    let mut pixels = vec![0u32; LARGURA * ALTURA];
    let duracao_frame = Duration::from_secs_f64(70_224.0 / 4_194_304.0);
    let mut ultimo_save = Instant::now();

    while window.is_open() && !window.is_key_down(Key::Escape) {
        let inicio = Instant::now();

        // 1. Input, uma vez por frame.
        for (tecla, botao) in TECLAS {
            bus.joypad.definir(botao, window.is_key_down(tecla), &mut bus.iflag);
        }

        // 2. Correr exatamente um frame de ciclos.
        let mut ciclos = 0u32;
        while ciclos < CICLOS_POR_FRAME {
            let c = cpu.step(&mut bus);
            bus.tick(c);
            ciclos += c;
        }

        // 3. Apresentar.
        for (px, &tom) in pixels.iter_mut().zip(bus.ppu.framebuffer.iter()) {
            *px = PALETA_DMG[tom as usize];
        }
        window.update_with_buffer(&pixels, LARGURA, ALTURA)?;
        bus.ppu.frame_pronto = false;

        // 4. Saída da porta serial (test ROMs).
        if !bus.serial.is_empty() {
            print!("{}", bus.serial);
            bus.serial.clear();
        }

        // 5. Save periódico.
        if ultimo_save.elapsed() > Duration::from_secs(1) {
            bus.cart.salvar();
            ultimo_save = Instant::now();
        }

        // 6. Ritmo.
        if let Some(sobra) = duracao_frame.checked_sub(inicio.elapsed()) {
            std::thread::sleep(sobra);
        }
    }

    bus.cart.salvar();
    Ok(())
}
```

### Sobre o ritmo

O `sleep` acima é a versão honesta e simples: o frame demora
`70224 / 4194304 = 16,74 ms`, e dormimos o que sobrar. Tem duas fraquezas:

- O `sleep` do sistema operativo tem granularidade de ~1 ms e tende a dormir
  **mais** do que se pede. O resultado é uma deriva lenta para baixo dos 59,7 fps.
- Não está sincronizado com o áudio, por isso o buffer da placa de som enche-se
  ou esvazia-se devagar e ouves estalos de minuto a minuto.

Quando isso incomodar, use o áudio como relógio: em vez de dormir um tempo fixo,
espera até o buffer de amostras descer abaixo de um limiar. A placa de som passa a
ditar o ritmo e o vídeo segue-a — é o que a maioria dos emuladores faz.

**Checkpoint 11** — imprima os fps reais e confirme que ficam em torno de 59,7.
Muito acima e o jogo roda rápido demais; muito abaixo e sente o _input lag_.

---

## 12. Testar e depurar

### As suites que interessam

| Suite                     | Testa                                    | Onde                        |
| ------------------------- | ---------------------------------------- | --------------------------- |
| **Blargg `cpu_instrs`**   | Os 512 opcodes e as flags                | `retrio/gb-test-roms`       |
| **Blargg `instr_timing`** | Ciclos de cada instrução                 | idem                        |
| **Blargg `mem_timing`**   | Ciclos dos acessos à memória             | idem                        |
| **dmg-acid2**             | PPU: fundo, janela, sprites, prioridades | `mattcurrie/dmg-acid2`      |
| **Mooneye Test Suite**    | Precisão ao ciclo (é dura)               | `Gekkio/mooneye-test-suite` |

Ordem sugerida: `cpu_instrs` → `dmg-acid2` → `instr_timing` → Mooneye. Não
perca tempo com a Mooneye antes das duas primeiras estarem verdes.

### O truque que resolve 90% dos bugs de CPU

O [**Gameboy Doctor**](https://github.com/robertheaton/gameboy-doctor) compara um
log seu com um log de referência e te diz **a instrução exata** onde divergiu.
Emita este formato, uma linha por instrução:

```
A:00 F:11 B:22 C:33 D:44 E:55 H:66 L:77 SP:8888 PC:9999 PCMEM:AA,BB,CC,DD
```

```rust
fn log_doctor(cpu: &Cpu, bus: &Bus) -> String {
    let r = &cpu.regs;
    format!(
        "A:{:02X} F:{:02X} B:{:02X} C:{:02X} D:{:02X} E:{:02X} H:{:02X} L:{:02X} \
         SP:{:04X} PC:{:04X} PCMEM:{:02X},{:02X},{:02X},{:02X}",
        r.a, r.f, r.b, r.c, r.d, r.e, r.h, r.l, r.sp, r.pc,
        bus.read(r.pc),
        bus.read(r.pc.wrapping_add(1)),
        bus.read(r.pc.wrapping_add(2)),
        bus.read(r.pc.wrapping_add(3)),
    )
}
```

O Gameboy Doctor exige que `LY` (`$FF44`) devolva sempre `$90` — tem uma opção
para isso, ou coloque um `if cfg!(feature = "doctor")` no seu `read_reg`.

### Um passo a passo mínimo

Vale mais do que qualquer `println!` espalhado:

```rust
// F1 pausa, F2 executa uma instrução, F3 despeja o estado
if window.is_key_pressed(Key::F2, minifb::KeyRepeat::No) {
    let c = cpu.step(&mut bus);
    bus.tick(c);
    println!("{}", log_doctor(&cpu, &bus));
}
```

### Ver a VRAM

Uma segunda janela com os 384 tiles desenhados numa grade de 16×24 te mostra
logo se o problema é _o que_ está na VRAM (bug de CPU/DMA) ou _como_ você está lendo
(bug de PPU). São trinta linhas de código e economizam horas.

---

## 13. Erros clássicos

Por ordem de frequência com que aparecem:

1. **Os 4 bits de baixo do `F`.** `POP AF` tem de mascarar com `0xF0`. Falha o
   teste `01:special` da Blargg.
2. **`INC`/`DEC` de 8 bits a mexer na flag `C`.** Não mexem. Os de 16 bits não
   mexem em flag nenhuma.
3. **Half-carry ao contrário no `SUB`.** É `(a & 0xF) < (v & 0xF)`, não `>`.
4. **O `EI` a ligar o `IME` de imediato.** Só liga depois da instrução seguinte.
   O padrão `EI; HALT` depende disto.
5. **`ADD SP,e8` e `LD HL,SP+e8` com flags de 16 bits.** Saem da soma dos bytes
   de baixo, como aritmética de 8 bits, e `Z` fica sempre a 0.
6. **O bit 7 do tile ser o pixel da esquerda.** Trocar dá tudo espelhado.
7. **Ignorar o limite de 10 sprites por linha.** Alguns efeitos deixam de
   funcionar.
8. **`Y` e `X` da OAM sem os deslocamentos de 16 e 8.** Tudo aparece deslocado
   para baixo e para a direita.
9. **O contador da janela a seguir o `LY`.** Tem de ser um contador próprio que
   só avança nas linhas em que a janela foi mesmo desenhada.
10. **`DIV` tratado como contador de 8 bits.** É a metade alta de um de 16.
11. **`banco_rom` sem a máscara ao número real de bancos.** Lê fora da ROM em
    jogos pequenos com MBC.
12. **Esquecer um `wrapping_*`.** Panic em debug, silêncio em release. Se só
    quebra em debug, é isto.

---

## 14. Próximos passos

Por ordem de dificuldade:

- **MBC3 e MBC5** — Pokémon (Gen 2) e quase tudo do fim da vida do console. O
  MBC3 traz um relógio de tempo real que continua contando com o console desligado.
- **Save states** — serialize CPU, bus, PPU, timer e cartucho com `serde`. É
  quase de graça se os seus `struct` não guardarem ponteiros, e paga-se sozinho
  em tempo de depuração.
- **Avançar o bus a cada M-cycle** — em vez de executar a instrução toda e só
  depois somar os ciclos, chame `bus.tick(4)` _dentro_ de cada acesso à memória.
  É o que os testes `mem_timing` querem, e o que permite efeitos de raster ao
  pixel.
- **O pixel FIFO da PPU** — substitua o desenho por linha pelo pipeline real de
  dois FIFOs. Necessário para os jogos que mexem no `SCX` no meio de uma linha.
- **Game Boy Color** — CPU em velocidade dupla, 8 bancos de WRAM, 2 bancos de
  VRAM, paletas de 15 bits com RGB. É quase um segundo emulador, mas em cima do
  mesmo esqueleto.

---

## 15. Referências

| Recurso                                                                       | Para quê                                                          |
| ----------------------------------------------------------------------------- | ----------------------------------------------------------------- |
| [**Pan Docs**](https://gbdev.io/pandocs/)                                     | A referência. Quando a dúvida for técnica, a resposta está aqui   |
| [**Tabela de opcodes**](https://gbdev.io/gb-opcodes/optables/)                | Os 512 opcodes com ciclos e flags                                 |
| [**gbops**](https://izik1.github.io/gbops/)                                   | Tabela alternativa, com as anotações de ciclos mais fáceis de ler |
| [**Blargg test ROMs**](https://github.com/retrio/gb-test-roms)                | A bateria de testes de CPU e timing                               |
| [**dmg-acid2**](https://github.com/mattcurrie/dmg-acid2)                      | Teste visual da PPU                                               |
| [**Mooneye Test Suite**](https://github.com/Gekkio/mooneye-test-suite)        | Precisão ao ciclo                                                 |
| [**Gameboy Doctor**](https://github.com/robertheaton/gameboy-doctor)          | Encontra a instrução exata onde a sua CPU diverge                 |
| [**The Ultimate Game Boy Talk**](https://www.youtube.com/watch?v=HyzD8pNlpwI) | 53 minutos que explicam o hardware melhor do que qualquer texto   |
| [**gbdev Discord**](https://gbdev.io/chat)                                    | Onde estão as pessoas que sabem responder                         |

---

## Ordem de trabalho, em resumo

```
cap. 0-1  →  projeto compila, ROM carrega          (uma tarde)
cap. 2-4  →  CPU executa instruções                 (o grosso do trabalho)
cap. 5    →  Blargg cpu_instrs passa ✅             (o marco que importa)
cap. 6-7  →  imagem na tela, dmg-acid2 passa ✅     (a parte gratificante)
cap. 8    →  jogável                                (uma hora)
cap. 9    →  jogos grandes e saves                  (uma tarde)
cap. 10   →  som                                    (fica para o fim, sempre)
```

Se o `cpu_instrs` passar, o resto é ladeira abaixo. É aí que a maioria das
pessoas desiste, e é aí que quase todo o trabalho difícil já está feito.
