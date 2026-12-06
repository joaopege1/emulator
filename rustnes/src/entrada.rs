//! Teclado e controles USB juntos. A cada quadro sai daqui:
//!   - os botões do NES de cada jogador;
//!   - os comandos do emulador que começaram neste quadro (navegar no hub,
//!     abrir o menu, mudar o volume).
//!
//! Teclado: setas, X = A, Z = B, Enter = Start, Shift direito = Select;
//!          P = menu, - e = = volume, F = tela cheia, Esc = voltar.
//!          Com um campo de texto em foco ("digitando"), as letras viram texto
//!          e só as setas, Enter e Esc continuam sendo comandos.
//! Controle: direcional, A, B, Start e Select como no NES; L e R = volume;
//!          Start+Select juntos = menu. Nas fitas, o Select sozinho já abre
//!          o menu (lá ele não tem jogo para controlar).

use crate::controle;
use crate::gamepad::{Botao, Estado, Gamepads};
use minifb::{Key, KeyRepeat, Window};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Acao {
    Cima,
    Baixo,
    Esquerda,
    Direita,
    Confirmar,
    Voltar,
    Menu,
    VolumeMais,
    VolumeMenos,
    TelaCheia,
    /// O Select do controle sozinho: nas fitas abre o menu; no jogo, é só o
    /// Select do NES e esta ação é ignorada.
    Select,
}

pub struct Entrada {
    pub nes: [u8; 2],
    pub acoes: Vec<Acao>,
}

impl Entrada {
    pub fn tem(&self, a: Acao) -> bool {
        self.acoes.contains(&a)
    }
}

const TECLAS_NES: [(Key, u8); 8] = [
    (Key::X, controle::A),
    (Key::Z, controle::B),
    (Key::RightShift, controle::SELECT),
    (Key::Enter, controle::START),
    (Key::Up, controle::CIMA),
    (Key::Down, controle::BAIXO),
    (Key::Left, controle::ESQUERDA),
    (Key::Right, controle::DIREITA),
];

/// Segurando um direcional, repete depois de um tempo, como num teclado.
const ESPERA: Duration = Duration::from_millis(350);
const REPETE: Duration = Duration::from_millis(90);

/// O direcional do controle 1 navegando nos menus e nas fitas, na ordem
/// Cima, Baixo, Esquerda, Direita.
///
/// Só navega a direção que desceu primeiro. Um direcional gasto escorrega
/// para a diagonal: segurando ←, ele manda ↑ ligando e desligando, e cada
/// ↑ viraria um pulo de letra nas fitas. Uma direção que desce com outra já
/// segurada fica ignorada até ser solta. (No jogo as diagonais passam
/// normalmente: lá elas valem.)
#[derive(Default)]
struct Direcional {
    /// Quando a direção segurada repete de novo; None = solta.
    proxima: [Option<Instant>; 4],
    ignorada: [bool; 4],
}

impl Direcional {
    /// Recebe as direções apertadas agora; devolve as que viram comando.
    fn atualizar(&mut self, apertadas: [bool; 4], agora: Instant) -> [bool; 4] {
        for (i, &apertada) in apertadas.iter().enumerate() {
            if !apertada {
                self.proxima[i] = None;
                self.ignorada[i] = false;
            }
        }
        let mut comandos = [false; 4];
        for (i, &apertada) in apertadas.iter().enumerate() {
            if !apertada {
                continue;
            }
            match self.proxima[i] {
                None => {
                    let outra_navegando = (0..4).any(|j| j != i && self.proxima[j].is_some() && !self.ignorada[j]);
                    self.proxima[i] = Some(agora + ESPERA);
                    self.ignorada[i] = outra_navegando;
                    comandos[i] = !outra_navegando;
                }
                Some(quando) if agora >= quando && !self.ignorada[i] => {
                    self.proxima[i] = Some(agora + REPETE);
                    comandos[i] = true;
                }
                Some(_) => {}
            }
        }
        comandos
    }
}

pub struct Leitor {
    pub gamepads: Option<Gamepads>,
    anterior: [Estado; 2],
    direcional: Direcional,
}

impl Leitor {
    pub fn novo(gamepads: Option<Gamepads>) -> Self {
        Self { gamepads, anterior: [Estado::default(); 2], direcional: Direcional::default() }
    }

    pub fn ler(&mut self, janela: &Window, digitando: bool) -> Entrada {
        let controles = self.gamepads.as_mut().map(|g| g.ler()).unwrap_or_default();

        let teclado = TECLAS_NES
            .iter()
            .filter(|(tecla, _)| janela.is_key_down(*tecla))
            .fold(0, |bits, (_, bit)| bits | bit);
        let nes = [teclado | controles[0].nes(), controles[1].nes()];

        let mut acoes = Vec::new();
        let mut se = |condicao: bool, a: Acao| {
            if condicao && !acoes.contains(&a) {
                acoes.push(a);
            }
        };

        // Teclado
        se(janela.is_key_pressed(Key::Up, KeyRepeat::Yes), Acao::Cima);
        se(janela.is_key_pressed(Key::Down, KeyRepeat::Yes), Acao::Baixo);
        se(janela.is_key_pressed(Key::Left, KeyRepeat::Yes), Acao::Esquerda);
        se(janela.is_key_pressed(Key::Right, KeyRepeat::Yes), Acao::Direita);
        se(janela.is_key_pressed(Key::Enter, KeyRepeat::No), Acao::Confirmar);
        se(janela.is_key_pressed(Key::Escape, KeyRepeat::No), Acao::Voltar);
        if !digitando {
            se(janela.is_key_pressed(Key::X, KeyRepeat::No), Acao::Confirmar);
            se(janela.is_key_pressed(Key::Backspace, KeyRepeat::No), Acao::Voltar);
            se(janela.is_key_pressed(Key::P, KeyRepeat::No), Acao::Menu);
            se(janela.is_key_pressed(Key::F, KeyRepeat::No), Acao::TelaCheia);
            se(janela.is_key_pressed(Key::Equal, KeyRepeat::Yes), Acao::VolumeMais);
            se(janela.is_key_pressed(Key::Minus, KeyRepeat::Yes), Acao::VolumeMenos);
        }

        // Controles: só o instante em que o botão desce conta como comando.
        let agora = Instant::now();
        for (j, &atual) in controles.iter().enumerate() {
            let antes = self.anterior[j];
            let desceu = |b: Botao| atual.tem(b) && !antes.tem(b);
            let menu = atual.tem(Botao::Select) && atual.tem(Botao::Start);
            let menu_antes = antes.tem(Botao::Select) && antes.tem(Botao::Start);
            se(menu && !menu_antes, Acao::Menu);
            if !menu {
                se(desceu(Botao::A) || desceu(Botao::Start), Acao::Confirmar);
                se(desceu(Botao::B), Acao::Voltar);
                se(desceu(Botao::Select), Acao::Select);
            }
            se(desceu(Botao::R), Acao::VolumeMais);
            se(desceu(Botao::L), Acao::VolumeMenos);
            self.anterior[j] = atual;
        }

        // Direcional do controle 1, com repetição.
        let apertadas = [Botao::Cima, Botao::Baixo, Botao::Esquerda, Botao::Direita].map(|b| controles[0].tem(b));
        let comandos = self.direcional.atualizar(apertadas, agora);
        for (comando, acao) in comandos.into_iter().zip([Acao::Cima, Acao::Baixo, Acao::Esquerda, Acao::Direita]) {
            se(comando, acao);
        }

        Entrada { nes, acoes }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    const CIMA: usize = 0;
    const ESQUERDA: usize = 2;

    /// Passa uma linha do tempo (ms, [cima, baixo, esquerda, direita]) pelo
    /// direcional, quadro a quadro (16 ms), e conta os comandos de cada direção.
    fn rodar(linha: &[(u64, [bool; 4])], ate_ms: u64) -> [u32; 4] {
        let mut d = Direcional::default();
        let t0 = Instant::now();
        let mut contagem = [0; 4];
        let mut ms = 0;
        while ms <= ate_ms {
            let apertadas = linha.iter().rev().find(|(desde, _)| *desde <= ms).map_or([false; 4], |(_, a)| *a);
            for (i, c) in d.atualizar(apertadas, t0 + Duration::from_millis(ms)).into_iter().enumerate() {
                contagem[i] += c as u32;
            }
            ms += 16;
        }
        contagem
    }

    const NADA: [bool; 4] = [false; 4];
    const ESQ: [bool; 4] = [false, false, true, false];
    const CIMA_ESQ: [bool; 4] = [true, false, true, false];
    const SO_CIMA: [bool; 4] = [true, false, false, false];

    #[test]
    fn segurando_a_esquerda_o_cima_que_pisca_nao_navega() {
        // O registro do controle de verdade: segurando ←, o ↑ liga e desliga.
        let linha =
            [(0, ESQ), (129, CIMA_ESQ), (2520, ESQ), (2560, NADA), (2855, ESQ), (2904, CIMA_ESQ), (2983, ESQ), (3279, CIMA_ESQ)];
        let c = rodar(&linha, 3500);
        assert_eq!(c[CIMA], 0, "o ↑ escorregado não pode pular letras");
        assert!(c[ESQUERDA] > 20, "a ← segurada repete: {c:?}");
    }

    #[test]
    fn toques_separados_valem_cada_um() {
        let linha = [(0, ESQ), (100, NADA), (400, SO_CIMA), (500, NADA)];
        assert_eq!(rodar(&linha, 700), [1, 0, 1, 0]);
    }

    #[test]
    fn segurar_repete_depois_da_espera() {
        // 0 ms: o toque; repete a partir de 350 ms, de 90 em 90 (no quadro seguinte).
        assert_eq!(rodar(&[(0, ESQ)], 340)[ESQUERDA], 1);
        assert_eq!(rodar(&[(0, ESQ)], 360)[ESQUERDA], 2);
        assert_eq!(rodar(&[(0, ESQ)], 1000)[ESQUERDA], 8);
    }
}
