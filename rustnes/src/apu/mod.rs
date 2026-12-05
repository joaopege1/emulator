//! A APU: 5 canais de som (2 pulsos, triângulo, ruído, DMC). Passo 9.
//! Por enquanto só aceita as escritas, para nenhum jogo tropeçar nela.

pub struct Apu {}

impl Apu {
    pub fn nova() -> Self {
        Self {}
    }

    /// Só $4015 é legível (status dos canais). `&mut` porque a leitura apaga a IRQ.
    pub fn ler(&mut self, _addr: u16) -> u8 {
        0
    }

    pub fn escrever(&mut self, _addr: u16, _val: u8) {}

    pub fn tick(&mut self) {}
}
