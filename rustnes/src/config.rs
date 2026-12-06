//! As preferências que sobrevivem entre uma sessão e outra, num arquivo de
//! texto simples (~/.rustnes/config.txt), uma por linha: `chave = valor`.
//! Quase tudo dá para mudar pela tela de Configurações; o resto, à mão.
//!
//! O token do RetroAchievements fica num arquivo à parte
//! (~/.rustnes/retroachievements.txt), que só o dono pode ler.

use crate::idioma::Idioma;
use crate::pastas;
use std::path::PathBuf;

pub struct Config {
    /// 0.0 a 1.0.
    pub volume: f32,
    pub pasta_roms: PathBuf,
    /// O profiles.json da calibração do universalgamepad.
    pub perfis_controle: PathBuf,
    /// O tamanho da janela, do jeito que você deixou da última vez.
    pub janela_largura: usize,
    pub janela_altura: usize,
    pub tela_cheia: bool,
    /// Desligado, o rustnes nem conecta no RetroAchievements.
    pub ra_ligado: bool,
    /// O último usuário que entrou: já vem preenchido no login.
    pub ra_usuario: String,
    pub idioma: Idioma,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            volume: 0.7,
            pasta_roms: pastas::expandir("~/Documents/RetroArch/NES"),
            perfis_controle: pastas::base().join("controles.json"),
            janela_largura: 768,
            janela_altura: 708,
            tela_cheia: false,
            ra_ligado: true,
            ra_usuario: String::new(),
            idioma: Idioma::Portugues,
        }
    }
}

fn sim(valor: &str) -> bool {
    matches!(valor, "sim" | "true" | "1")
}

impl Config {
    pub fn carregar() -> Self {
        let mut c = Self::default();
        let Ok(texto) = std::fs::read_to_string(pastas::config()) else {
            // Primeira vez: o idioma do macOS. (Quem já tinha config e não
            // tem a linha do idioma continua em português, como sempre foi.)
            c.idioma = Idioma::do_sistema().unwrap_or_default();
            return c;
        };
        for linha in texto.lines() {
            if linha.trim_start().starts_with('#') {
                continue;
            }
            let Some((chave, valor)) = linha.split_once('=') else { continue };
            let valor = valor.trim();
            match chave.trim() {
                "volume" => c.volume = valor.parse().unwrap_or(c.volume).clamp(0.0, 1.0),
                "pasta_roms" => c.pasta_roms = pastas::expandir(valor),
                "perfis_controle" => c.perfis_controle = pastas::expandir(valor),
                "janela_largura" => c.janela_largura = valor.parse().unwrap_or(c.janela_largura).max(256),
                "janela_altura" => c.janela_altura = valor.parse().unwrap_or(c.janela_altura).max(236),
                "tela_cheia" => c.tela_cheia = sim(valor),
                "ra_ligado" => c.ra_ligado = sim(valor),
                "ra_usuario" => c.ra_usuario = valor.to_string(),
                "idioma" => c.idioma = Idioma::do_codigo(valor).unwrap_or(c.idioma),
                _ => {}
            }
        }
        c
    }

    pub fn salvar(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(pastas::base())?;
        let sim_nao = |b: bool| if b { "sim" } else { "não" };
        let texto = format!(
            "# Preferências do rustnes. Dá para mudar pela tela de Configurações\n\
             # (P no jogo ou nas fitas) ou editar aqui com o rustnes fechado.\n\
             \n\
             # pt, en ou es\n\
             idioma = {}\n\
             volume = {:.2}\n\
             pasta_roms = {}\n\
             perfis_controle = {}\n\
             \n\
             # Janela\n\
             janela_largura = {}\n\
             janela_altura = {}\n\
             tela_cheia = {}\n\
             \n\
             # RetroAchievements (modo softcore). O token fica em retroachievements.txt.\n\
             ra_ligado = {}\n\
             ra_usuario = {}\n",
            self.idioma.codigo(),
            self.volume,
            self.pasta_roms.display(),
            self.perfis_controle.display(),
            self.janela_largura,
            self.janela_altura,
            sim_nao(self.tela_cheia),
            sim_nao(self.ra_ligado),
            self.ra_usuario,
        );
        std::fs::write(pastas::config(), texto)
    }
}
