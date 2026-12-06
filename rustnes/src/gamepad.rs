//! O universalgamepad dentro do emulador: os controles USB genéricos (os
//! clones de SNES sem marca) lidos direto pelo HID, sem passar pelo macOS.
//!
//! É a mesma ideia do projeto controllerTranslator. Todo controle manda,
//! sem parar, um relatório de bytes com o estado dele. A calibração de lá
//! (profiles.json) aprendeu, para cada botão, qual byte muda e como:
//!
//! ```json
//! "A": { "index": 5, "idle_value": 15, "mask": 32 }
//! ```
//!
//! e o botão está apertado quando `((relatório[index] ^ idle_value) & mask) == mask`.
//!
//! A diferença é o destino: em vez de virar uma tecla do Mac (que precisa da
//! permissão de Acessibilidade), o botão vai direto para o controle do NES.
//! Com dois controles calibrados, o segundo é o jogador 2.

use hidapi::{HidApi, HidDevice};
use std::ffi::CString;
use std::path::Path;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Botao {
    Cima,
    Baixo,
    Esquerda,
    Direita,
    A,
    B,
    X,
    Y,
    L,
    R,
    Select,
    Start,
}

/// Os nomes que a calibração usa no profiles.json.
const NOMES: [(&str, Botao); 12] = [
    ("up", Botao::Cima),
    ("down", Botao::Baixo),
    ("left", Botao::Esquerda),
    ("right", Botao::Direita),
    ("A", Botao::A),
    ("B", Botao::B),
    ("X", Botao::X),
    ("Y", Botao::Y),
    ("L", Botao::L),
    ("R", Botao::R),
    ("select", Botao::Select),
    ("start", Botao::Start),
];

pub const TODOS: [Botao; 12] = [
    Botao::Cima,
    Botao::Baixo,
    Botao::Esquerda,
    Botao::Direita,
    Botao::A,
    Botao::B,
    Botao::X,
    Botao::Y,
    Botao::L,
    Botao::R,
    Botao::Select,
    Botao::Start,
];

/// As palavras que identificam um controle pelo nome do produto USB.
const PALAVRAS: [&str; 5] = ["gamepad", "joystick", "controller", "snes", "retrolink"];
const BUSCA: Duration = Duration::from_millis(300);
const CONFERENCIA: Duration = Duration::from_secs(1);
/// Relatórios lidos por controle a cada quadro, no máximo.
const RELATORIOS_POR_QUADRO: usize = 32;

/// Os botões apertados de um controle: um bit por `Botao`.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Estado(pub u16);

impl Estado {
    pub fn tem(self, b: Botao) -> bool {
        self.0 & (1 << b as u16) != 0
    }

    /// Os botões que valem no controle do NES (X, Y, L e R não existem nele).
    pub fn nes(self) -> u8 {
        use crate::controle as c;
        [
            (Botao::A, c::A),
            (Botao::B, c::B),
            (Botao::Select, c::SELECT),
            (Botao::Start, c::START),
            (Botao::Cima, c::CIMA),
            (Botao::Baixo, c::BAIXO),
            (Botao::Esquerda, c::ESQUERDA),
            (Botao::Direita, c::DIREITA),
        ]
        .iter()
        .filter(|(b, _)| self.tem(*b))
        .fold(0, |bits, (_, bit)| bits | bit)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Regra {
    botao: Botao,
    indice: usize,
    repouso: u8,
    mascara: u8,
}

/// A calibração de um controle.
#[derive(Debug, PartialEq)]
pub struct Perfil {
    regras: Vec<Regra>,
}

impl Perfil {
    pub fn apertados(&self, relatorio: &[u8]) -> Estado {
        let mut e = 0;
        for r in &self.regras {
            if let Some(&byte) = relatorio.get(r.indice)
                && (byte ^ r.repouso) & r.mascara == r.mascara
            {
                e |= 1 << r.botao as u16;
            }
        }
        Estado(e)
    }
}

/// Lê o profiles.json: uma lista com um objeto por jogador.
pub fn ler_perfis(json: &str) -> Result<Vec<Perfil>, String> {
    let valor: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("profiles.json inválido: {e}"))?;
    let lista = valor.as_array().ok_or("profiles.json deveria ser uma lista")?;
    lista
        .iter()
        .map(|jogador| {
            let regras = NOMES
                .iter()
                .filter_map(|(nome, botao)| {
                    let r = jogador.get(nome)?;
                    let num = |campo: &str| r.get(campo)?.as_u64();
                    Some(Regra {
                        botao: *botao,
                        indice: num("index")? as usize,
                        repouso: num("idle_value")? as u8,
                        mascara: num("mask")? as u8,
                    })
                })
                .collect();
            Ok(Perfil { regras })
        })
        .collect()
}

struct Jogador {
    dispositivo: Option<HidDevice>,
    caminho: Option<CString>,
    nome: String,
    /// Os botões segundo o último relatório recebido.
    estado: Estado,
    proxima_busca: Instant,
}

/// Um relatório lido, guardado para o --testar-controle.
pub struct Lido {
    pub quando: Instant,
    pub jogador: usize,
    pub bytes: Vec<u8>,
    pub estado: Estado,
}

pub struct Gamepads {
    api: HidApi,
    perfis: Vec<Perfil>,
    jogadores: Vec<Jogador>,
    proxima_conferencia: Instant,
    /// Ligado só no --testar-controle: cada relatório lido vai para cá.
    pub registro: Option<Vec<Lido>>,
}

impl Gamepads {
    pub fn abrir(perfis: &Path) -> Result<Self, String> {
        let json = std::fs::read_to_string(perfis)
            .map_err(|_| format!("sem calibração em {} (calibre no universalgamepad)", perfis.display()))?;
        let perfis = ler_perfis(&json)?;
        let api = HidApi::new().map_err(|e| format!("HID indisponível: {e}"))?;
        let agora = Instant::now();
        let jogadores = perfis
            .iter()
            .take(2)
            .map(|_| Jogador {
                dispositivo: None,
                caminho: None,
                nome: String::new(),
                estado: Estado::default(),
                proxima_busca: agora,
            })
            .collect();
        Ok(Self { api, perfis, jogadores, proxima_conferencia: agora + CONFERENCIA, registro: None })
    }

    /// Os controles USB que parecem gamepads, sem repetir interfaces duplicadas.
    fn encontrados(&self) -> Vec<(CString, String)> {
        let mut lista: Vec<(CString, String)> = Vec::new();
        for d in self.api.device_list() {
            let Some(nome) = d.product_string() else { continue };
            let minusculo = nome.to_lowercase();
            if PALAVRAS.iter().any(|p| minusculo.contains(p))
                && !lista.iter().any(|(c, _)| c.as_c_str() == d.path())
            {
                lista.push((d.path().to_owned(), nome.to_string()));
            }
        }
        lista
    }

    /// O estado de cada jogador neste quadro. Também cuida de achar controles
    /// novos e de reconectar os que caíram, sem travar o jogo.
    pub fn ler(&mut self) -> [Estado; 2] {
        let agora = Instant::now();

        // Um controle que some do USB nem sempre dá erro na leitura: a cada
        // segundo, confere se ele ainda está na lista.
        if agora >= self.proxima_conferencia {
            self.proxima_conferencia = agora + CONFERENCIA;
            let _ = self.api.refresh_devices();
            let presentes: Vec<CString> = self.encontrados().into_iter().map(|(c, _)| c).collect();
            for j in &mut self.jogadores {
                if j.caminho.as_ref().is_some_and(|c| !presentes.contains(c)) {
                    j.dispositivo = None;
                    j.caminho = None;
                    j.estado = Estado::default(); // nada fica apertado sozinho
                }
            }
        }

        let mut estados = [Estado::default(); 2];
        // Pelo índice, e não com iter_mut: dentro do laço, `self.reconectar`
        // precisa do `self` inteiro.
        #[allow(clippy::needless_range_loop)]
        for i in 0..self.jogadores.len() {
            if self.jogadores[i].dispositivo.is_none() {
                self.reconectar(i, agora);
            }
            let Some(dispositivo) = &self.jogadores[i].dispositivo else { continue };

            // Esvazia a fila: com um relatório só por quadro, o controle atrasaria.
            // Um botão apertado em qualquer relatório do quadro conta, para um
            // toque rápido não se perder entre dois quadros.
            let mut buf = [0u8; 64];
            let mut acumulado = 0u16;
            let mut ultimo = None;
            let mut erro = false;
            for _ in 0..RELATORIOS_POR_QUADRO {
                match dispositivo.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        let e = self.perfis[i].apertados(&buf[..n]);
                        if let Some(r) = &mut self.registro {
                            r.push(Lido { quando: Instant::now(), jogador: i, bytes: buf[..n].to_vec(), estado: e });
                        }
                        acumulado |= e.0;
                        ultimo = Some(e);
                    }
                    Err(_) => {
                        erro = true;
                        break;
                    }
                }
            }
            let j = &mut self.jogadores[i];
            if erro {
                j.dispositivo = None;
                j.caminho = None;
                j.estado = Estado::default();
                continue;
            }
            // Alguns controles só mandam relatório quando algo muda: sem
            // relatório novo, o controle continua como no último.
            estados[i] = match ultimo {
                Some(e) => {
                    j.estado = e;
                    Estado(acumulado)
                }
                None => j.estado,
            };
        }
        estados
    }

    fn reconectar(&mut self, i: usize, agora: Instant) {
        if agora < self.jogadores[i].proxima_busca {
            return;
        }
        self.jogadores[i].proxima_busca = agora + BUSCA;
        let _ = self.api.refresh_devices();
        let ocupados: Vec<CString> = self.jogadores.iter().filter_map(|j| j.caminho.clone()).collect();
        for (caminho, nome) in self.encontrados() {
            if ocupados.contains(&caminho) {
                continue;
            }
            if let Ok(d) = self.api.open_path(&caminho)
                && d.set_blocking_mode(false).is_ok()
            {
                let j = &mut self.jogadores[i];
                j.dispositivo = Some(d);
                j.caminho = Some(caminho);
                j.nome = nome.trim().to_string(); // " USB Gamepad          " vira "USB Gamepad"
                return;
            }
        }
    }

    /// Os nomes dos controles conectados, por jogador.
    pub fn conectados(&self) -> Vec<String> {
        self.jogadores.iter().filter(|j| j.dispositivo.is_some()).map(|j| j.nome.clone()).collect()
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// O profiles.json de verdade do universalgamepad (dist/profiles.json), resumido.
    const PERFIL: &str = r#"[{
        "up": {"index": 4, "idle_value": 127, "mask": 127},
        "down": {"index": 4, "idle_value": 127, "mask": 128},
        "left": {"index": 3, "idle_value": 127, "mask": 127},
        "right": {"index": 3, "idle_value": 127, "mask": 128},
        "A": {"index": 5, "idle_value": 15, "mask": 32},
        "B": {"index": 5, "idle_value": 15, "mask": 64},
        "L": {"index": 6, "idle_value": 0, "mask": 1},
        "select": {"index": 6, "idle_value": 0, "mask": 16},
        "start": {"index": 6, "idle_value": 0, "mask": 32}
    }]"#;

    /// Um relatório em repouso: os eixos no meio (127) e os botões soltos.
    fn repouso() -> [u8; 8] {
        [0, 0, 0, 127, 127, 15, 0, 0]
    }

    #[test]
    fn le_o_perfil() {
        let perfis = ler_perfis(PERFIL).unwrap();
        assert_eq!(perfis.len(), 1);
        assert_eq!(perfis[0].regras.len(), 9);
    }

    #[test]
    fn repouso_nao_aperta_nada() {
        let p = &ler_perfis(PERFIL).unwrap()[0];
        assert_eq!(p.apertados(&repouso()), Estado(0));
    }

    #[test]
    fn eixos_viram_direcionais() {
        let p = &ler_perfis(PERFIL).unwrap()[0];
        let mut r = repouso();
        r[4] = 0; // eixo vertical no topo
        r[3] = 255; // horizontal na direita
        let e = p.apertados(&r);
        assert!(e.tem(Botao::Cima) && e.tem(Botao::Direita));
        assert!(!e.tem(Botao::Baixo) && !e.tem(Botao::Esquerda));
    }

    #[test]
    fn botoes_viram_o_controle_do_nes() {
        let p = &ler_perfis(PERFIL).unwrap()[0];
        let mut r = repouso();
        r[5] = 15 | 32; // A
        r[6] = 32 | 1; //  Start e L
        let e = p.apertados(&r);
        assert!(e.tem(Botao::L));
        assert_eq!(e.nes(), crate::controle::A | crate::controle::START, "L não existe no NES");
    }

    #[test]
    fn select_e_o_do_jogo_e_y_nao_existe_no_nes() {
        assert_eq!(Estado(1 << Botao::Select as u16).nes(), crate::controle::SELECT);
        assert_eq!(Estado(1 << Botao::Y as u16).nes(), 0);
    }

    #[test]
    fn relatorio_curto_nao_quebra() {
        let p = &ler_perfis(PERFIL).unwrap()[0];
        assert_eq!(p.apertados(&[0, 0]), Estado(0));
    }

    #[test]
    fn json_errado_vira_mensagem() {
        assert!(ler_perfis("{}").is_err());
        assert!(ler_perfis("nada").is_err());
    }
}
