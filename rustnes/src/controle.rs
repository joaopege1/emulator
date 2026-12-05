//! O controle: oito botões lidos um por vez, por um registrador de
//! deslocamento (um chip 4021 dentro do controle).
//!
//! O jogo escreve 1 e depois 0 em $4016 ("strobe"): isso fotografa os botões.
//! Depois, cada leitura devolve um bit, nesta ordem:
//! A, B, Select, Start, Cima, Baixo, Esquerda, Direita.

pub const A: u8 = 1 << 0;
pub const B: u8 = 1 << 1;
pub const SELECT: u8 = 1 << 2;
pub const START: u8 = 1 << 3;
pub const CIMA: u8 = 1 << 4;
pub const BAIXO: u8 = 1 << 5;
pub const ESQUERDA: u8 = 1 << 6;
pub const DIREITA: u8 = 1 << 7;

pub struct Controle {
    /// O que está apertado agora. Quem preenche é o main.rs, a partir do teclado.
    pub botoes: u8,
    deslocador: u8,
    strobe: bool,
}

impl Controle {
    pub fn novo() -> Self {
        Self { botoes: 0, deslocador: 0, strobe: false }
    }

    pub fn escrever(&mut self, val: u8) {
        self.strobe = val & 1 != 0;
        if self.strobe {
            self.deslocador = self.botoes;
        }
    }

    pub fn ler(&mut self) -> u8 {
        if self.strobe {
            // Com o strobe ligado, o chip fica recarregando: sempre devolve o A.
            return self.botoes & 1;
        }
        let bit = self.deslocador & 1;
        // Entra 1 por cima: depois do oitavo bit, o controle devolve 1 para sempre.
        self.deslocador = (self.deslocador >> 1) | 0x80;
        bit
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn ler_oito(c: &mut Controle) -> [u8; 8] {
        std::array::from_fn(|_| c.ler())
    }

    #[test]
    fn devolve_os_botoes_na_ordem() {
        let mut c = Controle::novo();
        c.botoes = A | START | DIREITA;
        c.escrever(1);
        c.escrever(0);
        assert_eq!(ler_oito(&mut c), [1, 0, 0, 1, 0, 0, 0, 1]);
        assert_eq!(c.ler(), 1, "depois do oitavo, sempre 1");
    }

    #[test]
    fn com_strobe_ligado_so_devolve_o_a() {
        let mut c = Controle::novo();
        c.botoes = A | B;
        c.escrever(1);
        assert_eq!(c.ler(), 1);
        assert_eq!(c.ler(), 1);
    }

    #[test]
    fn botao_apertado_depois_do_strobe_espera_o_proximo() {
        let mut c = Controle::novo();
        c.escrever(1);
        c.escrever(0);
        c.botoes = A;
        assert_eq!(c.ler(), 0, "a foto foi tirada antes");
    }
}
