//! Capítulo 5 — gera uma ROM de Game Boy mínima, válida e de verdade.
//!
//! Serve para testar o carregador do cartucho sem precisar baixar nada,
//! e — a partir do capítulo 9 — para executar código que você mesmo escreveu.
//!
//! Rode com:  cargo run --example 03-fazer-rom

use std::io::Write;

/// Os 48 bytes do logotipo da Nintendo, que a boot ROM confere.
/// Nós pulamos a boot ROM, mas um cartucho de verdade tem isto — e é
/// interessante ver que são simplesmente tiles comprimidos.
const LOGO: [u8; 48] = [
    0xCE, 0xED, 0x66, 0x66, 0xCC, 0x0D, 0x00, 0x0B, 0x03, 0x73, 0x00, 0x83,
    0x00, 0x0C, 0x00, 0x0D, 0x00, 0x08, 0x11, 0x1F, 0x88, 0x89, 0x00, 0x0E,
    0xDC, 0xCC, 0x6E, 0xE6, 0xDD, 0xDD, 0xD9, 0x99, 0xBB, 0xBB, 0x67, 0x63,
    0x6E, 0x0E, 0xEC, 0xCC, 0xDD, 0xDC, 0x99, 0x9F, 0xBB, 0xB9, 0x33, 0x3E,
];

fn main() -> std::io::Result<()> {
    // Um cartucho "ROM only" tem exatamente 32 KiB.
    let mut rom = vec![0x00u8; 0x8000];

    // ---- O programa, em 0x0150 ----
    // Conta de 1 a 3 num laço e para. É o programa do exercício 1.2.
    let programa: &[u8] = &[
        0x3E, 0x00, // LD A, $00
        0x06, 0x03, // LD B, $03
        0x3C, //       INC A        ← volta do laço
        0x05, //       DEC B
        0x20, 0xFC, // JR NZ, -4    ← salta de volta para o INC A
        0x76, //       HALT
    ];
    rom[0x0150..0x0150 + programa.len()].copy_from_slice(programa);

    // ---- O ponto de entrada, em 0x0100 ----
    // A boot ROM salta para cá. Só tem espaço para 4 bytes, então o
    // padrão é NOP + salto para o programa de verdade.
    rom[0x0100] = 0x00; //                      NOP
    rom[0x0101] = 0xC3; //                      JP $0150
    rom[0x0102] = 0x50; //   byte baixo  ← little-endian!
    rom[0x0103] = 0x01; //   byte alto

    // ---- O cabeçalho ----
    rom[0x0104..0x0134].copy_from_slice(&LOGO);

    let titulo = b"TESTE";
    rom[0x0134..0x0134 + titulo.len()].copy_from_slice(titulo);

    rom[0x0147] = 0x00; // tipo: ROM only, sem MBC
    rom[0x0148] = 0x00; // tamanho da ROM: 32 KiB
    rom[0x0149] = 0x00; // tamanho da RAM: nenhuma

    // ---- Checksum do cabeçalho (0x014D) ----
    // O algoritmo exato que a boot ROM usa. Se não bater, um Game Boy
    // de verdade se recusa a rodar o cartucho.
    let mut soma: u8 = 0;
    for i in 0x0134..=0x014C {
        soma = soma.wrapping_sub(rom[i]).wrapping_sub(1);
    }
    rom[0x014D] = soma;

    // ---- Checksum global (0x014E-0x014F) ----
    // A soma de todos os bytes da ROM, exceto estes dois.
    // O hardware NÃO confere este — mas vamos gravar certo mesmo assim.
    let total: u16 = rom
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != 0x014E && *i != 0x014F)
        .map(|(_, &b)| b as u16)
        .fold(0u16, |acc, b| acc.wrapping_add(b));
    rom[0x014E] = (total >> 8) as u8;
    rom[0x014F] = total as u8;

    let caminho = "teste.gb";
    std::fs::File::create(caminho)?.write_all(&rom)?;

    println!("Gravei {caminho} — {} bytes", rom.len());
    println!();
    println!("  título:            TESTE");
    println!("  entrada:           0x0100 → JP 0x0150");
    println!("  checksum cabeçalho: 0x{:02X}", rom[0x014D]);
    println!("  checksum global:    0x{:04X}", total);
    println!();
    println!("Agora rode:  cargo run -- teste.gb");

    Ok(())
}
