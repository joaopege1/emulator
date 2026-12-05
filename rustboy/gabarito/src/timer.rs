use crate::bus::IRQ_TIMER;

/// O contador interno de 16 bits. O DIV que o jogo lê são os 8 bits de cima.
pub struct Timer {
    contador: u16, // o "DIV completo"
    tima: u8,      // 0xFF05
    tma: u8,       // 0xFF06
    tac: u8,       // 0xFF07
    /// TIMA estourou e está no limbo de 4 ciclos antes de recarregar.
    recarga_pendente: u8,
}

impl Timer {
    pub fn novo() -> Self {
        Self {
            // O valor em que a boot ROM deixa o contador.
            contador: 0xABCC,
            tima: 0,
            tma: 0,
            tac: 0xF8,
            recarga_pendente: 0,
        }
    }

    pub fn read(&self, addr: u16) -> u8 {
        match addr {
            0xFF04 => (self.contador >> 8) as u8, // DIV = byte alto do contador
            0xFF05 => self.tima,
            0xFF06 => self.tma,
            0xFF07 => self.tac | 0xF8, // os bits 3-7 não existem, leem 1
            _ => 0xFF,
        }
    }

    pub fn write(&mut self, addr: u16, v: u8) {
        match addr {
            0xFF04 => {
                // Escrever QUALQUER coisa em DIV zera o contador INTEIRO.
                let antes = self.contador;
                self.contador = 0;
                // Se o bit vigiado caiu de 1 para 0, o TIMA incrementa.
                if self.bit_vigiado(antes) {
                    self.incrementar_tima();
                }
            }
            0xFF05 => {
                self.tima = v;
                self.recarga_pendente = 0; // escrever cancela a recarga
            }
            0xFF06 => self.tma = v,
            0xFF07 => {
                let antes = self.bit_vigiado(self.contador);
                self.tac = v & 0x07;
                // Mudar o TAC pode fazer o bit vigiado cair — e isso conta.
                let depois = self.bit_vigiado(self.contador);
                if antes && !depois {
                    self.incrementar_tima();
                }
            }
            _ => {}
        }
    }

    pub fn step(&mut self, ciclos: u32, iflag: &mut u8) {
        for _ in 0..ciclos {
            // A recarga do TIMA acontece 4 ciclos depois do estouro.
            if self.recarga_pendente > 0 {
                self.recarga_pendente -= 1;
                if self.recarga_pendente == 0 {
                    self.tima = self.tma;
                    *iflag |= IRQ_TIMER;
                }
            }

            let antes = self.bit_vigiado(self.contador);
            self.contador = self.contador.wrapping_add(1);
            let depois = self.bit_vigiado(self.contador);

            // O TIMA incrementa na BORDA DE DESCIDA do bit vigiado.
            if antes && !depois {
                self.incrementar_tima();
            }
        }
    }

    /// O bit do contador que o TAC manda vigiar, já combinado com o
    /// bit de habilitação. É a chave do funcionamento inteiro.
    fn bit_vigiado(&self, contador: u16) -> bool {
        if self.tac & 0x04 == 0 {
            return false; // timer desligado
        }
        let bit = match self.tac & 0x03 {
            0 => 9, // 4096 Hz   — a cada 1024 ciclos
            1 => 3, // 262144 Hz — a cada 16
            2 => 5, // 65536 Hz  — a cada 64
            _ => 7, // 16384 Hz  — a cada 256
        };
        contador & (1 << bit) != 0
    }

    fn incrementar_tima(&mut self) {
        let (r, estourou) = self.tima.overflowing_add(1);
        self.tima = r;
        if estourou {
            // NÃO recarrega agora: fica 4 ciclos em zero antes.
            self.recarga_pendente = 4;
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn timer_ligado(tac: u8) -> Timer {
        let mut t = Timer::novo();
        t.contador = 0;
        t.write(0xFF07, 0x04 | tac);
        t
    }

    fn avancar(t: &mut Timer, ciclos: u32) -> u8 {
        let mut iflag = 0;
        t.step(ciclos, &mut iflag);
        iflag
    }

    #[test]
    fn div_conta_a_cada_256_ciclos() {
        let mut t = Timer::novo();
        t.contador = 0;
        assert_eq!(t.read(0xFF04), 0);
        avancar(&mut t, 255);
        assert_eq!(t.read(0xFF04), 0, "ainda não virou");
        avancar(&mut t, 1);
        assert_eq!(t.read(0xFF04), 1, "256 ciclos = 1 no DIV");
    }

    #[test]
    fn escrever_em_div_zera() {
        let mut t = Timer::novo();
        avancar(&mut t, 1000);
        assert_ne!(t.read(0xFF04), 0);
        t.write(0xFF04, 0xFF); // o valor é ignorado
        assert_eq!(t.read(0xFF04), 0);
    }

    #[test]
    fn tima_desligado_nao_conta() {
        let mut t = Timer::novo();
        t.contador = 0;
        t.write(0xFF07, 0x00); // bit 2 desligado
        avancar(&mut t, 10_000);
        assert_eq!(t.read(0xFF05), 0);
    }

    #[test]
    fn as_quatro_frequencias() {
        // (bits do TAC, ciclos por incremento do TIMA)
        for (tac, periodo) in [(0u8, 1024u32), (1, 16), (2, 64), (3, 256)] {
            let mut t = timer_ligado(tac);
            avancar(&mut t, periodo - 1);
            assert_eq!(t.read(0xFF05), 0, "TAC={tac}: cedo demais");
            avancar(&mut t, 1);
            assert_eq!(t.read(0xFF05), 1, "TAC={tac}: deveria ter contado");
        }
    }

    #[test]
    fn estouro_recarrega_com_tma_e_pede_interrupcao() {
        let mut t = timer_ligado(1); // a cada 16 ciclos
        t.write(0xFF06, 0xAB); // TMA
        t.write(0xFF05, 0xFF); // TIMA a um passo de estourar

        let iflag = avancar(&mut t, 16);
        assert_eq!(t.read(0xFF05), 0x00, "fica em zero durante o limbo");
        assert_eq!(iflag, 0, "a interrupção ainda não veio");

        let iflag = avancar(&mut t, 4);
        assert_eq!(t.read(0xFF05), 0xAB, "recarregou com o TMA");
        assert_eq!(iflag, IRQ_TIMER, "e pediu a interrupção");
    }

    #[test]
    fn tac_le_os_bits_de_cima_ligados() {
        let mut t = Timer::novo();
        t.write(0xFF07, 0x00);
        assert_eq!(t.read(0xFF07), 0xF8);
    }

    #[test]
    fn zerar_div_pode_incrementar_o_tima() {
        // A esquisitice: se o bit vigiado está em 1 e o DIV é zerado,
        // a queda para 0 conta como uma borda de descida.
        let mut t = timer_ligado(3); // vigia o bit 7
        t.contador = 0x0080; // bit 7 ligado
        assert_eq!(t.read(0xFF05), 0);
        t.write(0xFF04, 0);
        assert_eq!(t.read(0xFF05), 1, "zerar o DIV incrementou o TIMA");
    }
}
