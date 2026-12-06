//! RetroAchievements, pelo rcheevos (a biblioteca oficial, em C, compilada pelo
//! build.rs). O rcheevos identifica a ROM pelo hash, baixa as conquistas do
//! jogo, confere as condições delas na memória a cada quadro e avisa quando
//! uma é desbloqueada. O rustnes só fornece três coisas:
//!
//!   - a memória do NES, para as condições serem conferidas;
//!   - as chamadas HTTP (o rcheevos não tem rede própria): aqui, pelo curl do macOS;
//!   - o que fazer com os eventos (avisos na tela, parar o relógio ao zerar).
//!
//! Modo softcore: o RetroAchievements só libera o hardcore para emuladores
//! aprovados por ele, e recomenda o softcore durante o desenvolvimento, para
//! um bug não marcar a conta como trapaça.

use crate::nes::Nes;
use crate::pastas;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};

#[allow(non_camel_case_types)]
mod ffi {
    use std::ffi::{c_char, c_int, c_void};

    pub enum rc_client_t {}
    pub enum rc_client_async_handle_t {}

    /// Só os três primeiros campos: depois vem um buffer interno que não lemos.
    #[repr(C)]
    pub struct rc_api_request_t {
        pub url: *const c_char,
        pub post_data: *const c_char,
        pub content_type: *const c_char,
    }

    #[repr(C)]
    pub struct rc_api_server_response_t {
        pub body: *const c_char,
        pub body_length: usize,
        pub http_status_code: c_int,
    }

    #[repr(C)]
    pub struct rc_client_user_t {
        pub display_name: *const c_char,
        pub username: *const c_char,
        pub token: *const c_char,
        pub score: u32,
        pub score_softcore: u32,
        pub num_unread_messages: u32,
        pub avatar_url: *const c_char,
        pub avatar_last_updated: i64, // time_t
    }

    #[repr(C)]
    pub struct rc_client_game_t {
        pub id: u32,
        pub console_id: u32,
        pub title: *const c_char,
        pub hash: *const c_char,
        pub badge_name: *const c_char,
        pub badge_url: *const c_char,
    }

    #[repr(C)]
    #[derive(Default)]
    pub struct rc_client_user_game_summary_t {
        pub num_core_achievements: u32,
        pub num_unofficial_achievements: u32,
        pub num_unlocked_achievements: u32,
        pub num_unsupported_achievements: u32,
        pub points_core: u32,
        pub points_unlocked: u32,
        pub beaten_time: i64,
        pub completed_time: i64,
    }

    #[repr(C)]
    pub struct rc_client_achievement_t {
        pub title: *const c_char,
        pub description: *const c_char,
        pub badge_name: [c_char; 8],
        pub measured_progress: [c_char; 24],
        pub measured_percent: f32,
        pub id: u32,
        pub points: u32,
        pub unlock_time: i64, // time_t
        pub state: u8,
        pub category: u8,
        pub bucket: u8,
        pub unlocked: u8,
        pub rarity: f32,
        pub rarity_hardcore: f32,
        pub tipo: u8,
        pub badge_url: *const c_char,
        pub badge_locked_url: *const c_char,
    }

    #[repr(C)]
    pub struct rc_client_event_t {
        pub tipo: u32,
        pub achievement: *const rc_client_achievement_t,
        pub leaderboard: *const c_void,
        pub leaderboard_tracker: *const c_void,
        pub leaderboard_scoreboard: *const c_void,
        pub server_error: *const c_void,
        pub subset: *const c_void,
    }

    pub type LerMemoria = extern "C" fn(u32, *mut u8, u32, *mut rc_client_t) -> u32;
    pub type RespostaDoServidor = extern "C" fn(*const rc_api_server_response_t, *mut c_void);
    pub type ChamarServidor =
        extern "C" fn(*const rc_api_request_t, RespostaDoServidor, *mut c_void, *mut rc_client_t);
    pub type AoTerminar = extern "C" fn(c_int, *const c_char, *mut rc_client_t, *mut c_void);
    pub type AoEvento = extern "C" fn(*const rc_client_event_t, *mut rc_client_t);
    pub type AoLog = extern "C" fn(*const c_char, *const rc_client_t);

    pub const RC_CONSOLE_NINTENDO: u32 = 7;
    pub const EVENTO_CONQUISTA: u32 = 1;
    pub const EVENTO_MAESTRIA: u32 = 15;
    pub const EVENTO_ERRO_DO_SERVIDOR: u32 = 16;
    pub const EVENTO_DESCONECTADO: u32 = 17;
    pub const EVENTO_RECONECTADO: u32 = 18;
    pub const TIPO_VITORIA: u8 = 3;
    pub const RESPOSTA_ERRO_DE_REDE: c_int = -2; // RC_API_SERVER_RESPONSE_RETRYABLE_CLIENT_ERROR
    pub const LOG_AVISOS: c_int = 2;

    unsafe extern "C" {
        pub fn rc_client_create(ler: LerMemoria, chamar: ChamarServidor) -> *mut rc_client_t;
        pub fn rc_client_destroy(c: *mut rc_client_t);
        pub fn rc_client_set_hardcore_enabled(c: *mut rc_client_t, ligado: c_int);
        pub fn rc_client_get_user_agent_clause(c: *mut rc_client_t, buf: *mut c_char, tam: usize) -> usize;
        pub fn rc_client_enable_logging(c: *mut rc_client_t, nivel: c_int, cb: AoLog);
        pub fn rc_client_set_event_handler(c: *mut rc_client_t, cb: AoEvento);
        pub fn rc_client_begin_login_with_password(
            c: *mut rc_client_t,
            usuario: *const c_char,
            senha: *const c_char,
            cb: AoTerminar,
            dados: *mut c_void,
        ) -> *mut rc_client_async_handle_t;
        pub fn rc_client_begin_login_with_token(
            c: *mut rc_client_t,
            usuario: *const c_char,
            token: *const c_char,
            cb: AoTerminar,
            dados: *mut c_void,
        ) -> *mut rc_client_async_handle_t;
        pub fn rc_client_get_user_info(c: *const rc_client_t) -> *const rc_client_user_t;
        pub fn rc_client_begin_identify_and_load_game(
            c: *mut rc_client_t,
            console: u32,
            caminho: *const c_char,
            dados: *const u8,
            tamanho: usize,
            cb: AoTerminar,
            ud: *mut c_void,
        ) -> *mut rc_client_async_handle_t;
        pub fn rc_client_get_game_info(c: *const rc_client_t) -> *const rc_client_game_t;
        pub fn rc_client_get_user_game_summary(c: *const rc_client_t, r: *mut rc_client_user_game_summary_t);
        pub fn rc_client_is_game_loaded(c: *const rc_client_t) -> c_int;
        pub fn rc_client_unload_game(c: *mut rc_client_t);
        pub fn rc_client_do_frame(c: *mut rc_client_t);
        pub fn rc_client_idle(c: *mut rc_client_t);
        // Marcada como antiga no rcheevos, mas é o mesmo hash do
        // rc_client_begin_identify_and_load_game, sem precisar de um cliente.
        pub fn rc_hash_generate_from_buffer(hash: *mut c_char, console: u32, dados: *const u8, tamanho: usize) -> c_int;
    }
}

/// O que aconteceu do lado do RetroAchievements, para a janela mostrar.
#[derive(Debug, Clone)]
pub enum Evento {
    Entrou(Result<String, String>),
    JogoCarregado(Result<String, String>),
    Conquista { titulo: String, descricao: String, pontos: u32, vitoria: bool },
    Maestria,
    Conexao(Conexao),
}

/// O que aconteceu com a conexão ao servidor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conexao {
    ErroDoServidor,
    /// Caiu: as conquistas ficam guardadas e vão quando voltar.
    Desconectado,
    Reconectado,
}

// Estado compartilhado com as funções que o C chama. Um cliente por processo.
static MEMORIA: Mutex<[u8; 0x10000]> = Mutex::new([0; 0x10000]);
static EVENTOS: Mutex<Vec<Evento>> = Mutex::new(Vec::new());
static RESPOSTAS: Mutex<Vec<Resposta>> = Mutex::new(Vec::new());
static USER_AGENT: OnceLock<String> = OnceLock::new();

/// Uma resposta HTTP esperando para ser entregue ao rcheevos na thread principal.
struct Resposta {
    entregar: ffi::RespostaDoServidor,
    dados: usize, // o ponteiro do rcheevos, guardado como número para atravessar threads
    status: c_int,
    corpo: Vec<u8>,
}

fn travar<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    // Uma função chamada pelo C não pode entrar em pânico: um Mutex envenenado
    // é aproveitado assim mesmo.
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn texto(p: *const c_char) -> String {
    if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() }
}

fn publicar(e: Evento) {
    travar(&EVENTOS).push(e);
}

extern "C" fn ler_memoria(endereco: u32, buffer: *mut u8, n: u32, _c: *mut ffi::rc_client_t) -> u32 {
    let mem = travar(&MEMORIA);
    let mut lidos = 0;
    for i in 0..n {
        let a = endereco as usize + i as usize;
        if a >= mem.len() {
            break;
        }
        unsafe { *buffer.add(i as usize) = mem[a] };
        lidos += 1;
    }
    lidos
}

extern "C" fn chamar_servidor(
    pedido: *const ffi::rc_api_request_t,
    entregar: ffi::RespostaDoServidor,
    dados: *mut c_void,
    _c: *mut ffi::rc_client_t,
) {
    // O pedido só vale durante esta chamada: copia tudo antes de ir para a thread.
    let p = unsafe { &*pedido };
    let url = texto(p.url);
    let corpo = (!p.post_data.is_null()).then(|| texto(p.post_data));
    let tipo = texto(p.content_type);
    let dados = dados as usize;
    std::thread::spawn(move || {
        let (status, resposta) = http(&url, corpo.as_deref(), &tipo);
        travar(&RESPOSTAS).push(Resposta { entregar, dados, status, corpo: resposta });
    });
}

/// Uma chamada HTTP pelo curl do macOS. O corpo (que pode ter a senha) vai
/// pela entrada padrão, nunca pela linha de comando.
pub fn http(url: &str, corpo: Option<&str>, tipo: &str) -> (c_int, Vec<u8>) {
    let agente = USER_AGENT.get().map(String::as_str).unwrap_or("rustnes/0.1");
    let mut cmd = Command::new("curl");
    cmd.args(["-sS", "--max-time", "30", "-A", agente, "-w", "\n%{http_code}"]);
    if corpo.is_some() {
        let tipo = if tipo.is_empty() { "application/x-www-form-urlencoded" } else { tipo };
        cmd.args(["-H", &format!("Content-Type: {tipo}"), "--data-binary", "@-"]);
    }
    cmd.arg(url).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    let Ok(mut filho) = cmd.spawn() else { return (ffi::RESPOSTA_ERRO_DE_REDE, Vec::new()) };
    if let (Some(c), Some(mut entrada)) = (corpo, filho.stdin.take()) {
        let _ = entrada.write_all(c.as_bytes());
    }
    let Ok(saida) = filho.wait_with_output() else { return (ffi::RESPOSTA_ERRO_DE_REDE, Vec::new()) };
    // A última linha é o código HTTP que o -w acrescentou.
    let mut corpo = saida.stdout;
    let Some(fim) = corpo.iter().rposition(|&b| b == b'\n') else {
        return (ffi::RESPOSTA_ERRO_DE_REDE, Vec::new());
    };
    let codigo: c_int = String::from_utf8_lossy(&corpo[fim + 1..]).trim().parse().unwrap_or(0);
    corpo.truncate(fim);
    if codigo == 0 { (ffi::RESPOSTA_ERRO_DE_REDE, Vec::new()) } else { (codigo, corpo) }
}

extern "C" fn ao_entrar(resultado: c_int, erro: *const c_char, c: *mut ffi::rc_client_t, _d: *mut c_void) {
    let r = if resultado == 0 {
        let u = unsafe { ffi::rc_client_get_user_info(c) };
        Ok(if u.is_null() { String::new() } else { texto(unsafe { (*u).display_name }) })
    } else {
        Err(texto(erro))
    };
    publicar(Evento::Entrou(r));
}

extern "C" fn ao_carregar(resultado: c_int, erro: *const c_char, c: *mut ffi::rc_client_t, _d: *mut c_void) {
    let r = if resultado == 0 {
        let g = unsafe { ffi::rc_client_get_game_info(c) };
        Ok(if g.is_null() { String::new() } else { texto(unsafe { (*g).title }) })
    } else {
        Err(texto(erro))
    };
    publicar(Evento::JogoCarregado(r));
}

extern "C" fn ao_evento(e: *const ffi::rc_client_event_t, _c: *mut ffi::rc_client_t) {
    let e = unsafe { &*e };
    match e.tipo {
        ffi::EVENTO_CONQUISTA if !e.achievement.is_null() => {
            let a = unsafe { &*e.achievement };
            publicar(Evento::Conquista {
                titulo: texto(a.title),
                descricao: texto(a.description),
                pontos: a.points,
                vitoria: a.tipo == ffi::TIPO_VITORIA,
            });
        }
        ffi::EVENTO_MAESTRIA => publicar(Evento::Maestria),
        ffi::EVENTO_ERRO_DO_SERVIDOR => publicar(Evento::Conexao(Conexao::ErroDoServidor)),
        ffi::EVENTO_DESCONECTADO => publicar(Evento::Conexao(Conexao::Desconectado)),
        ffi::EVENTO_RECONECTADO => publicar(Evento::Conexao(Conexao::Reconectado)),
        _ => {}
    }
}

extern "C" fn ao_log(msg: *const c_char, _c: *const ffi::rc_client_t) {
    eprintln!("rcheevos: {}", texto(msg));
}

/// O hash que o RetroAchievements usa para reconhecer uma ROM de NES: o MD5
/// do conteúdo, sem o cabeçalho iNES.
pub fn hash_da_rom(dados: &[u8]) -> Option<String> {
    let mut hash = [0 as c_char; 33];
    let ok = unsafe {
        ffi::rc_hash_generate_from_buffer(hash.as_mut_ptr(), ffi::RC_CONSOLE_NINTENDO, dados.as_ptr(), dados.len())
    };
    (ok != 0).then(|| texto(hash.as_ptr()))
}

pub struct RetroConquistas {
    cliente: *mut ffi::rc_client_t,
    /// A ROM inteira: o rcheevos calcula o hash a partir dela.
    rom: Option<Vec<u8>>,
    pub jogo_carregado: bool,
}

impl RetroConquistas {
    pub fn novo() -> Self {
        let cliente = unsafe { ffi::rc_client_create(ler_memoria, chamar_servidor) };
        assert!(!cliente.is_null(), "rc_client_create falhou");
        unsafe {
            ffi::rc_client_set_event_handler(cliente, ao_evento);
            ffi::rc_client_set_hardcore_enabled(cliente, 0);
            ffi::rc_client_enable_logging(cliente, ffi::LOG_AVISOS, ao_log);
        }
        // O RetroAchievements exige um nome de cliente próprio e estável.
        let mut clausula = vec![0 as c_char; 64];
        unsafe { ffi::rc_client_get_user_agent_clause(cliente, clausula.as_mut_ptr(), clausula.len()) };
        let clausula = texto(clausula.as_ptr());
        let _ = USER_AGENT.set(format!("rustnes/{} (macOS) {clausula}", env!("CARGO_PKG_VERSION")));
        Self { cliente, rom: None, jogo_carregado: false }
    }

    pub fn entrar_com_senha(&mut self, usuario: &str, senha: &str) {
        let (u, s) = (CString::new(usuario).unwrap_or_default(), CString::new(senha).unwrap_or_default());
        unsafe {
            ffi::rc_client_begin_login_with_password(self.cliente, u.as_ptr(), s.as_ptr(), ao_entrar, std::ptr::null_mut())
        };
    }

    pub fn entrar_com_token(&mut self, usuario: &str, token: &str) {
        let (u, t) = (CString::new(usuario).unwrap_or_default(), CString::new(token).unwrap_or_default());
        unsafe {
            ffi::rc_client_begin_login_with_token(self.cliente, u.as_ptr(), t.as_ptr(), ao_entrar, std::ptr::null_mut())
        };
    }

    /// O nome de quem está conectado e os pontos dele no modo softcore.
    pub fn conta(&self) -> Option<(String, u32)> {
        let u = unsafe { ffi::rc_client_get_user_info(self.cliente) };
        (!u.is_null()).then(|| unsafe { (texto((*u).display_name), (*u).score_softcore) })
    }

    /// O usuário e o token de quem entrou (para guardar; a senha nunca é guardada).
    pub fn credenciais(&self) -> Option<(String, String)> {
        let u = unsafe { ffi::rc_client_get_user_info(self.cliente) };
        (!u.is_null()).then(|| unsafe { (texto((*u).username), texto((*u).token)) })
    }

    /// Identifica a ROM e baixa as conquistas dela.
    pub fn carregar_jogo(&mut self, caminho: &Path) {
        self.descarregar_jogo();
        let Ok(dados) = std::fs::read(caminho) else { return };
        let c = CString::new(caminho.to_string_lossy().as_bytes()).unwrap_or_default();
        let rom = self.rom.insert(dados);
        unsafe {
            ffi::rc_client_begin_identify_and_load_game(
                self.cliente,
                ffi::RC_CONSOLE_NINTENDO,
                c.as_ptr(),
                rom.as_ptr(),
                rom.len(),
                ao_carregar,
                std::ptr::null_mut(),
            )
        };
    }

    pub fn descarregar_jogo(&mut self) {
        if self.jogo_carregado || self.rom.is_some() {
            unsafe { ffi::rc_client_unload_game(self.cliente) };
        }
        self.jogo_carregado = false;
        self.rom = None;
    }

    /// Depois de cada quadro emulado: o retrato da memória e a conferência das conquistas.
    pub fn quadro(&mut self, nes: &Nes) {
        {
            let mut mem = travar(&MEMORIA);
            // RAM (com os espelhos) e a RAM do cartucho, onde moram as
            // variáveis que as conquistas observam.
            for a in (0x0000..0x2000u16).chain(0x6000..0x8000u16) {
                mem[a as usize] = nes.bus.espiar(a);
            }
        }
        self.entregar_respostas();
        unsafe { ffi::rc_client_do_frame(self.cliente) };
    }

    /// Sem jogo rodando (pausa, hub): mantém a conexão viva.
    pub fn ocioso(&mut self) {
        self.entregar_respostas();
        unsafe { ffi::rc_client_idle(self.cliente) };
    }

    fn entregar_respostas(&mut self) {
        let prontas = std::mem::take(&mut *travar(&RESPOSTAS));
        for r in prontas {
            let resposta = ffi::rc_api_server_response_t {
                body: r.corpo.as_ptr() as *const c_char,
                body_length: r.corpo.len(),
                http_status_code: r.status,
            };
            (r.entregar)(&resposta, r.dados as *mut c_void);
        }
    }

    pub fn eventos(&mut self) -> Vec<Evento> {
        let eventos = std::mem::take(&mut *travar(&EVENTOS));
        for e in &eventos {
            if let Evento::JogoCarregado(Ok(_)) = e {
                self.jogo_carregado = true;
            }
        }
        eventos
    }

    /// O número do jogo carregado no RetroAchievements.
    pub fn jogo_id(&self) -> Option<u32> {
        if unsafe { ffi::rc_client_is_game_loaded(self.cliente) } == 0 {
            return None;
        }
        let g = unsafe { ffi::rc_client_get_game_info(self.cliente) };
        (!g.is_null()).then(|| unsafe { (*g).id })
    }

    /// (desbloqueadas, total) do jogo carregado.
    pub fn progresso(&self) -> Option<(u32, u32)> {
        if unsafe { ffi::rc_client_is_game_loaded(self.cliente) } == 0 {
            return None;
        }
        let mut r = ffi::rc_client_user_game_summary_t::default();
        unsafe { ffi::rc_client_get_user_game_summary(self.cliente, &mut r) };
        (r.num_core_achievements > 0).then_some((r.num_unlocked_achievements, r.num_core_achievements))
    }
}

impl Drop for RetroConquistas {
    fn drop(&mut self) {
        unsafe { ffi::rc_client_destroy(self.cliente) };
    }
}

/// ~/.rustnes/retroachievements.txt: o usuário e o token (nunca a senha).
fn arquivo_de_credenciais() -> PathBuf {
    pastas::base().join("retroachievements.txt")
}

pub fn credenciais_salvas() -> Option<(String, String)> {
    let texto = std::fs::read_to_string(arquivo_de_credenciais()).ok()?;
    let campo = |nome: &str| {
        texto.lines().find_map(|l| l.strip_prefix(nome)?.strip_prefix('=').map(|v| v.trim().to_string()))
    };
    Some((campo("usuario")?, campo("token")?))
}

pub fn esquecer_credenciais() -> std::io::Result<()> {
    match std::fs::remove_file(arquivo_de_credenciais()) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

pub fn salvar_credenciais(usuario: &str, token: &str) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let arquivo = arquivo_de_credenciais();
    std::fs::create_dir_all(pastas::base())?;
    std::fs::write(&arquivo, format!("usuario={usuario}\ntoken={token}\n"))?;
    // Só o dono lê: o token dá acesso à conta.
    std::fs::set_permissions(&arquivo, std::fs::Permissions::from_mode(0o600))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn layout_das_structs_bate_com_o_c() {
        // Os números saíram de um programa C compilado com o rc_client.h
        // (offsetof e sizeof no macOS de 64 bits). Se o rcheevos mudar uma
        // struct numa versão nova, este teste avisa antes de dar defeito.
        use std::mem::size_of;
        assert_eq!(size_of::<ffi::rc_client_achievement_t>(), 104);
        assert_eq!(size_of::<ffi::rc_client_user_t>(), 56);
        assert_eq!(size_of::<ffi::rc_client_game_t>(), 40);
        assert_eq!(size_of::<ffi::rc_api_server_response_t>(), 24);
        assert_eq!(std::mem::size_of::<ffi::rc_client_user_game_summary_t>(), 40);
        assert_eq!(std::mem::size_of::<ffi::rc_client_event_t>(), 56);
        assert_eq!(std::mem::offset_of!(ffi::rc_client_achievement_t, measured_percent), 48);
        assert_eq!(std::mem::offset_of!(ffi::rc_client_achievement_t, unlock_time), 64);
        assert_eq!(std::mem::offset_of!(ffi::rc_client_achievement_t, tipo), 84);
        assert_eq!(std::mem::offset_of!(ffi::rc_client_achievement_t, badge_url), 88);
    }

    #[test]
    fn hash_da_rom_ignora_o_cabecalho() {
        // O MD5 destes 16 KB, calculado à parte com o hashlib do Python.
        let corpo: Vec<u8> = (0..=255u8).cycle().take(16384).collect();
        let mut rom = b"NES\x1a\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00".to_vec();
        rom.extend(&corpo);
        assert_eq!(hash_da_rom(&rom).as_deref(), Some("3df67097cee5e4cea36e0f941c134ffc"));
        assert_eq!(hash_da_rom(&rom), hash_da_rom(&corpo), "com ou sem cabeçalho, o mesmo jogo");
    }

    #[test]
    fn cliente_nasce_e_morre() {
        // Cria e destrói o rc_client de verdade, sem rede: prova que o C linkou.
        let ra = RetroConquistas::novo();
        assert!(ra.progresso().is_none(), "sem jogo carregado");
        assert!(ra.credenciais().is_none(), "sem login");
    }
}
