//! Peças que vários canais compartilham: a duração (desliga a nota depois de
//! um tempo) e o envelope (volume que vai caindo).

/// Durações em meios-quadros (1/120 s), escolhidas pelos 5 bits altos do
/// último registrador de cada canal ($4003, $4007, $400B, $400F).
const DURACOES: [u8; 32] = [
    10, 254, 20, 2, 40, 4, 80, 6, 160, 8, 60, 10, 14, 12, 26, 14, 12, 16, 24, 18, 48, 20, 96, 22,
    192, 24, 72, 26, 16, 28, 32, 30,
];

#[derive(Default)]
pub struct Duracao {
    contador: u8,
    /// Parado: a nota não acaba sozinha (o mesmo bit liga a repetição do envelope).
    pub parado: bool,
    /// Ligado por $4015. Desligado, o canal fica mudo e ignora novas notas.
    ligado: bool,
}

impl Duracao {
    pub fn carregar(&mut self, indice: u8) {
        if self.ligado {
            self.contador = DURACOES[(indice & 0x1F) as usize];
        }
    }

    pub fn ligar(&mut self, ligado: bool) {
        self.ligado = ligado;
        if !ligado {
            self.contador = 0;
        }
    }

    pub fn meio_quadro(&mut self) {
        if !self.parado && self.contador > 0 {
            self.contador -= 1;
        }
    }

    pub fn tocando(&self) -> bool {
        self.contador > 0
    }
}

#[derive(Default)]
pub struct Envelope {
    /// Ligado quando uma nota começa: o volume volta a 15.
    pub reiniciar: bool,
    repetir: bool,
    constante: bool,
    /// O volume fixo, ou a velocidade da queda.
    valor: u8,
    divisor: u8,
    nivel: u8,
}

impl Envelope {
    /// Os bits --LC.VVVV do primeiro registrador do canal.
    pub fn configurar(&mut self, val: u8) {
        self.repetir = val & 0x20 != 0;
        self.constante = val & 0x10 != 0;
        self.valor = val & 0x0F;
    }

    pub fn quarto_de_quadro(&mut self) {
        if self.reiniciar {
            self.reiniciar = false;
            self.nivel = 15;
            self.divisor = self.valor;
        } else if self.divisor == 0 {
            self.divisor = self.valor;
            if self.nivel > 0 {
                self.nivel -= 1;
            } else if self.repetir {
                self.nivel = 15;
            }
        } else {
            self.divisor -= 1;
        }
    }

    pub fn volume(&self) -> u8 {
        if self.constante { self.valor } else { self.nivel }
    }
}
