pub const FLAG_Z: u8 = 0b1000_0000; // resultado deu zero
pub const FLAG_N: u8 = 0b0100_0000; // a última operação foi subtração
pub const FLAG_H: u8 = 0b0010_0000; // vai-um do bit 3 para o 4
pub const FLAG_C: u8 = 0b0001_0000; // vai-um do bit 7 para fora

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Registers {
    pub a: u8,
    pub f: u8,
    pub b: u8,
    pub c: u8,
    pub d: u8,
    pub e: u8,
    pub h: u8,
    pub l: u8,
    pub sp: u16,
    pub pc: u16,
}

/// Gera o par getter/setter de dois registradores de 8 bits vistos como um
/// de 16. Os três pares são idênticos, então a macro evita repetir.
macro_rules! par {
    ($get:ident, $set:ident, $hi:ident, $lo:ident) => {
        #[inline]
        pub fn $get(&self) -> u16 {
            ((self.$hi as u16) << 8) | self.$lo as u16
        }
        #[inline]
        pub fn $set(&mut self, v: u16) {
            self.$hi = (v >> 8) as u8;
            self.$lo = v as u8;
        }
    };
}

impl Registers {
    par!(bc, set_bc, b, c);
    par!(de, set_de, d, e);
    par!(hl, set_hl, h, l);

    // AF é escrito à mão: o nibble de baixo de F nunca guarda nada.
    #[inline]
    pub fn af(&self) -> u16 {
        ((self.a as u16) << 8) | self.f as u16
    }

    #[inline]
    pub fn set_af(&mut self, v: u16) {
        self.a = (v >> 8) as u8;
        self.f = (v as u8) & 0xF0; // ← os 4 bits de baixo NÃO existem
    }

    #[inline]
    pub fn flag(&self, f: u8) -> bool {
        self.f & f != 0
    }

    #[inline]
    pub fn set_flag(&mut self, f: u8, ligada: bool) {
        if ligada {
            self.f |= f
        } else {
            self.f &= !f
        }
    }

    /// Liga as quatro flags de uma vez. Mais legível que quatro chamadas
    /// seguidas, e é o padrão de quase toda instrução da ALU.
    #[inline]
    pub fn set_flags(&mut self, z: bool, n: bool, h: bool, c: bool) {
        self.f = (if z { FLAG_Z } else { 0 })
            | (if n { FLAG_N } else { 0 })
            | (if h { FLAG_H } else { 0 })
            | (if c { FLAG_C } else { 0 });
    }

    /// O estado dos registradores logo depois da boot ROM da DMG.
    /// Usar isto é o que nos permite pular a boot ROM.
    pub fn pos_boot() -> Self {
        Self {
            a: 0x01,
            f: 0xB0, // Z ligada, N desligada, H e C ligadas
            b: 0x00,
            c: 0x13,
            d: 0x00,
            e: 0xD8,
            h: 0x01,
            l: 0x4D,
            sp: 0xFFFE,
            pc: 0x0100,
        }
    }
}

impl std::fmt::Display for Registers {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(
            f,
            "A:{:02X} F:{}{}{}{} BC:{:04X} DE:{:04X} HL:{:04X} SP:{:04X} PC:{:04X}",
            self.a,
            if self.flag(FLAG_Z) { 'Z' } else { '-' },
            if self.flag(FLAG_N) { 'N' } else { '-' },
            if self.flag(FLAG_H) { 'H' } else { '-' },
            if self.flag(FLAG_C) { 'C' } else { '-' },
            self.bc(),
            self.de(),
            self.hl(),
            self.sp,
            self.pc
        )
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn pares_juntam_e_separam() {
        let mut r = Registers::default();
        r.set_bc(0x1234);
        assert_eq!(r.b, 0x12);
        assert_eq!(r.c, 0x34);
        assert_eq!(r.bc(), 0x1234);

        r.set_hl(0xC000);
        assert_eq!(r.h, 0xC0);
        assert_eq!(r.l, 0x00);
    }

    #[test]
    fn nibble_baixo_de_f_e_sempre_zero() {
        let mut r = Registers::default();
        r.set_af(0xFFFF);
        assert_eq!(r.af(), 0xFFF0, "os 4 bits de baixo de F não existem");
        assert_eq!(r.f, 0xF0);
    }

    #[test]
    fn flags_ligam_e_desligam_isoladamente() {
        let mut r = Registers::default();
        r.set_flag(FLAG_Z, true);
        assert_eq!(r.f, 0b1000_0000);

        r.set_flag(FLAG_C, true);
        assert_eq!(r.f, 0b1001_0000, "ligar C não pode mexer em Z");

        r.set_flag(FLAG_Z, false);
        assert_eq!(r.f, 0b0001_0000, "desligar Z não pode mexer em C");

        assert!(r.flag(FLAG_C));
        assert!(!r.flag(FLAG_Z));
    }

    #[test]
    fn set_flags_escreve_as_quatro() {
        let mut r = Registers::default();
        r.f = 0xF0;
        r.set_flags(true, false, true, false);
        assert_eq!(r.f, FLAG_Z | FLAG_H);
    }

    #[test]
    fn estado_pos_boot_confere() {
        let r = Registers::pos_boot();
        assert_eq!(r.a, 0x01);
        assert_eq!(r.bc(), 0x0013);
        assert_eq!(r.de(), 0x00D8);
        assert_eq!(r.hl(), 0x014D);
        assert_eq!(r.sp, 0xFFFE);
        assert_eq!(r.pc, 0x0100);
        assert!(r.flag(FLAG_Z) && !r.flag(FLAG_N) && r.flag(FLAG_H) && r.flag(FLAG_C));
    }
}
