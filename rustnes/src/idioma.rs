//! Os textos da tela em português, inglês e espanhol.
//!
//! O idioma vale para o rustnes inteiro de uma vez, como o idioma do sistema:
//! por isso ele fica num lugar só (um atômico global), em vez de ser passado
//! de função em função até cada texto. `t()` devolve os textos do idioma
//! escolhido.
//!
//! Cada idioma é um `Textos` completo: esquecer um texto num deles nem
//! compila. Os textos com números dentro são funções (`fn(u32) -> String`),
//! porque cada língua põe o número num lugar.

use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Idioma {
    #[default]
    Portugues,
    Ingles,
    Espanhol,
}

pub const TODOS: [Idioma; 3] = [Idioma::Portugues, Idioma::Ingles, Idioma::Espanhol];

impl Idioma {
    /// Como fica no config.txt.
    pub fn codigo(self) -> &'static str {
        match self {
            Idioma::Portugues => "pt",
            Idioma::Ingles => "en",
            Idioma::Espanhol => "es",
        }
    }

    /// "pt", "pt-BR", "en_US", "es-419"...: vale o começo.
    pub fn do_codigo(codigo: &str) -> Option<Self> {
        let c = codigo.trim().to_lowercase();
        TODOS.into_iter().find(|i| c.starts_with(i.codigo()))
    }

    /// O nome de cada idioma, escrito nele mesmo.
    pub fn nome(self) -> &'static str {
        match self {
            Idioma::Portugues => "PORTUGUÊS",
            Idioma::Ingles => "ENGLISH",
            Idioma::Espanhol => "ESPAÑOL",
        }
    }

    /// O próximo (ou o anterior, com `passos` negativo), dando a volta.
    pub fn proximo(self, passos: i32) -> Self {
        let i = TODOS.iter().position(|&x| x == self).unwrap_or(0) as i32;
        TODOS[(i + passos).rem_euclid(TODOS.len() as i32) as usize]
    }

    pub fn textos(self) -> &'static Textos {
        match self {
            Idioma::Portugues => &PT,
            Idioma::Ingles => &EN,
            Idioma::Espanhol => &ES,
        }
    }

    /// O primeiro idioma da lista de preferências do macOS, se for um dos três.
    pub fn do_sistema() -> Option<Self> {
        let saida = std::process::Command::new("defaults").args(["read", "-g", "AppleLanguages"]).output().ok()?;
        // ( "pt-BR", "en-US" ): o primeiro entre aspas.
        let texto = String::from_utf8_lossy(&saida.stdout);
        let primeiro = texto.split('"').nth(1)?;
        Self::do_codigo(primeiro)
    }
}

static ATUAL: AtomicU8 = AtomicU8::new(0);

pub fn definir(idioma: Idioma) {
    ATUAL.store(idioma as u8, Ordering::Relaxed);
}

pub fn atual() -> Idioma {
    match ATUAL.load(Ordering::Relaxed) {
        1 => Idioma::Ingles,
        2 => Idioma::Espanhol,
        _ => Idioma::Portugues,
    }
}

/// Os textos do idioma escolhido.
pub fn t() -> &'static Textos {
    atual().textos()
}

pub struct Textos {
    // As fitas
    pub fitas: fn(usize) -> String,
    pub controle_teclado: &'static str,
    pub nenhum_jogo: &'static str,
    pub nunca_jogado: &'static str,
    /// O rótulo do tempo de jogo (nas fitas e na barra).
    pub tempo: &'static str,
    /// O rótulo da barra quando o jogo foi zerado.
    pub zerado: &'static str,
    pub zerado_em: fn(&str) -> String,
    /// "3 DE 450"
    pub posicao: fn(usize, usize) -> String,
    pub ajuda_fitas: &'static str,
    pub ajuda_menu: &'static str,
    pub rom_danificada: &'static str,

    // O RetroAchievements nas fitas
    pub ra_carregando: &'static str,
    pub ra_sem_conexao: &'static str,
    pub ra_nao_reconhecida: &'static str,
    pub ra_sem_conquistas: &'static str,
    pub ra_entre_na_conta: &'static str,
    /// "1/25 CONQUISTAS"
    pub ra_progresso: fn(u32, u32) -> String,
    /// "TODAS AS 25 CONQUISTAS!"
    pub ra_todas: fn(u32) -> String,

    // O menu de pausa
    pub pausa: &'static str,
    pub continuar: &'static str,
    pub volume: &'static str,
    pub zerei: &'static str,
    pub desmarcar_zerado: &'static str,
    pub configuracoes: &'static str,
    pub reiniciar: &'static str,
    pub voltar_as_fitas: &'static str,
    pub sair: &'static str,

    // As Configurações
    pub titulo_configuracoes: &'static str,
    pub idioma: &'static str,
    pub tela_cheia: &'static str,
    pub sim: &'static str,
    pub nao: &'static str,
    pub conquistas: &'static str,
    pub ligadas: &'static str,
    pub desligadas: &'static str,
    pub usuario: &'static str,
    pub senha: &'static str,
    pub entrar: &'static str,
    pub entrando: &'static str,
    /// "Conta joao (42 pts)"
    pub conta: fn(&str, u32) -> String,
    pub sair_da_conta: &'static str,
    pub voltar: &'static str,
    pub softcore: &'static str,
    pub dica_digitando: &'static str,
    pub dica: &'static str,

    // Os avisos de baixo (no jogo cabem 28 letras)
    pub aviso_saiu_da_conta: &'static str,
    pub aviso_nao_abriu: fn(&str) -> String,
    pub aviso_ola: fn(&str) -> String,
    pub aviso_ra_nao_entrou: &'static str,
    pub aviso_ra_progresso: fn(u32, u32) -> String,
    pub aviso_ra_sem_conquistas: &'static str,
    pub aviso_rom_nao_reconhecida: &'static str,
    pub aviso_zerado_em: fn(&str) -> String,
    pub aviso_tempo_voltou: &'static str,
    pub aviso_travou: &'static str,
    pub aviso_erro_do_servidor: &'static str,
    pub aviso_desconectado: &'static str,
    pub aviso_reconectado: &'static str,

    // As notificações de conquista
    pub conquista: &'static str,
    pub maestria: &'static str,
    pub todas_do_jogo: &'static str,
}

pub static PT: Textos = Textos {
    fitas: |n| format!("{n} FITAS"),
    controle_teclado: "CONTROLE: TECLADO",
    nenhum_jogo: "NENHUM JOGO NA PASTA",
    nunca_jogado: "NUNCA JOGADO",
    tempo: "TEMPO",
    zerado: "ZERADO",
    zerado_em: |t| format!("ZERADO EM {t}"),
    posicao: |i, n| format!("{i} DE {n}"),
    ajuda_fitas: "< > ESCOLHER   ^ v LETRA   ENTER/A JOGAR",
    ajuda_menu: "P MENU E CONFIGURAÇÕES   F TELA CHEIA",
    rom_danificada: "ROM DANIFICADA?",

    ra_carregando: "RA: CARREGANDO…",
    ra_sem_conexao: "RA: SEM CONEXÃO",
    ra_nao_reconhecida: "ROM NÃO RECONHECIDA PELO RA",
    ra_sem_conquistas: "O RA CONHECE, MAS SEM CONQUISTAS",
    ra_entre_na_conta: "TEM RA · ENTRE NA CONTA PARA VER",
    ra_progresso: |f, t| format!("{f}/{t} CONQUISTAS"),
    ra_todas: |t| format!("TODAS AS {t} CONQUISTAS!"),

    pausa: "PAUSA",
    continuar: "Continuar",
    volume: "Volume",
    zerei: "Zerei! (para o tempo)",
    desmarcar_zerado: "Desmarcar zerado",
    configuracoes: "Configurações",
    reiniciar: "Reiniciar o jogo",
    voltar_as_fitas: "Voltar às fitas",
    sair: "Sair do rustnes",

    titulo_configuracoes: "CONFIGURAÇÕES",
    idioma: "Idioma",
    tela_cheia: "Tela cheia",
    sim: "SIM",
    nao: "NÃO",
    conquistas: "Conquistas",
    ligadas: "LIGADAS",
    desligadas: "DESLIGADAS",
    usuario: "Usuário",
    senha: "Senha",
    entrar: "Entrar",
    entrando: "Entrando...",
    conta: |nome, pontos| format!("Conta {nome} ({pontos} pts)"),
    sair_da_conta: "Sair da conta",
    voltar: "Voltar",
    softcore: "Modo softcore. O hardcore exige emulador aprovado.",
    dica_digitando: "Digite. Enter segue.",
    dica: "Enter escolhe, Esc volta.",

    aviso_saiu_da_conta: "SAIU DA CONTA DO RA",
    aviso_nao_abriu: |e| format!("NÃO ABRIU: {e}"),
    aviso_ola: |nome| format!("RA: OLÁ, {nome}"),
    aviso_ra_nao_entrou: "RA: NÃO ENTROU NA CONTA",
    aviso_ra_progresso: |f, t| format!("RA: {f} DE {t} CONQUISTAS"),
    aviso_ra_sem_conquistas: "RA: JOGO SEM CONQUISTAS",
    aviso_rom_nao_reconhecida: "RA: ROM NÃO RECONHECIDA",
    aviso_zerado_em: |t| format!("ZERADO EM {t}!"),
    aviso_tempo_voltou: "O TEMPO VOLTOU A CORRER",
    aviso_travou: "O JOGO TRAVOU (ROM RUIM?)",
    aviso_erro_do_servidor: "RA: ERRO NO SERVIDOR",
    aviso_desconectado: "RA: SEM CONEXÃO (PENDENTE)",
    aviso_reconectado: "RA: CONECTADO DE NOVO",

    conquista: "CONQUISTA!",
    maestria: "MAESTRIA!",
    todas_do_jogo: "Todas as conquistas do jogo.",
};

pub static EN: Textos = Textos {
    fitas: |n| format!("{n} CARTRIDGES"),
    controle_teclado: "CONTROLLER: KEYBOARD",
    nenhum_jogo: "NO GAMES IN THE FOLDER",
    nunca_jogado: "NEVER PLAYED",
    tempo: "TIME",
    zerado: "BEATEN",
    zerado_em: |t| format!("BEATEN IN {t}"),
    posicao: |i, n| format!("{i} OF {n}"),
    ajuda_fitas: "< > CHOOSE   ^ v LETTER   ENTER/A PLAY",
    ajuda_menu: "P MENU AND SETTINGS   F FULL SCREEN",
    rom_danificada: "DAMAGED ROM?",

    ra_carregando: "RA: LOADING…",
    ra_sem_conexao: "RA: OFFLINE",
    ra_nao_reconhecida: "ROM NOT RECOGNIZED BY RA",
    ra_sem_conquistas: "KNOWN TO RA, BUT NO ACHIEVEMENTS",
    ra_entre_na_conta: "HAS RA · LOG IN TO SEE IT",
    ra_progresso: |f, t| format!("{f}/{t} ACHIEVEMENTS"),
    ra_todas: |t| format!("ALL {t} ACHIEVEMENTS!"),

    pausa: "PAUSED",
    continuar: "Resume",
    volume: "Volume",
    zerei: "I beat it! (stop timer)",
    desmarcar_zerado: "Unmark as beaten",
    configuracoes: "Settings",
    reiniciar: "Restart game",
    voltar_as_fitas: "Back to cartridges",
    sair: "Quit rustnes",

    titulo_configuracoes: "SETTINGS",
    idioma: "Language",
    tela_cheia: "Full screen",
    sim: "ON",
    nao: "OFF",
    conquistas: "Achievements",
    ligadas: "ON",
    desligadas: "OFF",
    usuario: "User",
    senha: "Password",
    entrar: "Log in",
    entrando: "Logging in...",
    conta: |nome, pontos| format!("Account {nome} ({pontos} pts)"),
    sair_da_conta: "Log out",
    voltar: "Back",
    softcore: "Softcore mode. Hardcore requires an approved emulator.",
    dica_digitando: "Type now. Enter: next.",
    dica: "Enter: select. Esc: back.",

    aviso_saiu_da_conta: "LOGGED OUT OF RA",
    aviso_nao_abriu: |e| format!("COULD NOT OPEN: {e}"),
    aviso_ola: |nome| format!("RA: HELLO, {nome}"),
    aviso_ra_nao_entrou: "RA: LOGIN FAILED",
    aviso_ra_progresso: |f, t| format!("RA: {f} OF {t} ACHIEVEMENTS"),
    aviso_ra_sem_conquistas: "RA: NO ACHIEVEMENTS HERE",
    aviso_rom_nao_reconhecida: "RA: ROM NOT RECOGNIZED",
    aviso_zerado_em: |t| format!("BEATEN IN {t}!"),
    aviso_tempo_voltou: "THE TIMER IS RUNNING AGAIN",
    aviso_travou: "THE GAME CRASHED (BAD ROM?)",
    aviso_erro_do_servidor: "RA: SERVER ERROR",
    aviso_desconectado: "RA: OFFLINE (PENDING)",
    aviso_reconectado: "RA: BACK ONLINE",

    conquista: "ACHIEVEMENT!",
    maestria: "MASTERED!",
    todas_do_jogo: "Every achievement in the game.",
};

pub static ES: Textos = Textos {
    fitas: |n| format!("{n} CARTUCHOS"),
    controle_teclado: "MANDO: TECLADO",
    nenhum_jogo: "NO HAY JUEGOS EN LA CARPETA",
    nunca_jogado: "NUNCA JUGADO",
    tempo: "TIEMPO",
    zerado: "COMPLETADO",
    zerado_em: |t| format!("COMPLETADO EN {t}"),
    posicao: |i, n| format!("{i} DE {n}"),
    ajuda_fitas: "< > ELEGIR   ^ v LETRA   ENTER/A JUGAR",
    ajuda_menu: "P MENÚ Y CONFIGURACIÓN   F PANTALLA COMPLETA",
    rom_danificada: "¿ROM DAÑADA?",

    ra_carregando: "RA: CARGANDO…",
    ra_sem_conexao: "RA: SIN CONEXIÓN",
    ra_nao_reconhecida: "ROM NO RECONOCIDA POR RA",
    ra_sem_conquistas: "RA LO CONOCE, PERO SIN LOGROS",
    ra_entre_na_conta: "TIENE RA · INICIA SESIÓN",
    ra_progresso: |f, t| format!("{f}/{t} LOGROS"),
    ra_todas: |t| format!("¡TODOS LOS {t} LOGROS!"),

    pausa: "PAUSA",
    continuar: "Continuar",
    volume: "Volumen",
    zerei: "¡Lo terminé! (para tiempo)",
    desmarcar_zerado: "Desmarcar completado",
    configuracoes: "Configuración",
    reiniciar: "Reiniciar el juego",
    voltar_as_fitas: "Volver a los cartuchos",
    sair: "Salir de rustnes",

    titulo_configuracoes: "CONFIGURACIÓN",
    idioma: "Idioma",
    tela_cheia: "Pantalla completa",
    sim: "SÍ",
    nao: "NO",
    conquistas: "Logros",
    ligadas: "ACTIVADOS",
    desligadas: "DESACTIVADOS",
    usuario: "Usuario",
    senha: "Contraseña",
    entrar: "Iniciar sesión",
    entrando: "Iniciando...",
    conta: |nome, pontos| format!("Cuenta {nome} ({pontos} pts)"),
    sair_da_conta: "Cerrar sesión",
    voltar: "Volver",
    softcore: "Modo softcore. El hardcore exige un emulador aprobado.",
    dica_digitando: "Escribe. Enter: sigue.",
    dica: "Enter elige, Esc vuelve.",

    aviso_saiu_da_conta: "SESIÓN DE RA CERRADA",
    aviso_nao_abriu: |e| format!("NO SE ABRIÓ: {e}"),
    aviso_ola: |nome| format!("RA: HOLA, {nome}"),
    aviso_ra_nao_entrou: "RA: NO SE PUDO ENTRAR",
    aviso_ra_progresso: |f, t| format!("RA: {f} DE {t} LOGROS"),
    aviso_ra_sem_conquistas: "RA: JUEGO SIN LOGROS",
    aviso_rom_nao_reconhecida: "RA: ROM NO RECONOCIDA",
    aviso_zerado_em: |t| format!("¡COMPLETADO EN {t}!"),
    aviso_tempo_voltou: "EL TIEMPO CORRE DE NUEVO",
    aviso_travou: "EL JUEGO FALLÓ (¿ROM MALA?)",
    aviso_erro_do_servidor: "RA: ERROR DEL SERVIDOR",
    aviso_desconectado: "RA: SIN CONEXIÓN (PENDIENTE)",
    aviso_reconectado: "RA: CONECTADO DE NUEVO",

    conquista: "¡LOGRO!",
    maestria: "¡DOMINADO!",
    todas_do_jogo: "Todos los logros del juego.",
};

#[cfg(test)]
mod testes {
    use super::*;
    use crate::desenho::tem_glifo;

    /// Todos os textos de um idioma, com números de exemplo nos que têm.
    fn todos(t: &Textos) -> Vec<String> {
        let mut v: Vec<String> = [
            t.controle_teclado, t.nenhum_jogo, t.nunca_jogado, t.tempo, t.zerado, t.ajuda_fitas, t.ajuda_menu,
            t.rom_danificada, t.ra_carregando, t.ra_sem_conexao, t.ra_nao_reconhecida, t.ra_sem_conquistas,
            t.ra_entre_na_conta, t.pausa, t.continuar, t.volume, t.zerei, t.desmarcar_zerado, t.configuracoes,
            t.reiniciar, t.voltar_as_fitas, t.sair, t.titulo_configuracoes, t.idioma, t.tela_cheia, t.sim, t.nao,
            t.conquistas, t.ligadas, t.desligadas, t.usuario, t.senha, t.entrar, t.entrando, t.sair_da_conta,
            t.voltar, t.softcore, t.dica_digitando, t.dica, t.aviso_saiu_da_conta, t.aviso_ra_nao_entrou,
            t.aviso_ra_sem_conquistas, t.aviso_rom_nao_reconhecida, t.aviso_tempo_voltou, t.aviso_travou,
            t.aviso_erro_do_servidor, t.aviso_desconectado, t.aviso_reconectado, t.conquista, t.maestria,
            t.todas_do_jogo,
        ]
        .map(String::from)
        .to_vec();
        v.extend([
            (t.fitas)(450),
            (t.zerado_em)("12:34:56"),
            (t.posicao)(368, 450),
            (t.ra_progresso)(12, 631),
            (t.ra_todas)(631),
            (t.conta)("jogador1", 1234),
            (t.aviso_nao_abriu)("x"),
            (t.aviso_ola)("jogador1"),
            (t.aviso_ra_progresso)(12, 631),
            (t.aviso_zerado_em)("12:34:56"),
        ]);
        v
    }

    #[test]
    fn a_fonte_tem_todas_as_letras_dos_tres_idiomas() {
        for i in TODOS {
            for texto in todos(i.textos()) {
                for c in texto.chars() {
                    assert!(tem_glifo(c), "{i:?}: falta o '{c}' de \"{texto}\" na fonte");
                }
            }
            assert!(i.nome().chars().all(tem_glifo));
        }
    }

    #[test]
    fn os_textos_cabem_na_tela() {
        for i in TODOS {
            let t = i.textos();
            // Os avisos de baixo, no jogo: 256 px / 8 - 4 de margem.
            let avisos = [
                t.aviso_saiu_da_conta, t.aviso_ra_nao_entrou, t.aviso_ra_sem_conquistas,
                t.aviso_rom_nao_reconhecida, t.aviso_tempo_voltou, t.aviso_travou, t.aviso_erro_do_servidor,
                t.aviso_desconectado, t.aviso_reconectado,
            ];
            for a in avisos.iter().map(|a| a.to_string()).chain([(t.aviso_ra_progresso)(12, 40), (t.aviso_ola)("jogador1")]) {
                assert!(a.chars().count() <= 28, "{i:?}: aviso comprido demais: {a}");
            }
            // O menu de pausa: a caixa tem o texto mais 4 colunas, e a tela 32.
            for m in [t.continuar, t.zerei, t.desmarcar_zerado, t.configuracoes, t.reiniciar, t.voltar_as_fitas, t.sair] {
                assert!(m.chars().count() <= 28, "{i:?}: item do menu comprido demais: {m}");
            }
            // As ajudas das fitas, em escala 2 numa tela de 768 px.
            assert!(t.ajuda_fitas.chars().count() <= 46 && t.ajuda_menu.chars().count() <= 46);
        }
    }

    #[test]
    fn codigos_e_volta_dos_idiomas() {
        assert_eq!(Idioma::do_codigo("pt-BR"), Some(Idioma::Portugues));
        assert_eq!(Idioma::do_codigo("en_US"), Some(Idioma::Ingles));
        assert_eq!(Idioma::do_codigo("es-419"), Some(Idioma::Espanhol));
        assert_eq!(Idioma::do_codigo("fr"), None);
        assert_eq!(Idioma::Espanhol.proximo(1), Idioma::Portugues);
        assert_eq!(Idioma::Portugues.proximo(-1), Idioma::Espanhol);
        for i in TODOS {
            assert_eq!(Idioma::do_codigo(i.codigo()), Some(i));
        }
    }
}
