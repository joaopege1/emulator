//! Gera teste.nes: um cartucho NROM mínimo, válido, feito por nós.
//!
//! Serve para testar o emulador sem baixar nada. Os tiles abaixo (moldura de
//! janela e espada) são os primeiros desenhos do nosso RPG.
//!
//! Rode com:  cargo run --example fazer-rom

const KB: usize = 1024;

/// Cada tile tem 8×8 pixels de 2 bits: '.' é a cor 0, e '1' a '3' as outras três.
const TILES: [[&str; 8]; 6] = [
    // 0: vazio
    ["........", "........", "........", "........", "........", "........", "........", "........"],
    // 1: canto superior esquerdo da moldura
    ["........", ".3333333", ".3222222", ".32.....", ".32.....", ".32.....", ".32.....", ".32....."],
    // 2: borda de cima
    ["........", "33333333", "22222222", "........", "........", "........", "........", "........"],
    // 3: borda da esquerda
    [".32.....", ".32.....", ".32.....", ".32.....", ".32.....", ".32.....", ".32.....", ".32....."],
    // 4: espada (cabo 2, guarda 1, lâmina 3)
    ["........", "..1.....", "..1.....", "22133333", "..1.....", "..1.....", "........", "........"],
    // 5: as quatro cores lado a lado, para conferir a decodificação no passo 3
    ["..112233", "..112233", "..112233", "..112233", "..112233", "..112233", "..112233", "..112233"],
];

fn main() -> std::io::Result<()> {
    // ---- Cabeçalho iNES (16 bytes) ----
    let mut cabecalho = [0u8; 16];
    cabecalho[0..4].copy_from_slice(b"NES\x1A");
    cabecalho[4] = 2; //           PRG: 2 × 16 KB
    cabecalho[5] = 1; //           CHR: 1 × 8 KB
    cabecalho[6] = 0b0000_0001; // espelhamento vertical, sem bateria, mapper 0

    // ---- PRG: 32 KB, aparece em $8000-$FFFF ----
    let mut prg = vec![0xFF; 32 * KB]; // ROM apagada lê $FF
    let programa = [
        0xEA, //             $8000  NOP
        0xEA, //             $8001  NOP
        0x4C, 0x00, 0x80, // $8002  JMP $8000  (endereço em little-endian)
        0x40, //             $8005  RTI        (para onde NMI e IRQ apontam)
    ];
    prg[..programa.len()].copy_from_slice(&programa);

    // Os três vetores, nos últimos 6 bytes: NMI, RESET, IRQ.
    vetor(&mut prg, 0xFFFA, 0x8005);
    vetor(&mut prg, 0xFFFC, 0x8000);
    vetor(&mut prg, 0xFFFE, 0x8005);

    // ---- CHR: 8 KB = 512 tiles de 16 bytes ----
    let mut chr = vec![0u8; 8 * KB];
    for (i, arte) in TILES.iter().enumerate() {
        chr[i * 16..(i + 1) * 16].copy_from_slice(&codificar(arte));
    }

    let rom = [&cabecalho[..], &prg, &chr].concat();
    let caminho = "teste.nes";
    std::fs::write(caminho, &rom)?;

    println!("Gravei {caminho}: {} bytes", rom.len());
    println!("  PRG  32 KB, RESET → $8000 (NOP, NOP, JMP $8000)");
    println!("  CHR  8 KB, {} tiles desenhados", TILES.len());
    println!();
    println!("Agora rode:  cargo run -- {caminho}");
    Ok(())
}

/// Grava um endereço de 16 bits no PRG, byte baixo primeiro.
fn vetor(prg: &mut [u8], addr: u16, alvo: u16) {
    let i = (addr - 0x8000) as usize;
    prg[i] = alvo as u8;
    prg[i + 1] = (alvo >> 8) as u8;
}

/// Um tile são dois planos de 8 bytes: o primeiro guarda o bit 0 de cada pixel,
/// o segundo guarda o bit 1. O pixel da esquerda é o bit 7.
fn codificar(arte: &[&str; 8]) -> [u8; 16] {
    let mut tile = [0u8; 16];
    for (y, linha) in arte.iter().enumerate() {
        assert_eq!(linha.len(), 8, "a linha {y} do tile não tem 8 pixels: {linha:?}");
        for (x, c) in linha.bytes().enumerate() {
            let cor = match c {
                b'.' => 0,
                b'1'..=b'3' => c - b'0',
                _ => panic!("pixel inválido: {:?}", c as char),
            };
            tile[y] |= (cor & 1) << (7 - x);
            tile[y + 8] |= (cor >> 1) << (7 - x);
        }
    }
    tile
}
