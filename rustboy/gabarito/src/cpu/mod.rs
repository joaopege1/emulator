mod alu;
pub mod registers;

use crate::bus::{Bus, IRQ_JOYPAD, IRQ_SERIAL, IRQ_STAT, IRQ_TIMER, IRQ_VBLANK};
use registers::*;

pub struct Cpu {
    pub regs: Registers,
    /// A CPU está parada num HALT esperando interrupção?
    pub halted: bool,
    /// IME — a chave mestra das interrupções.
    pub ime: bool,
    /// EI só liga o IME depois da PRÓXIMA instrução.
    ime_pendente: bool,
    /// Imprime cada instrução executada. Ligue para depurar.
    pub rastrear: bool,
}

impl Cpu {
    pub fn nova() -> Self {
        Self {
            regs: Registers::pos_boot(),
            halted: false,
            ime: false,
            ime_pendente: false,
            rastrear: false,
        }
    }

    // ================= buscar =================

    #[inline]
    fn fetch8(&mut self, bus: &Bus) -> u8 {
        let b = bus.read(self.regs.pc);
        self.regs.pc = self.regs.pc.wrapping_add(1);
        b
    }

    #[inline]
    fn fetch16(&mut self, bus: &Bus) -> u16 {
        let v = bus.read16(self.regs.pc);
        self.regs.pc = self.regs.pc.wrapping_add(2);
        v
    }

    // ================= pilha =================

    fn push(&mut self, bus: &mut Bus, v: u16) {
        self.regs.sp = self.regs.sp.wrapping_sub(2);
        bus.write16(self.regs.sp, v);
    }

    fn pop(&mut self, bus: &Bus) -> u16 {
        let v = bus.read16(self.regs.sp);
        self.regs.sp = self.regs.sp.wrapping_add(2);
        v
    }

    // ================= os oito "registradores" =================
    // A codificação 01 ddd sss usa 000=B 001=C 010=D 011=E 100=H 101=L
    // 110=(HL) 111=A. Estas duas funções traduzem esse índice.

    fn ler_r(&self, bus: &Bus, i: u8) -> u8 {
        match i {
            0 => self.regs.b,
            1 => self.regs.c,
            2 => self.regs.d,
            3 => self.regs.e,
            4 => self.regs.h,
            5 => self.regs.l,
            6 => bus.read(self.regs.hl()),
            _ => self.regs.a,
        }
    }

    fn escrever_r(&mut self, bus: &mut Bus, i: u8, v: u8) {
        match i {
            0 => self.regs.b = v,
            1 => self.regs.c = v,
            2 => self.regs.d = v,
            3 => self.regs.e = v,
            4 => self.regs.h = v,
            5 => self.regs.l = v,
            6 => bus.write(self.regs.hl(), v),
            _ => self.regs.a = v,
        }
    }

    /// Acessar (HL) custa 4 ciclos a mais que um registrador.
    #[inline]
    fn custo_r(i: u8) -> u32 {
        if i == 6 { 4 } else { 0 }
    }

    /// As quatro condições: NZ, Z, NC, C.
    fn condicao(&self, i: u8) -> bool {
        match i {
            0 => !self.regs.flag(FLAG_Z),
            1 => self.regs.flag(FLAG_Z),
            2 => !self.regs.flag(FLAG_C),
            _ => self.regs.flag(FLAG_C),
        }
    }

    // ================= interrupções =================

    /// Se houver interrupção pendente e habilitada, desvia para o vetor.
    /// Devolve os ciclos gastos (20), ou None se não havia nada a servir.
    fn servir_interrupcao(&mut self, bus: &mut Bus) -> Option<u32> {
        let pedidas = bus.iflag & bus.ie & 0x1F;
        if pedidas == 0 || !self.ime {
            return None;
        }

        // Prioridade: o bit mais baixo ganha.
        let bit = pedidas.trailing_zeros() as u8;
        let mascara = 1u8 << bit;
        let vetor = 0x0040u16 + 0x08 * bit as u16;

        self.ime = false;
        bus.iflag &= !mascara;
        let pc = self.regs.pc;
        self.push(bus, pc);
        self.regs.pc = vetor;
        Some(20)
    }

    // ================= o laço =================

    /// Executa UMA instrução (ou serve uma interrupção).
    /// Devolve quantos T-cycles gastou.
    pub fn step(&mut self, bus: &mut Bus) -> u32 {
        // 1. Desviar, usando o IME ATUAL — um EI pendente ainda não conta.
        if let Some(c) = self.servir_interrupcao(bus) {
            self.halted = false;
            return c;
        }

        // 2. Só agora o EI pendente toma efeito: depois da checagem desta
        //    instrução, valendo a partir da próxima. É o atraso de um ciclo
        //    que o hardware tem.
        if self.ime_pendente {
            self.ime = true;
            self.ime_pendente = false;
        }

        // 3. Parado num HALT? Qualquer interrupção PENDENTE acorda, mesmo com
        //    o IME desligado — mas acordar gasta um ciclo e não executa nada.
        if self.halted {
            if bus.iflag & bus.ie & 0x1F != 0 {
                self.halted = false;
            }
            return 4;
        }

        if self.rastrear {
            println!("{}  [{:02X}]", self.regs, bus.read(self.regs.pc));
        }

        let opcode = self.fetch8(bus);
        self.executar(bus, opcode)
    }

    fn executar(&mut self, bus: &mut Bus, op: u8) -> u32 {
        // Os três campos da codificação: xx yyy zzz
        let x = op >> 6;
        let y = (op >> 3) & 7;
        let z = op & 7;

        match x {
            // ===================== x = 0 =====================
            0 => match z {
                0 => match y {
                    0 => 4,                                   // NOP
                    1 => {                                    // LD (nn), SP
                        let addr = self.fetch16(bus);
                        bus.write16(addr, self.regs.sp);
                        20
                    }
                    2 => { self.fetch8(bus); 4 }              // STOP
                    3 => { self.jr(bus); 12 }                 // JR e
                    _ => self.jr_se(bus, self.condicao(y - 4)), // JR cc, e
                },
                1 => {
                    if y & 1 == 0 {
                        // LD rr, nn
                        let v = self.fetch16(bus);
                        self.escrever_rr(y >> 1, v);
                        12
                    } else {
                        // ADD HL, rr
                        let v = self.ler_rr(y >> 1);
                        self.add16(v);
                        8
                    }
                }
                2 => {
                    // LD com endereçamento indireto
                    let hl = self.regs.hl();
                    match y {
                        0 => { bus.write(self.regs.bc(), self.regs.a); }
                        1 => { self.regs.a = bus.read(self.regs.bc()); }
                        2 => { bus.write(self.regs.de(), self.regs.a); }
                        3 => { self.regs.a = bus.read(self.regs.de()); }
                        4 => { bus.write(hl, self.regs.a); self.regs.set_hl(hl.wrapping_add(1)); }
                        5 => { self.regs.a = bus.read(hl); self.regs.set_hl(hl.wrapping_add(1)); }
                        6 => { bus.write(hl, self.regs.a); self.regs.set_hl(hl.wrapping_sub(1)); }
                        _ => { self.regs.a = bus.read(hl); self.regs.set_hl(hl.wrapping_sub(1)); }
                    }
                    8
                }
                3 => {
                    // INC rr / DEC rr — NÃO mexem em flag nenhuma
                    let i = y >> 1;
                    let v = self.ler_rr(i);
                    let r = if y & 1 == 0 { v.wrapping_add(1) } else { v.wrapping_sub(1) };
                    self.escrever_rr(i, r);
                    8
                }
                4 => {
                    // INC r
                    let v = self.ler_r(bus, y);
                    let r = self.inc8(v);
                    self.escrever_r(bus, y, r);
                    4 + Self::custo_r(y) * 2
                }
                5 => {
                    // DEC r
                    let v = self.ler_r(bus, y);
                    let r = self.dec8(v);
                    self.escrever_r(bus, y, r);
                    4 + Self::custo_r(y) * 2
                }
                6 => {
                    // LD r, n
                    let v = self.fetch8(bus);
                    self.escrever_r(bus, y, v);
                    8 + Self::custo_r(y)
                }
                _ => {
                    // Rotações de A, DAA, CPL, SCF, CCF
                    match y {
                        0 => { let a = self.regs.a; let r = self.rlc(a); self.regs.a = r; self.regs.set_flag(FLAG_Z, false); }
                        1 => { let a = self.regs.a; let r = self.rrc(a); self.regs.a = r; self.regs.set_flag(FLAG_Z, false); }
                        2 => { let a = self.regs.a; let r = self.rl(a);  self.regs.a = r; self.regs.set_flag(FLAG_Z, false); }
                        3 => { let a = self.regs.a; let r = self.rr(a);  self.regs.a = r; self.regs.set_flag(FLAG_Z, false); }
                        4 => self.daa(),
                        5 => self.cpl(),
                        6 => self.scf(),
                        _ => self.ccf(),
                    }
                    4
                }
            },

            // ===================== x = 1: LD r, r =====================
            1 => {
                if op == 0x76 {
                    self.halted = true;
                    return 4;
                }
                let v = self.ler_r(bus, z);
                self.escrever_r(bus, y, v);
                4 + Self::custo_r(y) + Self::custo_r(z)
            }

            // ===================== x = 2: ALU A, r =====================
            2 => {
                let v = self.ler_r(bus, z);
                self.alu(y, v);
                4 + Self::custo_r(z)
            }

            // ===================== x = 3 =====================
            _ => match z {
                0 => match y {
                    0..=3 => self.ret_se(bus, self.condicao(y)),
                    4 => { let n = self.fetch8(bus); bus.write(0xFF00 + n as u16, self.regs.a); 12 } // LDH (n), A
                    5 => { let e = self.fetch8(bus) as i8; let r = self.add_sp(e); self.regs.sp = r; 16 }
                    6 => { let n = self.fetch8(bus); self.regs.a = bus.read(0xFF00 + n as u16); 12 } // LDH A, (n)
                    _ => { let e = self.fetch8(bus) as i8; let r = self.add_sp(e); self.regs.set_hl(r); 12 }
                },
                1 => {
                    if y & 1 == 0 {
                        // POP rr
                        let v = self.pop(bus);
                        match y >> 1 {
                            0 => self.regs.set_bc(v),
                            1 => self.regs.set_de(v),
                            2 => self.regs.set_hl(v),
                            _ => self.regs.set_af(v), // mascara o nibble baixo
                        }
                        12
                    } else {
                        match y >> 1 {
                            0 => { self.regs.pc = self.pop(bus); 16 }                        // RET
                            1 => { self.regs.pc = self.pop(bus); self.ime = true; 16 }       // RETI
                            2 => { self.regs.pc = self.regs.hl(); 4 }                        // JP HL
                            _ => { self.regs.sp = self.regs.hl(); 8 }                        // LD SP, HL
                        }
                    }
                }
                2 => match y {
                    0..=3 => self.jp_se(bus, self.condicao(y)),
                    4 => { bus.write(0xFF00 + self.regs.c as u16, self.regs.a); 8 }          // LD (C), A
                    5 => { let a = self.fetch16(bus); bus.write(a, self.regs.a); 16 }        // LD (nn), A
                    6 => { self.regs.a = bus.read(0xFF00 + self.regs.c as u16); 8 }          // LD A, (C)
                    _ => { let a = self.fetch16(bus); self.regs.a = bus.read(a); 16 }        // LD A, (nn)
                },
                3 => match y {
                    0 => { self.regs.pc = self.fetch16(bus); 16 }                            // JP nn
                    1 => { let cb = self.fetch8(bus); self.executar_cb(bus, cb) }            // prefixo CB
                    6 => { self.ime = false; self.ime_pendente = false; 4 }                  // DI
                    7 => { self.ime_pendente = true; 4 }                                     // EI
                    _ => 4, // opcodes que não existem
                },
                4 => match y {
                    0..=3 => self.call_se(bus, self.condicao(y)),
                    _ => 4, // não existem
                },
                5 => {
                    if y & 1 == 0 {
                        // PUSH rr
                        let v = match y >> 1 {
                            0 => self.regs.bc(),
                            1 => self.regs.de(),
                            2 => self.regs.hl(),
                            _ => self.regs.af(),
                        };
                        self.push(bus, v);
                        16
                    } else if y == 1 {
                        // CALL nn
                        let destino = self.fetch16(bus);
                        let retorno = self.regs.pc;
                        self.push(bus, retorno);
                        self.regs.pc = destino;
                        24
                    } else {
                        4 // não existe
                    }
                }
                6 => {
                    // ALU A, n
                    let v = self.fetch8(bus);
                    self.alu(y, v);
                    8
                }
                _ => {
                    // RST — chamada rápida para um dos 8 vetores fixos
                    let retorno = self.regs.pc;
                    self.push(bus, retorno);
                    self.regs.pc = (y as u16) * 8;
                    16
                }
            },
        }
    }

    /// As oito operações da ALU, na ordem da codificação.
    fn alu(&mut self, i: u8, v: u8) {
        match i {
            0 => self.add(v),
            1 => self.adc(v),
            2 => self.sub(v),
            3 => self.sbc(v),
            4 => self.and(v),
            5 => self.xor(v),
            6 => self.or(v),
            _ => self.cp(v),
        }
    }

    /// O conjunto do prefixo 0xCB: 256 instruções de bit.
    fn executar_cb(&mut self, bus: &mut Bus, op: u8) -> u32 {
        let x = op >> 6;
        let y = (op >> 3) & 7;
        let z = op & 7;
        let v = self.ler_r(bus, z);

        match x {
            0 => {
                // rotações e deslocamentos
                let r = match y {
                    0 => self.rlc(v),
                    1 => self.rrc(v),
                    2 => self.rl(v),
                    3 => self.rr(v),
                    4 => self.sla(v),
                    5 => self.sra(v),
                    6 => self.swap(v),
                    _ => self.srl(v),
                };
                self.escrever_r(bus, z, r);
                8 + Self::custo_r(z) * 2
            }
            1 => {
                // BIT n, r — só lê, não escreve
                self.bit(y, v);
                8 + Self::custo_r(z)
            }
            2 => {
                let r = Self::res(y, v);
                self.escrever_r(bus, z, r);
                8 + Self::custo_r(z) * 2
            }
            _ => {
                let r = Self::set(y, v);
                self.escrever_r(bus, z, r);
                8 + Self::custo_r(z) * 2
            }
        }
    }

    // ================= pares de 16 bits =================
    // A codificação usa 00=BC 01=DE 10=HL 11=SP (ou AF, em PUSH/POP).

    fn ler_rr(&self, i: u8) -> u16 {
        match i {
            0 => self.regs.bc(),
            1 => self.regs.de(),
            2 => self.regs.hl(),
            _ => self.regs.sp,
        }
    }

    fn escrever_rr(&mut self, i: u8, v: u16) {
        match i {
            0 => self.regs.set_bc(v),
            1 => self.regs.set_de(v),
            2 => self.regs.set_hl(v),
            _ => self.regs.sp = v,
        }
    }

    // ================= saltos =================

    fn jr(&mut self, bus: &Bus) {
        let e = self.fetch8(bus) as i8;
        self.regs.pc = self.regs.pc.wrapping_add(e as u16);
    }

    fn jr_se(&mut self, bus: &Bus, condicao: bool) -> u32 {
        if condicao {
            self.jr(bus);
            12
        } else {
            self.regs.pc = self.regs.pc.wrapping_add(1);
            8
        }
    }

    fn jp_se(&mut self, bus: &Bus, condicao: bool) -> u32 {
        let destino = self.fetch16(bus);
        if condicao {
            self.regs.pc = destino;
            16
        } else {
            12
        }
    }

    fn call_se(&mut self, bus: &mut Bus, condicao: bool) -> u32 {
        let destino = self.fetch16(bus);
        if condicao {
            let retorno = self.regs.pc;
            self.push(bus, retorno);
            self.regs.pc = destino;
            24
        } else {
            12
        }
    }

    fn ret_se(&mut self, bus: &Bus, condicao: bool) -> u32 {
        if condicao {
            self.regs.pc = self.pop(bus);
            20
        } else {
            8
        }
    }
}

/// Os cinco vetores de interrupção, na ordem de prioridade.
pub const VETORES: [(u8, u16, &str); 5] = [
    (IRQ_VBLANK, 0x0040, "VBlank"),
    (IRQ_STAT, 0x0048, "LCD STAT"),
    (IRQ_TIMER, 0x0050, "Timer"),
    (IRQ_SERIAL, 0x0058, "Serial"),
    (IRQ_JOYPAD, 0x0060, "Joypad"),
];

#[cfg(test)]
mod testes {
    use super::*;
    use crate::cartridge::Cartridge;
    use std::path::Path;

    /// Monta uma CPU e um barramento com um programinha na WRAM.
    fn montar(programa: &[u8]) -> (Cpu, Bus) {
        let cart = Cartridge::carregar(Path::new("teste.gb"))
            .expect("rode antes: cargo run --example 03-fazer-rom");
        let mut bus = Bus::novo(cart);
        for (i, &b) in programa.iter().enumerate() {
            bus.write(0xC000 + i as u16, b);
        }
        let mut cpu = Cpu::nova();
        cpu.regs.pc = 0xC000;
        (cpu, bus)
    }

    fn rodar(cpu: &mut Cpu, bus: &mut Bus) {
        for _ in 0..10_000 {
            if cpu.halted {
                break;
            }
            cpu.step(bus);
        }
    }

    // ---------- o laço básico ----------

    #[test]
    fn o_programa_do_capitulo_1() {
        let (mut cpu, mut bus) =
            montar(&[0x3E, 0x00, 0x06, 0x03, 0x3C, 0x05, 0x20, 0xFC, 0x76]);
        rodar(&mut cpu, &mut bus);
        assert_eq!(cpu.regs.a, 3, "o laço deve rodar 3 vezes");
        assert_eq!(cpu.regs.b, 0);
        assert!(cpu.halted);
    }

    #[test]
    fn a_rom_de_teste_roda_ate_o_halt() {
        let cart = Cartridge::carregar(Path::new("teste.gb")).unwrap();
        let mut bus = Bus::novo(cart);
        let mut cpu = Cpu::nova();
        for _ in 0..10_000 {
            if cpu.halted {
                break;
            }
            let c = cpu.step(&mut bus);
            bus.tick(c);
        }
        assert!(cpu.halted);
        assert_eq!(cpu.regs.a, 3);
        assert_eq!(cpu.regs.pc, 0x0159);
    }

    // ---------- a decodificação estruturada ----------

    #[test]
    fn ld_r_r_cobre_os_49_casos() {
        // LD D, C = 0x51, do exercício 1.3.
        let (mut cpu, mut bus) = montar(&[0x51]);
        cpu.regs.c = 0x42;
        cpu.step(&mut bus);
        assert_eq!(cpu.regs.d, 0x42);

        // LD A, B = 0x78
        let (mut cpu, mut bus) = montar(&[0x78]);
        cpu.regs.b = 0x99;
        cpu.step(&mut bus);
        assert_eq!(cpu.regs.a, 0x99);

        // LD B, B = 0x40 — não faz nada, mas tem de existir
        let (mut cpu, mut bus) = montar(&[0x40]);
        cpu.regs.b = 0x11;
        assert_eq!(cpu.step(&mut bus), 4);
        assert_eq!(cpu.regs.b, 0x11);
    }

    #[test]
    fn hl_como_operando_custa_4_ciclos_a_mais() {
        // LD B, (HL) = 0x46
        let (mut cpu, mut bus) = montar(&[0x46]);
        cpu.regs.set_hl(0xC500);
        bus.write(0xC500, 0x77);
        let ciclos = cpu.step(&mut bus);
        assert_eq!(cpu.regs.b, 0x77);
        assert_eq!(ciclos, 8, "LD r,(HL) custa 8, não 4");

        // LD B, C = 0x41 custa 4
        let (mut cpu, mut bus) = montar(&[0x41]);
        assert_eq!(cpu.step(&mut bus), 4);
    }

    #[test]
    fn halt_nao_e_confundido_com_ld() {
        // 0x76 está bem no meio da faixa de LD r,r (x=1, y=6, z=6).
        let (mut cpu, mut bus) = montar(&[0x76]);
        cpu.step(&mut bus);
        assert!(cpu.halted, "0x76 é HALT, não LD (HL),(HL)");
    }

    #[test]
    fn as_oito_operacoes_da_alu() {
        // ADD A,B=0x80  SUB B=0x90  AND B=0xA0  XOR B=0xA8  OR B=0xB0  CP B=0xB8
        for (op, a, b, esperado) in [
            (0x80u8, 0x10u8, 0x05u8, 0x15u8), // ADD
            (0x90, 0x10, 0x05, 0x0B),         // SUB
            (0xA0, 0xFF, 0x0F, 0x0F),         // AND
            (0xA8, 0xFF, 0x0F, 0xF0),         // XOR
            (0xB0, 0xF0, 0x0F, 0xFF),         // OR
            (0xB8, 0x42, 0x05, 0x42),         // CP — não muda A
        ] {
            let (mut cpu, mut bus) = montar(&[op]);
            cpu.regs.a = a;
            cpu.regs.b = b;
            cpu.step(&mut bus);
            assert_eq!(cpu.regs.a, esperado, "opcode ${op:02X}");
        }
    }

    #[test]
    fn inc_rr_nao_mexe_em_flag_nenhuma() {
        let (mut cpu, mut bus) = montar(&[0x03]); // INC BC
        cpu.regs.set_bc(0xFFFF);
        cpu.regs.f = 0xF0;
        cpu.step(&mut bus);
        assert_eq!(cpu.regs.bc(), 0x0000, "deu a volta");
        assert_eq!(cpu.regs.f, 0xF0, "INC rr NÃO toca em flag");
    }

    #[test]
    fn rlca_zera_o_z_mas_rlc_b_nao() {
        // RLCA = 0x07 — sempre zera Z, mesmo com resultado 0
        let (mut cpu, mut bus) = montar(&[0x07]);
        cpu.regs.a = 0x00;
        cpu.step(&mut bus);
        assert!(!cpu.regs.flag(FLAG_Z), "RLCA sempre zera Z");

        // CB 00 = RLC B — calcula Z normalmente
        let (mut cpu, mut bus) = montar(&[0xCB, 0x00]);
        cpu.regs.b = 0x00;
        cpu.step(&mut bus);
        assert!(cpu.regs.flag(FLAG_Z), "RLC B calcula Z");
    }

    // ---------- saltos e chamadas ----------

    #[test]
    fn jr_para_tras_de_verdade() {
        let (mut cpu, mut bus) = montar(&[0x18, 0xFE]); // JR -2
        let pc = cpu.regs.pc;
        cpu.step(&mut bus);
        assert_eq!(cpu.regs.pc, pc);
    }

    #[test]
    fn jr_condicional_cobra_precos_diferentes() {
        let (mut cpu, mut bus) = montar(&[0x20, 0x05]);
        cpu.regs.set_flag(FLAG_Z, true);
        assert_eq!(cpu.step(&mut bus), 8, "não saltou");
        assert_eq!(cpu.regs.pc, 0xC002);

        let (mut cpu, mut bus) = montar(&[0x20, 0x05]);
        cpu.regs.set_flag(FLAG_Z, false);
        assert_eq!(cpu.step(&mut bus), 12, "saltou");
        assert_eq!(cpu.regs.pc, 0xC007);
    }

    #[test]
    fn call_e_ret_voltam_ao_lugar_certo() {
        let (mut cpu, mut bus) = montar(&[0xCD, 0x06, 0xC0, 0x76, 0x00, 0x00, 0xC9]);
        cpu.step(&mut bus);
        assert_eq!(cpu.regs.pc, 0xC006);
        assert_eq!(cpu.regs.sp, 0xFFFC);
        cpu.step(&mut bus);
        assert_eq!(cpu.regs.pc, 0xC003);
        assert_eq!(cpu.regs.sp, 0xFFFE);
    }

    #[test]
    fn rst_salta_para_o_vetor_fixo() {
        let (mut cpu, mut bus) = montar(&[0xDF]); // RST 18h — y=3, 3*8=0x18
        cpu.step(&mut bus);
        assert_eq!(cpu.regs.pc, 0x0018);
        assert_eq!(bus.read16(cpu.regs.sp), 0xC001, "empilhou o retorno");
    }

    #[test]
    fn jp_hl_nao_le_a_memoria() {
        let (mut cpu, mut bus) = montar(&[0xE9]); // JP HL
        cpu.regs.set_hl(0x1234);
        let ciclos = cpu.step(&mut bus);
        assert_eq!(cpu.regs.pc, 0x1234);
        assert_eq!(ciclos, 4, "JP HL é a mais barata das saltos");
    }

    // ---------- pilha ----------

    #[test]
    fn push_e_pop_preservam_o_valor() {
        let (mut cpu, mut bus) = montar(&[0xC5, 0xC1]);
        cpu.regs.set_bc(0x1234);
        cpu.step(&mut bus);
        cpu.regs.set_bc(0x0000);
        cpu.step(&mut bus);
        assert_eq!(cpu.regs.bc(), 0x1234);
    }

    #[test]
    fn pop_af_mascara_o_nibble_baixo() {
        let (mut cpu, mut bus) = montar(&[0xF1]); // POP AF
        bus.write16(cpu.regs.sp, 0xFFFF);
        cpu.step(&mut bus);
        assert_eq!(cpu.regs.f, 0xF0, "POP AF tem de mascarar");
        assert_eq!(cpu.regs.a, 0xFF);
    }

    // ---------- acesso rápido a I/O ----------

    #[test]
    fn ldh_acessa_a_pagina_ff() {
        // LDH (n), A = 0xE0
        let (mut cpu, mut bus) = montar(&[0xE0, 0x80]);
        cpu.regs.a = 0x42;
        cpu.step(&mut bus);
        assert_eq!(bus.read(0xFF80), 0x42, "LDH escreve em 0xFF00+n");

        // LDH A, (n) = 0xF0
        let (mut cpu, mut bus) = montar(&[0xF0, 0x80]);
        bus.write(0xFF80, 0x99);
        cpu.step(&mut bus);
        assert_eq!(cpu.regs.a, 0x99);
    }

    #[test]
    fn ld_hl_mais_e_menos() {
        let (mut cpu, mut bus) = montar(&[0x22]); // LD (HL+), A
        cpu.regs.a = 0x42;
        cpu.regs.set_hl(0xC500);
        cpu.step(&mut bus);
        assert_eq!(bus.read(0xC500), 0x42);
        assert_eq!(cpu.regs.hl(), 0xC501);

        let (mut cpu, mut bus) = montar(&[0x32]); // LD (HL-), A
        cpu.regs.a = 0x42;
        cpu.regs.set_hl(0xC500);
        cpu.step(&mut bus);
        assert_eq!(cpu.regs.hl(), 0xC4FF);
    }

    // ---------- prefixo CB ----------

    #[test]
    fn cb_bit_res_set() {
        // CB 7F = BIT 7, A
        let (mut cpu, mut bus) = montar(&[0xCB, 0x7F]);
        cpu.regs.a = 0x80;
        cpu.step(&mut bus);
        assert!(!cpu.regs.flag(FLAG_Z), "o bit 7 está ligado");

        // CB BF = RES 7, A
        let (mut cpu, mut bus) = montar(&[0xCB, 0xBF]);
        cpu.regs.a = 0xFF;
        cpu.step(&mut bus);
        assert_eq!(cpu.regs.a, 0x7F);

        // CB FF = SET 7, A
        let (mut cpu, mut bus) = montar(&[0xCB, 0xFF]);
        cpu.regs.a = 0x00;
        cpu.step(&mut bus);
        assert_eq!(cpu.regs.a, 0x80);
    }

    #[test]
    fn cb_swap_troca_nibbles() {
        let (mut cpu, mut bus) = montar(&[0xCB, 0x37]); // SWAP A
        cpu.regs.a = 0xAB;
        cpu.step(&mut bus);
        assert_eq!(cpu.regs.a, 0xBA);
    }

    // ---------- interrupções ----------

    #[test]
    fn interrupcao_desvia_para_o_vetor() {
        let (mut cpu, mut bus) = montar(&[0x00]); // NOP
        cpu.ime = true;
        bus.ie = IRQ_VBLANK;
        bus.iflag = IRQ_VBLANK;

        let ciclos = cpu.step(&mut bus);
        assert_eq!(ciclos, 20);
        assert_eq!(cpu.regs.pc, 0x0040, "vetor do VBlank");
        assert!(!cpu.ime, "servir desliga o IME");
        assert_eq!(bus.iflag & IRQ_VBLANK, 0, "e limpa o bit pendente");
        assert_eq!(bus.read16(cpu.regs.sp), 0xC000, "empilhou o PC");
    }

    #[test]
    fn interrupcao_respeita_a_prioridade() {
        let (mut cpu, mut bus) = montar(&[0x00]);
        cpu.ime = true;
        bus.ie = 0x1F;
        bus.iflag = IRQ_TIMER | IRQ_VBLANK; // as duas pendentes
        cpu.step(&mut bus);
        assert_eq!(cpu.regs.pc, 0x0040, "VBlank tem prioridade sobre Timer");
        assert_eq!(bus.iflag, IRQ_TIMER, "a outra continua pendente");
    }

    #[test]
    fn ime_desligado_bloqueia_o_desvio() {
        let (mut cpu, mut bus) = montar(&[0x00]);
        cpu.ime = false;
        bus.ie = IRQ_VBLANK;
        bus.iflag = IRQ_VBLANK;
        cpu.step(&mut bus);
        assert_eq!(cpu.regs.pc, 0xC001, "executou o NOP, não desviou");
    }

    #[test]
    fn ei_so_tem_efeito_depois_da_proxima_instrucao() {
        let (mut cpu, mut bus) = montar(&[0xFB, 0x00, 0x00]); // EI ; NOP ; NOP
        bus.ie = IRQ_VBLANK;
        bus.iflag = IRQ_VBLANK;

        cpu.step(&mut bus); // EI
        assert!(!cpu.ime, "o EI ainda não ligou o IME");
        assert_eq!(cpu.regs.pc, 0xC001);

        cpu.step(&mut bus); // NOP — agora o IME liga, mas a instrução roda
        assert!(cpu.ime);
        assert_eq!(cpu.regs.pc, 0xC002, "o NOP executou");

        cpu.step(&mut bus); // agora sim, desvia
        assert_eq!(cpu.regs.pc, 0x0040);
    }

    #[test]
    fn halt_acorda_mesmo_com_ime_desligado() {
        let (mut cpu, mut bus) = montar(&[0x76, 0x3C]); // HALT ; INC A
        cpu.ime = false;
        cpu.step(&mut bus); // HALT
        assert!(cpu.halted);

        bus.ie = IRQ_VBLANK;
        bus.iflag = IRQ_VBLANK;
        cpu.step(&mut bus);
        assert!(!cpu.halted, "a interrupção acorda do HALT");
        assert_eq!(cpu.regs.pc, 0xC001, "mas NÃO desvia, porque o IME está off");
    }

    #[test]
    fn reti_religa_o_ime() {
        let (mut cpu, mut bus) = montar(&[0xD9]); // RETI
        cpu.ime = false;
        bus.write16(cpu.regs.sp, 0xC500);
        cpu.step(&mut bus);
        assert_eq!(cpu.regs.pc, 0xC500);
        assert!(cpu.ime, "RETI religa o IME na hora");
    }

    #[test]
    fn di_desliga_e_cancela_um_ei_pendente() {
        let (mut cpu, mut bus) = montar(&[0xFB, 0xF3, 0x00]); // EI ; DI ; NOP
        cpu.step(&mut bus); // EI
        cpu.step(&mut bus); // DI — o IME liga por causa do EI, e o DI desliga
        assert!(!cpu.ime);
        cpu.step(&mut bus); // NOP
        assert!(!cpu.ime, "o EI pendente foi cancelado");
    }

    // ---------- cobertura ----------

    #[test]
    fn nenhum_opcode_valido_entra_em_panico() {
        // Os onze opcodes que genuinamente não existem no SM83.
        const INEXISTENTES: [u8; 11] = [
            0xD3, 0xDB, 0xDD, 0xE3, 0xE4, 0xEB, 0xEC, 0xED, 0xF4, 0xFC, 0xFD,
        ];
        for op in 0x00..=0xFFu8 {
            if INEXISTENTES.contains(&op) || op == 0x10 || op == 0xCB {
                continue;
            }
            let (mut cpu, mut bus) = montar(&[op, 0x00, 0x00]);
            let ciclos = cpu.step(&mut bus);
            assert!(ciclos > 0, "opcode ${op:02X} devolveu 0 ciclos");
        }
    }

    #[test]
    fn todos_os_256_opcodes_cb_funcionam() {
        for op in 0x00..=0xFFu8 {
            let (mut cpu, mut bus) = montar(&[0xCB, op]);
            let ciclos = cpu.step(&mut bus);
            assert!(ciclos >= 8, "CB ${op:02X} devolveu {ciclos} ciclos");
        }
    }
}
