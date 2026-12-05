//! A PPU (2C02): o chip que desenha a tela.
//!
//! Ela tem um barramento próprio, de 16 KB:
//!   $0000-$1FFF  pattern tables (o CHR, no cartucho)
//!   $2000-$2FFF  4 nametables de 1 KB (só existem 2 KB de VRAM: as outras são espelhos)
//!   $3F00-$3F1F  paletas
//! A CPU não enxerga esse espaço: conversa com a PPU por 8 registradores ($2000-$2007).
//!
//! O tempo: 341 pontos por linha, 262 linhas por quadro.
//!   linhas 0-239    visíveis: a imagem é desenhada
//!   linha  240      ociosa
//!   linhas 241-260  vblank: a PPU larga a VRAM e a CPU pode mexer à vontade
//!   linha  261      pré-render: prepara o próximo quadro
//!
//! O desenho aqui é por linha: no ponto 1 de cada linha visível montamos os 256
//! pixels de uma vez (fundo.rs e sprites.rs). O chip faz pixel a pixel, mas para
//! quase todos os jogos o resultado é o mesmo.

mod fundo;
pub mod paleta;
mod sprites;
pub mod tiles;

use crate::cartucho::Espelhamento;
use crate::mapper::Mapper;

pub const LARGURA: usize = 256;
pub const ALTURA: usize = 240;
const PONTOS_POR_LINHA: u16 = 341;
const LINHAS_POR_QUADRO: u16 = 262;
const LINHA_VBLANK: u16 = 241;
const LINHA_PRE_RENDER: u16 = 261;

// PPUCTRL ($2000)
const CTRL_INCREMENTO_32: u8 = 1 << 2; // $2007 anda 32 (uma linha de tiles) em vez de 1
const CTRL_TABELA_SPRITES: u8 = 1 << 3;
const CTRL_TABELA_FUNDO: u8 = 1 << 4;
const CTRL_SPRITES_8X16: u8 = 1 << 5;
const CTRL_NMI: u8 = 1 << 7;
// PPUMASK ($2001)
const MASK_CINZA: u8 = 1 << 0;
const MASK_FUNDO_ESQUERDA: u8 = 1 << 1; // mostrar o fundo nos 8 pixels da esquerda
const MASK_SPRITES_ESQUERDA: u8 = 1 << 2;
const MASK_FUNDO: u8 = 1 << 3;
const MASK_SPRITES: u8 = 1 << 4;
// PPUSTATUS ($2002)
const STATUS_OVERFLOW: u8 = 1 << 5; // mais de 8 sprites numa linha
const STATUS_SPRITE0: u8 = 1 << 6; //  o sprite 0 encostou no fundo
const STATUS_VBLANK: u8 = 1 << 7;

pub struct Ppu {
    /// 4 KB de nametables. O console só tem 2 KB; os raros cartuchos de quatro
    /// telas trazem mais 2 KB, e é mais simples deixar tudo aqui.
    pub vram: [u8; 4096],
    /// 4 paletas de fundo e 4 de sprites, 4 cores cada. Cada byte é um índice em `paleta::CORES`.
    pub paleta: [u8; 32],
    /// 64 sprites × 4 bytes: Y, tile, atributos, X.
    pub oam: [u8; 256],

    ctrl: u8,
    mask: u8,
    status: u8,
    oam_addr: u8,
    /// Os registradores internos (os nomes vêm de "loopy", quem os decifrou):
    /// `v` é o endereço atual na VRAM e, durante o desenho, a posição da rolagem;
    /// `t` guarda o que o jogo escreveu até a hora de copiar para `v`; `x` é a
    /// rolagem fina horizontal (0-7); `w` diz se a próxima escrita em $2005 ou
    /// $2006 é a primeira ou a segunda.
    ///
    /// ```text
    /// v e t:  yyy NN YYYYY XXXXX
    ///         │   │  │     └ coluna do tile (0-31)
    ///         │   │  └ fileira do tile (0-29)
    ///         │   └ qual das 4 nametables
    ///         └ linha dentro do tile (rolagem fina vertical)
    /// ```
    v: u16,
    t: u16,
    x: u8,
    w: bool,
    /// Ler $2007 devolve o valor da leitura anterior: a VRAM é lenta demais.
    buffer: u8,
    /// O último valor escrito em qualquer registrador. Ler um registrador que só
    /// aceita escrita devolve isto (os fios ainda guardam a carga).
    latch: u8,

    pub linha: u16,
    pub ponto: u16,
    quadro_impar: bool,
    /// Em que ponto desta linha o sprite 0 encosta no fundo, se encostar.
    ponto_sprite0: Option<u16>,

    /// Pedido de NMI para a CPU. O `Nes` atende e desliga.
    pub nmi: bool,
    /// Liga no começo do vblank: as 240 linhas visíveis estão prontas.
    pub quadro_pronto: bool,
    /// A imagem que vai para a janela, em 0xRRGGBB. São 256 × 240 × 4 bytes = 240 KB:
    /// grande demais para a pilha, então fica num Vec, no heap.
    pub tela: Vec<u32>,
}

impl Ppu {
    pub fn nova() -> Self {
        Self {
            vram: [0; 4096],
            paleta: [0; 32],
            oam: [0; 256],
            ctrl: 0,
            mask: 0,
            status: 0,
            oam_addr: 0,
            v: 0,
            t: 0,
            x: 0,
            w: false,
            buffer: 0,
            latch: 0,
            linha: 0,
            ponto: 0,
            quadro_impar: false,
            ponto_sprite0: None,
            nmi: false,
            quadro_pronto: false,
            tela: vec![0; LARGURA * ALTURA],
        }
    }

    fn desenho_ligado(&self) -> bool {
        self.mask & (MASK_FUNDO | MASK_SPRITES) != 0
    }

    // ---------- Os registradores, vistos pela CPU ----------

    pub fn ler_registrador(&mut self, reg: u16, cart: &dyn Mapper) -> u8 {
        match reg {
            // PPUSTATUS: ler apaga o vblank e zera o `w`.
            2 => {
                let r = (self.status & 0xE0) | (self.latch & 0x1F);
                self.status &= !STATUS_VBLANK;
                self.w = false;
                r
            }
            // OAMDATA
            4 => self.oam[self.oam_addr as usize],
            // PPUDATA
            7 => {
                let addr = self.v & 0x3FFF;
                let r = if addr >= 0x3F00 {
                    // A paleta fica dentro da PPU e responde na hora; o buffer
                    // recebe a nametable que está "embaixo" dela.
                    self.buffer = self.ler_vram(addr - 0x1000, cart);
                    self.ler_vram(addr, cart) | (self.latch & 0xC0)
                } else {
                    let anterior = self.buffer;
                    self.buffer = self.ler_vram(addr, cart);
                    anterior
                };
                self.avancar_v();
                r
            }
            _ => self.latch,
        }
    }

    pub fn escrever_registrador(&mut self, reg: u16, val: u8, cart: &mut dyn Mapper) {
        self.latch = val;
        let val16 = val as u16;
        match reg {
            // PPUCTRL
            0 => {
                let ligou_nmi = self.ctrl & CTRL_NMI == 0 && val & CTRL_NMI != 0;
                self.ctrl = val;
                self.t = (self.t & !0x0C00) | ((val16 & 0x03) << 10);
                // Ligar a NMI com o vblank em andamento dispara uma na hora.
                if ligou_nmi && self.status & STATUS_VBLANK != 0 {
                    self.nmi = true;
                }
            }
            // PPUMASK
            1 => self.mask = val,
            2 => {}
            // OAMADDR, OAMDATA
            3 => self.oam_addr = val,
            4 => self.escrever_oam(val),
            // PPUSCROLL: primeiro X, depois Y
            5 => {
                if !self.w {
                    self.t = (self.t & !0x001F) | (val16 >> 3);
                    self.x = val & 0x07;
                } else {
                    self.t = (self.t & !0x73E0) | ((val16 & 0xF8) << 2) | ((val16 & 0x07) << 12);
                }
                self.w = !self.w;
            }
            // PPUADDR: primeiro o byte alto, depois o baixo (ao contrário do 6502)
            6 => {
                if !self.w {
                    self.t = (self.t & 0x00FF) | ((val16 & 0x3F) << 8);
                } else {
                    self.t = (self.t & 0xFF00) | val16;
                    self.v = self.t;
                }
                self.w = !self.w;
            }
            // PPUDATA
            _ => {
                self.escrever_vram(self.v & 0x3FFF, val, cart);
                self.avancar_v();
            }
        }
    }

    /// Grava na OAM e avança o endereço. A DMA de $4014 chama isto 256 vezes.
    pub fn escrever_oam(&mut self, val: u8) {
        self.oam[self.oam_addr as usize] = val;
        self.oam_addr = self.oam_addr.wrapping_add(1);
    }

    fn avancar_v(&mut self) {
        let passo = if self.ctrl & CTRL_INCREMENTO_32 != 0 { 32 } else { 1 };
        self.v = self.v.wrapping_add(passo) & 0x7FFF;
    }

    // ---------- O barramento da PPU ----------

    fn ler_vram(&self, addr: u16, cart: &dyn Mapper) -> u8 {
        let addr = addr & 0x3FFF;
        match addr {
            0x0000..=0x1FFF => cart.chr_read(addr),
            0x2000..=0x3EFF => self.vram[indice_nametable(addr, cart.espelhamento())],
            _ => self.paleta[indice_paleta(addr)],
        }
    }

    fn escrever_vram(&mut self, addr: u16, val: u8, cart: &mut dyn Mapper) {
        let addr = addr & 0x3FFF;
        match addr {
            0x0000..=0x1FFF => cart.chr_write(addr, val),
            0x2000..=0x3EFF => self.vram[indice_nametable(addr, cart.espelhamento())] = val,
            _ => self.paleta[indice_paleta(addr)] = val & 0x3F,
        }
    }

    // ---------- O relógio ----------

    /// Um ponto (pixel) da PPU. São três destes por ciclo de CPU.
    /// O cartucho vem como `&mut` porque alguns mappers (o MMC3) contam as linhas.
    pub fn tick(&mut self, cart: &mut dyn Mapper) {
        let visivel = self.linha < ALTURA as u16;
        let pre_render = self.linha == LINHA_PRE_RENDER;

        if visivel && self.ponto == 1 {
            self.desenhar_linha(&*cart);
        }
        if visivel && Some(self.ponto) == self.ponto_sprite0 {
            self.status |= STATUS_SPRITE0;
        }

        // Com o desenho ligado, a PPU move `v` sozinha ao longo do quadro.
        if self.desenho_ligado() && (visivel || pre_render) {
            match self.ponto {
                256 => self.incrementar_y(),
                // Volta à coluna onde a linha começou.
                257 => self.v = (self.v & !0x041F) | (self.t & 0x041F),
                // A PPU passa a buscar os sprites da próxima linha: no chip real,
                // é aqui que o fio A12 sobe e o MMC3 conta mais uma linha.
                260 => cart.linha_da_ppu(),
                // E, antes do quadro, à fileira onde ele começa.
                280 if pre_render => self.v = (self.v & !0x7BE0) | (self.t & 0x7BE0),
                _ => {}
            }
        }

        if self.linha == LINHA_VBLANK && self.ponto == 1 {
            self.status |= STATUS_VBLANK;
            if self.ctrl & CTRL_NMI != 0 {
                self.nmi = true;
            }
            self.quadro_pronto = true;
        }
        if pre_render && self.ponto == 1 {
            self.status &= !(STATUS_VBLANK | STATUS_SPRITE0 | STATUS_OVERFLOW);
        }

        self.avancar_ponto();
    }

    fn avancar_ponto(&mut self) {
        self.ponto += 1;
        // Nos quadros ímpares com desenho ligado, o pré-render perde o último ponto.
        if self.linha == LINHA_PRE_RENDER
            && self.ponto == PONTOS_POR_LINHA - 1
            && self.quadro_impar
            && self.desenho_ligado()
        {
            self.ponto = PONTOS_POR_LINHA;
        }
        if self.ponto == PONTOS_POR_LINHA {
            self.ponto = 0;
            self.linha += 1;
            if self.linha == LINHAS_POR_QUADRO {
                self.linha = 0;
                self.quadro_impar = !self.quadro_impar;
            }
        }
    }

    /// Junta fundo e sprites da linha atual e pinta os 256 pixels na tela.
    fn desenhar_linha(&mut self, cart: &dyn Mapper) {
        self.ponto_sprite0 = None;
        let fundo = self.linha_de_fundo(cart);
        let sprites = self.linha_de_sprites(cart);
        let mascara_cor = if self.mask & MASK_CINZA != 0 { 0x30 } else { 0x3F };
        let inicio = self.linha as usize * LARGURA;

        for x in 0..LARGURA {
            let (valor_fundo, paleta_fundo) = fundo[x];

            // O primeiro sprite opaco ganha, a menos que esteja atrás de um fundo opaco.
            let indice = match sprites[x] {
                Some(s) if valor_fundo == 0 || !s.atras => 0x10 | (s.paleta << 2) | s.valor,
                _ if valor_fundo != 0 => (paleta_fundo << 2) | valor_fundo,
                _ => 0, // nada opaco: a cor de fundo universal, $3F00
            };

            // Sprite 0 hit: um pixel opaco do sprite 0 sobre um pixel opaco do fundo.
            if let Some(s) = sprites[x]
                && s.zero
                && valor_fundo != 0
                && x != 255
                && self.ponto_sprite0.is_none()
            {
                self.ponto_sprite0 = Some(x as u16 + 1);
            }

            let cor = self.paleta[indice_paleta(indice as u16)] & mascara_cor;
            self.tela[inicio + x] = paleta::CORES[cor as usize];
        }
    }
}

/// Qual byte da VRAM responde por um endereço de nametable.
/// O espaço tem 4 telas de 1 KB, mas a VRAM só tem 2: o cartucho escolhe o espelho.
///
/// ```text
///  vertical       horizontal
///  ┌───┬───┐      ┌───┬───┐
///  │ A │ B │      │ A │ A │
///  ├───┼───┤      ├───┼───┤
///  │ A │ B │      │ B │ B │
///  └───┴───┘      └───┴───┘
/// ```
fn indice_nametable(addr: u16, espelhamento: Espelhamento) -> usize {
    let a = (addr as usize - 0x2000) & 0x0FFF; // $3000-$3EFF repete $2000-$2EFF
    let tela = a / 0x400;
    let fisica = match espelhamento {
        Espelhamento::Vertical => tela % 2,
        Espelhamento::Horizontal => tela / 2,
        Espelhamento::QuatroTelas => tela,
        Espelhamento::UmaTelaA => 0,
        Espelhamento::UmaTelaB => 1,
    };
    fisica * 0x400 + a % 0x400
}

/// $3F10, $3F14, $3F18 e $3F1C são espelhos de $3F00, $3F04, $3F08 e $3F0C:
/// a cor 0 de toda paleta de sprite é "transparente", então o chip nem a guarda.
fn indice_paleta(addr: u16) -> usize {
    let i = (addr & 0x1F) as usize;
    if i >= 0x10 && i.is_multiple_of(4) { i - 0x10 } else { i }
}

#[cfg(test)]
pub(super) mod teste {
    use super::*;
    use crate::cartucho::teste::com_programa;
    use crate::mapper;

    /// Cartucho com tiles de teste na tabela 0:
    /// o tile 1 é inteiro da cor 1; o tile 2 só tem o pixel da esquerda, cor 1.
    pub fn cartucho() -> Box<dyn Mapper> {
        let mut cart = com_programa(&[]);
        for y in 0..8 {
            cart.chr[16 + y] = 0xFF;
            cart.chr[32 + y] = 0x80;
        }
        mapper::criar(cart).unwrap()
    }

    /// Escreve na VRAM pelos registradores, como um jogo faria.
    pub fn escrever(ppu: &mut Ppu, cart: &mut dyn Mapper, addr: u16, bytes: &[u8]) {
        ppu.escrever_registrador(6, (addr >> 8) as u8, cart);
        ppu.escrever_registrador(6, addr as u8, cart);
        for &b in bytes {
            ppu.escrever_registrador(7, b, cart);
        }
    }

    /// Ajusta a rolagem e o PPUMASK e roda dois quadros: o primeiro termina de
    /// arrumar `v` no pré-render; a tela fica com o segundo.
    pub fn desenhar(ppu: &mut Ppu, cart: &mut dyn Mapper, mask: u8, rolagem_x: u8) {
        ppu.escrever_registrador(0, 0, cart);
        ppu.escrever_registrador(5, rolagem_x, cart);
        ppu.escrever_registrador(5, 0, cart);
        ppu.escrever_registrador(1, mask, cart);
        for _ in 0..2 {
            while !ppu.quadro_pronto {
                ppu.tick(cart);
            }
            ppu.quadro_pronto = false;
        }
    }

    pub fn pixel(ppu: &Ppu, x: usize, y: usize) -> u32 {
        ppu.tela[y * LARGURA + x]
    }
}

#[cfg(test)]
mod testes {
    use super::teste::*;
    use super::*;

    fn ate(ppu: &mut Ppu, cart: &mut dyn Mapper, linha: u16, ponto: u16) {
        while (ppu.linha, ppu.ponto) != (linha, ponto) {
            ppu.tick(cart);
        }
    }

    #[test]
    fn vblank_liga_na_linha_241_e_a_leitura_apaga() {
        let mut cart = cartucho();
        let mut ppu = Ppu::nova();
        ate(&mut ppu, cart.as_mut(), 241, 1);
        assert_eq!(ppu.ler_registrador(2, cart.as_ref()) & 0x80, 0, "ainda não");
        ppu.tick(cart.as_mut());
        assert!(ppu.quadro_pronto);
        assert_eq!(ppu.ler_registrador(2, cart.as_ref()) & 0x80, 0x80);
        assert_eq!(ppu.ler_registrador(2, cart.as_ref()) & 0x80, 0, "a leitura apagou");
    }

    #[test]
    fn pre_render_apaga_o_vblank() {
        let mut cart = cartucho();
        let mut ppu = Ppu::nova();
        ate(&mut ppu, cart.as_mut(), 261, 2);
        assert_eq!(ppu.status & STATUS_VBLANK, 0);
    }

    #[test]
    fn nmi_so_com_o_bit_7_do_ctrl() {
        let mut cart = cartucho();
        let mut ppu = Ppu::nova();
        ate(&mut ppu, cart.as_mut(), 242, 0);
        assert!(!ppu.nmi);

        let mut ppu = Ppu::nova();
        ppu.escrever_registrador(0, 0x80, cart.as_mut());
        ate(&mut ppu, cart.as_mut(), 242, 0);
        assert!(ppu.nmi);
    }

    #[test]
    fn ligar_a_nmi_durante_o_vblank_dispara_na_hora() {
        let mut cart = cartucho();
        let mut ppu = Ppu::nova();
        ate(&mut ppu, cart.as_mut(), 250, 0);
        ppu.escrever_registrador(0, 0x80, cart.as_mut());
        assert!(ppu.nmi);
    }

    #[test]
    fn um_quadro_tem_341_por_262_pontos() {
        let mut cart = cartucho();
        let mut ppu = Ppu::nova();
        ate(&mut ppu, cart.as_mut(), 241, 1);
        let mut pontos = 0;
        ppu.tick(cart.as_mut());
        ppu.quadro_pronto = false;
        while !ppu.quadro_pronto {
            ppu.tick(cart.as_mut());
            pontos += 1;
        }
        assert_eq!(pontos, 341 * 262);
    }

    #[test]
    fn quadro_impar_com_desenho_e_um_ponto_mais_curto() {
        let mut cart = cartucho();
        let mut ppu = Ppu::nova();
        ppu.escrever_registrador(1, MASK_FUNDO, cart.as_mut());
        ate(&mut ppu, cart.as_mut(), 241, 2);
        let mut pontos = 0;
        for _ in 0..2 {
            ppu.quadro_pronto = false;
            while !ppu.quadro_pronto {
                ppu.tick(cart.as_mut());
                pontos += 1;
            }
        }
        assert_eq!(pontos, 2 * 341 * 262 - 1);
    }

    #[test]
    fn ppudata_le_com_um_byte_de_atraso() {
        let mut cart = cartucho();
        let mut ppu = Ppu::nova();
        escrever(&mut ppu, cart.as_mut(), 0x2000, &[0x11, 0x22]);
        ppu.escrever_registrador(6, 0x20, cart.as_mut());
        ppu.escrever_registrador(6, 0x00, cart.as_mut());
        let _lixo = ppu.ler_registrador(7, cart.as_ref());
        assert_eq!(ppu.ler_registrador(7, cart.as_ref()), 0x11);
        assert_eq!(ppu.ler_registrador(7, cart.as_ref()), 0x22);
    }

    #[test]
    fn incremento_de_32_desce_uma_fileira() {
        let mut cart = cartucho();
        let mut ppu = Ppu::nova();
        ppu.escrever_registrador(0, CTRL_INCREMENTO_32, cart.as_mut());
        escrever(&mut ppu, cart.as_mut(), 0x2000, &[0xAA, 0xBB]);
        assert_eq!(ppu.vram[0], 0xAA);
        assert_eq!(ppu.vram[32], 0xBB);
    }

    #[test]
    fn espelhamento_vertical_e_horizontal() {
        use Espelhamento::*;
        assert_eq!(indice_nametable(0x2000, Vertical), indice_nametable(0x2800, Vertical));
        assert_ne!(indice_nametable(0x2000, Vertical), indice_nametable(0x2400, Vertical));
        assert_eq!(indice_nametable(0x2000, Horizontal), indice_nametable(0x2400, Horizontal));
        assert_ne!(indice_nametable(0x2000, Horizontal), indice_nametable(0x2800, Horizontal));
        assert_eq!(indice_nametable(0x3123, Vertical), indice_nametable(0x2123, Vertical));
    }

    #[test]
    fn paleta_espelha_3f10_e_le_sem_atraso() {
        let mut cart = cartucho();
        let mut ppu = Ppu::nova();
        escrever(&mut ppu, cart.as_mut(), 0x3F10, &[0x2A]);
        assert_eq!(ppu.paleta[0], 0x2A, "$3F10 é $3F00");
        ppu.escrever_registrador(6, 0x3F, cart.as_mut());
        ppu.escrever_registrador(6, 0x00, cart.as_mut());
        assert_eq!(ppu.ler_registrador(7, cart.as_ref()) & 0x3F, 0x2A);
    }

    #[test]
    fn ppuscroll_monta_t_e_x() {
        let mut cart = cartucho();
        let mut ppu = Ppu::nova();
        ppu.escrever_registrador(5, 0x7D, cart.as_mut()); // X = 125: coluna 15, fino 5
        ppu.escrever_registrador(5, 0x5E, cart.as_mut()); // Y = 94: fileira 11, fino 6
        assert_eq!(ppu.t, (6 << 12) | (11 << 5) | 15);
        assert_eq!(ppu.x, 5);
    }

    #[test]
    fn ler_ppustatus_zera_o_w() {
        let mut cart = cartucho();
        let mut ppu = Ppu::nova();
        ppu.escrever_registrador(6, 0x21, cart.as_mut());
        ppu.ler_registrador(2, cart.as_ref());
        ppu.escrever_registrador(6, 0x23, cart.as_mut());
        ppu.escrever_registrador(6, 0x45, cart.as_mut());
        assert_eq!(ppu.v, 0x2345, "a escrita de $21 foi esquecida");
    }
}
