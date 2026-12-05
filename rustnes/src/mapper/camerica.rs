//! Mapper 71, Camerica/Codemasters (BF9093/BF9097). Micro Machines, Fire Hawk,
//! os Dizzy.
//!
//! Igual ao UxROM, mas o registrador do banco fica em $C000-$FFFF. A versão
//! BF9097 (Fire Hawk) ainda escolhe a tela única com o bit 4 em $8000-$9FFF.

use super::{Mapper, em_banco};
use crate::cartucho::{Cartucho, Espelhamento};

const BANCO: usize = 0x4000;

pub struct Camerica {
    prg: Vec<u8>,
    chr: Vec<u8>,
    chr_ram: bool,
    banco: usize,
    espelhamento: Espelhamento,
}

impl Camerica {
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

impl Mapper for Camerica {
    fn cpu_read(&self, addr: u16) -> u8 {
        let desloc = (addr & 0x3FFF) as usize;
        match addr {
            0x8000..=0xBFFF => self.prg[em_banco(self.prg.len(), self.banco, BANCO, desloc)],
            0xC000..=0xFFFF => self.prg[self.prg.len() - BANCO + desloc],
            _ => 0,
        }
    }

    fn cpu_write(&mut self, addr: u16, val: u8) {
        match addr {
            0x8000..=0x9FFF => {
                self.espelhamento =
                    if val & 0x10 != 0 { Espelhamento::UmaTelaB } else { Espelhamento::UmaTelaA };
            }
            0xC000..=0xFFFF => self.banco = (val & 0x0F) as usize,
            _ => {}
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
    fn banco_em_c000_e_ultimo_fixo() {
        let mut m = Camerica::novo(numerado(71, 8, 0));
        m.cpu_write(0x8000, 3); // não é o registrador do banco
        assert_eq!(m.cpu_read(0x8000), 0);
        m.cpu_write(0xC000, 3);
        assert_eq!(m.cpu_read(0x8000), 6);
        assert_eq!(m.cpu_read(0xC000), 14);
    }
}
