use std::path::Path;

pub struct Cartridge {
    rom: Vec<u8>,
    ram: Vec<u8>,
    pub titulo: String,
    pub tipo: u8,
}

impl Cartridge {
    pub fn carregar(caminho: &Path) -> std::io::Result<Self> {
        let rom = std::fs::read(caminho)?;

        if rom.len() < 0x8000 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("ROM pequena demais: {} bytes (mínimo 32768)", rom.len()),
            ));
        }

        let titulo = rom[0x0134..=0x0143]
            .iter()
            .take_while(|&&b| b != 0)
            .map(|&b| b as char)
            .collect::<String>()
            .trim()
            .to_string();

        let tipo = rom[0x0147];

        let tamanho_ram = match rom[0x0149] {
            0x02 => 8 * 1024,
            0x03 => 32 * 1024,
            0x04 => 128 * 1024,
            0x05 => 64 * 1024,
            _ => 0,
        };

        let cart = Self {
            rom,
            ram: vec![0; tamanho_ram],
            titulo,
            tipo,
        };
        cart.relatorio();
        Ok(cart)
    }

    fn relatorio(&self) {
        println!("┌─ Cartucho ────────────────────────");
        println!("│ Título:   {}", self.titulo);
        println!("│ Tipo:     ${:02X} ({})", self.tipo, nome_do_tipo(self.tipo));
        println!("│ ROM:      {} KiB ({} bancos)", self.rom.len() / 1024, self.rom.len() / 0x4000);
        println!("│ RAM:      {} KiB", self.ram.len() / 1024);

        let esperado = self.rom[0x014D];
        let calculado = checksum_cabecalho(&self.rom);
        if esperado == calculado {
            println!("│ Checksum: ${esperado:02X} ✓");
        } else {
            println!("│ Checksum: ${esperado:02X} ✗ (calculei ${calculado:02X})");
        }
        println!("└───────────────────────────────────");
    }

    pub fn read(&self, addr: u16) -> u8 {
        match addr {
            // Banco 0: sempre o começo da ROM.
            0x0000..=0x3FFF => self.rom[addr as usize],
            // Banco chaveável: por enquanto fixo no banco 1 (cap. 17 muda isto).
            0x4000..=0x7FFF => *self.rom.get(addr as usize).unwrap_or(&0xFF),
            // RAM do cartucho.
            0xA000..=0xBFFF => {
                let off = addr as usize - 0xA000;
                *self.ram.get(off).unwrap_or(&0xFF)
            }
            _ => 0xFF,
        }
    }

    pub fn write(&mut self, addr: u16, valor: u8) {
        match addr {
            // Escrever na ROM não grava nada: fala com o MBC. Capítulo 17.
            0x0000..=0x7FFF => {}
            0xA000..=0xBFFF => {
                let off = addr as usize - 0xA000;
                if off < self.ram.len() {
                    self.ram[off] = valor;
                }
            }
            _ => {}
        }
    }
}

/// O algoritmo exato que a boot ROM da DMG usa para validar o cabeçalho.
pub fn checksum_cabecalho(rom: &[u8]) -> u8 {
    let mut soma: u8 = 0;
    for i in 0x0134..=0x014C {
        soma = soma.wrapping_sub(rom[i]).wrapping_sub(1);
    }
    soma
}

fn nome_do_tipo(t: u8) -> &'static str {
    match t {
        0x00 => "ROM only",
        0x01..=0x03 => "MBC1",
        0x05..=0x06 => "MBC2",
        0x0F..=0x13 => "MBC3",
        0x19..=0x1E => "MBC5",
        _ => "desconhecido",
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Monta um cabeçalho mínimo em memória, sem tocar no disco.
    fn rom_falsa() -> Vec<u8> {
        let mut rom = vec![0u8; 0x8000];
        rom[0x0134..0x0139].copy_from_slice(b"TESTE");
        rom[0x0147] = 0x00;
        rom[0x0149] = 0x00;
        rom[0x014D] = checksum_cabecalho(&rom);
        rom
    }

    #[test]
    fn checksum_bate_consigo_mesmo() {
        let rom = rom_falsa();
        assert_eq!(checksum_cabecalho(&rom), rom[0x014D]);
    }

    #[test]
    fn checksum_pega_um_byte_trocado() {
        let mut rom = rom_falsa();
        rom[0x0134] = b'X'; // muda o título sem recalcular
        assert_ne!(checksum_cabecalho(&rom), rom[0x014D]);
    }

    #[test]
    fn titulo_para_no_primeiro_byte_nulo() {
        let rom = rom_falsa();
        let titulo = rom[0x0134..=0x0143]
            .iter()
            .take_while(|&&b| b != 0)
            .map(|&b| b as char)
            .collect::<String>();
        assert_eq!(titulo, "TESTE");
    }
}
