//! O ruído: bits pseudoaleatórios de um registrador de deslocamento de 15 bits.
//! Explosões, passos, a bateria das músicas.
//!
//!   $400C  --LC.VVVV  duração parada, volume constante, volume
//!   $400E  M---.PPPP  modo (curto, mais "metálico") e período
//!   $400F  LLLL.L---  duração (começa a nota)

use super::unidades::{Duracao, Envelope};

/// Períodos em ciclos de CPU (NTSC).
const PERIODOS: [u16; 16] = [4, 8, 16, 32, 64, 96, 128, 160, 202, 254, 380, 508, 762, 1016, 2034, 4068];

pub struct Ruido {
    pub duracao: Duracao,
    envelope: Envelope,
    modo_curto: bool,
    periodo: u16,
    contador: u16,
    registrador: u16,
}

impl Ruido {
    pub fn novo() -> Self {
        Self {
            duracao: Duracao::default(),
            envelope: Envelope::default(),
            modo_curto: false,
            periodo: PERIODOS[0],
            contador: 0,
            registrador: 1,
        }
    }

    pub fn escrever(&mut self, reg: u16, val: u8) {
        match reg {
            0 => {
                self.duracao.parado = val & 0x20 != 0;
                self.envelope.configurar(val);
            }
            1 => {}
            2 => {
                self.modo_curto = val & 0x80 != 0;
                self.periodo = PERIODOS[(val & 0x0F) as usize];
            }
            _ => {
                self.duracao.carregar(val >> 3);
                self.envelope.reiniciar = true;
            }
        }
    }

    pub fn tick(&mut self) {
        if self.contador > 0 {
            self.contador -= 1;
            return;
        }
        self.contador = self.periodo - 1;
        // O bit novo é o XOR do bit 0 com o bit 1 (ou o 6, no modo curto).
        let outro = if self.modo_curto { 6 } else { 1 };
        let novo = (self.registrador ^ (self.registrador >> outro)) & 1;
        self.registrador = (self.registrador >> 1) | (novo << 14);
    }

    pub fn quarto_de_quadro(&mut self) {
        self.envelope.quarto_de_quadro();
    }

    pub fn meio_quadro(&mut self) {
        self.duracao.meio_quadro();
    }

    /// 0 a 15.
    pub fn saida(&self) -> u8 {
        if self.registrador & 1 != 0 || !self.duracao.tocando() { 0 } else { self.envelope.volume() }
    }
}
