//! O circuito do cartucho. Cada mapper é um arquivo nesta pasta; o resto do
//! emulador só conhece o trait, então um mapper novo não mexe em mais nada.
//!
//! Próximos: mmc1.rs, uxrom.rs, cnrom.rs, mmc3.rs (passo 10). O MMC1 vem
//! primeiro, porque é o que o nosso RPG vai usar (bancos de PRG + save com bateria).

mod nrom;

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
    #[allow(dead_code)] // só o MMC3 usa (passo 10)
    fn irq(&self) -> bool {
        false
    }
}

/// Escolhe o mapper pelo número do cabeçalho. `Box<dyn Mapper>`: o tipo
/// exato só é conhecido quando o arquivo é aberto.
pub fn criar(cart: Cartucho) -> Result<Box<dyn Mapper>, String> {
    match cart.mapper {
        0 => Ok(Box::new(nrom::Nrom::novo(cart))),
        n => Err(format!("mapper {n} ({}) ainda não implementado", cart.nome_mapper())),
    }
}
