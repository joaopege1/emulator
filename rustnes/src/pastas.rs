//! Onde o rustnes guarda as coisas dele: tudo em ~/.rustnes, longe da pasta
//! das ROMs, para não misturar com os arquivos do RetroArch.
//!
//!   ~/.rustnes/config.txt          volume, pasta das ROMs, perfis do controle
//!   ~/.rustnes/saves/<jogo>.sav    a RAM com bateria
//!   ~/.rustnes/saves/<jogo>.tempo  o tempo de jogo
//!   ~/.rustnes/capas/<jogo>.bmp    a tela de título, para o rótulo da fita
//!   ~/.rustnes/ra/                 o que o RetroAchievements sabe das fitas

use std::path::{Path, PathBuf};

pub fn base() -> PathBuf {
    let casa = std::env::var_os("HOME").unwrap_or_else(|| ".".into());
    PathBuf::from(casa).join(".rustnes")
}

pub fn config() -> PathBuf {
    base().join("config.txt")
}

/// O nome da ROM sem a extensão, com outra extensão no lugar.
/// Não dá para usar `with_extension`: em "Dr. Mario", o Rust acharia que a
/// extensão é " Mario" e trocaria o nome para "Dr.sav".
fn arquivo(pasta: &str, rom: &Path, extensao: &str) -> PathBuf {
    let mut nome = rom.file_stem().unwrap_or_default().to_os_string();
    nome.push(extensao);
    base().join(pasta).join(nome)
}

/// O que o RetroAchievements respondeu, guardado para o hub abrir já sabendo.
pub fn ra() -> PathBuf {
    base().join("ra")
}

pub fn save(rom: &Path) -> PathBuf {
    arquivo("saves", rom, ".sav")
}

pub fn tempo(rom: &Path) -> PathBuf {
    arquivo("saves", rom, ".tempo")
}

pub fn capa(rom: &Path) -> PathBuf {
    arquivo("capas", rom, ".bmp")
}

/// Troca "~/" pelo caminho da pasta pessoal.
pub fn expandir(caminho: &str) -> PathBuf {
    match caminho.strip_prefix("~/") {
        Some(resto) => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(resto),
        None => PathBuf::from(caminho),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn nome_com_ponto_nao_perde_pedaco() {
        let s = save(Path::new("/roms/Dr. Mario (USA).nes"));
        assert_eq!(s.file_name().unwrap(), "Dr. Mario (USA).sav");
        assert_eq!(tempo(Path::new("x/Zelda.nes")).file_name().unwrap(), "Zelda.tempo");
    }
}
