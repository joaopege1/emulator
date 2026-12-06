//! Os avisos curtos embaixo da tela: volume, conquistas, erros. Fazem fila,
//! para uma conquista não apagar a outra quando saem juntas.

use crate::desenho::{Quadro, encurtar, largura_do_texto};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

pub const BRANCO: u32 = 0xC0C0D0;
pub const OURO: u32 = 0xFFD040;
pub const VERMELHO: u32 = 0xE05050;

struct Aviso {
    texto: String,
    duracao: Duration,
    cor: u32,
    /// O de volume: apertar de novo troca o texto em vez de enfileirar outro.
    trocavel: bool,
}

#[derive(Default)]
pub struct Avisos {
    fila: VecDeque<Aviso>,
    desde: Option<Instant>,
}

impl Avisos {
    /// Entra no fim da fila e aparece quando os anteriores acabarem.
    pub fn enfileirar(&mut self, texto: impl Into<String>, segundos: f32, cor: u32) {
        let duracao = Duration::from_secs_f32(segundos);
        self.fila.push_back(Aviso { texto: texto.into(), duracao, cor, trocavel: false });
    }

    /// Aparece na hora, na frente da fila. Se já houver um trocável na
    /// frente (o volume), só o texto muda.
    pub fn trocar(&mut self, texto: impl Into<String>) {
        let texto = texto.into();
        match self.fila.front_mut() {
            Some(a) if a.trocavel => a.texto = texto,
            _ => self.fila.push_front(Aviso {
                texto,
                duracao: Duration::from_millis(1500),
                cor: BRANCO,
                trocavel: true,
            }),
        }
        self.desde = Some(Instant::now());
    }

    /// O aviso que está na tela agora. Os vencidos saem da fila.
    fn na_tela(&mut self, agora: Instant) -> Option<&Aviso> {
        let desde = *self.desde.get_or_insert(agora);
        if let Some(a) = self.fila.front()
            && agora - desde > a.duracao
        {
            self.fila.pop_front();
            // Fila vazia: o relógio para, e o próximo aviso conta do
            // instante em que aparecer, não de quando o último sumiu.
            self.desde = (!self.fila.is_empty()).then_some(agora);
        }
        self.fila.front()
    }

    pub fn desenhar(&mut self, q: &mut Quadro, e: i32) {
        let Some(a) = self.na_tela(Instant::now()) else { return };

        let colunas = (q.largura as i32 / (8 * e)) - 4;
        let texto = encurtar(&a.texto, colunas as usize);
        let l = largura_do_texto(&texto, e) + 12 * e;
        let alt = 16 * e;
        let x = (q.largura as i32 - l) / 2;
        let y = q.altura as i32 - alt - 10 * e;
        q.retangulo(x, y, l, alt, 0x101030);
        q.moldura(x, y, l, alt, e, a.cor);
        q.texto(x + 6 * e, y + 4 * e, &texto, 0xFFFFFF, e);
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn volume_troca_o_texto_sem_enfileirar() {
        let mut a = Avisos::default();
        a.trocar("VOLUME 50%");
        a.trocar("VOLUME 60%");
        assert_eq!(a.fila.len(), 1);
        assert_eq!(a.fila[0].texto, "VOLUME 60%");
    }

    #[test]
    fn conquistas_fazem_fila() {
        let mut a = Avisos::default();
        a.enfileirar("primeira", 3.0, OURO);
        a.enfileirar("segunda", 3.0, OURO);
        a.trocar("VOLUME 70%"); // passa na frente, sem apagar as outras
        assert_eq!(a.fila.len(), 3);
        assert_eq!(a.fila[0].texto, "VOLUME 70%");
        assert_eq!(a.fila[2].texto, "segunda");
    }

    fn texto_em(a: &mut Avisos, agora: Instant) -> Option<String> {
        a.na_tela(agora).map(|a| a.texto.clone())
    }

    #[test]
    fn aviso_que_chega_depois_de_um_tempo_sem_avisos_aparece() {
        let mut a = Avisos::default();
        let t0 = Instant::now();
        a.enfileirar("primeiro", 1.0, BRANCO);
        assert_eq!(texto_em(&mut a, t0).as_deref(), Some("primeiro"));
        assert_eq!(texto_em(&mut a, t0 + Duration::from_secs(2)), None);

        // Um minuto sem nada na tela; aí chega outro (o do RA, por exemplo).
        let t1 = t0 + Duration::from_secs(60);
        a.enfileirar("segundo", 3.0, VERMELHO);
        assert_eq!(texto_em(&mut a, t1).as_deref(), Some("segundo"));
        assert_eq!(texto_em(&mut a, t1 + Duration::from_secs(2)).as_deref(), Some("segundo"));
        assert_eq!(texto_em(&mut a, t1 + Duration::from_secs(4)), None);
    }

    #[test]
    fn fila_mostra_um_depois_do_outro() {
        let mut a = Avisos::default();
        let t0 = Instant::now();
        a.enfileirar("primeira", 3.0, OURO);
        a.enfileirar("segunda", 3.0, OURO);
        assert_eq!(texto_em(&mut a, t0).as_deref(), Some("primeira"));
        assert_eq!(texto_em(&mut a, t0 + Duration::from_secs(4)).as_deref(), Some("segunda"));
        assert_eq!(texto_em(&mut a, t0 + Duration::from_secs(6)).as_deref(), Some("segunda"));
        assert_eq!(texto_em(&mut a, t0 + Duration::from_secs(8)), None);
    }
}
