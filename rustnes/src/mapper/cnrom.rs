//! Mapper 3, CNROM. Arkanoid, Gradius, Adventure Island.
//!
//! O contrário do UxROM: o PRG é fixo (16 ou 32 KB, como no NROM) e
//! escrever em $8000-$FFFF troca o banco de 8 KB de CHR inteiro.

use super::{Mapper, em_banco};
use crate::cartucho::{Cartucho, Espelhamento};

pub struct CnRom {
    prg: Vec<u8>,
    chr: Vec<u8>,
    chr_ram: bool,
    banco_chr: usize,
    espelhamento: Espelhamento,
}

impl CnRom {
    pub fn novo(cart: Cartucho) -> Self {
        Self {
            prg: cart.prg,
            chr: cart.chr,
            chr_ram: cart.chr_ram,
            banco_chr: 0,
            espelhamento: cart.espelhamento,
        }
    }

    fn indice_chr(&self, addr: u16) -> usize {
        em_banco(self.chr.len(), self.banco_chr, 0x2000, (addr & 0x1FFF) as usize)
    }
}

impl Mapper for CnRom {
    fn cpu_read(&self, addr: u16) -> u8 {
        match addr {
            0x8000..=0xFFFF => self.prg[(addr - 0x8000) as usize % self.prg.len()],
            _ => 0,
        }
    }

    fn cpu_write(&mut self, addr: u16, val: u8) {
        if addr >= 0x8000 {
            self.banco_chr = val as usize;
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
    fn troca_o_chr_inteiro() {
        let mut m = CnRom::novo(numerado(3, 2, 4)); // 32 KB de CHR: 4 bancos de 8 KB
        assert_eq!(m.chr_read(0x0000), 0);
        m.cpu_write(0x8000, 2);
        assert_eq!(m.chr_read(0x0000), 16, "banco de 8 KB 2 = banco de 1 KB 16");
        assert_eq!(m.chr_read(0x1C00), 23);
    }

    #[test]
    fn prg_fica_parado() {
        let mut m = CnRom::novo(numerado(3, 2, 4));
        m.cpu_write(0x8000, 3);
        assert_eq!(m.cpu_read(0x8000), 0);
        assert_eq!(m.cpu_read(0xC000), 2);
    }
}
