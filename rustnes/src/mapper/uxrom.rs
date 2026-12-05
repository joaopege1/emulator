//! Mapper 2, UxROM. Castlevania, Contra, Mega Man, Duck Tales.
//!
//! Um registrador só: escrever qualquer coisa em $8000-$FFFF escolhe o banco
//! de 16 KB que aparece em $8000. O último banco fica sempre em $C000 (é lá
//! que estão os vetores e o código comum). O CHR quase sempre é RAM.

use super::{Mapper, em_banco};
use crate::cartucho::{Cartucho, Espelhamento};

const BANCO: usize = 0x4000;

pub struct UxRom {
    prg: Vec<u8>,
    chr: Vec<u8>,
    chr_ram: bool,
    banco: usize,
    espelhamento: Espelhamento,
}

impl UxRom {
    pub fn novo(cart: Cartucho) -> Self {
        Self {
            prg: cart.prg,
            chr: cart.chr,
            chr_ram: cart.chr_ram,
            banco: 0,
            espelhamento: cart.espelhamento,
        }
    }
}

impl Mapper for UxRom {
    fn cpu_read(&self, addr: u16) -> u8 {
        let desloc = (addr & 0x3FFF) as usize;
        match addr {
            0x8000..=0xBFFF => self.prg[em_banco(self.prg.len(), self.banco, BANCO, desloc)],
            0xC000..=0xFFFF => self.prg[self.prg.len() - BANCO + desloc],
            _ => 0,
        }
    }

    fn cpu_write(&mut self, addr: u16, val: u8) {
        if addr >= 0x8000 {
            self.banco = val as usize;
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
        self.espelhamento
    }
}

#[cfg(test)]
mod testes {
    use super::super::teste::numerado;
    use super::*;

    #[test]
    fn troca_o_banco_de_8000_e_fixa_o_ultimo() {
        let mut m = UxRom::novo(numerado(2, 8, 0)); // 128 KB: bancos de 16 KB 0-7
        assert_eq!(m.cpu_read(0x8000), 0, "começa no banco 0");
        assert_eq!(m.cpu_read(0xC000), 14, "último banco de 16 KB = bancos de 8 KB 14 e 15");
        m.cpu_write(0x8000, 3);
        assert_eq!(m.cpu_read(0x8000), 6);
        assert_eq!(m.cpu_read(0xC000), 14);
    }

    #[test]
    fn banco_que_nao_existe_da_a_volta() {
        let mut m = UxRom::novo(numerado(2, 8, 0));
        m.cpu_write(0xFFFF, 9); // só há 8 bancos: 9 vira 1
        assert_eq!(m.cpu_read(0x8000), 2);
    }
}
