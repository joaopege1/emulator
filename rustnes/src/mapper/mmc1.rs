//! Mapper 1, MMC1 (Nintendo). Zelda, Metroid, Mega Man 2, Final Fantasy, Dragon Warrior.
//!
//! O jogo fala com ele um bit por vez: cada escrita em $8000-$FFFF empurra o
//! bit 0 do valor num registrador de deslocamento. Na quinta escrita, os 5 bits
//! juntos vão para um dos 4 registradores internos, escolhido pelo endereço
//! dessa última escrita:
//!
//!   $8000-$9FFF  controle: espelhamento (bits 0-1), modo do PRG (2-3), modo do CHR (4)
//!   $A000-$BFFF  banco de CHR 0
//!   $C000-$DFFF  banco de CHR 1
//!   $E000-$FFFF  banco de PRG
//!
//! Escrever um valor com o bit 7 ligado zera o deslocador no meio do caminho.
//!
//! O chip ignora a segunda de duas escritas em ciclos seguidos. Isso acontece
//! com INC e as outras instruções de ler-modificar-gravar, que escrevem o valor
//! antigo e, no ciclo seguinte, o novo. Muitos jogos resetam o MMC1 com um
//! `INC` num byte $FF da ROM: vale a primeira escrita ($FF, bit 7 ligado).

use super::{Mapper, PrgRam, em_banco};
use crate::cartucho::{Cartucho, Espelhamento};

const BANCO_PRG: usize = 0x4000;
const BANCO_CHR: usize = 0x1000;

pub struct Mmc1 {
    prg: Vec<u8>,
    chr: Vec<u8>,
    chr_ram: bool,
    ram: PrgRam,

    deslocador: u8,
    escritas: u8,
    ciclo: u64,
    ultima_escrita: u64,

    controle: u8,
    chr0: u8,
    chr1: u8,
    banco_prg: u8,
}

impl Mmc1 {
    pub fn novo(cart: Cartucho) -> Self {
        Self {
            prg: cart.prg,
            chr: cart.chr,
            chr_ram: cart.chr_ram,
            ram: PrgRam::nova(cart.bateria),
            deslocador: 0,
            escritas: 0,
            ciclo: 0,
            ultima_escrita: u64::MAX - 1,
            // Liga no modo 3 do PRG: o último banco fixo em $C000, onde estão os vetores.
            controle: 0x0C,
            chr0: 0,
            chr1: 0,
            banco_prg: 0,
        }
    }

    fn indice_prg(&self, addr: u16) -> usize {
        // SUROM (512 KB: Dragon Warrior III e IV): o bit 4 do banco de CHR 0
        // escolhe qual metade de 256 KB o resto do mapper enxerga.
        let metade = if self.prg.len() > 0x40000 { ((self.chr0 >> 4) & 1) as usize * 16 } else { 0 };
        let ultimo = (self.prg.len() / BANCO_PRG).min(16) - 1;
        let escolhido = (self.banco_prg & 0x0F) as usize;
        let alto = addr >= 0xC000;

        let banco = match (self.controle >> 2) & 0x03 {
            0 | 1 => (escolhido & !1) + alto as usize, // 32 KB de uma vez
            2 => if alto { escolhido } else { 0 },     // primeiro banco fixo em $8000
            _ => if alto { ultimo } else { escolhido }, // último banco fixo em $C000
        };
        em_banco(self.prg.len(), metade + banco, BANCO_PRG, (addr & 0x3FFF) as usize)
    }

    fn indice_chr(&self, addr: u16) -> usize {
        let desloc = (addr & 0x0FFF) as usize;
        let banco = if self.controle & 0x10 == 0 {
            // 8 KB de uma vez: o bit 0 do banco 0 é ignorado
            (self.chr0 & 0x1E) as usize + (addr >> 12) as usize
        } else if addr < 0x1000 {
            self.chr0 as usize
        } else {
            self.chr1 as usize
        };
        em_banco(self.chr.len(), banco, BANCO_CHR, desloc)
    }
}

impl Mapper for Mmc1 {
    fn cpu_read(&self, addr: u16) -> u8 {
        match addr {
            0x6000..=0x7FFF => self.ram.ler(addr),
            0x8000..=0xFFFF => self.prg[self.indice_prg(addr)],
            _ => 0,
        }
    }

    fn cpu_write(&mut self, addr: u16, val: u8) {
        match addr {
            0x6000..=0x7FFF => self.ram.escrever(addr, val),
            0x8000..=0xFFFF => {
                let seguida = self.ciclo == self.ultima_escrita.wrapping_add(1);
                self.ultima_escrita = self.ciclo;
                if seguida {
                    return;
                }
                if val & 0x80 != 0 {
                    self.deslocador = 0;
                    self.escritas = 0;
                    self.controle |= 0x0C;
                    return;
                }
                self.deslocador |= (val & 1) << self.escritas;
                self.escritas += 1;
                if self.escritas == 5 {
                    let v = self.deslocador;
                    match addr {
                        0x8000..=0x9FFF => self.controle = v,
                        0xA000..=0xBFFF => self.chr0 = v,
                        0xC000..=0xDFFF => self.chr1 = v,
                        _ => self.banco_prg = v,
                    }
                    self.deslocador = 0;
                    self.escritas = 0;
                }
            }
            _ => {}
        }
    }

    fn ciclo_de_cpu(&mut self) {
        self.ciclo += 1;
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
        match self.controle & 0x03 {
            0 => Espelhamento::UmaTelaA,
            1 => Espelhamento::UmaTelaB,
            2 => Espelhamento::Vertical,
            _ => Espelhamento::Horizontal,
        }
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

    /// Manda 5 bits, do menos para o mais significativo, como os jogos fazem.
    fn serial(m: &mut Mmc1, addr: u16, valor: u8) {
        for i in 0..5 {
            m.cpu_write(addr, (valor >> i) & 1);
        }
    }

    #[test]
    fn liga_com_o_ultimo_banco_em_c000() {
        let m = Mmc1::novo(numerado(1, 8, 2)); // 128 KB: bancos de 16 KB 0-7
        assert_eq!(m.cpu_read(0x8000), 0);
        assert_eq!(m.cpu_read(0xC000), 14);
    }

    #[test]
    fn cinco_escritas_trocam_o_banco() {
        let mut m = Mmc1::novo(numerado(1, 8, 2));
        serial(&mut m, 0xE000, 3);
        assert_eq!(m.cpu_read(0x8000), 6);
        assert_eq!(m.cpu_read(0xC000), 14, "o último continua fixo");
    }

    #[test]
    fn bit_7_recomeca_a_contagem() {
        let mut m = Mmc1::novo(numerado(1, 8, 2));
        m.cpu_write(0xE000, 1);
        m.cpu_write(0xE000, 1);
        m.cpu_write(0xE000, 0x80);
        serial(&mut m, 0xE000, 2);
        assert_eq!(m.cpu_read(0x8000), 4);
    }

    #[test]
    fn modo_2_fixa_o_primeiro_e_troca_c000() {
        let mut m = Mmc1::novo(numerado(1, 8, 2));
        serial(&mut m, 0x8000, 0b0_10_00); // controle: PRG modo 2
        serial(&mut m, 0xE000, 5);
        assert_eq!(m.cpu_read(0x8000), 0);
        assert_eq!(m.cpu_read(0xC000), 10);
    }

    #[test]
    fn modo_32kb_ignora_o_bit_0() {
        let mut m = Mmc1::novo(numerado(1, 8, 2));
        serial(&mut m, 0x8000, 0b0_00_00);
        serial(&mut m, 0xE000, 3); // 3 & !1 = 2: bancos de 16 KB 2 e 3
        assert_eq!(m.cpu_read(0x8000), 4);
        assert_eq!(m.cpu_read(0xC000), 6);
    }

    #[test]
    fn chr_em_dois_bancos_de_4kb() {
        let mut m = Mmc1::novo(numerado(1, 8, 2)); // 16 KB de CHR: bancos de 4 KB 0-3
        serial(&mut m, 0x8000, 0b1_11_00); // CHR em 4 KB
        serial(&mut m, 0xA000, 1);
        serial(&mut m, 0xC000, 3);
        assert_eq!(m.chr_read(0x0000), 4, "banco de 4 KB 1 = bancos de 1 KB 4-7");
        assert_eq!(m.chr_read(0x1000), 12);
    }

    #[test]
    fn espelhamento_pelo_controle() {
        let mut m = Mmc1::novo(numerado(1, 8, 2));
        for (bits, esperado) in [
            (0, Espelhamento::UmaTelaA),
            (1, Espelhamento::UmaTelaB),
            (2, Espelhamento::Vertical),
            (3, Espelhamento::Horizontal),
        ] {
            serial(&mut m, 0x8000, 0b0_11_00 | bits);
            assert_eq!(m.espelhamento(), esperado);
        }
    }

    #[test]
    fn surom_escolhe_a_metade_pelo_chr0() {
        let mut m = Mmc1::novo(numerado(1, 32, 0)); // 512 KB
        assert_eq!(m.cpu_read(0xC000), 30, "último banco da primeira metade (16 KB nº 15)");
        serial(&mut m, 0xA000, 0x10);
        assert_eq!(m.cpu_read(0xC000), 62, "último banco da segunda metade (16 KB nº 31)");
    }

    #[test]
    fn ram_com_bateria_vira_save() {
        let mut cart = numerado(1, 8, 2);
        cart.bateria = true;
        let mut m = Mmc1::novo(cart);
        m.cpu_write(0x6010, 0x42);
        assert_eq!(m.ram_salva().unwrap()[0x10], 0x42);
        assert!(Mmc1::novo(numerado(1, 8, 2)).ram_salva().is_none(), "sem bateria, sem save");
    }
}
