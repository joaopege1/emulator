//! Mapper 7, AxROM (da Rare). Battletoads, Marble Madness, Wizards & Warriors II.
//!
//! Escrever em $8000-$FFFF troca os 32 KB de PRG de uma vez (bits 0-2) e
//! escolhe qual das duas nametables aparece nas quatro telas (bit 4). O CHR é RAM.

use super::{Mapper, em_banco};
use crate::cartucho::{Cartucho, Espelhamento};

pub struct AxRom {
    prg: Vec<u8>,
    chr: Vec<u8>,
    chr_ram: bool,
    banco: usize,
    tela_b: bool,
}

impl AxRom {
    pub fn novo(cart: Cartucho) -> Self {
        Self { prg: cart.prg, chr: cart.chr, chr_ram: cart.chr_ram, banco: 0, tela_b: false }
    }
}

impl Mapper for AxRom {
    fn cpu_read(&self, addr: u16) -> u8 {
        match addr {
            0x8000..=0xFFFF => {
                self.prg[em_banco(self.prg.len(), self.banco, 0x8000, (addr - 0x8000) as usize)]
            }
            _ => 0,
        }
    }

    fn cpu_write(&mut self, addr: u16, val: u8) {
        if addr >= 0x8000 {
            self.banco = (val & 0x07) as usize;
            self.tela_b = val & 0x10 != 0;
        }
    }

    fn chr_read(&self, addr: u16) -> u8 {
        self.chr[(addr & 0x1FFF) as usize]
    }

    fn chr_write(&mut self, addr: u16, val: u8) {
        if self.chr_ram {
            self.chr[(addr & 0x1FFF) as usize] = val;
        }
    }

    fn espelhamento(&self) -> Espelhamento {
        if self.tela_b { Espelhamento::UmaTelaB } else { Espelhamento::UmaTelaA }
    }
}

#[cfg(test)]
mod testes {
    use super::super::teste::numerado;
    use super::*;

    #[test]
    fn troca_32kb_e_escolhe_a_tela() {
        let mut m = AxRom::novo(numerado(7, 8, 0)); // 128 KB: 4 bancos de 32 KB
        assert_eq!(m.espelhamento(), Espelhamento::UmaTelaA);
        m.cpu_write(0x8000, 0x12); // banco 2, tela B
        assert_eq!(m.cpu_read(0x8000), 8);
        assert_eq!(m.cpu_read(0xE000), 11);
        assert_eq!(m.espelhamento(), Espelhamento::UmaTelaB);
    }
}
