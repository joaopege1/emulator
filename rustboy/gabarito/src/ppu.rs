//! Esqueleto. Ganha conteúdo nos capítulos 13, 14 e 15.

pub const LARGURA: usize = 160;
pub const ALTURA: usize = 144;

pub struct Ppu {
    vram: [u8; 0x2000],
    oam: [u8; 0xA0],
    regs: [u8; 0x0C], // FF40..FF4B
    pub framebuffer: Vec<u8>,
    pub frame_pronto: bool,
}

impl Ppu {
    pub fn nova() -> Self {
        Self {
            vram: [0; 0x2000],
            oam: [0; 0xA0],
            regs: [0; 0x0C],
            framebuffer: vec![0; LARGURA * ALTURA],
            frame_pronto: false,
        }
    }

    pub fn read_vram(&self, addr: u16) -> u8 {
        self.vram[addr as usize - 0x8000]
    }

    pub fn write_vram(&mut self, addr: u16, v: u8) {
        self.vram[addr as usize - 0x8000] = v;
    }

    pub fn read_oam(&self, addr: u16) -> u8 {
        self.oam[addr as usize - 0xFE00]
    }

    pub fn write_oam(&mut self, addr: u16, v: u8) {
        self.oam[addr as usize - 0xFE00] = v;
    }

    pub fn read_reg(&self, addr: u16) -> u8 {
        self.regs[addr as usize - 0xFF40]
    }

    pub fn write_reg(&mut self, addr: u16, v: u8) {
        self.regs[addr as usize - 0xFF40] = v;
    }

    pub fn step(&mut self, _ciclos: u32, _iflag: &mut u8) {
        // Capítulo 13.
    }
}
