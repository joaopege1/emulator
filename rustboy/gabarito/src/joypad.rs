//! Esqueleto. Ganha conteúdo no capítulo 16.

pub struct Joypad {
    selecao: u8,
}

impl Joypad {
    pub fn novo() -> Self {
        Self { selecao: 0x30 }
    }

    pub fn read(&self) -> u8 {
        // Nada pressionado: os 4 bits de baixo em 1.
        self.selecao | 0xCF
    }

    pub fn write(&mut self, v: u8) {
        self.selecao = v & 0x30;
    }
}
