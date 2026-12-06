//! Desenho num buffer de pixels 0xRRGGBB: retângulos, imagens e texto.
//! É com isto que o hub, a barra do tempo e o menu de pausa são feitos.
//!
//! O texto usa uma fonte 8×8 de domínio público (crate font8x8): cada letra é
//! um [u8; 8], uma linha por byte, e o bit 0 é o pixel da esquerda.

use font8x8::UnicodeFonts;

/// Um troféu 8×8, no formato da fonte (bit 0 é o pixel da esquerda): o
/// símbolo das conquistas, nas notificações e nas fitas.
pub const TROFEU: [u8; 8] = [
    0b0111_1110,
    0b1111_1111,
    0b1011_1101,
    0b0111_1110,
    0b0011_1100,
    0b0001_1000,
    0b0001_1000,
    0b0011_1100,
];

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
            self.bitmap(cx, y, &glifo(c), cor, escala);
            cx += 8 * escala;
        }
        cx - x
    }

    /// Um desenho 8×8 no formato da fonte (um byte por linha, bit 0 à
    /// esquerda): as letras e os ícones pequenos, como o troféu.
    pub fn bitmap(&mut self, x: i32, y: i32, linhas: &[u8; 8], cor: u32, escala: i32) {
        for (linha, bits) in linhas.iter().enumerate() {
            for coluna in 0..8 {
                if bits & (1 << coluna) != 0 {
                    self.retangulo(x + coluna * escala, y + linha as i32 * escala, escala, escala, cor);
                }
            }
        }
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

/// Quebra o texto em linhas de até `largura` caracteres, nas palavras.
pub fn quebrar(texto: &str, largura: usize) -> Vec<String> {
    let mut linhas = Vec::new();
    let mut atual = String::new();
    for palavra in texto.split_whitespace() {
        if !atual.is_empty() && atual.chars().count() + 1 + palavra.chars().count() > largura {
            linhas.push(std::mem::take(&mut atual));
        }
        if !atual.is_empty() {
            atual.push(' ');
        }
        atual.push_str(palavra);
    }
    if !atual.is_empty() {
        linhas.push(atual);
    }
    linhas
}

fn glifo(c: char) -> [u8; 8] {
    // A fonte não tem reticências; o `encurtar` usa, então desenhamos à mão:
    // três pontos na penúltima linha (bit 0 é o pixel da esquerda).
    if c == '…' {
        return [0, 0, 0, 0, 0, 0, 0b0100_1001, 0];
    }
    if let Some(g) = maiuscula_acentuada(c) {
        return g;
    }
    font8x8::BASIC_FONTS
        .get(c)
        .or_else(|| font8x8::LATIN_FONTS.get(c))
        .or_else(|| font8x8::MISC_FONTS.get(c))
        .or_else(|| font8x8::BOX_FONTS.get(c))
        .or_else(|| font8x8::BLOCK_FONTS.get(c))
        .unwrap_or_else(|| font8x8::BASIC_FONTS.get('?').unwrap())
}

#[derive(Clone, Copy)]
enum Acento {
    Agudo,
    Grave,
    Circunflexo,
    Til,
    Trema,
}

/// As maiúsculas acentuadas da font8x8 têm o tamanho de minúsculas, para o
/// acento caber nas 8 linhas ("CONFIGURACIÓN" parecia "CONFIGURACI6N"). Aqui
/// elas são a maiúscula de sempre com uma linha repetida a menos (o meio de
/// uma haste) e o acento na linha de cima: a letra continua do tamanho das
/// outras e na mesma linha de base.
fn maiuscula_acentuada(c: char) -> Option<[u8; 8]> {
    use Acento::*;
    let (base, acento) = match c {
        'Á' => ('A', Agudo),
        'À' => ('A', Grave),
        'Â' => ('A', Circunflexo),
        'Ã' => ('A', Til),
        'Ä' => ('A', Trema),
        'É' => ('E', Agudo),
        'È' => ('E', Grave),
        'Ê' => ('E', Circunflexo),
        'Ë' => ('E', Trema),
        'Í' => ('I', Agudo),
        'Ì' => ('I', Grave),
        'Î' => ('I', Circunflexo),
        'Ï' => ('I', Trema),
        'Ó' => ('O', Agudo),
        'Ò' => ('O', Grave),
        'Ô' => ('O', Circunflexo),
        'Õ' => ('O', Til),
        'Ö' => ('O', Trema),
        'Ú' => ('U', Agudo),
        'Ù' => ('U', Grave),
        'Û' => ('U', Circunflexo),
        'Ü' => ('U', Trema),
        'Ñ' => ('N', Til),
        _ => return None,
    };
    let letra = font8x8::BASIC_FONTS.get(base)?;
    let tirar = (0..7).find(|&i| letra[i] != 0 && letra[i] == letra[i + 1]).unwrap_or(3);
    let mut g = [0u8; 8];
    for (destino, linha) in g[1..].iter_mut().zip(letra.iter().enumerate().filter(|(i, _)| *i != tirar)) {
        *destino = *linha.1;
    }
    // O acento vai centralizado sobre a letra (bit 0 é a coluna da esquerda).
    let colunas = letra.iter().fold(0u8, |a, l| a | l);
    let (esq, dir) = (colunas.trailing_zeros() as i32, 7 - colunas.leading_zeros() as i32);
    let meio = (esq + dir) / 2;
    let pontos = |cols: &[i32]| cols.iter().filter(|c| (0..8).contains(*c)).fold(0u8, |a, c| a | 1 << c);
    g[0] = match acento {
        Agudo => pontos(&[meio + 1, meio + 2]),
        Grave => pontos(&[meio - 1, meio]),
        Circunflexo => pontos(&[meio, meio + 1]),
        Til => pontos(&(esq + 1..dir).collect::<Vec<_>>()),
        Trema => pontos(&[esq + 1, dir - 1]),
    };
    Some(g)
}

/// A fonte sabe desenhar esta letra? (As que ela não tem saem como "?".)
#[cfg(test)]
pub fn tem_glifo(c: char) -> bool {
    c == '?' || glifo(c) != glifo('?')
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
    fn maiuscula_acentuada_tem_o_tamanho_das_outras() {
        let o = glifo('O');
        let base = |g: &[u8; 8]| g.iter().rposition(|&l| l != 0).unwrap();
        for c in ['Ó', 'Õ', 'Ô', 'Ú', 'Ñ', 'Ã', 'É', 'Í'] {
            let g = glifo(c);
            assert_ne!(g[0], 0, "{c}: o acento fica na primeira linha");
            assert_eq!(base(&g), base(&o), "{c}: na mesma linha de base das outras letras");
            assert_ne!(g, glifo(c.to_lowercase().next().unwrap()), "{c}: não é a minúscula");
        }
        assert_ne!(glifo('Ó'), glifo('Ò'), "agudo e grave são diferentes");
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
