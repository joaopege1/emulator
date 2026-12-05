//! O mapa de memória da CPU: quem responde a cada endereço.
//!
//!   $0000-$07FF  RAM interna (2 KB)
//!   $0800-$1FFF  espelhos da RAM
//!   $2000-$2007  registradores da PPU
//!   $2008-$3FFF  espelhos dos registradores
//!   $4000-$4017  APU, DMA e controles
//!   $4018-$401F  modo de teste (desligado no console)
//!   $4020-$FFFF  cartucho
//!
//! Os `match` abaixo não têm `_`: o compilador confere que cada um dos 65 536
//! endereços tem dono. Se faltar uma faixa, não compila.

use crate::apu::Apu;
use crate::controle::Controle;
use crate::mapper::Mapper;
use crate::ppu::Ppu;

pub struct Bus {
    /// O chip de RAM da placa. Array fixo: o tamanho nunca muda.
    ram: [u8; 2048],
    pub ppu: Ppu,
    pub apu: Apu,
    pub controle1: Controle,
    pub controle2: Controle,
    /// Qualquer cartucho: o tipo exato só se sabe ao abrir o arquivo.
    pub cartucho: Box<dyn Mapper>,
    /// Uma DMA de sprites acabou de acontecer: o `Nes` cobra da CPU os ciclos parados.
    pub dma_pendente: bool,
    /// Quantos ciclos da instrução atual já foram andados pelos acessos à memória.
    /// O `Nes` completa o resto no fim da instrução e zera.
    pub ciclos_feitos: u32,
}

impl Bus {
    pub fn novo(cartucho: Box<dyn Mapper>) -> Self {
        Self {
            ram: [0; 2048],
            ppu: Ppu::nova(),
            apu: Apu::nova(),
            controle1: Controle::novo(),
            controle2: Controle::novo(),
            cartucho,
            dma_pendente: false,
            ciclos_feitos: 0,
        }
    }

    /// Cada leitura ou escrita da CPU leva um ciclo. Os outros chips andam esse
    /// ciclo antes do acesso, e então a CPU enxerga a PPU no ponto certo: um
    /// LDA $2002 lê no seu 4º ciclo, como no chip, e não no começo da instrução.
    fn ciclo_de_acesso(&mut self) {
        self.tick(1);
        self.ciclos_feitos += 1;
    }

    /// `&mut self` mesmo sendo leitura: ler um registrador muda o chip
    /// (ler $2002 apaga o vblank, ler $4016 avança o controle).
    pub fn read(&mut self, addr: u16) -> u8 {
        self.ciclo_de_acesso();
        match addr {
            // Só 11 fios de endereço chegam à RAM. A máscara faz o mesmo:
            // $0800, $1000 e $1800 viram $0000.
            0x0000..=0x1FFF => self.ram[(addr & 0x07FF) as usize],
            // A PPU só vê 3 fios: os 8 registradores se repetem até $3FFF.
            // Ela recebe o cartucho emprestado porque $2007 lê o CHR. O Rust deixa
            // emprestar dois campos diferentes do mesmo struct ao mesmo tempo.
            0x2000..=0x3FFF => self.ppu.ler_registrador(addr & 0x0007, self.cartucho.as_ref()),
            0x4016 => self.controle1.ler(),
            0x4017 => self.controle2.ler(),
            0x4000..=0x4015 => self.apu.ler(addr),
            0x4018..=0x401F => 0,
            0x4020..=0xFFFF => self.cartucho.cpu_read(addr),
        }
    }

    pub fn write(&mut self, addr: u16, val: u8) {
        self.ciclo_de_acesso();
        match addr {
            0x0000..=0x1FFF => self.ram[(addr & 0x07FF) as usize] = val,
            0x2000..=0x3FFF => {
                self.ppu.escrever_registrador(addr & 0x0007, val, self.cartucho.as_mut())
            }
            0x4014 => self.dma_oam(val),
            // Uma escrita em $4016 chega aos dois controles ao mesmo tempo.
            0x4016 => {
                self.controle1.escrever(val);
                self.controle2.escrever(val);
            }
            0x4000..=0x4013 | 0x4015 | 0x4017 => self.apu.escrever(addr, val),
            0x4018..=0x401F => {}
            0x4020..=0xFFFF => self.cartucho.cpu_write(addr, val),
        }
    }

    /// Lê sem efeito nenhum, para o depurador e os testes. Os registradores dos
    /// chips mudam quando lidos, então aqui devolvem 0.
    pub fn espiar(&self, addr: u16) -> u8 {
        match addr {
            0x0000..=0x1FFF => self.ram[(addr & 0x07FF) as usize],
            0x4020..=0xFFFF => self.cartucho.cpu_read(addr),
            _ => 0,
        }
    }

    /// 16 bits em little-endian: byte baixo primeiro. É assim que o 6502 guarda
    /// endereços, inclusive os vetores em $FFFA-$FFFF.
    pub fn read16(&mut self, addr: u16) -> u16 {
        let baixo = self.read(addr) as u16;
        let alto = self.read(addr.wrapping_add(1)) as u16;
        (alto << 8) | baixo
    }

    /// DMA de sprites: escrever $XX em $4014 copia a página $XX00-$XXFF inteira
    /// para a OAM. É assim que os jogos atualizam os 64 sprites a cada quadro,
    /// em vez de mandar 256 bytes um por um por $2004.
    fn dma_oam(&mut self, pagina: u8) {
        let base = (pagina as u16) << 8;
        for i in 0..256 {
            let b = self.read(base + i);
            self.ppu.escrever_oam(b);
        }
        self.dma_pendente = true;
    }

    /// Avança os outros chips pelo tempo que a CPU acabou de gastar.
    /// No NES NTSC a PPU anda 3 pontos a cada ciclo de CPU.
    pub fn tick(&mut self, ciclos: u32) {
        for _ in 0..ciclos * 3 {
            self.ppu.tick(self.cartucho.as_mut());
        }
        for _ in 0..ciclos {
            self.cartucho.ciclo_de_cpu();
            self.apu.tick(self.cartucho.as_ref());
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::cartucho::teste::com_programa;
    use crate::{controle, mapper};

    fn bus_com(programa: &[u8]) -> Bus {
        Bus::novo(mapper::criar(com_programa(programa)).unwrap())
    }

    #[test]
    fn ram_guarda_e_devolve() {
        let mut bus = bus_com(&[]);
        bus.write(0x0042, 0x99);
        assert_eq!(bus.read(0x0042), 0x99);
    }

    #[test]
    fn ram_aparece_quatro_vezes() {
        let mut bus = bus_com(&[]);
        bus.write(0x0123, 0x77);
        for espelho in [0x0923, 0x1123, 0x1923] {
            assert_eq!(bus.read(espelho), 0x77, "espelho ${espelho:04X}");
        }
    }

    #[test]
    fn escrever_no_espelho_muda_a_ram() {
        let mut bus = bus_com(&[]);
        bus.write(0x1FFF, 0x55);
        assert_eq!(bus.read(0x07FF), 0x55);
    }

    #[test]
    fn cartucho_responde_em_8000() {
        let mut bus = bus_com(&[0xEA, 0x4C]);
        assert_eq!(bus.read(0x8000), 0xEA);
        assert_eq!(bus.read(0x8001), 0x4C);
    }

    #[test]
    fn vetor_de_reset_e_little_endian() {
        let mut bus = bus_com(&[]);
        assert_eq!(bus.read(0xFFFC), 0x00, "byte baixo primeiro");
        assert_eq!(bus.read(0xFFFD), 0x80);
        assert_eq!(bus.read16(0xFFFC), 0x8000);
    }

    #[test]
    fn dma_copia_a_pagina_inteira_para_a_oam() {
        let mut bus = bus_com(&[]);
        for i in 0..256u16 {
            bus.write(0x0200 + i, i as u8);
        }
        bus.write(0x4014, 0x02);
        assert!(bus.dma_pendente);
        assert_eq!(bus.ppu.oam[0], 0x00);
        assert_eq!(bus.ppu.oam[255], 0xFF);
    }

    #[test]
    fn registradores_da_ppu_se_repetem_ate_3fff() {
        let mut bus = bus_com(&[]);
        bus.write(0x3456, 0x20); // = $2006
        bus.write(0x2006, 0x00);
        bus.write(0x2007, 0x99);
        assert_eq!(bus.ppu.vram[0], 0x99);
    }

    #[test]
    fn controle_e_lido_em_4016() {
        let mut bus = bus_com(&[]);
        bus.controle1.botoes = controle::A;
        bus.write(0x4016, 1);
        bus.write(0x4016, 0);
        assert_eq!(bus.read(0x4016), 1, "A");
        assert_eq!(bus.read(0x4016), 0, "B");
    }
}
