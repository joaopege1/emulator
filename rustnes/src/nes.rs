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
        self.bus.tick(ciclos);

        // A PPU pediu NMI no começo do vblank: a CPU atende antes da próxima instrução.
        if self.bus.ppu.nmi {
            self.bus.ppu.nmi = false;
            let c = self.cpu.nmi(&mut self.bus);
            self.bus.tick(c);
            ciclos += c;
        }
        ciclos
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
    fn mapper_desconhecido_vira_erro() {
        let mut cart = com_programa(&[]);
        cart.mapper = 99;
        let erro = Nes::novo(cart).err().unwrap();
        assert_eq!(erro, "mapper 99 (desconhecido) ainda não implementado");
    }
}
