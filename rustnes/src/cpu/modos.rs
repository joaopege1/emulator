//! Os 13 modos de endereçamento: de onde cada instrução tira o seu operando.
//!
//! A mesma instrução (LDA, por exemplo) existe em vários modos, e cada
//! combinação é um opcode diferente: $A9 é LDA #imediato, $AD é LDA absoluto.

use super::Cpu;
use crate::bus::Bus;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modo {
    Implicito,   // CLC           não há operando
    Acumulador,  // ASL A         o operando é o próprio A
    Imediato,    // LDA #$05      o byte logo depois do opcode
    PaginaZero,  // LDA $80       endereço de 1 byte: $0000-$00FF
    PaginaZeroX, // LDA $80,X     $80 + X, sem sair da página zero
    PaginaZeroY, // LDX $80,Y
    Relativo,    // BNE $C010     desvio de -128 a +127 a partir do PC
    Absoluto,    // LDA $1234
    AbsolutoX,   // LDA $1234,X
    AbsolutoY,   // LDA $1234,Y
    Indireto,    // JMP ($1234)   o destino está guardado em $1234-$1235
    IndiretoX,   // LDA ($80,X)   ponteiro na página zero, em $80 + X
    IndiretoY,   // LDA ($80),Y   ponteiro em $80, e soma Y ao endereço lido
}

impl Modo {
    /// Quantos bytes de operando vêm depois do opcode.
    pub fn bytes(self) -> u16 {
        match self {
            Modo::Implicito | Modo::Acumulador => 0,
            Modo::Absoluto | Modo::AbsolutoX | Modo::AbsolutoY | Modo::Indireto => 2,
            _ => 1,
        }
    }
}

// Um `impl Cpu` fora de cpu/mod.rs: o Rust deixa espalhar os métodos de um
// tipo por vários arquivos do mesmo crate.
impl Cpu {
    /// Lê o operando, avança o PC por cima dele e devolve o endereço efetivo.
    /// O `bool` diz se somar o índice fez o endereço mudar de página
    /// ($12FF + 1 = $1300): o 6502 gasta um ciclo a mais para corrigir o byte alto.
    pub(super) fn endereco(&mut self, bus: &mut Bus, modo: Modo) -> (u16, bool) {
        match modo {
            Modo::Implicito | Modo::Acumulador => (0, false),
            Modo::Imediato => {
                let addr = self.pc;
                self.pc = self.pc.wrapping_add(1);
                (addr, false)
            }
            Modo::PaginaZero => (self.ler_pc(bus) as u16, false),
            // A soma é feita em u8: $F8 + $10 dá a volta para $08, não vai a $0108.
            Modo::PaginaZeroX => (self.ler_pc(bus).wrapping_add(self.x) as u16, false),
            Modo::PaginaZeroY => (self.ler_pc(bus).wrapping_add(self.y) as u16, false),
            Modo::Relativo => {
                // `as i8` lê o byte como número com sinal; `as u16` estende o sinal,
                // então -5 vira $FFFB e a soma com wrapping subtrai 5.
                let desvio = self.ler_pc(bus) as i8;
                let alvo = self.pc.wrapping_add(desvio as u16);
                (alvo, pagina(self.pc) != pagina(alvo))
            }
            Modo::Absoluto => (self.ler_pc16(bus), false),
            Modo::AbsolutoX => indexar(self.ler_pc16(bus), self.x),
            Modo::AbsolutoY => indexar(self.ler_pc16(bus), self.y),
            Modo::Indireto => {
                let ptr = self.ler_pc16(bus);
                // Bug do 6502 original: se o ponteiro está no fim de uma página ($02FF),
                // o byte alto vem do começo da MESMA página ($0200), não de $0300.
                let ptr_alto = (ptr & 0xFF00) | (ptr.wrapping_add(1) & 0x00FF);
                (u16::from_le_bytes([bus.read(ptr), bus.read(ptr_alto)]), false)
            }
            Modo::IndiretoX => {
                let zp = self.ler_pc(bus).wrapping_add(self.x);
                (ler_zp16(bus, zp), false)
            }
            Modo::IndiretoY => {
                let zp = self.ler_pc(bus);
                indexar(ler_zp16(bus, zp), self.y)
            }
        }
    }
}

/// Um ponteiro de 16 bits na página zero. O segundo byte também dá a volta:
/// o ponteiro em $FF usa $FF e $00.
fn ler_zp16(bus: &mut Bus, zp: u8) -> u16 {
    u16::from_le_bytes([bus.read(zp as u16), bus.read(zp.wrapping_add(1) as u16)])
}

fn indexar(base: u16, indice: u8) -> (u16, bool) {
    let addr = base.wrapping_add(indice as u16);
    (addr, pagina(base) != pagina(addr))
}

fn pagina(addr: u16) -> u16 {
    addr & 0xFF00
}
