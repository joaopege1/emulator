//! Passo 9: a APU, o som. Cinco canais, um contador de quadros que avança
//! envelopes e durações, e um mixer.
//!
//!   $4000-$4007  pulsos 1 e 2         $4015  liga canais / status
//!   $4008-$400B  triângulo            $4017  modo do contador de quadros
//!   $400C-$400F  ruído
//!   $4010-$4013  DMC
//!
//! A APU anda no ritmo da CPU (1,79 MHz). Para virar som, a cada tantos ciclos
//! tiramos a média da saída e guardamos uma amostra (48 mil por segundo, por
//! exemplo); o main.rs manda essas amostras para a placa de som.

mod dmc;
mod pulso;
mod ruido;
mod triangulo;
mod unidades;

use crate::mapper::Mapper;
use dmc::Dmc;
use pulso::Pulso;
use ruido::Ruido;
use triangulo::Triangulo;

/// Ciclos de CPU por segundo (NTSC).
const CPU_HZ: f64 = 1_789_773.0;

pub struct Apu {
    pulso1: Pulso,
    pulso2: Pulso,
    triangulo: Triangulo,
    ruido: Ruido,
    dmc: Dmc,

    ciclo: u64,
    ciclo_do_quadro: u32,
    modo_5_passos: bool,
    irq_inibida: bool,
    irq_quadro: bool,

    /// Amostras por segundo. Zero: não gera som (sem janela, nos testes).
    pub taxa: f64,
    /// As amostras prontas; quem toca esvazia.
    pub amostras: Vec<f32>,
    soma: f32,
    somados: u32,
    fracao: f64,
    filtro_entrada: f32,
    filtro_saida: f32,

    tabela_pulsos: [f32; 31],
    tabela_tnd: [f32; 203],
}

impl Apu {
    pub fn nova() -> Self {
        // O mixer do NES não soma os canais em linha reta: são resistores, e o
        // resultado satura. Estas tabelas são a aproximação usual do circuito.
        let tabela_pulsos =
            std::array::from_fn(|n| if n == 0 { 0.0 } else { 95.52 / (8128.0 / n as f32 + 100.0) });
        let tabela_tnd =
            std::array::from_fn(|n| if n == 0 { 0.0 } else { 163.67 / (24329.0 / n as f32 + 100.0) });
        Self {
            pulso1: Pulso::novo(true),
            pulso2: Pulso::novo(false),
            triangulo: Triangulo::default(),
            ruido: Ruido::novo(),
            dmc: Dmc::novo(),
            ciclo: 0,
            ciclo_do_quadro: 0,
            modo_5_passos: false,
            irq_inibida: false,
            irq_quadro: false,
            taxa: 0.0,
            amostras: Vec::new(),
            soma: 0.0,
            somados: 0,
            fracao: 0.0,
            filtro_entrada: 0.0,
            filtro_saida: 0.0,
            tabela_pulsos,
            tabela_tnd,
        }
    }

    /// Só $4015 é legível: quem está tocando e quem pediu IRQ. Ler apaga a IRQ do quadro.
    pub fn ler(&mut self, addr: u16) -> u8 {
        if addr != 0x4015 {
            return 0;
        }
        let r = self.pulso1.duracao.tocando() as u8
            | (self.pulso2.duracao.tocando() as u8) << 1
            | (self.triangulo.duracao.tocando() as u8) << 2
            | (self.ruido.duracao.tocando() as u8) << 3
            | ((self.dmc.restantes > 0) as u8) << 4
            | (self.irq_quadro as u8) << 6
            | (self.dmc.irq as u8) << 7;
        self.irq_quadro = false;
        r
    }

    pub fn escrever(&mut self, addr: u16, val: u8) {
        let reg = addr & 0x03;
        match addr {
            0x4000..=0x4003 => self.pulso1.escrever(reg, val),
            0x4004..=0x4007 => self.pulso2.escrever(reg, val),
            0x4008..=0x400B => self.triangulo.escrever(reg, val),
            0x400C..=0x400F => self.ruido.escrever(reg, val),
            0x4010..=0x4013 => self.dmc.escrever(reg, val),
            0x4015 => {
                self.pulso1.duracao.ligar(val & 0x01 != 0);
                self.pulso2.duracao.ligar(val & 0x02 != 0);
                self.triangulo.duracao.ligar(val & 0x04 != 0);
                self.ruido.duracao.ligar(val & 0x08 != 0);
                self.dmc.ligar(val & 0x10 != 0);
                self.dmc.irq = false;
            }
            0x4017 => {
                self.modo_5_passos = val & 0x80 != 0;
                self.irq_inibida = val & 0x40 != 0;
                if self.irq_inibida {
                    self.irq_quadro = false;
                }
                self.ciclo_do_quadro = 0;
                // No modo de 5 passos, a escrita já dá um passo completo na hora.
                if self.modo_5_passos {
                    self.quarto_de_quadro();
                    self.meio_quadro();
                }
            }
            _ => {}
        }
    }

    /// A APU pede IRQ pelo contador de quadros ou pelo fim de uma amostra do DMC.
    pub fn irq(&self) -> bool {
        self.irq_quadro || self.dmc.irq
    }

    /// Um ciclo de CPU. O DMC recebe o cartucho porque lê as amostras dele.
    pub fn tick(&mut self, cart: &dyn Mapper) {
        self.triangulo.tick();
        self.ruido.tick();
        self.dmc.tick(cart);
        if self.ciclo & 1 == 1 {
            self.pulso1.tick();
            self.pulso2.tick();
        }
        self.ciclo += 1;
        self.contador_de_quadros();
        if self.taxa > 0.0 {
            self.amostrar();
        }
    }

    /// O relógio de ~240 Hz da APU: quartos de quadro avançam envelopes e o
    /// contador linear do triângulo; meios quadros, durações e sweeps.
    fn contador_de_quadros(&mut self) {
        self.ciclo_do_quadro += 1;
        match (self.modo_5_passos, self.ciclo_do_quadro) {
            (_, 7457) | (_, 22371) => self.quarto_de_quadro(),
            (_, 14913) => {
                self.quarto_de_quadro();
                self.meio_quadro();
            }
            (false, 29829) => {
                self.quarto_de_quadro();
                self.meio_quadro();
                if !self.irq_inibida {
                    self.irq_quadro = true;
                }
            }
            (false, 29830) | (true, 37282) => self.ciclo_do_quadro = 0,
            (true, 37281) => {
                self.quarto_de_quadro();
                self.meio_quadro();
            }
            _ => {}
        }
    }

    fn quarto_de_quadro(&mut self) {
        self.pulso1.quarto_de_quadro();
        self.pulso2.quarto_de_quadro();
        self.triangulo.quarto_de_quadro();
        self.ruido.quarto_de_quadro();
    }

    fn meio_quadro(&mut self) {
        self.pulso1.meio_quadro();
        self.pulso2.meio_quadro();
        self.triangulo.meio_quadro();
        self.ruido.meio_quadro();
    }

    /// A saída do mixer, de 0 a quase 1.
    fn mixer(&self) -> f32 {
        let pulsos = self.pulso1.saida() + self.pulso2.saida();
        let tnd = 3 * self.triangulo.saida() as usize
            + 2 * self.ruido.saida() as usize
            + self.dmc.nivel as usize;
        self.tabela_pulsos[pulsos as usize] + self.tabela_tnd[tnd]
    }

    /// Acumula a saída de cada ciclo e, quando dá o tempo de uma amostra,
    /// guarda a média: é um filtro passa-baixa simples, que tira os agudos
    /// que a placa de som não conseguiria tocar.
    fn amostrar(&mut self) {
        self.soma += self.mixer();
        self.somados += 1;
        self.fracao += self.taxa / CPU_HZ;
        if self.fracao < 1.0 {
            return;
        }
        self.fracao -= 1.0;
        let media = self.soma / self.somados as f32;
        self.soma = 0.0;
        self.somados = 0;

        // Passa-alta de um polo (~40 Hz), como o capacitor na saída do console:
        // tira o nível contínuo e deixa a onda oscilando em volta de zero.
        let saida = media - self.filtro_entrada + 0.995 * self.filtro_saida;
        self.filtro_entrada = media;
        self.filtro_saida = saida;
        self.amostras.push(saida);
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::cartucho::teste::com_programa;
    use crate::mapper;

    fn ciclos(apu: &mut Apu, cart: &dyn Mapper, n: u32) {
        for _ in 0..n {
            apu.tick(cart);
        }
    }

    #[test]
    fn status_mostra_quem_esta_tocando() {
        let mut apu = Apu::nova();
        apu.escrever(0x4015, 0x01); // liga o pulso 1
        apu.escrever(0x4003, 0x08); // duração índice 1 = 254
        apu.escrever(0x400F, 0x08); // o ruído está desligado: ignora
        assert_eq!(apu.ler(0x4015) & 0x0F, 0x01);
        apu.escrever(0x4015, 0x00);
        assert_eq!(apu.ler(0x4015) & 0x0F, 0x00, "desligar zera a duração");
    }

    #[test]
    fn duracao_acaba_nos_meios_quadros() {
        let cart = mapper::criar(com_programa(&[])).unwrap();
        let mut apu = Apu::nova();
        apu.escrever(0x4015, 0x01);
        apu.escrever(0x4003, 0x18); // índice 3 = 2 meios quadros
        ciclos(&mut apu, cart.as_ref(), 14913);
        assert_eq!(apu.ler(0x4015) & 1, 1, "um meio quadro: falta um");
        ciclos(&mut apu, cart.as_ref(), 29829 - 14913);
        assert_eq!(apu.ler(0x4015) & 1, 0);
    }

    #[test]
    fn irq_do_quadro_e_como_desligar() {
        let cart = mapper::criar(com_programa(&[])).unwrap();
        let mut apu = Apu::nova();
        ciclos(&mut apu, cart.as_ref(), 29829);
        assert!(apu.irq());
        assert_eq!(apu.ler(0x4015) & 0x40, 0x40);
        assert!(!apu.irq(), "ler $4015 confirma");

        apu.escrever(0x4017, 0x40); // inibe
        ciclos(&mut apu, cart.as_ref(), 40000);
        assert!(!apu.irq());
    }

    #[test]
    fn pulso_agudo_demais_fica_mudo() {
        let mut apu = Apu::nova();
        apu.escrever(0x4015, 0x01);
        apu.escrever(0x4000, 0xBF); // 50%, volume constante 15
        apu.escrever(0x4002, 0x05); // período 5 < 8
        apu.escrever(0x4003, 0x08);
        let cart = mapper::criar(com_programa(&[])).unwrap();
        for _ in 0..100 {
            apu.tick(cart.as_ref());
            assert_eq!(apu.pulso1.saida(), 0);
        }
    }

    #[test]
    fn pulso_alterna_entre_zero_e_o_volume() {
        let cart = mapper::criar(com_programa(&[])).unwrap();
        let mut apu = Apu::nova();
        apu.escrever(0x4015, 0x01);
        apu.escrever(0x4000, 0xBF);
        apu.escrever(0x4002, 0x40);
        apu.escrever(0x4003, 0x08);
        let mut vistos = std::collections::BTreeSet::new();
        for _ in 0..3000 {
            apu.tick(cart.as_ref());
            vistos.insert(apu.pulso1.saida());
        }
        assert_eq!(vistos.into_iter().collect::<Vec<_>>(), vec![0, 15]);
    }

    /// Conta quantas vezes por segundo (emulado) a saída do canal sobe ao máximo.
    /// Antes, aquece 10 mil ciclos: o triângulo só anda depois que o contador
    /// linear é carregado, no primeiro quarto de quadro (ciclo 7457).
    fn frequencia(apu: &mut Apu, saida: fn(&Apu) -> u8, topo: u8) -> u32 {
        let cart = mapper::criar(com_programa(&[])).unwrap();
        ciclos(apu, cart.as_ref(), 10_000);
        let mut anterior = saida(apu);
        let mut subidas = 0;
        for _ in 0..CPU_HZ as u32 {
            apu.tick(cart.as_ref());
            let agora = saida(apu);
            if agora == topo && anterior != topo {
                subidas += 1;
            }
            anterior = agora;
        }
        subidas
    }

    #[test]
    fn pulso_afinado_em_la_440() {
        // f = CPU / (16 × (período + 1)): com período 253, 1789773 / 4064 = 440,4 Hz.
        let mut apu = Apu::nova();
        apu.escrever(0x4017, 0x40);
        apu.escrever(0x4015, 0x01);
        apu.escrever(0x4000, 0xBF); // 50%, duração parada, volume constante 15
        apu.escrever(0x4002, 253);
        apu.escrever(0x4003, 0x08);
        let f = frequencia(&mut apu, |a| a.pulso1.saida(), 15);
        assert!((439..=441).contains(&f), "{f} Hz");
    }

    #[test]
    fn triangulo_afinado_em_la_440() {
        // f = CPU / (32 × (período + 1)): com período 126, 1789773 / 4064 = 440,4 Hz.
        let mut apu = Apu::nova();
        apu.escrever(0x4017, 0x40);
        apu.escrever(0x4015, 0x04);
        apu.escrever(0x4008, 0xFF); // controle ligado: toca sem parar
        apu.escrever(0x400A, 126);
        apu.escrever(0x400B, 0x08);
        let f = frequencia(&mut apu, |a| a.triangulo.saida(), 15);
        assert!((439..=441).contains(&f), "{f} Hz");
    }

    #[test]
    fn dmc_le_a_amostra_do_cartucho_e_pede_irq_no_fim() {
        let mut cart = com_programa(&[]);
        cart.prg[0x4000] = 0xFF; // $C000: oito bits 1, o nível sobe
        let cart = mapper::criar(cart).unwrap();
        let mut apu = Apu::nova();
        apu.escrever(0x4010, 0x8F); // IRQ ligada, mais rápido
        apu.escrever(0x4012, 0x00); // $C000
        apu.escrever(0x4013, 0x00); // 1 byte
        apu.escrever(0x4015, 0x10);
        ciclos(&mut apu, cart.as_ref(), 2);
        assert!(apu.irq(), "buscou o único byte");
        ciclos(&mut apu, cart.as_ref(), 54 * 20);
        assert_eq!(apu.dmc.nivel, 16, "8 bits 1: subiu 2 por bit");
    }

    #[test]
    fn canais_calados_nao_mudam_a_saida() {
        // O triângulo parado segura o degrau em que está (15, ao ligar): a saída
        // fica num nível constante, que o filtro passa-alta tira.
        let cart = mapper::criar(com_programa(&[])).unwrap();
        let mut apu = Apu::nova();
        let antes = apu.mixer();
        for _ in 0..10_000 {
            apu.tick(cart.as_ref());
            assert_eq!(apu.mixer(), antes);
        }
    }

    #[test]
    fn amostras_saem_na_taxa_pedida() {
        let cart = mapper::criar(com_programa(&[])).unwrap();
        let mut apu = Apu::nova();
        apu.taxa = 48_000.0;
        ciclos(&mut apu, cart.as_ref(), CPU_HZ as u32 / 10);
        assert!((4799..=4801).contains(&apu.amostras.len()), "{}", apu.amostras.len());
    }
}
