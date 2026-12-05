use super::registers::*;
use super::Cpu;

impl Cpu {
    // ---------- 8 bits ----------

    pub fn add(&mut self, v: u8) {
        let a = self.regs.a;
        let r = a.wrapping_add(v);
        self.regs.set_flags(
            r == 0,
            false,
            (a & 0xF) + (v & 0xF) > 0xF,
            a as u16 + v as u16 > 0xFF,
        );
        self.regs.a = r;
    }

    pub fn adc(&mut self, v: u8) {
        let a = self.regs.a;
        let c = self.regs.flag(FLAG_C) as u8;
        let r = a.wrapping_add(v).wrapping_add(c);
        self.regs.set_flags(
            r == 0,
            false,
            (a & 0xF) + (v & 0xF) + c > 0xF,
            a as u16 + v as u16 + c as u16 > 0xFF,
        );
        self.regs.a = r;
    }

    pub fn sub(&mut self, v: u8) {
        let a = self.regs.a;
        let r = a.wrapping_sub(v);
        self.regs.set_flags(r == 0, true, (a & 0xF) < (v & 0xF), a < v);
        self.regs.a = r;
    }

    pub fn sbc(&mut self, v: u8) {
        let a = self.regs.a;
        let c = self.regs.flag(FLAG_C) as u8;
        let r = a.wrapping_sub(v).wrapping_sub(c);
        self.regs.set_flags(
            r == 0,
            true,
            (a & 0xF) < (v & 0xF) + c,
            (a as u16) < v as u16 + c as u16,
        );
        self.regs.a = r;
    }

    pub fn and(&mut self, v: u8) {
        self.regs.a &= v;
        let z = self.regs.a == 0;
        self.regs.set_flags(z, false, true, false); // H sempre ligada no AND!
    }

    pub fn or(&mut self, v: u8) {
        self.regs.a |= v;
        let z = self.regs.a == 0;
        self.regs.set_flags(z, false, false, false);
    }

    pub fn xor(&mut self, v: u8) {
        self.regs.a ^= v;
        let z = self.regs.a == 0;
        self.regs.set_flags(z, false, false, false);
    }

    /// Compara: é um SUB que joga o resultado fora e só guarda as flags.
    pub fn cp(&mut self, v: u8) {
        let a = self.regs.a;
        self.sub(v);
        self.regs.a = a; // desfaz
    }

    pub fn inc8(&mut self, v: u8) -> u8 {
        let r = v.wrapping_add(1);
        self.regs.set_flag(FLAG_Z, r == 0);
        self.regs.set_flag(FLAG_N, false);
        self.regs.set_flag(FLAG_H, (v & 0xF) == 0xF);
        // C NÃO é tocada — é a pegadinha do INC/DEC.
        r
    }

    pub fn dec8(&mut self, v: u8) -> u8 {
        let r = v.wrapping_sub(1);
        self.regs.set_flag(FLAG_Z, r == 0);
        self.regs.set_flag(FLAG_N, true);
        self.regs.set_flag(FLAG_H, (v & 0xF) == 0);
        r
    }

    // ---------- 16 bits ----------

    pub fn add16(&mut self, v: u16) {
        let hl = self.regs.hl();
        let r = hl.wrapping_add(v);
        self.regs.set_flag(FLAG_N, false);
        self.regs.set_flag(FLAG_H, (hl & 0x0FFF) + (v & 0x0FFF) > 0x0FFF);
        self.regs.set_flag(FLAG_C, hl as u32 + v as u32 > 0xFFFF);
        // Z NÃO é tocada.
        self.regs.set_hl(r);
    }

    /// ADD SP, e8 — soma um deslocamento COM SINAL ao stack pointer.
    /// As flags H e C são calculadas sobre os 8 bits de baixo, não sobre 16.
    pub fn add_sp(&mut self, e: i8) -> u16 {
        let sp = self.regs.sp;
        let v = e as u16; // estende o sinal
        let r = sp.wrapping_add(v);
        self.regs.set_flags(
            false,
            false,
            (sp & 0xF) + (v & 0xF) > 0xF,
            (sp & 0xFF) + (v & 0xFF) > 0xFF,
        );
        r
    }

    // ---------- rotações e deslocamentos ----------

    pub fn rlc(&mut self, v: u8) -> u8 {
        let c = v >> 7;
        let r = v.rotate_left(1);
        self.regs.set_flags(r == 0, false, false, c != 0);
        r
    }

    pub fn rrc(&mut self, v: u8) -> u8 {
        let c = v & 1;
        let r = v.rotate_right(1);
        self.regs.set_flags(r == 0, false, false, c != 0);
        r
    }

    pub fn rl(&mut self, v: u8) -> u8 {
        let entra = self.regs.flag(FLAG_C) as u8;
        let c = v >> 7;
        let r = (v << 1) | entra;
        self.regs.set_flags(r == 0, false, false, c != 0);
        r
    }

    pub fn rr(&mut self, v: u8) -> u8 {
        let entra = (self.regs.flag(FLAG_C) as u8) << 7;
        let c = v & 1;
        let r = (v >> 1) | entra;
        self.regs.set_flags(r == 0, false, false, c != 0);
        r
    }

    pub fn sla(&mut self, v: u8) -> u8 {
        let c = v >> 7;
        let r = v << 1;
        self.regs.set_flags(r == 0, false, false, c != 0);
        r
    }

    /// Deslocamento à direita ARITMÉTICO: o bit 7 é preservado.
    pub fn sra(&mut self, v: u8) -> u8 {
        let c = v & 1;
        let r = ((v as i8) >> 1) as u8;
        self.regs.set_flags(r == 0, false, false, c != 0);
        r
    }

    /// Deslocamento à direita LÓGICO: entra zero.
    pub fn srl(&mut self, v: u8) -> u8 {
        let c = v & 1;
        let r = v >> 1;
        self.regs.set_flags(r == 0, false, false, c != 0);
        r
    }

    pub fn swap(&mut self, v: u8) -> u8 {
        let r = v.rotate_left(4);
        self.regs.set_flags(r == 0, false, false, false);
        r
    }

    // ---------- bits ----------

    pub fn bit(&mut self, n: u8, v: u8) {
        self.regs.set_flag(FLAG_Z, v & (1 << n) == 0);
        self.regs.set_flag(FLAG_N, false);
        self.regs.set_flag(FLAG_H, true);
        // C não é tocada.
    }

    pub fn res(n: u8, v: u8) -> u8 {
        v & !(1 << n)
    }

    pub fn set(n: u8, v: u8) -> u8 {
        v | (1 << n)
    }

    // ---------- as esquisitas ----------

    /// DAA — Decimal Adjust Accumulator. Corrige o resultado de uma soma ou
    /// subtração para decimal codificado em binário. É a ÚNICA instrução que
    /// lê as flags N e H, e é por isso que elas existem.
    pub fn daa(&mut self) {
        let mut a = self.regs.a;
        let mut ajuste = 0u8;
        let mut carry = self.regs.flag(FLAG_C);

        if self.regs.flag(FLAG_H) || (!self.regs.flag(FLAG_N) && (a & 0xF) > 9) {
            ajuste |= 0x06;
        }
        if carry || (!self.regs.flag(FLAG_N) && a > 0x99) {
            ajuste |= 0x60;
            carry = true;
        }

        a = if self.regs.flag(FLAG_N) {
            a.wrapping_sub(ajuste)
        } else {
            a.wrapping_add(ajuste)
        };

        self.regs.a = a;
        self.regs.set_flag(FLAG_Z, a == 0);
        self.regs.set_flag(FLAG_H, false);
        self.regs.set_flag(FLAG_C, carry);
    }

    /// CPL — complementa A (inverte todos os bits).
    pub fn cpl(&mut self) {
        self.regs.a = !self.regs.a;
        self.regs.set_flag(FLAG_N, true);
        self.regs.set_flag(FLAG_H, true);
    }

    /// SCF — liga a flag de carry.
    pub fn scf(&mut self) {
        self.regs.set_flag(FLAG_N, false);
        self.regs.set_flag(FLAG_H, false);
        self.regs.set_flag(FLAG_C, true);
    }

    /// CCF — inverte a flag de carry.
    pub fn ccf(&mut self) {
        let c = self.regs.flag(FLAG_C);
        self.regs.set_flag(FLAG_N, false);
        self.regs.set_flag(FLAG_H, false);
        self.regs.set_flag(FLAG_C, !c);
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn cpu() -> Cpu {
        let mut c = Cpu::nova();
        c.regs.f = 0;
        c
    }

    #[test]
    fn add_com_half_carry() {
        let mut c = cpu();
        c.regs.a = 0x0F;
        c.add(0x01);
        assert_eq!(c.regs.a, 0x10);
        assert!(c.regs.flag(FLAG_H), "0xF + 1 estoura o nibble");
        assert!(!c.regs.flag(FLAG_C));
        assert!(!c.regs.flag(FLAG_Z));
    }

    #[test]
    fn add_com_carry_e_zero() {
        let mut c = cpu();
        c.regs.a = 0xFF;
        c.add(0x01);
        assert_eq!(c.regs.a, 0x00);
        assert!(c.regs.flag(FLAG_Z));
        assert!(c.regs.flag(FLAG_C));
        assert!(c.regs.flag(FLAG_H));
        assert!(!c.regs.flag(FLAG_N));
    }

    #[test]
    fn adc_soma_o_carry() {
        let mut c = cpu();
        c.regs.a = 0x10;
        c.regs.set_flag(FLAG_C, true);
        c.adc(0x01);
        assert_eq!(c.regs.a, 0x12, "0x10 + 0x01 + carry");
    }

    #[test]
    fn sub_liga_n() {
        let mut c = cpu();
        c.regs.a = 0x10;
        c.sub(0x01);
        assert_eq!(c.regs.a, 0x0F);
        assert!(c.regs.flag(FLAG_N), "SUB sempre liga N");
        assert!(c.regs.flag(FLAG_H), "0 < 1 no nibble");
        assert!(!c.regs.flag(FLAG_C));
    }

    #[test]
    fn sub_com_emprestimo() {
        let mut c = cpu();
        c.regs.a = 0x00;
        c.sub(0x01);
        assert_eq!(c.regs.a, 0xFF);
        assert!(c.regs.flag(FLAG_C), "0 - 1 pede emprestado");
    }

    #[test]
    fn cp_nao_altera_o_acumulador() {
        let mut c = cpu();
        c.regs.a = 0x42;
        c.cp(0x42);
        assert_eq!(c.regs.a, 0x42, "CP não pode mudar A");
        assert!(c.regs.flag(FLAG_Z), "iguais → Z");
    }

    #[test]
    fn and_liga_h_sempre() {
        let mut c = cpu();
        c.regs.a = 0xFF;
        c.and(0x0F);
        assert_eq!(c.regs.a, 0x0F);
        assert!(c.regs.flag(FLAG_H), "AND liga H — é uma esquisitice do SM83");
        assert!(!c.regs.flag(FLAG_C));
    }

    #[test]
    fn or_e_xor_zeram_as_flags() {
        let mut c = cpu();
        c.regs.a = 0xF0;
        c.or(0x0F);
        assert_eq!(c.regs.a, 0xFF);
        assert_eq!(c.regs.f, 0, "OR zera N, H e C");

        c.regs.a = 0xFF;
        c.xor(0xFF);
        assert_eq!(c.regs.a, 0);
        assert!(c.regs.flag(FLAG_Z));
    }

    #[test]
    fn inc_nao_toca_no_carry() {
        let mut c = cpu();
        c.regs.set_flag(FLAG_C, true);
        c.regs.a = 0xFF;
        c.regs.a = c.inc8(c.regs.a);
        assert_eq!(c.regs.a, 0x00);
        assert!(c.regs.flag(FLAG_Z));
        assert!(c.regs.flag(FLAG_C), "INC preserva C mesmo dando a volta!");
    }

    #[test]
    fn dec_half_carry_no_limite() {
        let mut c = cpu();
        let r = c.dec8(0x10);
        assert_eq!(r, 0x0F);
        assert!(c.regs.flag(FLAG_H), "0x10 - 1 pede emprestado no nibble");
        assert!(c.regs.flag(FLAG_N));
    }

    #[test]
    fn add16_nao_toca_no_zero() {
        let mut c = cpu();
        c.regs.set_flag(FLAG_Z, true);
        c.regs.set_hl(0x8000);
        c.add16(0x8000);
        assert_eq!(c.regs.hl(), 0x0000);
        assert!(c.regs.flag(FLAG_C));
        assert!(c.regs.flag(FLAG_Z), "ADD HL,rr NÃO mexe em Z");
    }

    #[test]
    fn add16_half_carry_e_no_bit_11() {
        let mut c = cpu();
        c.regs.set_hl(0x0FFF);
        c.add16(0x0001);
        assert_eq!(c.regs.hl(), 0x1000);
        assert!(c.regs.flag(FLAG_H), "H em 16 bits é o vai-um do bit 11");
    }

    #[test]
    fn add_sp_usa_flags_de_8_bits() {
        let mut c = cpu();
        c.regs.sp = 0xFFF8;
        let r = c.add_sp(0x08);
        assert_eq!(r, 0x0000);
        assert!(!c.regs.flag(FLAG_Z), "ADD SP zera Z sempre");
        assert!(c.regs.flag(FLAG_C), "0xF8 + 0x08 estoura 8 bits");
        assert!(c.regs.flag(FLAG_H));
    }

    #[test]
    fn add_sp_com_deslocamento_negativo() {
        let mut c = cpu();
        c.regs.sp = 0x0100;
        let r = c.add_sp(-4);
        assert_eq!(r, 0x00FC);
    }

    #[test]
    fn rotacoes() {
        let mut c = cpu();
        assert_eq!(c.rlc(0b1000_0001), 0b0000_0011);
        assert!(c.regs.flag(FLAG_C));

        assert_eq!(c.rrc(0b1000_0001), 0b1100_0000);
        assert!(c.regs.flag(FLAG_C));

        c.regs.set_flag(FLAG_C, true);
        assert_eq!(c.rl(0b0000_0000), 0b0000_0001, "RL puxa o carry para dentro");

        c.regs.set_flag(FLAG_C, false);
        assert_eq!(c.rl(0b1000_0000), 0b0000_0000);
        assert!(c.regs.flag(FLAG_C), "o bit 7 vira o novo carry");
    }

    #[test]
    fn sra_preserva_o_sinal_srl_nao() {
        let mut c = cpu();
        assert_eq!(c.sra(0b1000_0000), 0b1100_0000, "SRA repete o bit 7");
        assert_eq!(c.srl(0b1000_0000), 0b0100_0000, "SRL entra com zero");
    }

    #[test]
    fn swap_troca_nibbles() {
        let mut c = cpu();
        assert_eq!(c.swap(0xAB), 0xBA);
        assert_eq!(c.swap(0x00), 0x00);
        assert!(c.regs.flag(FLAG_Z));
    }

    #[test]
    fn bit_res_set() {
        let mut c = cpu();
        c.bit(7, 0b1000_0000);
        assert!(!c.regs.flag(FLAG_Z), "o bit está ligado → Z desligada");

        c.bit(0, 0b1000_0000);
        assert!(c.regs.flag(FLAG_Z), "o bit está desligado → Z ligada");

        assert_eq!(Cpu::res(3, 0xFF), 0xF7);
        assert_eq!(Cpu::set(3, 0x00), 0x08);
    }

    #[test]
    fn daa_corrige_soma_decimal() {
        let mut c = cpu();
        // 0x09 + 0x01 = 0x0A, que em BCD deveria ser 0x10.
        c.regs.a = 0x09;
        c.add(0x01);
        assert_eq!(c.regs.a, 0x0A);
        c.daa();
        assert_eq!(c.regs.a, 0x10, "DAA transforma 0x0A em 0x10");
    }

    #[test]
    fn daa_corrige_subtracao_decimal() {
        let mut c = cpu();
        // 0x10 - 0x01 = 0x0F, que em BCD deveria ser 0x09.
        c.regs.a = 0x10;
        c.sub(0x01);
        assert_eq!(c.regs.a, 0x0F);
        c.daa();
        assert_eq!(c.regs.a, 0x09);
    }

    #[test]
    fn cpl_scf_ccf() {
        let mut c = cpu();
        c.regs.a = 0b1010_1010;
        c.cpl();
        assert_eq!(c.regs.a, 0b0101_0101);
        assert!(c.regs.flag(FLAG_N) && c.regs.flag(FLAG_H));

        c.scf();
        assert!(c.regs.flag(FLAG_C));
        c.ccf();
        assert!(!c.regs.flag(FLAG_C));
    }
}
