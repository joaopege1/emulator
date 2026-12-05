//! Passo 3: os tiles. A PPU não tem uma tela onde o jogo pinta pixels: ela monta
//! a imagem com pedaços de 8×8, guardados no CHR do cartucho.
//!
//! Cada pixel tem só 2 bits (0 a 3); a cor vem depois, da paleta. Os 16 bytes de
//! um tile são dois planos: os 8 primeiros guardam o bit baixo de cada linha,
//! os 8 seguintes o bit alto. O pixel da esquerda é o bit 7.
//!
//! O CHR tem 8 KB: duas pattern tables de 4 KB ($0000 e $1000), 256 tiles cada.

use crate::mapper::Mapper;

/// Os 8 pixels de uma linha de tile, juntando os dois planos.
///
/// ```text
/// baixo  0 0 1 1 0 0 1 1   ($33)
/// alto   0 0 0 0 1 1 1 1   ($0F)
/// pixel  0 0 1 1 2 2 3 3   (alto × 2 + baixo)
/// ```
pub fn linha(baixo: u8, alto: u8) -> [u8; 8] {
    std::array::from_fn(|x| {
        let bit = 7 - x;
        (((alto >> bit) & 1) << 1) | ((baixo >> bit) & 1)
    })
}

/// A linha `y` (0 a 7) do tile `tile` da pattern table `tabela` (0 ou 1).
/// A PPU de verdade busca exatamente assim: dois bytes por linha de tile,
/// lidos do cartucho pelo barramento dela.
pub fn linha_do_tile(cart: &dyn Mapper, tabela: u16, tile: u8, y: u16) -> [u8; 8] {
    let addr = tabela * 0x1000 + tile as u16 * 16 + y;
    linha(cart.chr_read(addr), cart.chr_read(addr + 8))
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::cartucho::teste::com_programa;
    use crate::mapper;

    #[test]
    fn junta_os_dois_planos() {
        // A faixa de quatro cores do teste.nes: "..112233".
        assert_eq!(linha(0x33, 0x0F), [0, 0, 1, 1, 2, 2, 3, 3]);
    }

    #[test]
    fn bit_7_e_o_pixel_da_esquerda() {
        assert_eq!(linha(0x80, 0x00), [1, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(linha(0x00, 0x01), [0, 0, 0, 0, 0, 0, 0, 2]);
    }

    #[test]
    fn le_o_tile_da_tabela_certa() {
        let mut cart = com_programa(&[]);
        // Tabela 1, tile 1, linha 2: os dois planos com o bit 7 ligado.
        cart.chr[0x1000 + 16 + 2] = 0x80;
        cart.chr[0x1000 + 16 + 2 + 8] = 0x80;
        let m = mapper::criar(cart).unwrap();

        assert_eq!(linha_do_tile(m.as_ref(), 1, 1, 2), [3, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(linha_do_tile(m.as_ref(), 0, 1, 2), [0; 8], "a tabela 0 está vazia");
    }
}
