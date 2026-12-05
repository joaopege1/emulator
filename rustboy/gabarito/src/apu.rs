//! Esqueleto. Ganha conteúdo no capítulo 18.

pub struct Apu {
    regs: [u8; 0x30], // FF10..FF3F
}

impl Apu {
    pub fn nova() -> Self {
        Self { regs: [0; 0x30] }
    }

    pub fn read(&self, addr: u16) -> u8 {
        self.regs[addr as usize - 0xFF10]
    }

    pub fn write(&mut self, addr: u16, v: u8) {
        self.regs[addr as usize - 0xFF10] = v;
    }

    pub fn step(&mut self, _ciclos: u32) {
        // Capítulo 18.
    }
}
