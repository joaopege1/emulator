//! Passo 4: o fundo. A nametable diz qual tile vai em cada uma das 32×30 casas
//! da tela; os 64 bytes de atributos, no fim dela, escolhem a paleta de cada
//! bloco de 16×16 pixels. Por isso as cores dos jogos de NES mudam em degraus.

use super::{CTRL_TABELA_FUNDO, MASK_FUNDO, MASK_FUNDO_ESQUERDA, Ppu, tiles};
use crate::mapper::Mapper;

impl Ppu {
    /// Os 256 pixels de fundo da linha atual, como (valor 0-3, paleta 0-3).
    /// Começa no tile para onde `v` aponta e anda 33 tiles para a direita:
    /// com rolagem fina, o primeiro e o último aparecem só em parte.
    pub(super) fn linha_de_fundo(&self, cart: &dyn Mapper) -> [(u8, u8); 256] {
        let mut linha = [(0, 0); 256];
        if self.mask & MASK_FUNDO == 0 {
            return linha;
        }

        let tabela = (self.ctrl & CTRL_TABELA_FUNDO != 0) as u16;
        let fino_y = (self.v >> 12) & 0x07;
        let mut v = self.v;

        for i in 0..33 {
            let coluna = v & 0x001F;
            let fileira = (v >> 5) & 0x001F;
            let tile = self.ler_vram(0x2000 | (v & 0x0FFF), cart);

            // Um byte de atributo cobre 4×4 tiles; cada par de bits dele, um bloco de 2×2.
            let atributo =
                self.ler_vram(0x23C0 | (v & 0x0C00) | ((fileira >> 2) << 3) | (coluna >> 2), cart);
            let desloc = ((fileira & 2) << 1) | (coluna & 2);
            let paleta = (atributo >> desloc) & 0x03;

            let pixels = tiles::linha_do_tile(cart, tabela, tile, fino_y);
            for (px, &valor) in pixels.iter().enumerate() {
                let x = (i * 8 + px) as isize - self.x as isize;
                if (0..256).contains(&x) {
                    linha[x as usize] = (valor, paleta);
                }
            }
            v = incrementar_x(v);
        }

        if self.mask & MASK_FUNDO_ESQUERDA == 0 {
            linha[..8].fill((0, 0));
        }
        linha
    }

    /// Desce uma linha: primeiro a rolagem fina (0 a 7); passando do 7, a fileira
    /// de tiles. A fileira 29 é a última da tela, e dali se vai para a nametable de baixo.
    pub(super) fn incrementar_y(&mut self) {
        if self.v & 0x7000 != 0x7000 {
            self.v += 0x1000;
            return;
        }
        self.v &= !0x7000;
        let fileira = match (self.v >> 5) & 0x1F {
            29 => {
                self.v ^= 0x0800;
                0
            }
            31 => 0, // as fileiras 30 e 31 são os atributos: dá a volta sem trocar de tela
            f => f + 1,
        };
        self.v = (self.v & !0x03E0) | (fileira << 5);
    }
}

/// Próximo tile à direita. Depois da coluna 31, passa para a nametable vizinha.
fn incrementar_x(v: u16) -> u16 {
    if v & 0x001F == 31 { (v & !0x001F) ^ 0x0400 } else { v + 1 }
}

#[cfg(test)]
mod testes {
    use super::super::paleta::CORES;
    use super::super::teste::*;
    use super::super::{MASK_FUNDO, MASK_FUNDO_ESQUERDA, Ppu};

    const FUNDO_E_BORDA: u8 = MASK_FUNDO | MASK_FUNDO_ESQUERDA;

    /// Fundo preto ($0F), paleta 0 com a cor 1 azul ($21), e o tile 1 no canto (0, 0).
    fn preparar() -> (Ppu, Box<dyn crate::mapper::Mapper>) {
        let mut cart = cartucho();
        let mut ppu = Ppu::nova();
        escrever(&mut ppu, cart.as_mut(), 0x3F00, &[0x0F, 0x21]);
        escrever(&mut ppu, cart.as_mut(), 0x2000, &[1]);
        (ppu, cart)
    }

    #[test]
    fn desenha_o_tile_da_nametable() {
        let (mut ppu, mut cart) = preparar();
        desenhar(&mut ppu, cart.as_mut(), FUNDO_E_BORDA, 0);
        assert_eq!(pixel(&ppu, 0, 0), CORES[0x21]);
        assert_eq!(pixel(&ppu, 7, 7), CORES[0x21]);
        assert_eq!(pixel(&ppu, 8, 0), CORES[0x0F], "o tile 0 é vazio: cor de fundo");
        assert_eq!(pixel(&ppu, 0, 8), CORES[0x0F]);
    }

    #[test]
    fn rolagem_fina_empurra_para_a_esquerda() {
        let (mut ppu, mut cart) = preparar();
        desenhar(&mut ppu, cart.as_mut(), FUNDO_E_BORDA, 3);
        assert_eq!(pixel(&ppu, 4, 0), CORES[0x21]);
        assert_eq!(pixel(&ppu, 5, 0), CORES[0x0F]);
    }

    #[test]
    fn atributo_escolhe_a_paleta_do_bloco() {
        let (mut ppu, mut cart) = preparar();
        escrever(&mut ppu, cart.as_mut(), 0x3F05, &[0x16]); // paleta 1, cor 1: vermelho
        escrever(&mut ppu, cart.as_mut(), 0x23C0, &[0b01]); // bloco de cima à esquerda: paleta 1
        desenhar(&mut ppu, cart.as_mut(), FUNDO_E_BORDA, 0);
        assert_eq!(pixel(&ppu, 0, 0), CORES[0x16]);
    }

    #[test]
    fn borda_esquerda_pode_ser_escondida() {
        let (mut ppu, mut cart) = preparar();
        desenhar(&mut ppu, cart.as_mut(), MASK_FUNDO, 0);
        assert_eq!(pixel(&ppu, 0, 0), CORES[0x0F]);
    }

    #[test]
    fn incrementar_y_passa_da_fileira_29_para_a_nametable_de_baixo() {
        let mut ppu = Ppu::nova();
        ppu.v = (7 << 12) | (29 << 5);
        ppu.incrementar_y();
        assert_eq!(ppu.v, 0x0800);
    }
}
