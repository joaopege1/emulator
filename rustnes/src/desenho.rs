//! Desenho num buffer de pixels 0xRRGGBB: retângulos, imagens e texto.
//! É com isto que o hub, a barra do tempo e o menu de pausa são feitos.
//!
//! O texto usa uma fonte 8×8 de domínio público (crate font8x8): cada letra é
//! um [u8; 8], uma linha por byte, e o bit 0 é o pixel da esquerda.

use font8x8::UnicodeFonts;

pub struct Quadro<'a> {
    pub px: &'a mut [u32],
    pub largura: usize,
    pub altura: usize,
}

impl<'a> Quadro<'a> {
    pub fn novo(px: &'a mut [u32], largura: usize, altura: usize) -> Self {
        assert_eq!(px.len(), largura * altura);
        Self { px, largura, altura }
    }

    /// Recorta um retângulo nos limites do quadro. Devolve (x0, y0, x1, y1).
    fn recortar(&self, x: i32, y: i32, l: i32, a: i32) -> (usize, usize, usize, usize) {
        let x0 = x.clamp(0, self.largura as i32) as usize;
        let y0 = y.clamp(0, self.altura as i32) as usize;
        let x1 = (x + l).clamp(0, self.largura as i32) as usize;
        let y1 = (y + a).clamp(0, self.altura as i32) as usize;
        (x0, y0, x1, y1)
    }

    pub fn retangulo(&mut self, x: i32, y: i32, l: i32, a: i32, cor: u32) {
        let (x0, y0, x1, y1) = self.recortar(x, y, l, a);
        for linha in y0..y1 {
            self.px[linha * self.largura + x0..linha * self.largura + x1].fill(cor);
        }
    }

    /// Só a borda, com `espessura` pixels.
    pub fn moldura(&mut self, x: i32, y: i32, l: i32, a: i32, espessura: i32, cor: u32) {
        self.retangulo(x, y, l, espessura, cor);
        self.retangulo(x, y + a - espessura, l, espessura, cor);
        self.retangulo(x, y, espessura, a, cor);
        self.retangulo(x + l - espessura, y, espessura, a, cor);
    }

    /// Escurece o que já está desenhado: 0.0 apaga, 1.0 não muda nada.
    pub fn escurecer(&mut self, x: i32, y: i32, l: i32, a: i32, fator: f32) {
        let (x0, y0, x1, y1) = self.recortar(x, y, l, a);
        for linha in y0..y1 {
            for p in &mut self.px[linha * self.largura + x0..linha * self.largura + x1] {
                *p = escurecer(*p, fator);
            }
        }
    }

    /// Copia uma imagem `ol`×`oa` esticada para `dl`×`da`, pegando o pixel
    /// mais próximo (sem borrar: o pixel art continua nítido).
    #[allow(clippy::too_many_arguments)]
    pub fn imagem(&mut self, x: i32, y: i32, img: &[u32], ol: usize, oa: usize, dl: i32, da: i32) {
        if dl <= 0 || da <= 0 {
            return;
        }
        let (x0, y0, x1, y1) = self.recortar(x, y, dl, da);
        for py in y0..y1 {
            let sy = (py as i32 - y) as usize * oa / da as usize;
            for px in x0..x1 {
                let sx = (px as i32 - x) as usize * ol / dl as usize;
                self.px[py * self.largura + px] = img[sy * ol + sx];
            }
        }
    }

    /// Escreve `texto` com o canto de cima à esquerda em (x, y). Cada pixel da
    /// fonte vira um quadrado de `escala`×`escala`. Devolve a largura usada.
    pub fn texto(&mut self, x: i32, y: i32, texto: &str, cor: u32, escala: i32) -> i32 {
        let mut cx = x;
        for c in texto.chars() {
            let desenho = glifo(c);
            for (linha, bits) in desenho.iter().enumerate() {
                for coluna in 0..8 {
                    if bits & (1 << coluna) != 0 {
                        let px = cx + coluna * escala;
                        let py = y + linha as i32 * escala;
                        self.retangulo(px, py, escala, escala, cor);
                    }
                }
            }
            cx += 8 * escala;
        }
        cx - x
    }

    /// Texto com uma sombra escura um pixel abaixo e à direita: lê-se sobre qualquer fundo.
    pub fn texto_com_sombra(&mut self, x: i32, y: i32, texto: &str, cor: u32, escala: i32) -> i32 {
        self.texto(x + escala, y + escala, texto, 0x000000, escala);
        self.texto(x, y, texto, cor, escala)
    }

    /// Centraliza o texto horizontalmente em torno de `centro_x`.
    pub fn texto_centrado(&mut self, centro_x: i32, y: i32, texto: &str, cor: u32, escala: i32) {
        let l = largura_do_texto(texto, escala);
        self.texto_com_sombra(centro_x - l / 2, y, texto, cor, escala);
    }
}

pub fn largura_do_texto(texto: &str, escala: i32) -> i32 {
    texto.chars().count() as i32 * 8 * escala
}

/// Corta o texto para caber em `max` caracteres, terminando com "…".
pub fn encurtar(texto: &str, max: usize) -> String {
    if texto.chars().count() <= max {
        return texto.to_string();
    }
    let mut s: String = texto.chars().take(max.saturating_sub(1)).collect();
    s.push('…');
    s
}

fn glifo(c: char) -> [u8; 8] {
    // A fonte não tem reticências; o `encurtar` usa, então desenhamos à mão:
    // três pontos na penúltima linha (bit 0 é o pixel da esquerda).
    if c == '…' {
        return [0, 0, 0, 0, 0, 0, 0b0100_1001, 0];
    }
    font8x8::BASIC_FONTS
        .get(c)
        .or_else(|| font8x8::LATIN_FONTS.get(c))
        .or_else(|| font8x8::MISC_FONTS.get(c))
        .or_else(|| font8x8::BOX_FONTS.get(c))
        .or_else(|| font8x8::BLOCK_FONTS.get(c))
        .unwrap_or_else(|| font8x8::BASIC_FONTS.get('?').unwrap())
}

pub fn escurecer(cor: u32, fator: f32) -> u32 {
    let canal = |deslocamento: u32| (((cor >> deslocamento) & 0xFF) as f32 * fator) as u32;
    (canal(16) << 16) | (canal(8) << 8) | canal(0)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn texto_acende_os_pixels_da_letra() {
        let mut px = vec![0u32; 16 * 8];
        let mut q = Quadro::novo(&mut px, 16, 8);
        let l = q.texto(0, 0, "I", 0xFFFFFF, 1);
        assert_eq!(l, 8);
        let acesos = px.iter().filter(|&&p| p == 0xFFFFFF).count();
        assert!(acesos > 5, "o I tem uma haste");
        assert!(px[8..16].iter().all(|&p| p == 0), "só a primeira coluna de 8 é usada");
    }

    #[test]
    fn acentos_e_simbolos_usados_existem_na_fonte() {
        for c in ['ã', 'ç', 'Ç', 'Õ', 'à', 'ó', '…', '█', '░', '─', '·', '>', '^'] {
            assert_ne!(glifo(c), glifo('?'), "falta o glifo de {c:?}");
        }
    }

    #[test]
    fn retangulo_fora_da_tela_e_recortado() {
        let mut px = vec![0u32; 4 * 4];
        let mut q = Quadro::novo(&mut px, 4, 4);
        q.retangulo(-2, -2, 4, 4, 1);
        assert_eq!(px.iter().filter(|&&p| p == 1).count(), 4);
    }

    #[test]
    fn imagem_reduzida_pela_metade() {
        let img: Vec<u32> = (0..16).collect(); // 4×4
        let mut px = vec![0u32; 2 * 2];
        let mut q = Quadro::novo(&mut px, 2, 2);
        q.imagem(0, 0, &img, 4, 4, 2, 2);
        assert_eq!(px, vec![0, 2, 8, 10]);
    }

    #[test]
    fn encurta_com_reticencias() {
        assert_eq!(encurtar("Castlevania", 6), "Castl…");
        assert_eq!(encurtar("Zelda", 6), "Zelda");
    }
}
