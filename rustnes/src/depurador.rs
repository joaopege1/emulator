//! Telas de depuração: mostram o que o jogo tem por dentro. Na janela, Tab
//! alterna entre o jogo e estas telas. Elas desenham num buffer do mesmo
//! tamanho da tela do NES, então a janela não precisa saber a diferença.

use crate::mapper::Mapper;
use crate::ppu::{ALTURA, LARGURA, tiles};
use std::io;
use std::path::Path;

/// Quatro cinzas para ver os tiles sem depender da paleta do jogo.
pub const CINZAS: [u32; 4] = [0x000000, 0x555555, 0xAAAAAA, 0xFFFFFF];
/// Em volta das tabelas, para dar para ver onde elas terminam.
pub const FUNDO: u32 = 0x2B3A4A;

/// Uma pattern table tem 16 × 16 tiles de 8 pixels: 128 × 128.
const TABELA: usize = 128;

/// As duas pattern tables lado a lado (256 × 128), no meio da tela.
pub fn pattern_tables(cart: &dyn Mapper, tela: &mut [u32]) {
    tela.fill(FUNDO);
    let topo = (ALTURA - TABELA) / 2;

    for tabela in 0..2 {
        for tile in 0..=255u8 {
            let coluna = tile as usize % 16;
            let fileira = tile as usize / 16;
            for y in 0..8 {
                let pixels = tiles::linha_do_tile(cart, tabela as u16, tile, y as u16);
                let py = topo + fileira * 8 + y;
                for (x, &p) in pixels.iter().enumerate() {
                    let px = tabela * TABELA + coluna * 8 + x;
                    tela[py * LARGURA + px] = CINZAS[p as usize];
                }
            }
        }
    }
}

/// Grava uma imagem 0xRRGGBB como BMP de 24 bits: um cabeçalho de 54 bytes e
/// os pixels crus, sem compressão. É o formato de imagem mais simples de
/// escrever à mão, e o Preview do macOS abre.
pub fn salvar_bmp(caminho: &Path, pixels: &[u32], largura: usize, altura: usize) -> io::Result<()> {
    // Cada linha ocupa um múltiplo de 4 bytes; o que sobra é enchimento.
    let bytes_por_linha = (largura * 3 + 3) & !3;
    let tam_pixels = bytes_por_linha * altura;
    let mut b = Vec::with_capacity(54 + tam_pixels);

    // Cabeçalho do arquivo (14 bytes)
    b.extend_from_slice(b"BM");
    b.extend_from_slice(&((54 + tam_pixels) as u32).to_le_bytes());
    b.extend_from_slice(&[0; 4]);
    b.extend_from_slice(&54u32.to_le_bytes()); // onde começam os pixels

    // Cabeçalho da imagem (40 bytes)
    b.extend_from_slice(&40u32.to_le_bytes());
    b.extend_from_slice(&(largura as i32).to_le_bytes());
    b.extend_from_slice(&(altura as i32).to_le_bytes()); // positivo: de baixo para cima
    b.extend_from_slice(&1u16.to_le_bytes()); // planos de cor
    b.extend_from_slice(&24u16.to_le_bytes()); // bits por pixel
    b.extend_from_slice(&[0; 24]); // sem compressão; o resto pode ser zero

    // O BMP guarda a última linha primeiro, e cada pixel como B, G, R.
    for y in (0..altura).rev() {
        for &px in &pixels[y * largura..(y + 1) * largura] {
            b.extend_from_slice(&[px as u8, (px >> 8) as u8, (px >> 16) as u8]);
        }
        b.resize(b.len() + bytes_por_linha - largura * 3, 0);
    }

    std::fs::write(caminho, b)
}

/// Lê de volta um BMP de 24 bits como os que `salvar_bmp` grava.
/// Devolve (pixels, largura, altura).
pub fn ler_bmp(caminho: &Path) -> io::Result<(Vec<u32>, usize, usize)> {
    let b = std::fs::read(caminho)?;
    let invalido = || io::Error::new(io::ErrorKind::InvalidData, "BMP que não é dos nossos");
    if b.len() < 54 || &b[0..2] != b"BM" {
        return Err(invalido());
    }
    let u32_em = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    let inicio = u32_em(10) as usize;
    let largura = u32_em(18) as usize;
    let altura = u32_em(22) as usize;
    let bytes_por_linha = (largura * 3 + 3) & !3;
    if b.len() < inicio + bytes_por_linha * altura || u16::from_le_bytes([b[28], b[29]]) != 24 {
        return Err(invalido());
    }
    let mut px = vec![0u32; largura * altura];
    for y in 0..altura {
        let linha = inicio + (altura - 1 - y) * bytes_por_linha;
        for x in 0..largura {
            let i = linha + x * 3;
            px[y * largura + x] = (b[i + 2] as u32) << 16 | (b[i + 1] as u32) << 8 | b[i] as u32;
        }
    }
    Ok((px, largura, altura))
}

/// Grava amostras (-1 a 1) como WAV de 16 bits, mono: um cabeçalho de 44
/// bytes e os números crus. Qualquer tocador abre.
pub fn salvar_wav(caminho: &Path, amostras: &[f32], taxa: u32) -> io::Result<()> {
    let bytes_de_som = amostras.len() as u32 * 2;
    let mut b = Vec::with_capacity(44 + bytes_de_som as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + bytes_de_som).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes()); // tamanho deste bloco
    b.extend_from_slice(&1u16.to_le_bytes()); //  PCM
    b.extend_from_slice(&1u16.to_le_bytes()); //  1 canal
    b.extend_from_slice(&taxa.to_le_bytes());
    b.extend_from_slice(&(taxa * 2).to_le_bytes()); // bytes por segundo
    b.extend_from_slice(&2u16.to_le_bytes()); //       bytes por amostra
    b.extend_from_slice(&16u16.to_le_bytes()); //      bits por amostra
    b.extend_from_slice(b"data");
    b.extend_from_slice(&bytes_de_som.to_le_bytes());
    for &a in amostras {
        let v = (a.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        b.extend_from_slice(&v.to_le_bytes());
    }
    std::fs::write(caminho, b)
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::cartucho::teste::com_programa;
    use crate::mapper;

    #[test]
    fn bmp_tem_cabecalho_e_pixels_de_baixo_para_cima() {
        let caminho = std::env::temp_dir().join("rustnes-teste.bmp");
        // 2×2: em cima vermelho e verde, embaixo azul e branco.
        salvar_bmp(&caminho, &[0xFF0000, 0x00FF00, 0x0000FF, 0xFFFFFF], 2, 2).unwrap();
        let b = std::fs::read(&caminho).unwrap();
        std::fs::remove_file(&caminho).unwrap();

        // Linhas de 2 × 3 = 6 bytes, com enchimento até 8.
        assert_eq!(b.len(), 54 + 2 * 8);
        assert_eq!(&b[0..2], b"BM");
        assert_eq!(&b[54..60], &[0xFF, 0, 0, 0xFF, 0xFF, 0xFF], "linha de baixo: azul, branco");
        assert_eq!(&b[62..68], &[0, 0, 0xFF, 0, 0xFF, 0], "linha de cima: vermelho, verde");
    }

    #[test]
    fn bmp_gravado_e_lido_de_volta_e_igual() {
        let caminho = std::env::temp_dir().join("rustnes-teste-ida-e-volta.bmp");
        let img = [0xFF0000, 0x00FF00, 0x0000FF, 0xFFFFFF, 0x123456, 0x654321];
        salvar_bmp(&caminho, &img, 3, 2).unwrap();
        let (lido, l, a) = ler_bmp(&caminho).unwrap();
        std::fs::remove_file(&caminho).unwrap();
        assert_eq!((l, a), (3, 2));
        assert_eq!(lido, img);
    }

    #[test]
    fn cada_tile_vai_para_a_sua_casa() {
        let mut cart = com_programa(&[]);
        // Tabela 1, tile $11 (coluna 1, fileira 1), linha 0 inteira com a cor 1.
        cart.chr[0x1000 + 0x11 * 16] = 0xFF;
        let m = mapper::criar(cart).unwrap();
        let mut tela = vec![0; LARGURA * ALTURA];
        pattern_tables(m.as_ref(), &mut tela);

        let topo = (ALTURA - TABELA) / 2;
        let linha = &tela[(topo + 8) * LARGURA..(topo + 9) * LARGURA];
        assert_eq!(linha[128 + 7], CINZAS[0], "último pixel do tile $10");
        assert!(linha[128 + 8..128 + 16].iter().all(|&c| c == CINZAS[1]), "tile $11");
        assert_eq!(linha[128 + 16], CINZAS[0], "primeiro pixel do tile $12");
    }

    #[test]
    fn fora_das_tabelas_fica_o_fundo() {
        let m = mapper::criar(com_programa(&[])).unwrap();
        let mut tela = vec![0; LARGURA * ALTURA];
        pattern_tables(m.as_ref(), &mut tela);
        assert_eq!(tela[0], FUNDO);
        assert_eq!(tela[LARGURA * ALTURA - 1], FUNDO);
    }
}
