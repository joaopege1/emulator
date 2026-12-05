//! O checkpoint do passo 2: rodar o nestest e comparar, instrução por
//! instrução, com o log gravado num emulador de referência.
//!
//! O nestest (kevtris) tem um "modo automático": começando em $C000, ele
//! testa a CPU sem precisar da tela. As primeiras 5003 linhas usam só os
//! opcodes oficiais; o resto testa os não oficiais.
//!
//! Os arquivos ficam em testes/nestest/. Para baixar: sh testes/baixar-nestest.sh

use super::opcodes;
use crate::cartucho::Cartucho;
use crate::nes::Nes;
use std::path::PathBuf;

/// Tira do log só o que comparamos: PC, registradores e ciclos.
/// "C000  4C F5 C5  JMP $C5F5      A:00 X:00 Y:00 P:24 SP:FD PPU:  0, 21 CYC:7"
/// vira "C000 A:00 X:00 Y:00 P:24 SP:FD CYC:7".
fn resumo(linha: &str) -> String {
    let regs = &linha[linha.find("A:").unwrap()..linha.find(" PPU:").unwrap()];
    let ciclos = &linha[linha.find("CYC:").unwrap()..];
    format!("{} {regs} {ciclos}", &linha[..4])
}

#[test]
fn nestest_bate_com_o_log_ate_a_ultima_linha() {
    let pasta = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("testes/nestest");
    let faltou = "falta o nestest; baixe com: sh testes/baixar-nestest.sh";
    let cart = Cartucho::abrir(&pasta.join("nestest.nes")).expect(faltou);
    let log = std::fs::read_to_string(pasta.join("nestest.log")).expect(faltou);

    let mut nes = Nes::novo(cart).unwrap();
    nes.cpu.pc = 0xC000; // modo automático

    let mut anterior = String::from("(nenhuma)");
    let mut comparadas = 0;
    for (i, linha) in log.lines().enumerate() {
        let obtido = format!("{:04X} {}", nes.cpu.pc, nes.cpu);
        assert_eq!(
            obtido,
            resumo(linha),
            "\nlinha {} do log diverge.\nanterior: {anterior}\nesperada: {linha}\n",
            i + 1
        );
        // O log acrescenta o valor lido ("STX $00 = 00"); o nosso texto é o começo da linha.
        let texto = opcodes::desmontar(&nes.bus, nes.cpu.pc);
        assert!(linha.starts_with(&texto), "\ndesmontagem: {texto}\nesperada:    {linha}\n");

        anterior = linha.to_string();
        nes.step();
        comparadas += 1;
    }
    assert_eq!(comparadas, 8991, "o log está incompleto");

    // O nestest grava um código de erro em $02 (oficiais) e $03 (não oficiais).
    assert_eq!((nes.bus.espiar(0x02), nes.bus.espiar(0x03)), (0x00, 0x00));
}
