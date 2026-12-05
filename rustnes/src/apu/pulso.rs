//! Os dois canais de pulso: ondas quadradas com 4 larguras, envelope e
//! "sweep", que sobe ou desce a nota sozinho (o som de pulo e de tiro).
//!
//!   $4000/$4004  DDLC.VVVV  largura, duração parada, volume constante, volume
//!   $4001/$4005  EPPP.NSSS  sweep: ligado, período, negativo, deslocamento
//!   $4002/$4006  TTTT.TTTT  período, 8 bits baixos
//!   $4003/$4007  LLLL.LTTT  duração e período, 3 bits altos (começa a nota)

use super::unidades::{Duracao, Envelope};

const LARGURAS: [[u8; 8]; 4] = [
    [0, 1, 0, 0, 0, 0, 0, 0], // 12,5%
    [0, 1, 1, 0, 0, 0, 0, 0], // 25%
    [0, 1, 1, 1, 1, 0, 0, 0], // 50%
    [1, 0, 0, 1, 1, 1, 1, 1], // 75% (soa igual a 25%)
];

pub struct Pulso {
    /// No pulso 1, o sweep negativo subtrai um a mais (complemento de um, um
    /// detalhe do circuito). É por isso que os dois pulsos não soam idênticos.
    primeiro: bool,
    pub duracao: Duracao,
    envelope: Envelope,
    largura: u8,
    passo: u8,
    periodo: u16,
    contador: u16,

    sweep_ligado: bool,
    sweep_periodo: u8,
    sweep_negativo: bool,
    sweep_deslocamento: u8,
    sweep_recarregar: bool,
    sweep_divisor: u8,
}

impl Pulso {
    pub fn novo(primeiro: bool) -> Self {
        Self {
            primeiro,
            duracao: Duracao::default(),
            envelope: Envelope::default(),
            largura: 0,
            passo: 0,
            periodo: 0,
            contador: 0,
            sweep_ligado: false,
            sweep_periodo: 0,
            sweep_negativo: false,
            sweep_deslocamento: 0,
            sweep_recarregar: false,
            sweep_divisor: 0,
        }
    }

    pub fn escrever(&mut self, reg: u16, val: u8) {
        match reg {
            0 => {
                self.largura = val >> 6;
                self.duracao.parado = val & 0x20 != 0;
                self.envelope.configurar(val);
            }
            1 => {
                self.sweep_ligado = val & 0x80 != 0;
                self.sweep_periodo = (val >> 4) & 0x07;
                self.sweep_negativo = val & 0x08 != 0;
                self.sweep_deslocamento = val & 0x07;
                self.sweep_recarregar = true;
            }
            2 => self.periodo = (self.periodo & 0x0700) | val as u16,
            _ => {
                self.periodo = (self.periodo & 0x00FF) | ((val as u16 & 0x07) << 8);
                self.duracao.carregar(val >> 3);
                self.passo = 0;
                self.envelope.reiniciar = true;
            }
        }
    }

    /// O temporizador anda a cada 2 ciclos de CPU.
    pub fn tick(&mut self) {
        if self.contador == 0 {
            self.contador = self.periodo;
            self.passo = (self.passo + 1) & 7;
        } else {
            self.contador -= 1;
        }
    }

    fn alvo_do_sweep(&self) -> u16 {
        let mudanca = self.periodo >> self.sweep_deslocamento;
        if self.sweep_negativo {
            self.periodo.saturating_sub(mudanca + self.primeiro as u16)
        } else {
            self.periodo + mudanca
        }
    }

    /// Notas agudas demais (período < 8) ou que o sweep jogaria para fora da
    /// faixa ficam mudas, mesmo com o sweep desligado.
    fn mudo(&self) -> bool {
        self.periodo < 8 || self.alvo_do_sweep() > 0x7FF
    }

    pub fn quarto_de_quadro(&mut self) {
        self.envelope.quarto_de_quadro();
    }

    pub fn meio_quadro(&mut self) {
        self.duracao.meio_quadro();
        if self.sweep_divisor == 0 && self.sweep_ligado && self.sweep_deslocamento > 0 && !self.mudo() {
            self.periodo = self.alvo_do_sweep();
        }
        if self.sweep_divisor == 0 || self.sweep_recarregar {
            self.sweep_divisor = self.sweep_periodo;
            self.sweep_recarregar = false;
        } else {
            self.sweep_divisor -= 1;
        }
    }

    /// 0 a 15.
    pub fn saida(&self) -> u8 {
        let alto = LARGURAS[self.largura as usize][self.passo as usize] != 0;
        if !alto || !self.duracao.tocando() || self.mudo() { 0 } else { self.envelope.volume() }
    }
}
