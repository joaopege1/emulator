//! O que o RetroAchievements sabe de cada fita, para o hub mostrar antes de
//! abrir o jogo: se a ROM é reconhecida, quantas conquistas o jogo tem e
//! quantas a sua conta já desbloqueou.
//!
//! São só duas consultas ao servidor, cada uma valendo para o NES inteiro:
//!   - `hashlibrary`: o hash de cada ROM conhecida e o jogo dela (pública);
//!   - `allprogress`: para cada jogo, o total de conquistas e quantas a sua
//!     conta tem (precisa do token).
//!
//! O hash de cada ROM da pasta é o mesmo que o rcheevos calcula ao abrir o
//! jogo. As respostas ficam guardadas em ~/.rustnes/ra/: o hub abre já
//! sabendo e busca a versão nova em segundo plano.

use crate::{pastas, ra};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

const SERVIDOR: &str = "https://retroachievements.org/dorequest.php";
/// A lista de hashes muda pouco: busca de novo uma vez por semana.
const VALIDADE_DA_BIBLIOTECA: Duration = Duration::from_secs(7 * 24 * 3600);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Situacao {
    /// Ainda calculando o hash ou esperando o servidor.
    Carregando,
    /// Sem resposta do servidor e sem nada guardado.
    SemConexao,
    /// Nenhum jogo do RA tem este hash: cópia alterada, hack ou tradução.
    NaoReconhecida,
    /// O RA conhece a ROM, mas sem conta não dá para ver as conquistas.
    Reconhecida,
    /// O RA conhece o jogo, mas ele ainda não tem conquistas.
    SemConquistas,
    Conquistas { feitas: u32, total: u32 },
}

#[derive(Default)]
struct Dados {
    /// O hash de cada ROM da pasta.
    hashes: HashMap<PathBuf, String>,
    hashes_prontos: bool,
    /// hash → jogo. None: ainda não chegou.
    biblioteca: Option<HashMap<String, u32>>,
    biblioteca_falhou: bool,
    tem_conta: bool,
    /// jogo → (feitas, total). None: ainda não chegou.
    progresso: Option<HashMap<u32, (u32, u32)>>,
    progresso_falhou: bool,
}

impl Dados {
    fn situacao(&self, rom: &Path) -> Situacao {
        let Some(hash) = self.hashes.get(rom) else {
            return if self.hashes_prontos { Situacao::NaoReconhecida } else { Situacao::Carregando };
        };
        let Some(biblioteca) = &self.biblioteca else {
            return if self.biblioteca_falhou { Situacao::SemConexao } else { Situacao::Carregando };
        };
        let Some(jogo) = biblioteca.get(hash) else { return Situacao::NaoReconhecida };
        if !self.tem_conta {
            return Situacao::Reconhecida;
        }
        let Some(progresso) = &self.progresso else {
            return if self.progresso_falhou { Situacao::Reconhecida } else { Situacao::Carregando };
        };
        // O allprogress traz todo jogo de NES com conquistas: se este não
        // está lá, ele não tem nenhuma.
        match progresso.get(jogo) {
            Some(&(feitas, total)) if total > 0 => Situacao::Conquistas { feitas, total },
            _ => Situacao::SemConquistas,
        }
    }

    /// Já dá para mostrar tudo (ou o servidor já disse que não vai dar)?
    fn pronto(&self) -> bool {
        let biblioteca = self.biblioteca.is_some() || self.biblioteca_falhou;
        let progresso = !self.tem_conta || self.progresso.is_some() || self.progresso_falhou;
        self.hashes_prontos && biblioteca && progresso
    }
}

pub struct Catalogo {
    dados: Arc<Mutex<Dados>>,
}

fn travar(d: &Mutex<Dados>) -> MutexGuard<'_, Dados> {
    d.lock().unwrap_or_else(|e| e.into_inner())
}

impl Catalogo {
    /// Começa a montar o catálogo destas ROMs numa thread de fundo.
    pub fn abrir(roms: Vec<PathBuf>) -> Self {
        let dados = Arc::new(Mutex::new(Dados::default()));
        let d = Arc::clone(&dados);
        let _ = std::thread::Builder::new().name("catalogo-ra".into()).spawn(move || {
            carregar_guardados(&d);
            for rom in roms {
                if let Ok(bytes) = std::fs::read(&rom)
                    && let Some(hash) = ra::hash_da_rom(&bytes)
                {
                    travar(&d).hashes.insert(rom, hash);
                }
            }
            travar(&d).hashes_prontos = true;
            if biblioteca_velha() || travar(&d).biblioteca.is_none() {
                buscar_biblioteca(&d);
            }
            buscar_progresso(&d);
        });
        Self { dados }
    }

    pub fn situacao(&self, rom: &Path) -> Situacao {
        travar(&self.dados).situacao(rom)
    }

    pub fn pronto(&self) -> bool {
        travar(&self.dados).pronto()
    }

    /// Ainda sem conta: um login acabou de acontecer e o progresso precisa vir.
    pub fn sem_conta(&self) -> bool {
        !travar(&self.dados).tem_conta
    }

    /// Busca de novo o progresso da conta (depois de entrar ou sair dela).
    pub fn recarregar_progresso(&self) {
        let d = Arc::clone(&self.dados);
        let _ = std::thread::Builder::new().name("catalogo-ra".into()).spawn(move || buscar_progresso(&d));
    }

    /// Ao sair de um jogo: o hub mostra na hora o que você acabou de
    /// desbloquear, sem esperar o servidor.
    pub fn anotar(&self, jogo: u32, feitas: u32, total: u32) {
        if let Some(p) = &mut travar(&self.dados).progresso {
            p.insert(jogo, (feitas, total));
        }
    }
}

fn arquivo_da_biblioteca() -> PathBuf {
    pastas::ra().join("biblioteca-nes.json")
}

/// O progresso é de uma conta: cada uma no seu arquivo.
fn arquivo_do_progresso(usuario: &str) -> PathBuf {
    let seguro: String = usuario.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
    pastas::ra().join(format!("progresso-nes-{seguro}.json"))
}

fn biblioteca_velha() -> bool {
    std::fs::metadata(arquivo_da_biblioteca())
        .and_then(|m| m.modified())
        .ok()
        .and_then(|quando| quando.elapsed().ok())
        .is_none_or(|idade| idade > VALIDADE_DA_BIBLIOTECA)
}

/// O que ficou guardado da última vez aparece na hora.
fn carregar_guardados(d: &Mutex<Dados>) {
    let biblioteca = std::fs::read(arquivo_da_biblioteca()).ok().and_then(|b| ler_biblioteca(&b));
    let conta = ra::credenciais_salvas();
    let progresso = conta
        .as_ref()
        .and_then(|(usuario, _)| std::fs::read(arquivo_do_progresso(usuario)).ok())
        .and_then(|b| ler_progresso(&b));
    let mut d = travar(d);
    d.biblioteca = biblioteca;
    d.tem_conta = conta.is_some();
    d.progresso = progresso;
}

fn buscar_biblioteca(d: &Mutex<Dados>) {
    let (status, corpo) = ra::http(SERVIDOR, Some("r=hashlibrary&c=7"), "");
    match (status == 200).then(|| ler_biblioteca(&corpo)).flatten() {
        Some(biblioteca) => {
            guardar(&arquivo_da_biblioteca(), &corpo);
            let mut d = travar(d);
            d.biblioteca = Some(biblioteca);
            d.biblioteca_falhou = false;
        }
        None => travar(d).biblioteca_falhou = true,
    }
}

fn buscar_progresso(d: &Mutex<Dados>) {
    let Some((usuario, token)) = ra::credenciais_salvas() else {
        let mut d = travar(d);
        d.tem_conta = false;
        d.progresso = None;
        return;
    };
    travar(d).tem_conta = true;
    let pedido = format!("r=allprogress&u={}&t={}&c=7", codificar(&usuario), codificar(&token));
    let (status, corpo) = ra::http(SERVIDOR, Some(&pedido), "");
    match (status == 200).then(|| ler_progresso(&corpo)).flatten() {
        Some(progresso) => {
            guardar(&arquivo_do_progresso(&usuario), &corpo);
            let mut d = travar(d);
            d.progresso = Some(progresso);
            d.progresso_falhou = false;
        }
        None => travar(d).progresso_falhou = true,
    }
}

fn guardar(arquivo: &Path, corpo: &[u8]) {
    if let Some(pasta) = arquivo.parent() {
        let _ = std::fs::create_dir_all(pasta);
    }
    let _ = std::fs::write(arquivo, corpo);
}

/// Para um formulário (application/x-www-form-urlencoded).
fn codificar(texto: &str) -> String {
    texto
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// {"Success":true,"MD5List":{"<hash>":<jogo>, ...}}
fn ler_biblioteca(json: &[u8]) -> Option<HashMap<String, u32>> {
    let v: serde_json::Value = serde_json::from_slice(json).ok()?;
    if v.get("Success")?.as_bool() != Some(true) {
        return None;
    }
    let lista = v.get("MD5List")?.as_object()?;
    Some(lista.iter().filter_map(|(hash, jogo)| Some((hash.to_lowercase(), jogo.as_u64()? as u32))).collect())
}

/// {"Success":true,"Response":{"<jogo>":{"Achievements":25,"Unlocked":1,"UnlockedHardcore":0}, ...}}
/// Quem desbloqueia no hardcore ganha também no softcore: vale o maior.
fn ler_progresso(json: &[u8]) -> Option<HashMap<u32, (u32, u32)>> {
    let v: serde_json::Value = serde_json::from_slice(json).ok()?;
    if v.get("Success")?.as_bool() != Some(true) {
        return None;
    }
    let lista = v.get("Response")?.as_object()?;
    Some(
        lista
            .iter()
            .filter_map(|(jogo, p)| {
                let n = |campo: &str| p.get(campo).and_then(|x| x.as_u64()).unwrap_or(0) as u32;
                let feitas = n("Unlocked").max(n("UnlockedHardcore"));
                Some((jogo.parse().ok()?, (feitas, n("Achievements"))))
            })
            .collect(),
    )
}

#[cfg(test)]
mod testes {
    use super::*;

    const BIBLIOTECA: &[u8] =
        br#"{"Success":true,"MD5List":{"4de82cfceadbf1a5e693b669b1221107":1448,"AAAA0000aaaa0000aaaa0000aaaa0000":9}}"#;
    const PROGRESSO: &[u8] = br#"{"Success":true,"Response":{
        "1448":{"Achievements":25,"Unlocked":1},
        "1469":{"Achievements":70},
        "1500":{"Achievements":10,"Unlocked":3,"UnlockedHardcore":10}}}"#;

    fn dados(hashes: &[(&str, &str)]) -> Dados {
        Dados {
            hashes: hashes.iter().map(|(r, h)| (PathBuf::from(r), h.to_string())).collect(),
            hashes_prontos: true,
            biblioteca: ler_biblioteca(BIBLIOTECA),
            tem_conta: true,
            progresso: ler_progresso(PROGRESSO),
            ..Default::default()
        }
    }

    #[test]
    fn le_as_respostas_do_servidor() {
        let b = ler_biblioteca(BIBLIOTECA).unwrap();
        assert_eq!(b.get("4de82cfceadbf1a5e693b669b1221107"), Some(&1448));
        assert_eq!(b.get("aaaa0000aaaa0000aaaa0000aaaa0000"), Some(&9), "hash sempre em minúsculas");
        let p = ler_progresso(PROGRESSO).unwrap();
        assert_eq!(p[&1448], (1, 25));
        assert_eq!(p[&1469], (0, 70));
        assert_eq!(p[&1500], (10, 10), "vale o maior entre softcore e hardcore");
        assert!(ler_biblioteca(br#"{"Success":false,"Error":"x"}"#).is_none());
    }

    #[test]
    fn situacao_de_cada_fita() {
        let d = dados(&[("mega.nes", "4de82cfceadbf1a5e693b669b1221107"), ("sem.nes", "aaaa0000aaaa0000aaaa0000aaaa0000"), ("hack.nes", "ffff")]);
        assert_eq!(d.situacao(Path::new("mega.nes")), Situacao::Conquistas { feitas: 1, total: 25 });
        assert_eq!(d.situacao(Path::new("sem.nes")), Situacao::SemConquistas);
        assert_eq!(d.situacao(Path::new("hack.nes")), Situacao::NaoReconhecida);
        assert_eq!(d.situacao(Path::new("ilegivel.nes")), Situacao::NaoReconhecida);
    }

    #[test]
    fn sem_conta_so_da_para_saber_se_e_reconhecida() {
        let d = Dados { tem_conta: false, progresso: None, ..dados(&[("mega.nes", "4de82cfceadbf1a5e693b669b1221107")]) };
        assert_eq!(d.situacao(Path::new("mega.nes")), Situacao::Reconhecida);
    }

    #[test]
    fn enquanto_nada_chegou_esta_carregando_e_sem_rede_avisa() {
        let mut d = Dados::default();
        assert_eq!(d.situacao(Path::new("mega.nes")), Situacao::Carregando);
        assert!(!d.pronto());
        d.hashes.insert("mega.nes".into(), "4de82cfceadbf1a5e693b669b1221107".into());
        d.hashes_prontos = true;
        assert_eq!(d.situacao(Path::new("mega.nes")), Situacao::Carregando);
        d.biblioteca_falhou = true;
        assert_eq!(d.situacao(Path::new("mega.nes")), Situacao::SemConexao);
    }

    #[test]
    fn anotar_atualiza_sem_esperar_o_servidor() {
        let c = Catalogo { dados: Arc::new(Mutex::new(dados(&[("mega.nes", "4de82cfceadbf1a5e693b669b1221107")]))) };
        c.anotar(1448, 2, 25);
        assert_eq!(c.situacao(Path::new("mega.nes")), Situacao::Conquistas { feitas: 2, total: 25 });
    }

    #[test]
    fn codifica_o_formulario() {
        assert_eq!(codificar("joao pege&x=1"), "joao%20pege%26x%3D1");
        assert_eq!(codificar("Abc_123"), "Abc_123");
    }
}
