use crate::apu::Apu;
use crate::cartridge::Cartridge;
use crate::joypad::Joypad;
use crate::ppu::Ppu;
use crate::timer::Timer;

/// Bits do registrador IF (0xFF0F) e IE (0xFFFF).
pub const IRQ_VBLANK: u8 = 0b0000_0001;
pub const IRQ_STAT: u8 = 0b0000_0010;
pub const IRQ_TIMER: u8 = 0b0000_0100;
pub const IRQ_SERIAL: u8 = 0b0000_1000;
pub const IRQ_JOYPAD: u8 = 0b0001_0000;

pub struct Bus {
    pub cart: Cartridge,
    pub ppu: Ppu,
    pub timer: Timer,
    pub joypad: Joypad,
    pub apu: Apu,

    wram: [u8; 0x2000],
    hram: [u8; 0x7F],

    pub iflag: u8, // 0xFF0F — interrupções pendentes
    pub ie: u8,    // 0xFFFF — interrupções habilitadas

    /// Tudo que o jogo escreveu na porta serial. O nosso console de depuração.
    pub serial: String,
}

impl Bus {
    pub fn novo(cart: Cartridge) -> Self {
        Self {
            cart,
            ppu: Ppu::nova(),
            timer: Timer::novo(),
            joypad: Joypad::novo(),
            apu: Apu::nova(),
            wram: [0; 0x2000],
            hram: [0; 0x7F],
            iflag: 0,
            ie: 0,
            serial: String::new(),
        }
    }

    pub fn read(&self, addr: u16) -> u8 {
        match addr {
            0x0000..=0x7FFF => self.cart.read(addr),
            0x8000..=0x9FFF => self.ppu.read_vram(addr),
            0xA000..=0xBFFF => self.cart.read(addr),
            0xC000..=0xDFFF => self.wram[addr as usize - 0xC000],
            0xE000..=0xFDFF => self.wram[addr as usize - 0xE000], // echo RAM
            0xFE00..=0xFE9F => self.ppu.read_oam(addr),
            0xFEA0..=0xFEFF => 0xFF,                              // zona proibida
            0xFF00 => self.joypad.read(),
            0xFF01 => 0x00,                                       // SB
            0xFF02 => 0x7E,                                       // SC
            0xFF04..=0xFF07 => self.timer.read(addr),
            0xFF0F => self.iflag | 0xE0,                          // bits 5-7 leem 1
            0xFF10..=0xFF3F => self.apu.read(addr),
            0xFF40..=0xFF4B => self.ppu.read_reg(addr),
            0xFF80..=0xFFFE => self.hram[addr as usize - 0xFF80],
            0xFFFF => self.ie,
            _ => 0xFF,
        }
    }

    pub fn write(&mut self, addr: u16, v: u8) {
        match addr {
            0x0000..=0x7FFF => self.cart.write(addr, v), // fala com o MBC
            0x8000..=0x9FFF => self.ppu.write_vram(addr, v),
            0xA000..=0xBFFF => self.cart.write(addr, v),
            0xC000..=0xDFFF => self.wram[addr as usize - 0xC000] = v,
            0xE000..=0xFDFF => self.wram[addr as usize - 0xE000] = v,
            0xFE00..=0xFE9F => self.ppu.write_oam(addr, v),
            0xFEA0..=0xFEFF => {}
            0xFF00 => self.joypad.write(v),
            0xFF01 => self.serial.push(v as char), // o truque do console
            0xFF04..=0xFF07 => self.timer.write(addr, v),
            0xFF0F => self.iflag = v & 0x1F,
            0xFF10..=0xFF3F => self.apu.write(addr, v),
            0xFF46 => self.dma_oam(v), // ANTES da faixa da PPU!
            0xFF40..=0xFF4B => self.ppu.write_reg(addr, v),
            0xFF80..=0xFFFE => self.hram[addr as usize - 0xFF80] = v,
            0xFFFF => self.ie = v,
            _ => {}
        }
    }

    /// Lê 16 bits em little-endian: byte baixo primeiro.
    pub fn read16(&self, addr: u16) -> u16 {
        let baixo = self.read(addr) as u16;
        let alto = self.read(addr.wrapping_add(1)) as u16;
        (alto << 8) | baixo
    }

    /// Escreve 16 bits em little-endian.
    pub fn write16(&mut self, addr: u16, v: u16) {
        self.write(addr, v as u8);
        self.write(addr.wrapping_add(1), (v >> 8) as u8);
    }

    /// DMA de OAM: escrever X em 0xFF46 copia 0xA0 bytes de 0xXX00 para 0xFE00.
    /// No console real leva 160 M-cycles e bloqueia quase tudo; aqui copiamos
    /// de uma vez só.
    fn dma_oam(&mut self, alto: u8) {
        let base = (alto as u16) << 8;
        for i in 0..0xA0u16 {
            let b = self.read(base + i);
            self.ppu.write_oam(0xFE00 + i, b);
        }
    }

    #[inline]
    pub fn pedir_interrupcao(&mut self, bit: u8) {
        self.iflag |= bit;
    }

    /// Avança todos os periféricos pelos ciclos que a CPU acabou de gastar.
    pub fn tick(&mut self, ciclos: u32) {
        self.timer.step(ciclos, &mut self.iflag);
        self.ppu.step(ciclos, &mut self.iflag);
        self.apu.step(ciclos);
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::path::Path;

    fn bus_de_teste() -> Bus {
        let cart = Cartridge::carregar(Path::new("teste.gb"))
            .expect("rode antes: cargo run --example 03-fazer-rom");
        Bus::novo(cart)
    }

    #[test]
    fn wram_guarda_e_devolve() {
        let mut bus = bus_de_teste();
        bus.write(0xC000, 0x42);
        assert_eq!(bus.read(0xC000), 0x42);
    }

    #[test]
    fn echo_ram_espelha_a_wram() {
        let mut bus = bus_de_teste();
        bus.write(0xC000, 0x42);
        assert_eq!(bus.read(0xE000), 0x42, "ler o echo deve ver a wram");

        bus.write(0xE123, 0x99);
        assert_eq!(bus.read(0xC123), 0x99, "escrever no echo deve mudar a wram");
    }

    #[test]
    fn zona_proibida_le_ff() {
        let bus = bus_de_teste();
        assert_eq!(bus.read(0xFEA0), 0xFF);
        assert_eq!(bus.read(0xFEFF), 0xFF);
    }

    #[test]
    fn escrever_na_rom_nao_muda_nada() {
        let mut bus = bus_de_teste();
        let antes = bus.read(0x0100);
        bus.write(0x0100, 0x00);
        assert_eq!(bus.read(0x0100), antes);
    }

    #[test]
    fn leitura_de_16_bits_e_little_endian() {
        let mut bus = bus_de_teste();
        bus.write(0xC000, 0x50);
        bus.write(0xC001, 0x01);
        assert_eq!(bus.read16(0xC000), 0x0150);
    }

    #[test]
    fn escrita_de_16_bits_e_little_endian() {
        let mut bus = bus_de_teste();
        bus.write16(0xC000, 0x1234);
        assert_eq!(bus.read(0xC000), 0x34, "byte baixo primeiro");
        assert_eq!(bus.read(0xC001), 0x12);
    }

    #[test]
    fn iflag_le_os_bits_de_cima_ligados() {
        let mut bus = bus_de_teste();
        bus.write(0xFF0F, 0x00);
        assert_eq!(bus.read(0xFF0F), 0xE0);
    }

    #[test]
    fn dma_copia_para_a_oam() {
        let mut bus = bus_de_teste();
        for i in 0..0xA0u16 {
            bus.write(0xC000 + i, i as u8);
        }
        bus.write(0xFF46, 0xC0); // copia de 0xC000
        assert_eq!(bus.read(0xFE00), 0x00);
        assert_eq!(bus.read(0xFE9F), 0x9F);
    }

    #[test]
    fn porta_serial_acumula_texto() {
        let mut bus = bus_de_teste();
        for c in b"oi" {
            bus.write(0xFF01, *c);
        }
        assert_eq!(bus.serial, "oi");
    }
}
