//! Mappers "discretos": feitos com chips de lógica comuns em vez de um chip
//! próprio. Um registrador só, que troca 32 KB de PRG e 8 KB de CHR de uma vez.
//! Muda só onde o registrador fica e quais bits fazem o quê:
//!
//!   11  Color Dreams   $8000-$FFFF  bits 0-1 PRG, bits 4-7 CHR
//!   66  GxROM          $8000-$FFFF  bits 4-5 PRG, bits 0-1 CHR
//!   79  NINA-03/06     $4100-$5FFF  bit 3 PRG,    bits 0-2 CHR

use super::{Mapper, em_banco};
use crate::cartucho::{Cartucho, Espelhamento};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tipo {
    ColorDreams,
    GxRom,
    Nina,
}

pub struct Discreto {
    tipo: Tipo,
    prg: Vec<u8>,
    chr: Vec<u8>,
    chr_ram: bool,
    banco_prg: usize,
    banco_chr: usize,
    espelhamento: Espelhamento,
}

impl Discreto {
    pub fn novo(cart: Cartucho, tipo: Tipo) -> Self {
        Self {
            tipo,
            prg: cart.prg,
            chr: cart.chr,
            chr_ram: cart.chr_ram,
            banco_prg: 0,
            banco_chr: 0,
            espelhamento: cart.espelhamento,
        }
    }

    fn indice_chr(&self, addr: u16) -> usize {
        em_banco(self.chr.len(), self.banco_chr, 0x2000, (addr & 0x1FFF) as usize)
    }
}

impl Mapper for Discreto {
    fn cpu_read(&self, addr: u16) -> u8 {
        match addr {
            0x8000..=0xFFFF => {
                self.prg[em_banco(self.prg.len(), self.banco_prg, 0x8000, (addr - 0x8000) as usize)]
            }
            _ => 0,
        }
    }

    fn cpu_write(&mut self, addr: u16, val: u8) {
        let v = val as usize;
        match (self.tipo, addr) {
            (Tipo::ColorDreams, 0x8000..=0xFFFF) => {
                self.banco_prg = v & 0x03;
                self.banco_chr = v >> 4;
            }
            (Tipo::GxRom, 0x8000..=0xFFFF) => {
                self.banco_prg = (v >> 4) & 0x03;
                self.banco_chr = v & 0x03;
            }
            // O NINA responde em $4100 e em todos os espelhos dele até $5FFF.
            (Tipo::Nina, 0x4100..=0x5FFF) if addr & 0xE100 == 0x4100 => {
                self.banco_prg = (v >> 3) & 0x01;
                self.banco_chr = v & 0x07;
            }
            _ => {}
        }
    }

    fn chr_read(&self, addr: u16) -> u8 {
        self.chr[self.indice_chr(addr)]
    }

    fn chr_write(&mut self, addr: u16, val: u8) {
        if self.chr_ram {
            let i = self.indice_chr(addr);
            self.chr[i] = val;
        }
    }

    fn espelhamento(&self) -> Espelhamento {
        self.espelhamento
    }
}

#[cfg(test)]
mod testes {
    use super::super::teste::numerado;
    use super::*;

    #[test]
    fn color_dreams() {
        let mut m = Discreto::novo(numerado(11, 4, 4), Tipo::ColorDreams); // 64 KB PRG, 32 KB CHR
        m.cpu_write(0x8000, 0x31); // PRG 1, CHR 3
        assert_eq!(m.cpu_read(0x8000), 4, "32 KB nº 1 = 8 KB nº 4");
        assert_eq!(m.chr_read(0x0000), 24, "8 KB nº 3 = 1 KB nº 24");
    }

    #[test]
    fn gxrom() {
        let mut m = Discreto::novo(numerado(66, 4, 4), Tipo::GxRom);
        m.cpu_write(0x8000, 0x13); // PRG 1, CHR 3
        assert_eq!(m.cpu_read(0x8000), 4);
        assert_eq!(m.chr_read(0x0000), 24);
    }

    #[test]
    fn nina_responde_em_4100_e_nao_na_rom() {
        let mut m = Discreto::novo(numerado(79, 4, 4), Tipo::Nina);
        m.cpu_write(0x8000, 0x0B); // não é o registrador dele
        assert_eq!(m.cpu_read(0x8000), 0);
        m.cpu_write(0x4100, 0x0B); // PRG 1, CHR 3
        assert_eq!(m.cpu_read(0x8000), 4);
        assert_eq!(m.chr_read(0x0000), 24);
        m.cpu_write(0x5F00, 0x02); // espelho de $4100: CHR 2
        assert_eq!(m.chr_read(0x0000), 16);
    }
}
