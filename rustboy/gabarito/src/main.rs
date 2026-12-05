mod apu;
mod bus;
mod cartridge;
mod cpu;
mod joypad;
mod ppu;
mod timer;

use bus::Bus;
use cartridge::Cartridge;
use cpu::Cpu;
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let caminho = args.next().ok_or("uso: cargo run -- <rom.gb> [--rastrear]")?;
    let rastrear = args.any(|a| a == "--rastrear");

    let cart = Cartridge::carregar(Path::new(&caminho))?;
    let mut bus = Bus::novo(cart);
    let mut cpu = Cpu::nova();
    cpu.rastrear = rastrear;

    println!();
    let mut ciclos_totais: u64 = 0;
    let mut instrucoes: u64 = 0;

    while !cpu.halted && instrucoes < 1_000_000 {
        let c = cpu.step(&mut bus);
        bus.tick(c);
        ciclos_totais += c as u64;
        instrucoes += 1;
    }

    println!();
    println!("┌─ Parou ───────────────────────────");
    println!("│ {}", cpu.regs);
    println!("│ instruções: {instrucoes}");
    println!("│ ciclos:     {ciclos_totais}");
    println!("│ halted:     {}", cpu.halted);
    println!("└───────────────────────────────────");

    if !bus.serial.is_empty() {
        println!("Porta serial: {}", bus.serial);
    }

    Ok(())
}
