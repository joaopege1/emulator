//! O DMC: toca amostras gravadas no próprio cartucho, um bit por vez. Cada
//! bit sobe ou desce o nível de saída em 2. Vozes, tambores "de verdade".
//!
//!   $4010  IL--.RRRR  IRQ no fim, repetir, velocidade
//!   $4011  -DDD.DDDD  nível de saída direto (0-127)
//!   $4012  AAAA.AAAA  início da amostra: $C000 + A × 64
//!   $4013  LLLL.LLLL  tamanho: L × 16 + 1 bytes
//!
//! Simplificação: no chip, cada byte buscado rouba uns 4 ciclos da CPU. Aqui
//! a leitura é de graça.

use crate::mapper::Mapper;

/// Ciclos de CPU entre um bit e o próximo (NTSC).
const VELOCIDADES: [u16; 16] =
    [428, 380, 340, 320, 286, 254, 226, 214, 190, 160, 142, 128, 106, 84, 72, 54];

pub struct Dmc {
    irq_ligada: bool,
    repetir: bool,
    velocidade: u16,
    contador: u16,
    /// O valor que vai para o mixer.
    pub nivel: u8,

    inicio: u16,
    tamanho: u16,
    endereco: u16,
    /// Bytes que ainda faltam buscar da amostra.
    pub restantes: u16,
    buffer: Option<u8>,

    deslocador: u8,
    bits: u8,
    silencio: bool,

    pub irq: bool,
}

impl Dmc {
    pub fn novo() -> Self {
        Self {
            irq_ligada: false,
            repetir: false,
            velocidade: VELOCIDADES[0],
            contador: 0,
            nivel: 0,
            inicio: 0xC000,
            tamanho: 1,
            endereco: 0xC000,
            restantes: 0,
            buffer: None,
            deslocador: 0,
            bits: 8,
            silencio: true,
            irq: false,
        }
    }

    pub fn escrever(&mut self, reg: u16, val: u8) {
        match reg {
            0 => {
                self.irq_ligada = val & 0x80 != 0;
                if !self.irq_ligada {
                    self.irq = false;
                }
                self.repetir = val & 0x40 != 0;
                self.velocidade = VELOCIDADES[(val & 0x0F) as usize];
            }
            1 => self.nivel = val & 0x7F,
            2 => self.inicio = 0xC000 + val as u16 * 64,
            _ => self.tamanho = val as u16 * 16 + 1,
        }
    }

    /// Bit 4 de $4015: desligar para a amostra; ligar recomeça se ela tinha acabado.
    pub fn ligar(&mut self, ligado: bool) {
        if !ligado {
            self.restantes = 0;
        } else if self.restantes == 0 {
            self.recomecar();
        }
    }

    fn recomecar(&mut self) {
        self.endereco = self.inicio;
        self.restantes = self.tamanho;
    }

    pub fn tick(&mut self, cart: &dyn Mapper) {
        // Leitor: mantém o buffer de um byte cheio enquanto houver amostra.
        if self.buffer.is_none() && self.restantes > 0 {
            self.buffer = Some(cart.cpu_read(self.endereco));
            self.endereco = if self.endereco == 0xFFFF { 0x8000 } else { self.endereco + 1 };
            self.restantes -= 1;
            if self.restantes == 0 {
                if self.repetir {
                    self.recomecar();
                } else if self.irq_ligada {
                    self.irq = true;
                }
            }
        }

        if self.contador > 0 {
            self.contador -= 1;
            return;
        }
        self.contador = self.velocidade - 1;

        // Saída: um bit do byte atual sobe ou desce o nível, sem sair de 0-127.
        if !self.silencio {
            if self.deslocador & 1 != 0 {
                if self.nivel <= 125 {
                    self.nivel += 2;
                }
            } else if self.nivel >= 2 {
                self.nivel -= 2;
            }
        }
        self.deslocador >>= 1;
        self.bits -= 1;
        if self.bits == 0 {
            self.bits = 8;
            match self.buffer.take() {
                Some(b) => {
                    self.deslocador = b;
                    self.silencio = false;
                }
                None => self.silencio = true,
            }
        }
    }
}
