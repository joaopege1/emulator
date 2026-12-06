//! As notificações do RetroAchievements no canto de cima à direita: entram
//! deslizando da borda, ficam alguns segundos e saem por onde vieram. Fazem
//! fila, e cada uma, ao aparecer, pede o som de conquista.

use crate::desenho::{Quadro, TROFEU, encurtar, largura_do_texto, quebrar};
use crate::idioma::t;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Quanto tempo cada uma fica (contando a entrada e a saída).
const DURACAO: Duration = Duration::from_millis(5000);
/// Segundos para entrar deslizando (e para sair).
const ANIMACAO: f32 = 0.3;
/// Caracteres por linha de texto.
const COLUNAS: usize = 20;
/// Altura de uma linha: 8 da fonte mais 2 de respiro.
const LINHA: i32 = 10;

const FUNDO: u32 = 0x101030;
const OURO: u32 = 0xFFD040;
const BRANCO: u32 = 0xFFFFFF;
const CINZA: u32 = 0xA8A8C0;

struct Notificacao {
    cabecalho: &'static str,
    titulo: String,
    descricao: String,
    pontos: Option<u32>,
}

#[derive(Default)]
pub struct Notificacoes {
    fila: VecDeque<Notificacao>,
    /// Quando a da frente apareceu.
    desde: Option<Instant>,
    /// O instante da última `atualizar`: o desenho usa este, e não o relógio,
    /// para a captura sem janela poder escolher o momento.
    agora: Option<Instant>,
}

impl Notificacoes {
    pub fn conquista(&mut self, titulo: &str, descricao: &str, pontos: u32) {
        self.fila.push_back(Notificacao {
            cabecalho: t().conquista,
            titulo: titulo.to_string(),
            descricao: descricao.to_string(),
            pontos: Some(pontos),
        });
    }

    pub fn maestria(&mut self, jogo: &str) {
        self.fila.push_back(Notificacao {
            cabecalho: t().maestria,
            titulo: jogo.to_string(),
            descricao: t().todas_do_jogo.to_string(),
            pontos: None,
        });
    }

    /// Avança o relógio. Devolve true no quadro em que uma notificação
    /// aparece: é a hora de tocar o som.
    pub fn atualizar(&mut self, agora: Instant) -> bool {
        if let Some(desde) = self.desde
            && agora - desde >= DURACAO
        {
            self.fila.pop_front();
            self.desde = None;
        }
        self.agora = Some(agora);
        if self.desde.is_none() && !self.fila.is_empty() {
            self.desde = Some(agora);
            return true;
        }
        false
    }

    /// Desenha a da frente no canto de cima à direita, logo abaixo de `topo`.
    /// `e` é a escala (1 no jogo, 3 nas fitas).
    pub fn desenhar(&self, q: &mut Quadro, e: i32, topo: i32) {
        let (Some(n), Some(desde), Some(agora)) = (self.fila.front(), self.desde, self.agora) else { return };

        let titulo = linhas(&n.titulo, 2);
        let descricao = linhas(&n.descricao, 3);
        let pontos = n.pontos.map(|p| format!("+{p}")).unwrap_or_default();

        // A largura acompanha o texto, até COLUNAS caracteres.
        let cabecalho = 8 + 4 + largura_do_texto(n.cabecalho, 1) + 8 + largura_do_texto(&pontos, 1);
        let maior = titulo.iter().chain(&descricao).map(|l| largura_do_texto(l, 1)).max().unwrap_or(0);
        let l = (cabecalho.max(maior) + 8) * e;
        let a = (4 + LINHA + 2 + LINHA * (titulo.len() + descricao.len()) as i32 + 2) * e;

        let margem = 4 * e;
        let fora = recuo(agora.saturating_duration_since(desde));
        let x = q.largura as i32 - l - margem + (fora * (l + margem) as f32).round() as i32;
        let y = topo + margem;

        q.retangulo(x, y, l, a, FUNDO);
        q.moldura(x, y, l, a, e, OURO);

        let mut ly = y + 4 * e;
        q.bitmap(x + 4 * e, ly, &TROFEU, OURO, e);
        q.texto(x + 16 * e, ly, n.cabecalho, OURO, e);
        q.texto(x + l - 4 * e - largura_do_texto(&pontos, e), ly, &pontos, OURO, e);
        ly += (LINHA + 2) * e;
        for (texto, cor) in titulo.iter().map(|t| (t, BRANCO)).chain(descricao.iter().map(|d| (d, CINZA))) {
            q.texto(x + 4 * e, ly, texto, cor, e);
            ly += LINHA * e;
        }
    }
}

/// O texto quebrado em até `max` linhas de COLUNAS caracteres; o que não
/// couber termina em "…".
fn linhas(texto: &str, max: usize) -> Vec<String> {
    let mut l: Vec<String> = quebrar(texto, COLUNAS).iter().map(|s| encurtar(s, COLUNAS)).collect();
    if l.len() > max {
        l.truncate(max);
        let ultima = l.last_mut().expect("max > 0");
        let mut s: String = ultima.chars().take(COLUNAS - 1).collect();
        s.push('…');
        *ultima = s;
    }
    l
}

/// Quanto da caixa está para fora da tela: 1.0 escondida, 0.0 inteira. Entra
/// desacelerando e sai acelerando.
fn recuo(passado: Duration) -> f32 {
    let t = passado.as_secs_f32();
    let resta = DURACAO.as_secs_f32() - t;
    let dentro = (t / ANIMACAO).min(resta / ANIMACAO).clamp(0.0, 1.0);
    (1.0 - dentro).powi(3)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn uma_de_cada_vez_e_cada_uma_pede_o_som() {
        let mut n = Notificacoes::default();
        let t0 = Instant::now();
        assert!(!n.atualizar(t0), "fila vazia: nada a tocar");
        n.conquista("Ballin'", "Obtain the Morph Ball.", 2);
        n.conquista("Extra Punch", "Obtain your first set of missiles.", 3);
        assert!(n.atualizar(t0), "a primeira aparece e toca");
        assert!(!n.atualizar(t0 + Duration::from_secs(2)), "o som toca uma vez só");
        assert!(n.atualizar(t0 + DURACAO), "a segunda entra quando a primeira sai");
        assert_eq!(n.fila.front().unwrap().titulo, "Extra Punch");
        assert!(!n.atualizar(t0 + DURACAO * 2));
        assert!(n.fila.is_empty());
    }

    #[test]
    fn entra_deslizando_e_sai_por_onde_veio() {
        assert_eq!(recuo(Duration::ZERO), 1.0, "começa escondida");
        assert!(recuo(Duration::from_millis(150)) < 0.2, "desacelera: já entrou quase toda");
        assert_eq!(recuo(Duration::from_millis(300)), 0.0);
        assert_eq!(recuo(Duration::from_secs(3)), 0.0, "parada no meio do tempo");
        assert!(recuo(DURACAO - Duration::from_millis(150)) > 0.0, "saindo");
        assert_eq!(recuo(DURACAO), 1.0, "terminou escondida");
    }

    #[test]
    fn texto_comprido_quebra_e_termina_em_reticencias() {
        assert_eq!(linhas("Obtain the Morph Ball.", 3), vec!["Obtain the Morph", "Ball."]);
        let longo = linhas("Open all treasure chests in Coneria, Elfland and the Northwest castles.", 2);
        assert_eq!(longo.len(), 2);
        assert!(longo[1].ends_with('…'));
        assert!(longo.iter().all(|l| l.chars().count() <= COLUNAS));
    }
}
