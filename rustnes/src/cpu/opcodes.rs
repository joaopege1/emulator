//! A tabela dos 256 opcodes: que instrução, em que modo, quantos ciclos.
//!
//! 151 são oficiais. Os outros 105 não constam do manual da MOS, mas o chip
//! executa assim mesmo: são efeitos colaterais do circuito de decodificação.
//! Implementamos os 80 que o nestest confere (e que alguns jogos usam). Os 25
//! restantes ficam `None`: 12 JAM, que travam o processador, e 13 raros ou
//! instáveis (ANC, ALR, XAA...), que entram se algum jogo precisar.

use super::modos::Modo::{self, *};
use crate::bus::Bus;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Instr {
    Adc, And, Asl, Bcc, Bcs, Beq, Bit, Bmi, Bne, Bpl, Brk, Bvc, Bvs, Clc,
    Cld, Cli, Clv, Cmp, Cpx, Cpy, Dec, Dex, Dey, Eor, Inc, Inx, Iny, Jmp,
    Jsr, Lda, Ldx, Ldy, Lsr, Nop, Ora, Pha, Php, Pla, Plp, Rol, Ror, Rti,
    Rts, Sbc, Sec, Sed, Sei, Sta, Stx, Sty, Tax, Tay, Tsx, Txa, Txs, Tya,
    // Não oficiais, combinações de duas oficiais:
    Lax, // LDA + LDX
    Sax, // grava A & X
    Dcp, // DEC + CMP
    Isb, // INC + SBC
    Slo, // ASL + ORA
    Rla, // ROL + AND
    Sre, // LSR + EOR
    Rra, // ROR + ADC
}

#[derive(Clone, Copy, Debug)]
pub struct Opcode {
    pub instr: Instr,
    pub modo: Modo,
    pub ciclos: u8,
    /// Ganha 1 ciclo quando o índice cruza a página. Só leituras: escritas e
    /// ler-modificar-gravar já pagam esse ciclo sempre, e ele está em `ciclos`.
    pub cruza: bool,
    pub ilegal: bool,
}

/// Calculada uma vez, pelo compilador: `montar` é uma `const fn`.
pub static TABELA: [Option<Opcode>; 256] = montar();

const fn montar() -> [Option<Opcode>; 256] {
    let mut tabela = [None; 256];
    let mut i = 0;
    while i < 256 {
        tabela[i] = decodificar(i as u8);
        i += 1;
    }
    tabela
}

const fn decodificar(op: u8) -> Option<Opcode> {
    use Instr::*;
    let (instr, modo, ciclos) = match op {
        // ---- Carga e armazenamento ----
        0xA9 => (Lda, Imediato, 2),
        0xA5 => (Lda, PaginaZero, 3),
        0xB5 => (Lda, PaginaZeroX, 4),
        0xAD => (Lda, Absoluto, 4),
        0xBD => (Lda, AbsolutoX, 4),
        0xB9 => (Lda, AbsolutoY, 4),
        0xA1 => (Lda, IndiretoX, 6),
        0xB1 => (Lda, IndiretoY, 5),

        0xA2 => (Ldx, Imediato, 2),
        0xA6 => (Ldx, PaginaZero, 3),
        0xB6 => (Ldx, PaginaZeroY, 4),
        0xAE => (Ldx, Absoluto, 4),
        0xBE => (Ldx, AbsolutoY, 4),

        0xA0 => (Ldy, Imediato, 2),
        0xA4 => (Ldy, PaginaZero, 3),
        0xB4 => (Ldy, PaginaZeroX, 4),
        0xAC => (Ldy, Absoluto, 4),
        0xBC => (Ldy, AbsolutoX, 4),

        0x85 => (Sta, PaginaZero, 3),
        0x95 => (Sta, PaginaZeroX, 4),
        0x8D => (Sta, Absoluto, 4),
        0x9D => (Sta, AbsolutoX, 5),
        0x99 => (Sta, AbsolutoY, 5),
        0x81 => (Sta, IndiretoX, 6),
        0x91 => (Sta, IndiretoY, 6),

        0x86 => (Stx, PaginaZero, 3),
        0x96 => (Stx, PaginaZeroY, 4),
        0x8E => (Stx, Absoluto, 4),

        0x84 => (Sty, PaginaZero, 3),
        0x94 => (Sty, PaginaZeroX, 4),
        0x8C => (Sty, Absoluto, 4),

        // ---- Transferências entre registradores ----
        0xAA => (Tax, Implicito, 2),
        0xA8 => (Tay, Implicito, 2),
        0x8A => (Txa, Implicito, 2),
        0x98 => (Tya, Implicito, 2),
        0xBA => (Tsx, Implicito, 2),
        0x9A => (Txs, Implicito, 2),

        // ---- Pilha ----
        0x48 => (Pha, Implicito, 3),
        0x08 => (Php, Implicito, 3),
        0x68 => (Pla, Implicito, 4),
        0x28 => (Plp, Implicito, 4),

        // ---- Aritmética ----
        0x69 => (Adc, Imediato, 2),
        0x65 => (Adc, PaginaZero, 3),
        0x75 => (Adc, PaginaZeroX, 4),
        0x6D => (Adc, Absoluto, 4),
        0x7D => (Adc, AbsolutoX, 4),
        0x79 => (Adc, AbsolutoY, 4),
        0x61 => (Adc, IndiretoX, 6),
        0x71 => (Adc, IndiretoY, 5),

        0xE9 => (Sbc, Imediato, 2),
        0xE5 => (Sbc, PaginaZero, 3),
        0xF5 => (Sbc, PaginaZeroX, 4),
        0xED => (Sbc, Absoluto, 4),
        0xFD => (Sbc, AbsolutoX, 4),
        0xF9 => (Sbc, AbsolutoY, 4),
        0xE1 => (Sbc, IndiretoX, 6),
        0xF1 => (Sbc, IndiretoY, 5),

        0xC9 => (Cmp, Imediato, 2),
        0xC5 => (Cmp, PaginaZero, 3),
        0xD5 => (Cmp, PaginaZeroX, 4),
        0xCD => (Cmp, Absoluto, 4),
        0xDD => (Cmp, AbsolutoX, 4),
        0xD9 => (Cmp, AbsolutoY, 4),
        0xC1 => (Cmp, IndiretoX, 6),
        0xD1 => (Cmp, IndiretoY, 5),

        0xE0 => (Cpx, Imediato, 2),
        0xE4 => (Cpx, PaginaZero, 3),
        0xEC => (Cpx, Absoluto, 4),

        0xC0 => (Cpy, Imediato, 2),
        0xC4 => (Cpy, PaginaZero, 3),
        0xCC => (Cpy, Absoluto, 4),

        0xE6 => (Inc, PaginaZero, 5),
        0xF6 => (Inc, PaginaZeroX, 6),
        0xEE => (Inc, Absoluto, 6),
        0xFE => (Inc, AbsolutoX, 7),

        0xC6 => (Dec, PaginaZero, 5),
        0xD6 => (Dec, PaginaZeroX, 6),
        0xCE => (Dec, Absoluto, 6),
        0xDE => (Dec, AbsolutoX, 7),

        0xE8 => (Inx, Implicito, 2),
        0xC8 => (Iny, Implicito, 2),
        0xCA => (Dex, Implicito, 2),
        0x88 => (Dey, Implicito, 2),

        // ---- Lógica ----
        0x29 => (And, Imediato, 2),
        0x25 => (And, PaginaZero, 3),
        0x35 => (And, PaginaZeroX, 4),
        0x2D => (And, Absoluto, 4),
        0x3D => (And, AbsolutoX, 4),
        0x39 => (And, AbsolutoY, 4),
        0x21 => (And, IndiretoX, 6),
        0x31 => (And, IndiretoY, 5),

        0x09 => (Ora, Imediato, 2),
        0x05 => (Ora, PaginaZero, 3),
        0x15 => (Ora, PaginaZeroX, 4),
        0x0D => (Ora, Absoluto, 4),
        0x1D => (Ora, AbsolutoX, 4),
        0x19 => (Ora, AbsolutoY, 4),
        0x01 => (Ora, IndiretoX, 6),
        0x11 => (Ora, IndiretoY, 5),

        0x49 => (Eor, Imediato, 2),
        0x45 => (Eor, PaginaZero, 3),
        0x55 => (Eor, PaginaZeroX, 4),
        0x4D => (Eor, Absoluto, 4),
        0x5D => (Eor, AbsolutoX, 4),
        0x59 => (Eor, AbsolutoY, 4),
        0x41 => (Eor, IndiretoX, 6),
        0x51 => (Eor, IndiretoY, 5),

        0x24 => (Bit, PaginaZero, 3),
        0x2C => (Bit, Absoluto, 4),

        // ---- Deslocamentos e rotações ----
        0x0A => (Asl, Acumulador, 2),
        0x06 => (Asl, PaginaZero, 5),
        0x16 => (Asl, PaginaZeroX, 6),
        0x0E => (Asl, Absoluto, 6),
        0x1E => (Asl, AbsolutoX, 7),

        0x4A => (Lsr, Acumulador, 2),
        0x46 => (Lsr, PaginaZero, 5),
        0x56 => (Lsr, PaginaZeroX, 6),
        0x4E => (Lsr, Absoluto, 6),
        0x5E => (Lsr, AbsolutoX, 7),

        0x2A => (Rol, Acumulador, 2),
        0x26 => (Rol, PaginaZero, 5),
        0x36 => (Rol, PaginaZeroX, 6),
        0x2E => (Rol, Absoluto, 6),
        0x3E => (Rol, AbsolutoX, 7),

        0x6A => (Ror, Acumulador, 2),
        0x66 => (Ror, PaginaZero, 5),
        0x76 => (Ror, PaginaZeroX, 6),
        0x6E => (Ror, Absoluto, 6),
        0x7E => (Ror, AbsolutoX, 7),

        // ---- Saltos e sub-rotinas ----
        0x4C => (Jmp, Absoluto, 3),
        0x6C => (Jmp, Indireto, 5),
        0x20 => (Jsr, Absoluto, 6),
        0x60 => (Rts, Implicito, 6),
        0x00 => (Brk, Implicito, 7),
        0x40 => (Rti, Implicito, 6),

        // ---- Desvios: +1 ciclo se desviar, +1 se o destino for em outra página ----
        0x90 => (Bcc, Relativo, 2),
        0xB0 => (Bcs, Relativo, 2),
        0xF0 => (Beq, Relativo, 2),
        0xD0 => (Bne, Relativo, 2),
        0x30 => (Bmi, Relativo, 2),
        0x10 => (Bpl, Relativo, 2),
        0x70 => (Bvs, Relativo, 2),
        0x50 => (Bvc, Relativo, 2),

        // ---- Flags ----
        0x18 => (Clc, Implicito, 2),
        0x38 => (Sec, Implicito, 2),
        0x58 => (Cli, Implicito, 2),
        0x78 => (Sei, Implicito, 2),
        0xB8 => (Clv, Implicito, 2),
        0xD8 => (Cld, Implicito, 2),
        0xF8 => (Sed, Implicito, 2),

        0xEA => (Nop, Implicito, 2),

        // ======== Não oficiais ========
        0x1A | 0x3A | 0x5A | 0x7A | 0xDA | 0xFA => (Nop, Implicito, 2),
        0x80 | 0x82 | 0x89 | 0xC2 | 0xE2 => (Nop, Imediato, 2),
        0x04 | 0x44 | 0x64 => (Nop, PaginaZero, 3),
        0x14 | 0x34 | 0x54 | 0x74 | 0xD4 | 0xF4 => (Nop, PaginaZeroX, 4),
        0x0C => (Nop, Absoluto, 4),
        0x1C | 0x3C | 0x5C | 0x7C | 0xDC | 0xFC => (Nop, AbsolutoX, 4),

        0xEB => (Sbc, Imediato, 2), // igual ao $E9

        0xA7 => (Lax, PaginaZero, 3),
        0xB7 => (Lax, PaginaZeroY, 4),
        0xAF => (Lax, Absoluto, 4),
        0xBF => (Lax, AbsolutoY, 4),
        0xA3 => (Lax, IndiretoX, 6),
        0xB3 => (Lax, IndiretoY, 5),

        0x87 => (Sax, PaginaZero, 3),
        0x97 => (Sax, PaginaZeroY, 4),
        0x8F => (Sax, Absoluto, 4),
        0x83 => (Sax, IndiretoX, 6),

        // Os seis ler-modificar-gravar seguem o mesmo molde: 5, 6, 6, 7, 7, 8, 8 ciclos.
        0xC7 => (Dcp, PaginaZero, 5),
        0xD7 => (Dcp, PaginaZeroX, 6),
        0xCF => (Dcp, Absoluto, 6),
        0xDF => (Dcp, AbsolutoX, 7),
        0xDB => (Dcp, AbsolutoY, 7),
        0xC3 => (Dcp, IndiretoX, 8),
        0xD3 => (Dcp, IndiretoY, 8),

        0xE7 => (Isb, PaginaZero, 5),
        0xF7 => (Isb, PaginaZeroX, 6),
        0xEF => (Isb, Absoluto, 6),
        0xFF => (Isb, AbsolutoX, 7),
        0xFB => (Isb, AbsolutoY, 7),
        0xE3 => (Isb, IndiretoX, 8),
        0xF3 => (Isb, IndiretoY, 8),

        0x07 => (Slo, PaginaZero, 5),
        0x17 => (Slo, PaginaZeroX, 6),
        0x0F => (Slo, Absoluto, 6),
        0x1F => (Slo, AbsolutoX, 7),
        0x1B => (Slo, AbsolutoY, 7),
        0x03 => (Slo, IndiretoX, 8),
        0x13 => (Slo, IndiretoY, 8),

        0x27 => (Rla, PaginaZero, 5),
        0x37 => (Rla, PaginaZeroX, 6),
        0x2F => (Rla, Absoluto, 6),
        0x3F => (Rla, AbsolutoX, 7),
        0x3B => (Rla, AbsolutoY, 7),
        0x23 => (Rla, IndiretoX, 8),
        0x33 => (Rla, IndiretoY, 8),

        0x47 => (Sre, PaginaZero, 5),
        0x57 => (Sre, PaginaZeroX, 6),
        0x4F => (Sre, Absoluto, 6),
        0x5F => (Sre, AbsolutoX, 7),
        0x5B => (Sre, AbsolutoY, 7),
        0x43 => (Sre, IndiretoX, 8),
        0x53 => (Sre, IndiretoY, 8),

        0x67 => (Rra, PaginaZero, 5),
        0x77 => (Rra, PaginaZeroX, 6),
        0x6F => (Rra, Absoluto, 6),
        0x7F => (Rra, AbsolutoX, 7),
        0x7B => (Rra, AbsolutoY, 7),
        0x63 => (Rra, IndiretoX, 8),
        0x73 => (Rra, IndiretoY, 8),

        _ => return None,
    };

    let le_memoria = matches!(instr, Lda | Ldx | Ldy | Adc | Sbc | Cmp | And | Ora | Eor | Lax | Nop);
    let cruza = le_memoria && matches!(modo, AbsolutoX | AbsolutoY | IndiretoY);
    let ilegal = match instr {
        Lax | Sax | Dcp | Isb | Slo | Rla | Sre | Rra => true,
        Nop => op != 0xEA,
        Sbc => op == 0xEB,
        _ => false,
    };

    Some(Opcode { instr, modo, ciclos, cruza, ilegal })
}

/// Uma instrução em texto, no formato do log do nestest: "C000  4C F5 C5  JMP $C5F5".
/// Usa `espiar` para não mexer em nada enquanto lê.
pub fn desmontar(bus: &Bus, pc: u16) -> String {
    let op = bus.espiar(pc);
    let b1 = bus.espiar(pc.wrapping_add(1));
    let b2 = bus.espiar(pc.wrapping_add(2));

    let Some(opcode) = TABELA[op as usize] else {
        return format!("{pc:04X}  {op:02X}        ???");
    };

    let bytes = match opcode.modo.bytes() {
        0 => format!("{op:02X}"),
        1 => format!("{op:02X} {b1:02X}"),
        _ => format!("{op:02X} {b1:02X} {b2:02X}"),
    };
    let palavra = u16::from_le_bytes([b1, b2]);
    let operando = match opcode.modo {
        Implicito => String::new(),
        Acumulador => "A".to_string(),
        Imediato => format!("#${b1:02X}"),
        PaginaZero => format!("${b1:02X}"),
        PaginaZeroX => format!("${b1:02X},X"),
        PaginaZeroY => format!("${b1:02X},Y"),
        Relativo => format!("${:04X}", pc.wrapping_add(2).wrapping_add(b1 as i8 as u16)),
        Absoluto => format!("${palavra:04X}"),
        AbsolutoX => format!("${palavra:04X},X"),
        AbsolutoY => format!("${palavra:04X},Y"),
        Indireto => format!("(${palavra:04X})"),
        IndiretoX => format!("(${b1:02X},X)"),
        IndiretoY => format!("(${b1:02X}),Y"),
    };
    // {:?} de Instr::Lda é "Lda"; em maiúsculas vira o mnemônico.
    let nome = format!("{:?}", opcode.instr).to_uppercase();
    let marca = if opcode.ilegal { '*' } else { ' ' };
    format!("{pc:04X}  {bytes:<8} {marca}{nome} {operando}").trim_end().to_string()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn tabela_tem_151_oficiais_e_80_ilegais() {
        let oficiais = TABELA.iter().flatten().filter(|o| !o.ilegal).count();
        let ilegais = TABELA.iter().flatten().filter(|o| o.ilegal).count();
        let vazios = TABELA.iter().filter(|o| o.is_none()).count();
        assert_eq!((oficiais, ilegais, vazios), (151, 80, 25));
    }

    #[test]
    fn lda_absoluto_x_cruza_e_sta_absoluto_x_nao() {
        let lda = TABELA[0xBD].unwrap();
        let sta = TABELA[0x9D].unwrap();
        assert_eq!((lda.instr, lda.modo, lda.ciclos, lda.cruza), (Instr::Lda, AbsolutoX, 4, true));
        assert_eq!((sta.instr, sta.ciclos, sta.cruza), (Instr::Sta, 5, false));
    }
}
