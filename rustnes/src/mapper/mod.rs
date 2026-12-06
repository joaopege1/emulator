//! O circuito do cartucho. Cada mapper é um arquivo nesta pasta; o resto do
//! emulador só conhece o trait, então um mapper novo não mexe em mais nada.
//!
//! Quase todo mapper existe pelo mesmo motivo: a CPU só enxerga 32 KB de
//! programa ($8000-$FFFF) e a PPU só 8 KB de desenhos ($0000-$1FFF), mas os
//! jogos querem mais. O mapper divide a ROM em bancos e deixa o jogo escolher
//! quais aparecem nessas janelas, escrevendo em endereços da própria ROM.

mod axrom;
mod camerica;
mod cnrom;
mod discretos;
mod mmc1;
mod mmc3;
mod nrom;
mod uxrom;

use crate::cartucho::{Cartucho, Espelhamento};

pub trait Mapper {
    /// A CPU lendo de $4020-$FFFF: PRG-RAM e PRG-ROM.
    fn cpu_read(&self, addr: u16) -> u8;
    /// Escrever na ROM não grava nada, mas o mapper entende como comando ("troque o banco").
    fn cpu_write(&mut self, addr: u16, val: u8);
    /// A PPU lendo de $0000-$1FFF: as pattern tables.
    fn chr_read(&self, addr: u16) -> u8;
    fn chr_write(&mut self, addr: u16, val: u8);
    fn espelhamento(&self) -> Espelhamento;

    /// Passou um ciclo de CPU. O MMC1 usa isso para notar duas escritas em
    /// ciclos seguidos; os outros ignoram.
    fn ciclo_de_cpu(&mut self) {}
    /// A PPU terminou de buscar uma linha (ponto 260). O MMC3 conta essas
    /// linhas para disparar uma IRQ no meio da tela; os outros ignoram.
    fn linha_da_ppu(&mut self) {}
    /// O cartucho está pedindo uma IRQ à CPU.
    fn irq(&self) -> bool {
        false
    }

    /// A PRG-RAM, se tiver bateria: o save que sobrevive ao desligar o console.
    fn ram_salva(&self) -> Option<&[u8]> {
        None
    }
    fn carregar_ram(&mut self, _dados: &[u8]) {}
}

/// Os mappers que `criar` conhece.
pub const SUPORTADOS: [u8; 10] = [0, 1, 2, 3, 4, 7, 11, 66, 71, 79];

/// Escolhe o mapper pelo número do cabeçalho. `Box<dyn Mapper>`: o tipo
/// exato só é conhecido quando o arquivo é aberto.
pub fn criar(cart: Cartucho) -> Result<Box<dyn Mapper>, String> {
    Ok(match cart.mapper {
        0 => Box::new(nrom::Nrom::novo(cart)),
        1 => Box::new(mmc1::Mmc1::novo(cart)),
        2 => Box::new(uxrom::UxRom::novo(cart)),
        3 => Box::new(cnrom::CnRom::novo(cart)),
        4 => Box::new(mmc3::Mmc3::novo(cart)),
        7 => Box::new(axrom::AxRom::novo(cart)),
        11 => Box::new(discretos::Discreto::novo(cart, discretos::Tipo::ColorDreams)),
        66 => Box::new(discretos::Discreto::novo(cart, discretos::Tipo::GxRom)),
        71 => Box::new(camerica::Camerica::novo(cart)),
        79 => Box::new(discretos::Discreto::novo(cart, discretos::Tipo::Nina)),
        n => return Err(format!("mapper {n} ({}) ainda não implementado", cart.nome_mapper())),
    })
}

/// Posição do byte `desloc` dentro do banco `banco`, para bancos de `tamanho`
/// bytes numa memória de `total` bytes. Um banco que não existe dá a volta:
/// o chip não tem os fios de endereço mais altos, então ele simplesmente os ignora.
fn em_banco(total: usize, banco: usize, tamanho: usize, desloc: usize) -> usize {
    (banco * tamanho + desloc % tamanho) % total
}

/// Os 8 KB de PRG-RAM em $6000-$7FFF, comuns a vários mappers. Com bateria,
/// é onde os jogos guardam o save.
struct PrgRam {
    dados: Vec<u8>,
    bateria: bool,
}

impl PrgRam {
    fn nova(bateria: bool) -> Self {
        Self { dados: vec![0; 0x2000], bateria }
    }

    fn ler(&self, addr: u16) -> u8 {
        self.dados[(addr & 0x1FFF) as usize]
    }

    fn escrever(&mut self, addr: u16, val: u8) {
        self.dados[(addr & 0x1FFF) as usize] = val;
    }

    fn salva(&self) -> Option<&[u8]> {
        self.bateria.then_some(&self.dados[..])
    }

    fn carregar(&mut self, dados: &[u8]) {
        let n = dados.len().min(self.dados.len());
        self.dados[..n].copy_from_slice(&dados[..n]);
    }
}

#[cfg(test)]
mod teste {
    use crate::cartucho::{Cartucho, KB, teste::ines};

    /// Um cartucho em que o primeiro byte de cada banco de 8 KB de PRG e de cada
    /// banco de 1 KB de CHR guarda o número do banco: ler o primeiro byte de
    /// uma janela diz qual banco está nela.
    pub fn numerado(mapper: u8, blocos_prg: u8, blocos_chr: u8) -> Cartucho {
        let mut b = ines(blocos_prg, blocos_chr, (mapper & 0x0F) << 4);
        b[7] = mapper & 0xF0; // o nibble alto do número do mapper
        let tam_prg = blocos_prg as usize * 16 * KB;
        for i in 0..tam_prg / (8 * KB) {
            b[16 + i * 8 * KB] = i as u8;
        }
        for i in 0..blocos_chr as usize * 8 {
            b[16 + tam_prg + i * KB] = i as u8;
        }
        Cartucho::de_bytes(&b).unwrap()
    }
}
