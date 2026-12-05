//! A placa: uma CPU e um barramento, onde estão pendurados todos os outros chips.

use crate::bus::Bus;
use crate::cartucho::Cartucho;
use crate::cpu::{Cpu, opcodes};
use crate::mapper;

pub struct Nes {
    pub cpu: Cpu,
    pub bus: Bus,
    /// Imprime cada instrução antes de executar, no formato do log do nestest.
    pub rastrear: bool,
}

impl Nes {
    /// Encaixa o cartucho e aperta RESET.
    pub fn novo(cart: Cartucho) -> Result<Self, String> {
        let mut bus = Bus::novo(mapper::criar(cart)?);
        let mut cpu = Cpu::nova();
        cpu.reset(&mut bus);
        bus.ciclos_feitos = 0;
        Ok(Self { cpu, bus, rastrear: false })
    }

    /// Uma instrução da CPU; os outros chips andam o mesmo tempo.
    pub fn step(&mut self) -> u32 {
        if self.rastrear {
            println!("{:<48}{}", opcodes::desmontar(&self.bus, self.cpu.pc), self.cpu);
        }
        let mut ciclos = self.cpu.step(&mut self.bus);

        // A DMA de sprites deixa a CPU parada por 513 ciclos (514 se começar
        // num ciclo ímpar), enquanto os outros chips continuam andando.
        if self.bus.dma_pendente {
            self.bus.dma_pendente = false;
            let parada = 513 + (self.cpu.ciclos % 2) as u32;
            self.cpu.ciclos += parada as u64;
            ciclos += parada;
        }
        self.completar(ciclos);

        // A PPU pediu NMI no começo do vblank: a CPU atende antes da próxima instrução.
        if self.bus.ppu.nmi {
            self.bus.ppu.nmi = false;
            let c = self.cpu.nmi(&mut self.bus);
            self.completar(c);
            ciclos += c;
        }

        // A IRQ (do cartucho ou da APU) fica pedindo até o jogo confirmar; a
        // CPU só atende quando a flag I está desligada.
        if self.bus.cartucho.irq() || self.bus.apu.irq() {
            let c = self.cpu.irq(&mut self.bus);
            self.completar(c);
            ciclos += c;
        }
        ciclos
    }

    /// Cada acesso à memória já andou um ciclo (veja `Bus::read`). Aqui andam
    /// os ciclos que sobraram: os internos da CPU, que não tocam no barramento.
    fn completar(&mut self, ciclos: u32) {
        let resto = ciclos.saturating_sub(self.bus.ciclos_feitos);
        self.bus.tick(resto);
        self.bus.ciclos_feitos = 0;
    }

    /// Roda até a PPU fechar um quadro: uns 29 781 ciclos de CPU, 1/60 de segundo.
    pub fn quadro(&mut self) {
        while !self.bus.ppu.quadro_pronto {
            self.step();
        }
        self.bus.ppu.quadro_pronto = false;
    }

    pub fn tela(&self) -> &[u32] {
        &self.bus.ppu.tela
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::cartucho::teste::com_programa;

    #[test]
    fn um_quadro_leva_uns_29781_ciclos() {
        // JMP $8000: um laço infinito de 3 ciclos.
        let mut nes = Nes::novo(com_programa(&[0x4C, 0x00, 0x80])).unwrap();
        nes.quadro();
        let antes = nes.cpu.ciclos;
        nes.quadro();
        let gastos = nes.cpu.ciclos - antes;
        // 341 × 262 / 3 = 29 780,67; cada quadro termina no fim de uma instrução,
        // então a conta varia alguns ciclos para cima ou para baixo.
        assert!((29_778..=29_784).contains(&gastos), "gastou {gastos}");
    }

    #[test]
    fn dma_de_sprites_para_a_cpu() {
        // LDA #$02; STA $4014; JMP $8005
        let mut nes = Nes::novo(com_programa(&[0xA9, 0x02, 0x8D, 0x14, 0x40, 0x4C, 0x05, 0x80]))
            .unwrap();
        nes.bus.write(0x0200, 0x42);
        nes.step();
        let ciclos = nes.step();
        assert!(ciclos == 4 + 513 || ciclos == 4 + 514, "gastou {ciclos}");
        assert_eq!(nes.bus.ppu.oam[0], 0x42);
    }

    #[test]
    fn nmi_chama_a_rotina_do_jogo_a_cada_quadro() {
        // LDA #$80; STA $2000 (liga a NMI); JMP $8005 (laço)
        let mut nes = Nes::novo(com_programa(&[0xA9, 0x80, 0x8D, 0x00, 0x20, 0x4C, 0x05, 0x80]))
            .unwrap();
        // O vetor de NMI deste cartucho é $0000: a rotina fica na RAM.
        for (i, b) in [0xE6, 0x10, 0x40].into_iter().enumerate() {
            nes.bus.write(i as u16, b); // INC $10; RTI
        }
        // Cada quadro termina com a NMI aceita; a rotina roda no quadro seguinte.
        for _ in 0..3 {
            nes.quadro();
        }
        assert_eq!(nes.bus.espiar(0x10), 2);
    }

    #[test]
    fn irq_do_mmc3_chega_na_linha_escolhida() {
        use crate::cartucho::teste::ines;
        let mut b = ines(2, 1, 0x40); // MMC3, 32 KB de PRG
        let fixo = 16 + 3 * 0x2000; //    o último banco de 8 KB fica em $E000
        let mut gravar = |addr: u16, bytes: &[u8]| {
            let i = fixo + (addr - 0xE000) as usize;
            b[i..i + bytes.len()].copy_from_slice(bytes);
        };
        #[rustfmt::skip]
        gravar(0xE000, &[
            0xA9, 0x40, 0x8D, 0x17, 0x40, // LDA #$40; STA $4017  desliga a IRQ da APU
            0xA9, 0x80, 0x8D, 0x00, 0x20, // LDA #$80; STA $2000  liga a NMI
            0xA9, 0x1E, 0x8D, 0x01, 0x20, // LDA #$1E; STA $2001  liga o desenho
            0xA9, 20, 0x8D, 0x00, 0xC0,   // LDA #20;  STA $C000  latch: 20 linhas
            0x58,                         // CLI
            0x4C, 0x15, 0xE0,             // JMP $E015            espera para sempre
        ]);
        gravar(0xE100, &[0x8D, 0x01, 0xC0, 0x8D, 0x01, 0xE0, 0x40]); // NMI: recarrega, liga, RTI
        gravar(0xE080, &[0x8D, 0x00, 0xE0, 0x40]); //                     IRQ: confirma e desliga, RTI
        gravar(0xFFFA, &[0x00, 0xE1, 0x00, 0xE0, 0x80, 0xE0]); //         vetores NMI, RESET, IRQ

        let mut nes = Nes::novo(Cartucho::de_bytes(&b).unwrap()).unwrap();
        let mut linhas = vec![];
        for _ in 0..200_000 {
            nes.step();
            if nes.cpu.pc == 0xE080 {
                linhas.push(nes.bus.ppu.linha);
            }
        }
        // O pré-render recarrega o contador com 20; ele zera ao fim da linha 19.
        assert!(linhas.len() >= 3, "IRQs: {linhas:?}");
        assert!(linhas.iter().all(|&l| l == 19), "IRQs nas linhas {linhas:?}");
    }

    #[test]
    fn inc_na_rom_reseta_o_mmc1() {
        use crate::cartucho::teste::ines;
        let mut b = ines(8, 1, 0x10); // MMC1, 128 KB de PRG
        for banco in 0..8 {
            b[16 + banco * 0x4000] = banco as u8; // primeiro byte de cada banco = número dele
        }
        b[16] = 0xFF; // ...menos o do banco 0, que é o $FF que o INC vai ler
        let ultimo = 16 + 7 * 0x4000; // o último banco fica fixo em $C000
        #[rustfmt::skip]
        let programa = [
            0xA9, 0x00,             // LDA #0
            0x8D, 0x00, 0xE0,       // STA $E000   um bit...
            0x8D, 0x00, 0xE0,       // STA $E000   ...dois bits de lixo no deslocador
            0xEE, 0x00, 0x80,       // INC $8000   lê $FF, grava $FF (reseta) e $00 (ignorada)
            0xA9, 0x05,             // LDA #5      banco 5, um bit por escrita:
            0x8D, 0x00, 0xE0, 0x4A, // STA $E000; LSR
            0x8D, 0x00, 0xE0, 0x4A,
            0x8D, 0x00, 0xE0, 0x4A,
            0x8D, 0x00, 0xE0, 0x4A,
            0x8D, 0x00, 0xE0,
            0x4C, 0x22, 0xC0,       // JMP $C022
        ];
        b[ultimo..ultimo + programa.len()].copy_from_slice(&programa);
        b[ultimo + 0x3FFC] = 0x00; // RESET → $C000
        b[ultimo + 0x3FFD] = 0xC0;

        let mut nes = Nes::novo(Cartucho::de_bytes(&b).unwrap()).unwrap();
        for _ in 0..20 {
            nes.step();
        }
        // Sem o reset, o lixo e o $00 do INC entrariam no registrador e o
        // resultado seria o banco 0 (cujo primeiro byte é o $FF).
        assert_eq!(nes.bus.espiar(0x8000), 5, "o banco 5 tem que estar em $8000");
    }

    #[test]
    fn mapper_desconhecido_vira_erro() {
        let mut cart = com_programa(&[]);
        cart.mapper = 99;
        let erro = Nes::novo(cart).err().unwrap();
        assert_eq!(erro, "mapper 99 (desconhecido) ainda não implementado");
    }
}
