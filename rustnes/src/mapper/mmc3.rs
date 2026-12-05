//! Mapper 4, MMC3 (Nintendo). Mega Man 3 a 6, Super Mario Bros. 3, Crystalis.
//!
//! Bancos pequenos: PRG em pedaços de 8 KB e CHR em pedaços de 1 e 2 KB,
//! escolhidos por 8 registradores (R0-R7). Escrever em $8000 diz qual deles
//! a próxima escrita em $8001 vai mudar.
//!
//! ```text
//!   CHR (bit 7 de $8000 = 0)        PRG (bit 6 de $8000 = 0)
//!   $0000-$07FF  R0 (2 KB)          $8000-$9FFF  R6
//!   $0800-$0FFF  R1 (2 KB)          $A000-$BFFF  R7
//!   $1000-$13FF  R2 (1 KB)          $C000-$DFFF  penúltimo banco
//!   $1400-$17FF  R3                 $E000-$FFFF  último banco
//!   $1800-$1BFF  R4
//!   $1C00-$1FFF  R5
//! ```
//!
//! Com o bit 7 ligado, as duas metades do CHR trocam de lugar; com o bit 6,
//! R6 e o penúltimo banco trocam de lugar.
//!
//! O MMC3 também conta as linhas que a PPU desenha e pode pedir uma IRQ numa
//! linha escolhida: é assim que um jogo deixa a barra de status parada
//! enquanto o resto da tela rola.

use super::{Mapper, PrgRam, em_banco};
use crate::cartucho::{Cartucho, Espelhamento};

pub struct Mmc3 {
    prg: Vec<u8>,
    chr: Vec<u8>,
    chr_ram: bool,
    ram: PrgRam,

    selecao: u8,
    r: [u8; 8],
    espelhamento: Espelhamento,
    quatro_telas: bool,

    irq_latch: u8,
    irq_contador: u8,
    irq_recarregar: bool,
    irq_ligada: bool,
    irq_pedida: bool,
}

impl Mmc3 {
    pub fn novo(cart: Cartucho) -> Self {
        Self {
            prg: cart.prg,
            chr: cart.chr,
            chr_ram: cart.chr_ram,
            ram: PrgRam::nova(cart.bateria),
            selecao: 0,
            r: [0, 2, 4, 5, 6, 7, 0, 1],
            quatro_telas: cart.espelhamento == Espelhamento::QuatroTelas,
            espelhamento: cart.espelhamento,
            irq_latch: 0,
            irq_contador: 0,
            irq_recarregar: false,
            irq_ligada: false,
            irq_pedida: false,
        }
    }

    fn indice_prg(&self, addr: u16) -> usize {
        let total = self.prg.len() / 0x2000;
        let penultimo = total - 2;
        let troca = self.selecao & 0x40 != 0;
        let r6 = (self.r[6] & 0x3F) as usize;
        let banco = match (addr >> 13) & 0x03 {
            0 => if troca { penultimo } else { r6 }, // $8000
            1 => (self.r[7] & 0x3F) as usize,          // $A000
            2 => if troca { r6 } else { penultimo },   // $C000
            _ => total - 1,                            // $E000
        };
        em_banco(self.prg.len(), banco, 0x2000, (addr & 0x1FFF) as usize)
    }

    fn indice_chr(&self, addr: u16) -> usize {
        let a = if self.selecao & 0x80 != 0 { addr ^ 0x1000 } else { addr } & 0x1FFF;
        let banco = match a >> 10 {
            0 => self.r[0] & 0xFE, // os registradores de 2 KB ignoram o bit 0
            1 => self.r[0] | 1,
            2 => self.r[1] & 0xFE,
            3 => self.r[1] | 1,
            n => self.r[n as usize - 2],
        };
        em_banco(self.chr.len(), banco as usize, 0x400, (addr & 0x3FF) as usize)
    }
}

impl Mapper for Mmc3 {
    fn cpu_read(&self, addr: u16) -> u8 {
        match addr {
            0x6000..=0x7FFF => self.ram.ler(addr),
            0x8000..=0xFFFF => self.prg[self.indice_prg(addr)],
            _ => 0,
        }
    }

    fn cpu_write(&mut self, addr: u16, val: u8) {
        let par = addr & 1 == 0;
        match addr {
            0x6000..=0x7FFF => self.ram.escrever(addr, val),
            0x8000..=0x9FFF if par => self.selecao = val,
            0x8000..=0x9FFF => self.r[(self.selecao & 0x07) as usize] = val,
            0xA000..=0xBFFF if par => {
                if !self.quatro_telas {
                    self.espelhamento =
                        if val & 1 == 0 { Espelhamento::Vertical } else { Espelhamento::Horizontal };
                }
            }
            0xA000..=0xBFFF => {} // proteção da PRG-RAM: ignorada
            0xC000..=0xDFFF if par => self.irq_latch = val,
            0xC000..=0xDFFF => {
                self.irq_contador = 0;
                self.irq_recarregar = true;
            }
            0xE000..=0xFFFF if par => {
                self.irq_ligada = false;
                self.irq_pedida = false; // também confirma uma IRQ pendente
            }
            0xE000..=0xFFFF => self.irq_ligada = true,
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

    /// O contador desce uma vez por linha. Chegando a zero com a IRQ ligada,
    /// pede a interrupção; zerado, recarrega com o latch na linha seguinte.
    fn linha_da_ppu(&mut self) {
        if self.irq_contador == 0 || self.irq_recarregar {
            self.irq_contador = self.irq_latch;
            self.irq_recarregar = false;
        } else {
            self.irq_contador -= 1;
        }
        if self.irq_contador == 0 && self.irq_ligada {
            self.irq_pedida = true;
        }
    }

    fn irq(&self) -> bool {
        self.irq_pedida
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
    use super::super::teste::numerado;
    use super::*;

    fn registrador(m: &mut Mmc3, n: u8, val: u8, selecao_extra: u8) {
        m.cpu_write(0x8000, n | selecao_extra);
        m.cpu_write(0x8001, val);
    }

    #[test]
    fn prg_em_bancos_de_8kb() {
        let mut m = Mmc3::novo(numerado(4, 8, 8)); // 128 KB: bancos de 8 KB 0-15
        registrador(&mut m, 6, 3, 0);
        registrador(&mut m, 7, 5, 0);
        assert_eq!(m.cpu_read(0x8000), 3);
        assert_eq!(m.cpu_read(0xA000), 5);
        assert_eq!(m.cpu_read(0xC000), 14, "penúltimo");
        assert_eq!(m.cpu_read(0xE000), 15, "último");
    }

    #[test]
    fn bit_6_troca_r6_com_o_penultimo() {
        let mut m = Mmc3::novo(numerado(4, 8, 8));
        registrador(&mut m, 6, 3, 0x40);
        assert_eq!(m.cpu_read(0x8000), 14);
        assert_eq!(m.cpu_read(0xC000), 3);
    }

    #[test]
    fn chr_em_bancos_de_2_e_1_kb() {
        let mut m = Mmc3::novo(numerado(4, 8, 8)); // 64 KB de CHR: bancos de 1 KB 0-63
        registrador(&mut m, 0, 9, 0); // 2 KB: o bit 0 é ignorado, fica 8 e 9
        registrador(&mut m, 2, 20, 0);
        assert_eq!(m.chr_read(0x0000), 8);
        assert_eq!(m.chr_read(0x0400), 9);
        assert_eq!(m.chr_read(0x1000), 20);
    }

    #[test]
    fn bit_7_troca_as_metades_do_chr() {
        let mut m = Mmc3::novo(numerado(4, 8, 8));
        registrador(&mut m, 0, 8, 0x80);
        registrador(&mut m, 2, 20, 0x80);
        assert_eq!(m.chr_read(0x0000), 20);
        assert_eq!(m.chr_read(0x1000), 8);
    }

    #[test]
    fn a000_escolhe_o_espelhamento() {
        let mut m = Mmc3::novo(numerado(4, 8, 8));
        m.cpu_write(0xA000, 1);
        assert_eq!(m.espelhamento(), Espelhamento::Horizontal);
        m.cpu_write(0xA000, 0);
        assert_eq!(m.espelhamento(), Espelhamento::Vertical);
    }

    #[test]
    fn irq_depois_de_latch_mais_uma_linhas() {
        let mut m = Mmc3::novo(numerado(4, 8, 8));
        m.cpu_write(0xC000, 3); // latch
        m.cpu_write(0xC001, 0); // recarregar
        m.cpu_write(0xE001, 0); // ligar
        for linha in 1..=3 {
            m.linha_da_ppu();
            assert!(!m.irq(), "linha {linha}");
        }
        m.linha_da_ppu(); // recarregou com 3 e desceu até 0
        assert!(m.irq());
        m.cpu_write(0xE000, 0);
        assert!(!m.irq(), "$E000 confirma e desliga");
    }
}
