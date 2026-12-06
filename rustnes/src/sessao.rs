//! Um jogo aberto: o NES, o save com bateria e o tempo de jogo.

use crate::cartucho::Cartucho;
use crate::nes::Nes;
use crate::pastas;
use crate::tempo::TempoDeJogo;
use std::error::Error;
use std::path::{Path, PathBuf};

/// Grava o save e o tempo a cada 30 segundos de jogo, não só ao sair: se o
/// emulador for fechado de qualquer jeito, perde-se no máximo meio minuto.
const SALVAR_A_CADA: u32 = 60 * 30;

pub struct Sessao {
    pub nes: Nes,
    pub rom: PathBuf,
    pub nome: String,
    pub tempo: TempoDeJogo,
    save: Option<PathBuf>,
    quadros_desde_salvar: u32,
}

impl Sessao {
    pub fn abrir(rom: &Path) -> Result<Self, Box<dyn Error>> {
        let nes = Self::ligar(rom)?;
        let save = nes.bus.cartucho.ram_salva().is_some().then(|| pastas::save(rom));
        Ok(Self {
            nes,
            rom: rom.to_path_buf(),
            nome: nome_do_jogo(rom),
            tempo: TempoDeJogo::carregar(&pastas::tempo(rom)),
            save,
            quadros_desde_salvar: 0,
        })
    }

    /// Encaixa o cartucho, devolve a RAM com bateria e aperta RESET.
    fn ligar(rom: &Path) -> Result<Nes, Box<dyn Error>> {
        let mut nes = Nes::novo(Cartucho::abrir(rom)?)?;
        if nes.bus.cartucho.ram_salva().is_some()
            && let Ok(dados) = std::fs::read(pastas::save(rom))
        {
            nes.bus.cartucho.carregar_ram(&dados);
        }
        Ok(nes)
    }

    pub fn quadro(&mut self, jogador1: u8, jogador2: u8) {
        self.nes.bus.controle1.botoes = jogador1;
        self.nes.bus.controle2.botoes = jogador2;
        self.nes.quadro();
        self.tempo.quadro();
        self.quadros_desde_salvar += 1;
        if self.quadros_desde_salvar >= SALVAR_A_CADA
            && let Err(e) = self.salvar()
        {
            eprintln!("não consegui salvar: {e}");
        }
    }

    pub fn salvar(&mut self) -> std::io::Result<()> {
        self.quadros_desde_salvar = 0;
        self.tempo.salvar()?;
        if let Some(arquivo) = &self.save
            && let Some(ram) = self.nes.bus.cartucho.ram_salva()
        {
            if let Some(pasta) = arquivo.parent() {
                std::fs::create_dir_all(pasta)?;
            }
            std::fs::write(arquivo, ram)?;
        }
        Ok(())
    }

    /// O botão RESET do console: a RAM com bateria sobrevive, o tempo continua.
    pub fn reiniciar(&mut self) -> Result<(), Box<dyn Error>> {
        self.salvar()?;
        self.nes = Self::ligar(&self.rom)?;
        Ok(())
    }
}

/// O nome para mostrar: "Legend of Zelda, The (USA) (Rev A).nes" vira
/// "The Legend of Zelda". Tira as etiquetas entre parênteses e colchetes.
pub fn nome_do_jogo(rom: &Path) -> String {
    let arquivo = rom.file_stem().unwrap_or_default().to_string_lossy();
    let fim = [" (", " ["].iter().filter_map(|m| arquivo.find(m)).min().unwrap_or(arquivo.len());
    let nome = arquivo[..fim].trim();
    // "Legend of Zelda, The - Algo" → "The Legend of Zelda - Algo"
    let (principal, resto) = match nome.find(" - ") {
        Some(i) => (&nome[..i], &nome[i..]),
        None => (nome, ""),
    };
    match principal.strip_suffix(", The") {
        Some(sem) => format!("The {sem}{resto}"),
        None => nome.to_string(),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn nomes_limpos() {
        let n = |s: &str| nome_do_jogo(Path::new(s));
        assert_eq!(n("/x/Legend of Zelda, The (USA) (Rev A).nes"), "The Legend of Zelda");
        assert_eq!(n("Mega Man 2 (USA).nes"), "Mega Man 2");
        assert_eq!(n("Adventures of Lolo 2 (USA) [!].nes"), "Adventures of Lolo 2");
        assert_eq!(
            n("Addams Family, The - Pugsley's Scavenger Hunt (USA).nes"),
            "The Addams Family - Pugsley's Scavenger Hunt"
        );
        assert_eq!(n("MOTORCv1.NES"), "MOTORCv1");
    }
}
