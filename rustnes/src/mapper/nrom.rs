//! Mapper 0, NROM: nenhum circuito. 16 ou 32 KB de PRG e 8 KB de CHR, fixos.

use super::{Mapper, PrgRam};
use crate::cartucho::{Cartucho, Espelhamento};

pub struct Nrom {
    prg: Vec<u8>,
    chr: Vec<u8>,
    chr_ram: bool,
    /// 8 KB em $6000-$7FFF. O NROM de fábrica não tem; damos mesmo assim, como a
    /// maioria dos emuladores, porque é útil nos testes e nos nossos primeiros programas.
    ram: PrgRam,
    espelhamento: Espelhamento,
}

impl Nrom {
    pub fn novo(cart: Cartucho) -> Self {
        Self {
            prg: cart.prg,
            chr: cart.chr,
            chr_ram: cart.chr_ram,
            ram: PrgRam::nova(cart.bateria),
            espelhamento: cart.espelhamento,
        }
    }
}

impl Mapper for Nrom {
    fn cpu_read(&self, addr: u16) -> u8 {
        match addr {
            0x6000..=0x7FFF => self.ram.ler(addr),
            // Com 16 KB, o mesmo banco aparece em $8000 e em $C000: o resto da
            // divisão pelo tamanho faz o espelho. Com 32 KB, ele não muda nada.
            0x8000..=0xFFFF => self.prg[(addr - 0x8000) as usize % self.prg.len()],
            _ => 0,
        }
    }

    fn cpu_write(&mut self, addr: u16, val: u8) {
        if let 0x6000..=0x7FFF = addr {
            self.ram.escrever(addr, val);
        }
        // $8000-$FFFF é ROM: a escrita se perde.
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

    fn ram_salva(&self) -> Option<&[u8]> {
        self.ram.salva()
    }

    fn carregar_ram(&mut self, dados: &[u8]) {
        self.ram.carregar(dados);
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::cartucho::teste::ines;

    fn nrom(blocos_prg: u8, blocos_chr: u8, prg0: u8) -> Nrom {
        let mut b = ines(blocos_prg, blocos_chr, 0);
        b[16] = prg0; // primeiro byte do PRG
        Nrom::novo(Cartucho::de_bytes(&b).unwrap())
    }

    #[test]
    fn prg_de_16kb_aparece_duas_vezes() {
        let m = nrom(1, 1, 0x42);
        assert_eq!(m.cpu_read(0x8000), 0x42);
        assert_eq!(m.cpu_read(0xC000), 0x42);
    }

    #[test]
    fn prg_de_32kb_nao_se_repete() {
        let m = nrom(2, 1, 0x42);
        assert_eq!(m.cpu_read(0x8000), 0x42);
        assert_eq!(m.cpu_read(0xC000), 0x00);
    }

    #[test]
    fn escrever_na_rom_nao_muda_nada() {
        let mut m = nrom(2, 1, 0x42);
        m.cpu_write(0x8000, 0x99);
        assert_eq!(m.cpu_read(0x8000), 0x42);
    }

    #[test]
    fn prg_ram_guarda_e_devolve() {
        let mut m = nrom(2, 1, 0);
        m.cpu_write(0x6123, 0x77);
        assert_eq!(m.cpu_read(0x6123), 0x77);
    }

    #[test]
    fn chr_rom_ignora_escrita_e_chr_ram_aceita() {
        let mut rom = nrom(2, 1, 0);
        rom.chr_write(0x0010, 0x55);
        assert_eq!(rom.chr_read(0x0010), 0x00);

        let mut ram = nrom(2, 0, 0);
        ram.chr_write(0x0010, 0x55);
        assert_eq!(ram.chr_read(0x0010), 0x55);
    }
}
