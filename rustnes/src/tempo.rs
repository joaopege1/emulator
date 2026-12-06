//! O tempo de jogo de cada jogo, mostrado na barra do topo e guardado junto
//! do save. Começa em zero no primeiro jogo e continua de onde parou sempre
//! que o jogo volta. Quando o jogo é zerado, o relógio para e fica na tela.
//!
//! Conta quadros emulados, não segundos do relógio: pausado, no menu ou no
//! hub, nenhum quadro roda e o tempo não anda.

use std::path::{Path, PathBuf};

/// Quadros por segundo de um NES NTSC.
const QUADROS_POR_SEGUNDO: f64 = 60.0988;

pub struct TempoDeJogo {
    pub quadros: u64,
    pub zerado: bool,
    arquivo: PathBuf,
}

impl TempoDeJogo {
    /// Lê o arquivo de tempo; se não existir, começa do zero.
    pub fn carregar(arquivo: &Path) -> Self {
        let mut t = Self { quadros: 0, zerado: false, arquivo: arquivo.to_path_buf() };
        if let Ok(texto) = std::fs::read_to_string(arquivo) {
            for linha in texto.lines() {
                match linha.split_once('=') {
                    Some(("quadros", v)) => t.quadros = v.trim().parse().unwrap_or(0),
                    Some(("zerado", v)) => t.zerado = v.trim() == "sim",
                    _ => {}
                }
            }
        }
        t
    }

    pub fn salvar(&self) -> std::io::Result<()> {
        if let Some(pasta) = self.arquivo.parent() {
            std::fs::create_dir_all(pasta)?;
        }
        let zerado = if self.zerado { "sim" } else { "não" };
        std::fs::write(&self.arquivo, format!("quadros={}\nzerado={zerado}\n", self.quadros))
    }

    /// Mais um quadro jogado (a não ser que o jogo já tenha sido zerado).
    pub fn quadro(&mut self) {
        if !self.zerado {
            self.quadros += 1;
        }
    }

    pub fn segundos(&self) -> u64 {
        (self.quadros as f64 / QUADROS_POR_SEGUNDO) as u64
    }

    /// "01:23:45". Passando de 99 horas, as horas crescem: "123:04:05".
    pub fn texto(&self) -> String {
        formatar(self.segundos())
    }
}

pub fn formatar(segundos: u64) -> String {
    format!("{:02}:{:02}:{:02}", segundos / 3600, segundos / 60 % 60, segundos % 60)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn formata_horas_minutos_segundos() {
        assert_eq!(formatar(0), "00:00:00");
        assert_eq!(formatar(3725), "01:02:05");
        assert_eq!(formatar(123 * 3600 + 4 * 60 + 5), "123:04:05");
    }

    #[test]
    fn sessenta_quadros_e_quase_um_segundo() {
        let mut t = TempoDeJogo::carregar(Path::new("/nao/existe.tempo"));
        for _ in 0..61 {
            t.quadro();
        }
        assert_eq!(t.segundos(), 1);
    }

    #[test]
    fn zerado_para_o_relogio() {
        let mut t = TempoDeJogo::carregar(Path::new("/nao/existe.tempo"));
        t.quadros = 100;
        t.zerado = true;
        t.quadro();
        assert_eq!(t.quadros, 100);
    }

    #[test]
    fn salva_e_continua_de_onde_parou() {
        let arquivo = std::env::temp_dir().join("rustnes-teste.tempo");
        let mut t = TempoDeJogo::carregar(&arquivo);
        t.quadros = 12345;
        t.zerado = true;
        t.salvar().unwrap();
        let lido = TempoDeJogo::carregar(&arquivo);
        std::fs::remove_file(&arquivo).unwrap();
        assert_eq!((lido.quadros, lido.zerado), (12345, true));
    }
}
