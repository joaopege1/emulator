//! O menu de pausa: P no teclado ou Start+Select no controle (nas fitas,
//! o Select sozinho basta). O jogo e o
//! relógio param enquanto ele está aberto. ← e → mudam o volume na hora.

use crate::desenho::Quadro;
use crate::entrada::{Acao, Entrada};
use crate::idioma::t;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Opcao {
    Continuar,
    Volume,
    Zerado,
    Configuracoes,
    Reiniciar,
    Biblioteca,
    Sair,
}

#[derive(PartialEq, Eq, Debug)]
pub enum Resultado {
    Nada,
    Fechar,
    AlternarZerado,
    Configuracoes,
    Reiniciar,
    Biblioteca,
    Sair,
}

pub struct Menu {
    opcoes: Vec<Opcao>,
    cursor: usize,
}

/// O volume anda de 10 em 10%.
pub const PASSO_DO_VOLUME: f32 = 0.1;

impl Menu {
    /// O menu dentro de um jogo.
    pub fn do_jogo() -> Self {
        use Opcao::*;
        Self {
            opcoes: vec![Continuar, Volume, Zerado, Configuracoes, Reiniciar, Biblioteca, Sair],
            cursor: 0,
        }
    }

    /// O menu no hub: só o que faz sentido sem jogo aberto.
    pub fn do_hub() -> Self {
        use Opcao::*;
        Self { opcoes: vec![Continuar, Volume, Configuracoes, Sair], cursor: 1 }
    }

    pub fn atualizar(&mut self, entrada: &Entrada, volume: &mut f32) -> Resultado {
        let n = self.opcoes.len();
        if entrada.tem(Acao::Cima) {
            self.cursor = (self.cursor + n - 1) % n;
        }
        if entrada.tem(Acao::Baixo) {
            self.cursor = (self.cursor + 1) % n;
        }
        if self.opcoes[self.cursor] == Opcao::Volume {
            if entrada.tem(Acao::Esquerda) {
                *volume = mudar_volume(*volume, -1);
            }
            if entrada.tem(Acao::Direita) {
                *volume = mudar_volume(*volume, 1);
            }
        }
        if entrada.tem(Acao::Menu) || entrada.tem(Acao::Voltar) {
            return Resultado::Fechar;
        }
        if entrada.tem(Acao::Confirmar) {
            return match self.opcoes[self.cursor] {
                Opcao::Continuar | Opcao::Volume => Resultado::Fechar,
                Opcao::Zerado => Resultado::AlternarZerado,
                Opcao::Configuracoes => Resultado::Configuracoes,
                Opcao::Reiniciar => Resultado::Reiniciar,
                Opcao::Biblioteca => Resultado::Biblioteca,
                Opcao::Sair => Resultado::Sair,
            };
        }
        Resultado::Nada
    }

    /// Desenha a caixa do menu no meio do quadro. `e` é a escala da fonte.
    pub fn desenhar(&self, q: &mut Quadro, e: i32, volume: f32, zerado: bool) {
        q.escurecer(0, 0, q.largura as i32, q.altura as i32, 0.45);

        let t = t();
        let linhas: Vec<String> = self
            .opcoes
            .iter()
            .map(|o| match o {
                Opcao::Continuar => t.continuar.to_string(),
                Opcao::Volume => format!("{}  {}", t.volume, barra_de_volume(volume)),
                Opcao::Zerado if zerado => t.desmarcar_zerado.to_string(),
                Opcao::Zerado => t.zerei.to_string(),
                Opcao::Configuracoes => t.configuracoes.to_string(),
                Opcao::Reiniciar => t.reiniciar.to_string(),
                Opcao::Biblioteca => t.voltar_as_fitas.to_string(),
                Opcao::Sair => t.sair.to_string(),
            })
            .collect();

        let colunas = linhas.iter().map(|l| l.chars().count()).max().unwrap_or(0) as i32 + 4;
        let l = colunas * 8 * e;
        let a = (linhas.len() as i32 * 12 + 26) * e;
        let x = (q.largura as i32 - l) / 2;
        let y = (q.altura as i32 - a) / 2;

        q.retangulo(x, y, l, a, 0x101030);
        q.moldura(x, y, l, a, e, 0xF0F0F0);
        q.texto_centrado(x + l / 2, y + 6 * e, t.pausa, 0xFFD040, e);

        for (i, texto) in linhas.iter().enumerate() {
            let ly = y + (20 + i as i32 * 12) * e;
            let escolhido = i == self.cursor;
            if escolhido {
                q.retangulo(x + 2 * e, ly - 2 * e, l - 4 * e, 12 * e, 0x3050A0);
                q.texto(x + 6 * e, ly, ">", 0xFFFFFF, e);
            }
            q.texto(x + 18 * e, ly, texto, if escolhido { 0xFFFFFF } else { 0xB0B0C0 }, e);
        }
    }
}

pub fn mudar_volume(volume: f32, passos: i32) -> f32 {
    ((volume / PASSO_DO_VOLUME).round() + passos as f32).clamp(0.0, 10.0) * PASSO_DO_VOLUME
}

/// "████░░░░░░ 40%"
pub fn barra_de_volume(volume: f32) -> String {
    let cheios = (volume / PASSO_DO_VOLUME).round() as usize;
    format!("{}{} {:3}%", "█".repeat(cheios), "░".repeat(10 - cheios.min(10)), cheios * 10)
}

#[cfg(test)]
mod testes {
    use super::*;

    fn entrada(acoes: &[Acao]) -> Entrada {
        Entrada { nes: [0, 0], acoes: acoes.to_vec() }
    }

    #[test]
    fn volume_anda_de_10_em_10_e_para_nas_pontas() {
        assert!((mudar_volume(0.5, 1) - 0.6).abs() < 1e-6);
        assert_eq!(mudar_volume(1.0, 1), 1.0);
        assert_eq!(mudar_volume(0.0, -1), 0.0);
    }

    #[test]
    fn setas_mudam_o_volume_so_na_linha_do_volume() {
        let mut m = Menu::do_jogo();
        let mut v = 0.5;
        m.atualizar(&entrada(&[Acao::Direita]), &mut v);
        assert_eq!(v, 0.5, "o cursor está em Continuar");
        m.atualizar(&entrada(&[Acao::Baixo]), &mut v);
        m.atualizar(&entrada(&[Acao::Esquerda]), &mut v);
        assert!((v - 0.4).abs() < 1e-6);
    }

    #[test]
    fn p_fecha_e_confirmar_escolhe() {
        let mut m = Menu::do_jogo();
        let mut v = 0.5;
        assert_eq!(m.atualizar(&entrada(&[Acao::Menu]), &mut v), Resultado::Fechar);
        m.atualizar(&entrada(&[Acao::Cima]), &mut v); // dá a volta até "Sair"
        assert_eq!(m.atualizar(&entrada(&[Acao::Confirmar]), &mut v), Resultado::Sair);
    }

    #[test]
    fn barra_mostra_o_volume() {
        assert_eq!(barra_de_volume(0.4), "████░░░░░░  40%");
    }
}
