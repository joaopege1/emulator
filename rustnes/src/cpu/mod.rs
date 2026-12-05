//! A CPU: o Ricoh 2A03, um 6502 sem o modo decimal.
//!
//! O laço é sempre o mesmo: buscar o byte apontado pelo PC, decodificar
//! (opcodes.rs diz a instrução e o modo), achar o operando (modos.rs) e
//! executar (aqui).

pub mod modos;
pub mod opcodes;

#[cfg(test)]
mod nestest;

use crate::bus::Bus;
use modos::Modo;
use opcodes::{Instr, Opcode, TABELA};
use std::fmt;

// Os bits do registrador P (status).
pub const CARRY: u8 = 1 << 0;
pub const ZERO: u8 = 1 << 1;
pub const INTERRUPCAO: u8 = 1 << 2; // ligado = IRQ ignorada
pub const DECIMAL: u8 = 1 << 3; //     existe, mas o 2A03 não faz conta decimal
pub const BREAK: u8 = 1 << 4; //       só existe na cópia de P que vai para a pilha
pub const SEMPRE_1: u8 = 1 << 5;
pub const OVERFLOW: u8 = 1 << 6;
pub const NEGATIVO: u8 = 1 << 7;

pub struct Cpu {
    pub a: u8,
    pub x: u8,
    pub y: u8,
    /// A pilha mora em $0100-$01FF e cresce para baixo; o SP é o byte baixo do topo.
    pub sp: u8,
    pub pc: u16,
    pub p: u8,
    /// Ciclos desde o reset. O log do nestest confere este número.
    pub ciclos: u64,
}

impl Cpu {
    pub fn nova() -> Self {
        Self { a: 0, x: 0, y: 0, sp: 0xFD, pc: 0, p: INTERRUPCAO | SEMPRE_1, ciclos: 0 }
    }

    /// O botão RESET: o 6502 busca o endereço inicial no vetor $FFFC-$FFFD.
    pub fn reset(&mut self, bus: &mut Bus) {
        self.pc = bus.read16(0xFFFC);
        self.sp = 0xFD;
        self.p = INTERRUPCAO | SEMPRE_1;
        self.ciclos = 7; // o reset leva 7 ciclos
    }

    /// Executa uma instrução e devolve quantos ciclos ela gastou.
    /// A CPU não é dona do barramento: recebe emprestado (`&mut Bus`) a cada passo.
    pub fn step(&mut self, bus: &mut Bus) -> u32 {
        let inicio = self.pc;
        let byte = self.ler_pc(bus);
        let Some(op) = TABELA[byte as usize] else {
            panic!("opcode ${byte:02X} em ${inicio:04X}: o 6502 travaria aqui (JAM ou instável)");
        };

        let (addr, cruzou) = self.endereco(bus, op.modo);
        let mut ciclos = op.ciclos as u32;
        if cruzou && op.cruza {
            ciclos += 1;
        }
        ciclos += self.executar(bus, op, addr, cruzou);

        self.ciclos += ciclos as u64;
        ciclos
    }

    /// Interrupção não mascarável: a PPU dispara no começo do vblank (passo 5).
    pub fn nmi(&mut self, bus: &mut Bus) -> u32 {
        self.interromper(bus, 0xFFFA, false);
        self.ciclos += 7;
        7
    }

    /// Interrupção comum (APU, MMC3). Ignorada se a flag I estiver ligada.
    pub fn irq(&mut self, bus: &mut Bus) -> u32 {
        if self.p & INTERRUPCAO != 0 {
            return 0;
        }
        self.interromper(bus, 0xFFFE, false);
        self.ciclos += 7;
        7
    }

    /// Devolve os ciclos extras dos desvios; o resto já está na tabela.
    fn executar(&mut self, bus: &mut Bus, op: Opcode, addr: u16, cruzou: bool) -> u32 {
        use Instr::*;
        let mut extra = 0;

        match op.instr {
            // ---- Carga e armazenamento ----
            Lda => {
                self.a = bus.read(addr);
                self.zn(self.a);
            }
            Ldx => {
                self.x = bus.read(addr);
                self.zn(self.x);
            }
            Ldy => {
                self.y = bus.read(addr);
                self.zn(self.y);
            }
            Sta => bus.write(addr, self.a),
            Stx => bus.write(addr, self.x),
            Sty => bus.write(addr, self.y),

            // ---- Transferências ----
            Tax => {
                self.x = self.a;
                self.zn(self.x);
            }
            Tay => {
                self.y = self.a;
                self.zn(self.y);
            }
            Txa => {
                self.a = self.x;
                self.zn(self.a);
            }
            Tya => {
                self.a = self.y;
                self.zn(self.a);
            }
            Tsx => {
                self.x = self.sp;
                self.zn(self.x);
            }
            Txs => self.sp = self.x, // a única transferência que não mexe nas flags

            // ---- Pilha ----
            Pha => self.empilhar(bus, self.a),
            Php => self.empilhar(bus, self.p | BREAK | SEMPRE_1),
            Pla => {
                self.a = self.desempilhar(bus);
                self.zn(self.a);
            }
            Plp => self.p = (self.desempilhar(bus) & !BREAK) | SEMPRE_1,

            // ---- Aritmética ----
            Adc => self.adc(bus.read(addr)),
            // A - M - (1 - C) é o mesmo que A + !M + C: a subtração reusa a soma.
            Sbc => self.adc(!bus.read(addr)),
            Cmp => self.comparar(self.a, bus.read(addr)),
            Cpx => self.comparar(self.x, bus.read(addr)),
            Cpy => self.comparar(self.y, bus.read(addr)),
            Inc => {
                self.modificar(bus, op.modo, addr, Self::inc);
            }
            Dec => {
                self.modificar(bus, op.modo, addr, Self::dec);
            }
            Inx => {
                self.x = self.x.wrapping_add(1);
                self.zn(self.x);
            }
            Iny => {
                self.y = self.y.wrapping_add(1);
                self.zn(self.y);
            }
            Dex => {
                self.x = self.x.wrapping_sub(1);
                self.zn(self.x);
            }
            Dey => {
                self.y = self.y.wrapping_sub(1);
                self.zn(self.y);
            }

            // ---- Lógica ----
            And => {
                self.a &= bus.read(addr);
                self.zn(self.a);
            }
            Ora => {
                self.a |= bus.read(addr);
                self.zn(self.a);
            }
            Eor => {
                self.a ^= bus.read(addr);
                self.zn(self.a);
            }
            Bit => {
                let v = bus.read(addr);
                self.por(ZERO, self.a & v == 0);
                self.por(OVERFLOW, v & 0x40 != 0);
                self.por(NEGATIVO, v & 0x80 != 0);
            }

            // ---- Deslocamentos e rotações (no A ou na memória) ----
            Asl => {
                self.modificar(bus, op.modo, addr, Self::asl);
            }
            Lsr => {
                self.modificar(bus, op.modo, addr, Self::lsr);
            }
            Rol => {
                self.modificar(bus, op.modo, addr, Self::rol);
            }
            Ror => {
                self.modificar(bus, op.modo, addr, Self::ror);
            }

            // ---- Saltos e sub-rotinas ----
            Jmp => self.pc = addr,
            Jsr => {
                // Empilha o endereço do último byte do JSR; o RTS soma 1 na volta.
                self.empilhar16(bus, self.pc.wrapping_sub(1));
                self.pc = addr;
            }
            Rts => self.pc = self.desempilhar16(bus).wrapping_add(1),
            Rti => {
                self.p = (self.desempilhar(bus) & !BREAK) | SEMPRE_1;
                self.pc = self.desempilhar16(bus);
            }
            Brk => {
                // O BRK tem um byte de enchimento depois do opcode, que a volta pula.
                self.pc = self.pc.wrapping_add(1);
                self.interromper(bus, 0xFFFE, true);
            }

            // ---- Desvios ----
            Bcc => extra = self.desviar(!self.flag(CARRY), addr, cruzou),
            Bcs => extra = self.desviar(self.flag(CARRY), addr, cruzou),
            Bne => extra = self.desviar(!self.flag(ZERO), addr, cruzou),
            Beq => extra = self.desviar(self.flag(ZERO), addr, cruzou),
            Bpl => extra = self.desviar(!self.flag(NEGATIVO), addr, cruzou),
            Bmi => extra = self.desviar(self.flag(NEGATIVO), addr, cruzou),
            Bvc => extra = self.desviar(!self.flag(OVERFLOW), addr, cruzou),
            Bvs => extra = self.desviar(self.flag(OVERFLOW), addr, cruzou),

            // ---- Flags ----
            Clc => self.por(CARRY, false),
            Sec => self.por(CARRY, true),
            Cli => self.por(INTERRUPCAO, false),
            Sei => self.por(INTERRUPCAO, true),
            Clv => self.por(OVERFLOW, false),
            Cld => self.por(DECIMAL, false),
            Sed => self.por(DECIMAL, true),

            // Os NOPs não oficiais leem o operando, mas ninguém usa o valor.
            Nop => {}

            // ---- Não oficiais ----
            Lax => {
                self.a = bus.read(addr);
                self.x = self.a;
                self.zn(self.a);
            }
            Sax => bus.write(addr, self.a & self.x),
            Dcp => {
                let v = self.modificar(bus, op.modo, addr, |_, v| v.wrapping_sub(1));
                self.comparar(self.a, v);
            }
            Isb => {
                let v = self.modificar(bus, op.modo, addr, |_, v| v.wrapping_add(1));
                self.adc(!v);
            }
            Slo => {
                let v = self.modificar(bus, op.modo, addr, Self::asl);
                self.a |= v;
                self.zn(self.a);
            }
            Rla => {
                let v = self.modificar(bus, op.modo, addr, Self::rol);
                self.a &= v;
                self.zn(self.a);
            }
            Sre => {
                let v = self.modificar(bus, op.modo, addr, Self::lsr);
                self.a ^= v;
                self.zn(self.a);
            }
            Rra => {
                let v = self.modificar(bus, op.modo, addr, Self::ror);
                self.adc(v); // usa o carry que o ROR acabou de produzir
            }
        }

        extra
    }

    // ---------- Aritmética ----------

    fn adc(&mut self, v: u8) {
        let soma = self.a as u16 + v as u16 + (self.p & CARRY) as u16;
        let r = soma as u8;
        // Overflow: somar dois números de mesmo sinal deu resultado de sinal trocado
        // (ex.: $50 + $50 = $A0, ou seja, 80 + 80 = -96 em complemento de dois).
        self.por(OVERFLOW, (self.a ^ r) & (v ^ r) & 0x80 != 0);
        self.por(CARRY, soma > 0xFF);
        self.a = r;
        self.zn(r);
    }

    /// CMP, CPX e CPY: uma subtração que só guarda as flags.
    fn comparar(&mut self, registrador: u8, v: u8) {
        self.por(CARRY, registrador >= v);
        self.zn(registrador.wrapping_sub(v));
    }

    // ---------- Deslocamentos ----------

    /// Ler, modificar e gravar: no acumulador ou na memória, conforme o modo.
    /// `f` é uma função qualquer com a forma `fn(&mut Cpu, u8) -> u8`.
    fn modificar(&mut self, bus: &mut Bus, modo: Modo, addr: u16, f: fn(&mut Self, u8) -> u8) -> u8 {
        if modo == Modo::Acumulador {
            let v = self.a;
            self.a = f(self, v);
            self.a
        } else {
            // Como no 6502: lê, grava o valor antigo de volta (uma escrita
            // "fantasma") e só no ciclo seguinte grava o novo. Chips que reagem
            // a escritas sentem as duas: o MMC1, por exemplo, aceita a primeira
            // e ignora a segunda.
            let v = bus.read(addr);
            bus.write(addr, v);
            let r = f(self, v);
            bus.write(addr, r);
            r
        }
    }

    fn inc(&mut self, v: u8) -> u8 {
        let r = v.wrapping_add(1);
        self.zn(r);
        r
    }

    fn dec(&mut self, v: u8) -> u8 {
        let r = v.wrapping_sub(1);
        self.zn(r);
        r
    }

    fn asl(&mut self, v: u8) -> u8 {
        self.por(CARRY, v & 0x80 != 0);
        let r = v << 1;
        self.zn(r);
        r
    }

    fn lsr(&mut self, v: u8) -> u8 {
        self.por(CARRY, v & 0x01 != 0);
        let r = v >> 1;
        self.zn(r);
        r
    }

    /// Como o ASL, mas o carry antigo entra no bit 0.
    fn rol(&mut self, v: u8) -> u8 {
        let carry_antigo = self.p & CARRY;
        self.por(CARRY, v & 0x80 != 0);
        let r = (v << 1) | carry_antigo;
        self.zn(r);
        r
    }

    /// Como o LSR, mas o carry antigo entra no bit 7.
    fn ror(&mut self, v: u8) -> u8 {
        let carry_antigo = (self.p & CARRY) << 7;
        self.por(CARRY, v & 0x01 != 0);
        let r = (v >> 1) | carry_antigo;
        self.zn(r);
        r
    }

    // ---------- Desvios e interrupções ----------

    /// +1 ciclo se desviar, +1 se o destino estiver em outra página.
    fn desviar(&mut self, condicao: bool, alvo: u16, cruzou: bool) -> u32 {
        if !condicao {
            return 0;
        }
        self.pc = alvo;
        1 + cruzou as u32
    }

    /// BRK, NMI e IRQ: guardam PC e P na pilha e saltam pelo vetor.
    /// A diferença entre eles na pilha é só o bit B (ligado no BRK).
    fn interromper(&mut self, bus: &mut Bus, vetor: u16, brk: bool) {
        self.empilhar16(bus, self.pc);
        let p = if brk { self.p | BREAK } else { self.p & !BREAK };
        self.empilhar(bus, p | SEMPRE_1);
        self.por(INTERRUPCAO, true);
        self.pc = bus.read16(vetor);
    }

    // ---------- Pilha ----------

    fn empilhar(&mut self, bus: &mut Bus, v: u8) {
        bus.write(0x0100 | self.sp as u16, v);
        self.sp = self.sp.wrapping_sub(1);
    }

    fn desempilhar(&mut self, bus: &mut Bus) -> u8 {
        self.sp = self.sp.wrapping_add(1);
        bus.read(0x0100 | self.sp as u16)
    }

    /// Byte alto primeiro, para que o baixo fique no endereço menor.
    fn empilhar16(&mut self, bus: &mut Bus, v: u16) {
        self.empilhar(bus, (v >> 8) as u8);
        self.empilhar(bus, v as u8);
    }

    fn desempilhar16(&mut self, bus: &mut Bus) -> u16 {
        let baixo = self.desempilhar(bus);
        let alto = self.desempilhar(bus);
        u16::from_le_bytes([baixo, alto])
    }

    // ---------- Flags e leitura do programa ----------

    fn flag(&self, f: u8) -> bool {
        self.p & f != 0
    }

    fn por(&mut self, f: u8, ligada: bool) {
        if ligada {
            self.p |= f;
        } else {
            self.p &= !f;
        }
    }

    /// Quase toda instrução atualiza Z e N a partir do resultado.
    fn zn(&mut self, v: u8) {
        self.por(ZERO, v == 0);
        self.por(NEGATIVO, v & 0x80 != 0);
    }

    /// Lê o byte no PC e avança o PC.
    fn ler_pc(&mut self, bus: &mut Bus) -> u8 {
        let b = bus.read(self.pc);
        self.pc = self.pc.wrapping_add(1);
        b
    }

    fn ler_pc16(&mut self, bus: &mut Bus) -> u16 {
        let baixo = self.ler_pc(bus);
        let alto = self.ler_pc(bus);
        u16::from_le_bytes([baixo, alto])
    }
}

/// As colunas de registradores do log do nestest: "A:00 X:00 Y:00 P:24 SP:FD CYC:7".
impl fmt::Display for Cpu {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f,
            "A:{:02X} X:{:02X} Y:{:02X} P:{:02X} SP:{:02X} CYC:{}",
            self.a, self.x, self.y, self.p, self.sp, self.ciclos
        )
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::cartucho::teste::com_programa;
    use crate::mapper;

    fn preparar(programa: &[u8]) -> (Cpu, Bus) {
        let mut bus = Bus::novo(mapper::criar(com_programa(programa)).unwrap());
        let mut cpu = Cpu::nova();
        cpu.reset(&mut bus);
        (cpu, bus)
    }

    /// Roda `n` instruções e devolve os ciclos da última.
    fn rodar(cpu: &mut Cpu, bus: &mut Bus, n: usize) -> u32 {
        (0..n).map(|_| cpu.step(bus)).last().unwrap()
    }

    #[test]
    fn reset_le_o_vetor() {
        let (cpu, _) = preparar(&[]);
        assert_eq!(cpu.pc, 0x8000);
        assert_eq!(cpu.to_string(), "A:00 X:00 Y:00 P:24 SP:FD CYC:7");
    }

    #[test]
    fn nop_avanca_um_byte_e_gasta_2_ciclos() {
        let (mut cpu, mut bus) = preparar(&[0xEA]);
        assert_eq!(cpu.step(&mut bus), 2);
        assert_eq!(cpu.pc, 0x8001);
    }

    #[test]
    fn lda_liga_zero_e_negativo() {
        let (mut cpu, mut bus) = preparar(&[0xA9, 0x00, 0xA9, 0x80]);
        cpu.step(&mut bus);
        assert!(cpu.flag(ZERO) && !cpu.flag(NEGATIVO));
        cpu.step(&mut bus);
        assert!(!cpu.flag(ZERO) && cpu.flag(NEGATIVO));
    }

    #[test]
    fn adc_marca_overflow_quando_o_sinal_vira() {
        // CLC; LDA #$50; ADC #$50  →  80 + 80 = 160, que não cabe em -128..127
        let (mut cpu, mut bus) = preparar(&[0x18, 0xA9, 0x50, 0x69, 0x50]);
        rodar(&mut cpu, &mut bus, 3);
        assert_eq!(cpu.a, 0xA0);
        assert!(cpu.flag(OVERFLOW) && cpu.flag(NEGATIVO) && !cpu.flag(CARRY));
    }

    #[test]
    fn adc_liga_carry_quando_passa_de_255() {
        // CLC; LDA #$FF; ADC #$01
        let (mut cpu, mut bus) = preparar(&[0x18, 0xA9, 0xFF, 0x69, 0x01]);
        rodar(&mut cpu, &mut bus, 3);
        assert_eq!(cpu.a, 0x00);
        assert!(cpu.flag(CARRY) && cpu.flag(ZERO) && !cpu.flag(OVERFLOW));
    }

    #[test]
    fn sbc_desliga_carry_quando_pede_emprestado() {
        // SEC; LDA #$05; SBC #$06  →  -1
        let (mut cpu, mut bus) = preparar(&[0x38, 0xA9, 0x05, 0xE9, 0x06]);
        rodar(&mut cpu, &mut bus, 3);
        assert_eq!(cpu.a, 0xFF);
        assert!(!cpu.flag(CARRY) && cpu.flag(NEGATIVO));
    }

    #[test]
    fn cmp_igual_e_menor() {
        // LDA #$10; CMP #$10; CMP #$20
        let (mut cpu, mut bus) = preparar(&[0xA9, 0x10, 0xC9, 0x10, 0xC9, 0x20]);
        rodar(&mut cpu, &mut bus, 2);
        assert!(cpu.flag(ZERO) && cpu.flag(CARRY));
        cpu.step(&mut bus);
        assert!(!cpu.flag(ZERO) && !cpu.flag(CARRY) && cpu.flag(NEGATIVO));
    }

    #[test]
    fn pagina_zero_x_da_a_volta_sem_sair_da_pagina() {
        // LDX #$10; LDA #$42; STA $F8,X  →  grava em $08, não em $0108
        let (mut cpu, mut bus) = preparar(&[0xA2, 0x10, 0xA9, 0x42, 0x95, 0xF8]);
        rodar(&mut cpu, &mut bus, 3);
        assert_eq!(bus.read(0x0008), 0x42);
        assert_eq!(bus.read(0x0108), 0x00);
    }

    #[test]
    fn cruzar_pagina_custa_um_ciclo_na_leitura() {
        // LDX #$01; LDA $8000,X (mesma página); LDA $80FF,X (cruza para $8100)
        let (mut cpu, mut bus) = preparar(&[0xA2, 0x01, 0xBD, 0x00, 0x80, 0xBD, 0xFF, 0x80]);
        cpu.step(&mut bus);
        assert_eq!(cpu.step(&mut bus), 4);
        assert_eq!(cpu.step(&mut bus), 5);
    }

    #[test]
    fn desvio_custa_mais_quando_desvia() {
        // LDA #$01; BNE +0 (desvia: 3 ciclos); LDA #$00; BNE +0 (não desvia: 2)
        let (mut cpu, mut bus) = preparar(&[0xA9, 0x01, 0xD0, 0x00, 0xA9, 0x00, 0xD0, 0x00]);
        cpu.step(&mut bus);
        assert_eq!(cpu.step(&mut bus), 3);
        cpu.step(&mut bus);
        assert_eq!(cpu.step(&mut bus), 2);
    }

    #[test]
    fn desvio_para_tras() {
        // LDX #$03; DEX; BNE -3 (volta ao DEX). Depois de 3 voltas, X = 0.
        let (mut cpu, mut bus) = preparar(&[0xA2, 0x03, 0xCA, 0xD0, 0xFD]);
        rodar(&mut cpu, &mut bus, 7);
        assert_eq!((cpu.x, cpu.pc), (0, 0x8005));
    }

    #[test]
    fn jsr_e_rts_usam_a_pilha() {
        // $8000 JSR $8004; $8003 NOP; $8004 RTS
        let (mut cpu, mut bus) = preparar(&[0x20, 0x04, 0x80, 0xEA, 0x60]);
        assert_eq!(cpu.step(&mut bus), 6);
        assert_eq!((cpu.pc, cpu.sp), (0x8004, 0xFB));
        assert_eq!((bus.read(0x01FD), bus.read(0x01FC)), (0x80, 0x02), "guarda $8002");
        cpu.step(&mut bus);
        assert_eq!((cpu.pc, cpu.sp), (0x8003, 0xFD));
    }

    #[test]
    fn jmp_indireto_tem_o_bug_da_pagina() {
        let (mut cpu, mut bus) = preparar(&[0x6C, 0xFF, 0x02]); // JMP ($02FF)
        bus.write(0x02FF, 0x34);
        bus.write(0x0200, 0x12); // o 6502 lê o byte alto daqui...
        bus.write(0x0300, 0x56); // ...e não daqui
        cpu.step(&mut bus);
        assert_eq!(cpu.pc, 0x1234);
    }

    #[test]
    fn php_liga_o_break_e_plp_ignora() {
        // PHP; LDA #$FF; PHA; PLP
        let (mut cpu, mut bus) = preparar(&[0x08, 0xA9, 0xFF, 0x48, 0x28]);
        cpu.step(&mut bus);
        assert_eq!(bus.read(0x01FD), 0x34, "P = $24 com B ligado");
        rodar(&mut cpu, &mut bus, 3);
        assert_eq!(cpu.p, 0xEF, "B não existe dentro da CPU");
    }

    #[test]
    fn brk_salta_pelo_vetor_e_rti_volta() {
        // CLI; BRK; (enchimento); NOP. O vetor de IRQ/BRK deste cartucho é $0000
        // (PRG zerado), então pomos um RTI na RAM.
        let (mut cpu, mut bus) = preparar(&[0x58, 0x00, 0xEA, 0xEA]);
        bus.write(0x0000, 0x40);
        cpu.step(&mut bus);
        assert_eq!(cpu.step(&mut bus), 7);
        assert_eq!(cpu.pc, 0x0000);
        assert!(cpu.flag(INTERRUPCAO), "o BRK desliga novas IRQs");
        assert_eq!(bus.read(0x01FB), 0x30, "P na pilha com B ligado");
        cpu.step(&mut bus);
        assert_eq!(cpu.pc, 0x8003, "pula o byte de enchimento");
        assert!(!cpu.flag(INTERRUPCAO), "o RTI restaura o P de antes");
    }

    #[test]
    fn nmi_empilha_sem_o_break() {
        let (mut cpu, mut bus) = preparar(&[]);
        assert_eq!(cpu.nmi(&mut bus), 7);
        assert_eq!(bus.read(0x01FB), 0x24);
        assert_eq!(cpu.pc, 0x0000); // vetor $FFFA deste cartucho
    }

    #[test]
    fn irq_e_ignorada_com_a_flag_i() {
        let (mut cpu, mut bus) = preparar(&[]);
        assert_eq!(cpu.irq(&mut bus), 0);
        assert_eq!(cpu.pc, 0x8000);
    }

    #[test]
    #[should_panic(expected = "opcode $02 em $8000")]
    fn opcode_jam_para_com_endereco() {
        let (mut cpu, mut bus) = preparar(&[0x02]);
        cpu.step(&mut bus);
    }
}
