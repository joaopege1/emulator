//! Passo 6: os sprites. A OAM guarda 64, com 4 bytes cada:
//!
//!   0  Y: o sprite aparece a partir da linha Y+1
//!   1  tile
//!   2  atributos: bits 0-1 paleta, bit 5 atrás do fundo,
//!      bit 6 espelho horizontal, bit 7 espelho vertical
//!   3  X
//!
//! Cada linha só comporta 8 sprites. É por isso que os jogos de NES piscam
//! quando muita coisa se junta: eles revezam quem fica de fora.

use super::{
    CTRL_SPRITES_8X16, CTRL_TABELA_SPRITES, MASK_SPRITES, MASK_SPRITES_ESQUERDA, Ppu,
    STATUS_OVERFLOW, tiles,
};
use crate::mapper::Mapper;

#[derive(Clone, Copy)]
pub(super) struct PixelSprite {
    pub valor: u8,
    pub paleta: u8,
    pub atras: bool,
    /// Veio do sprite 0 da OAM: é o que dispara o sprite 0 hit.
    pub zero: bool,
}

impl Ppu {
    /// Os pixels de sprite da linha atual (`None` onde não há sprite opaco).
    pub(super) fn linha_de_sprites(&mut self, cart: &dyn Mapper) -> [Option<PixelSprite>; 256] {
        let mut linha = [None; 256];
        if self.mask & MASK_SPRITES == 0 {
            return linha;
        }

        let y = self.linha as i16;
        let altura: i16 = if self.ctrl & CTRL_SPRITES_8X16 != 0 { 16 } else { 8 };

        // Avaliação: os 8 primeiros da OAM que cobrem esta linha.
        let mut achados = [0usize; 8];
        let mut n = 0;
        for i in 0..64 {
            let fila = y - (self.oam[i * 4] as i16 + 1);
            if (0..altura).contains(&fila) {
                if n == 8 {
                    self.status |= STATUS_OVERFLOW;
                    break;
                }
                achados[n] = i;
                n += 1;
            }
        }

        // Desenho: o primeiro da OAM que põe um pixel opaco numa coluna fica com ela.
        for &i in &achados[..n] {
            let [sy, tile, atributos, sx]: [u8; 4] = self.oam[i * 4..i * 4 + 4].try_into().unwrap();
            let mut fila = y - (sy as i16 + 1);
            if atributos & 0x80 != 0 {
                fila = altura - 1 - fila;
            }

            // Em 8×16, o bit 0 do tile escolhe a tabela, e o sprite usa dois tiles seguidos.
            let (tabela, tile) = if altura == 16 {
                ((tile & 1) as u16, (tile & 0xFE) + (fila >= 8) as u8)
            } else {
                ((self.ctrl & CTRL_TABELA_SPRITES != 0) as u16, tile)
            };

            let pixels = tiles::linha_do_tile(cart, tabela, tile, (fila & 7) as u16);
            for px in 0..8 {
                let valor = if atributos & 0x40 != 0 { pixels[7 - px] } else { pixels[px] };
                let x = sx as usize + px;
                if valor == 0 || x >= 256 || linha[x].is_some() {
                    continue;
                }
                linha[x] = Some(PixelSprite {
                    valor,
                    paleta: atributos & 0x03,
                    atras: atributos & 0x20 != 0,
                    zero: i == 0,
                });
            }
        }

        if self.mask & MASK_SPRITES_ESQUERDA == 0 {
            linha[..8].fill(None);
        }
        linha
    }
}

#[cfg(test)]
mod testes {
    use super::super::paleta::CORES;
    use super::super::teste::*;
    use super::super::*;

    const TUDO: u8 = MASK_FUNDO | MASK_SPRITES | MASK_FUNDO_ESQUERDA | MASK_SPRITES_ESQUERDA;

    /// Fundo preto, cor 1 do fundo azul ($21), cor 1 da paleta de sprite 0 vermelha ($16).
    fn preparar() -> (Ppu, Box<dyn crate::mapper::Mapper>) {
        let mut cart = cartucho();
        let mut ppu = Ppu::nova();
        escrever(&mut ppu, cart.as_mut(), 0x3F00, &[0x0F, 0x21]);
        escrever(&mut ppu, cart.as_mut(), 0x3F11, &[0x16]);
        (ppu, cart)
    }

    fn sprite(ppu: &mut Ppu, i: usize, y: u8, tile: u8, atributos: u8, x: u8) {
        ppu.oam[i * 4..i * 4 + 4].copy_from_slice(&[y, tile, atributos, x]);
    }

    #[test]
    fn sprite_aparece_uma_linha_abaixo_do_y() {
        let (mut ppu, mut cart) = preparar();
        sprite(&mut ppu, 0, 9, 1, 0, 20);
        desenhar(&mut ppu, cart.as_mut(), TUDO, 0);
        assert_eq!(pixel(&ppu, 20, 9), CORES[0x0F]);
        assert_eq!(pixel(&ppu, 20, 10), CORES[0x16]);
        assert_eq!(pixel(&ppu, 27, 17), CORES[0x16]);
        assert_eq!(pixel(&ppu, 28, 10), CORES[0x0F]);
    }

    #[test]
    fn espelho_horizontal() {
        let (mut ppu, mut cart) = preparar();
        sprite(&mut ppu, 0, 9, 2, 0x40, 20); // o tile 2 só tem o pixel da esquerda
        desenhar(&mut ppu, cart.as_mut(), TUDO, 0);
        assert_eq!(pixel(&ppu, 20, 10), CORES[0x0F]);
        assert_eq!(pixel(&ppu, 27, 10), CORES[0x16]);
    }

    #[test]
    fn sprite_atras_do_fundo_so_aparece_no_transparente() {
        let (mut ppu, mut cart) = preparar();
        escrever(&mut ppu, cart.as_mut(), 0x2000, &[1]); // fundo opaco em (0..8, 0..8)
        sprite(&mut ppu, 0, 3, 1, 0x20, 4); // cobre x 4..12, linhas 4..12
        desenhar(&mut ppu, cart.as_mut(), TUDO, 0);
        assert_eq!(pixel(&ppu, 5, 5), CORES[0x21], "o fundo ganha");
        assert_eq!(pixel(&ppu, 9, 5), CORES[0x16], "fora do tile de fundo, o sprite aparece");
    }

    #[test]
    fn o_primeiro_da_oam_fica_na_frente() {
        let (mut ppu, mut cart) = preparar();
        escrever(&mut ppu, cart.as_mut(), 0x3F15, &[0x2A]); // paleta de sprite 1: verde
        sprite(&mut ppu, 0, 9, 1, 0, 20);
        sprite(&mut ppu, 1, 9, 1, 1, 24);
        desenhar(&mut ppu, cart.as_mut(), TUDO, 0);
        assert_eq!(pixel(&ppu, 26, 10), CORES[0x16]);
        assert_eq!(pixel(&ppu, 30, 10), CORES[0x2A]);
    }

    #[test]
    fn so_cabem_8_por_linha() {
        let (mut ppu, mut cart) = preparar();
        for i in 0..9 {
            sprite(&mut ppu, i, 9, 1, 0, (i * 10) as u8);
        }
        desenhar(&mut ppu, cart.as_mut(), TUDO, 0);
        assert_eq!(pixel(&ppu, 70, 10), CORES[0x16], "o oitavo aparece");
        assert_eq!(pixel(&ppu, 80, 10), CORES[0x0F], "o nono não");
    }

    #[test]
    fn sprite_0_hit_quando_encosta_no_fundo() {
        let (mut ppu, mut cart) = preparar();
        escrever(&mut ppu, cart.as_mut(), 0x2000, &[1]);
        sprite(&mut ppu, 0, 0, 1, 0, 4); // aparece na linha 1, sobre o tile de fundo
        desenhar(&mut ppu, cart.as_mut(), TUDO, 0);
        // O quadro seguinte, olhando o status linha a linha.
        while (ppu.linha, ppu.ponto) != (1, 0) {
            ppu.tick(cart.as_mut());
        }
        assert_eq!(ppu.status & STATUS_SPRITE0, 0, "linha 0: o sprite ainda não apareceu");
        while (ppu.linha, ppu.ponto) != (2, 0) {
            ppu.tick(cart.as_mut());
        }
        assert_ne!(ppu.status & STATUS_SPRITE0, 0);
    }
}
