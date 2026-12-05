//! O triângulo: uma rampa de 32 degraus, sem controle de volume. É o baixo
//! de quase toda música de NES.
//!
//!   $4008  CRRR.RRRR  controle (duração parada), recarga do contador linear
//!   $400A  TTTT.TTTT  período, 8 bits baixos
//!   $400B  LLLL.LTTT  duração e período, 3 bits altos

use super::unidades::Duracao;

const DEGRAUS: [u8; 32] = [
    15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12,
    13, 14, 15,
];

#[derive(Default)]
pub struct Triangulo {
    pub duracao: Duracao,
    controle: bool,
    /// Um segundo contador de duração, mais fino (em quartos de quadro).
    linear_recarga: u8,
    linear: u8,
    linear_recarregar: bool,
    periodo: u16,
    contador: u16,
    passo: u8,
}

impl Triangulo {
    pub fn escrever(&mut self, reg: u16, val: u8) {
        match reg {
            0 => {
                self.controle = val & 0x80 != 0;
                self.duracao.parado = self.controle;
                self.linear_recarga = val & 0x7F;
            }
            1 => {}
            2 => self.periodo = (self.periodo & 0x0700) | val as u16,
            _ => {
                self.periodo = (self.periodo & 0x00FF) | ((val as u16 & 0x07) << 8);
                self.duracao.carregar(val >> 3);
                self.linear_recarregar = true;
            }
        }
    }

    /// O temporizador do triângulo anda a cada ciclo de CPU: por isso ele
    /// toca uma oitava abaixo dos pulsos com o mesmo período.
    pub fn tick(&mut self) {
        if self.contador == 0 {
            self.contador = self.periodo;
            // Períodos menores que 2 dariam ultrassom; o chip estala, nós calamos.
            if self.duracao.tocando() && self.linear > 0 && self.periodo >= 2 {
                self.passo = (self.passo + 1) & 31;
            }
        } else {
            self.contador -= 1;
        }
    }

    pub fn quarto_de_quadro(&mut self) {
        if self.linear_recarregar {
            self.linear = self.linear_recarga;
        } else if self.linear > 0 {
            self.linear -= 1;
        }
        if !self.controle {
            self.linear_recarregar = false;
        }
    }

    pub fn meio_quadro(&mut self) {
        self.duracao.meio_quadro();
    }

    /// 0 a 15. Parado, o triângulo segura o último degrau em vez de ir a zero.
    pub fn saida(&self) -> u8 {
        DEGRAUS[self.passo as usize]
    }
}
