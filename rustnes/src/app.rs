//! A janela do rustnes: o hub das fitas, o jogo com a barra do tempo, o menu
//! de pausa, o volume, os avisos e o RetroAchievements. Tudo num laço de 60
//! quadros por segundo.

use crate::audio::{self, Som};
use crate::avisos::{self, Avisos};
use crate::catalogo::Catalogo;
use crate::config::Config;
use crate::configuracoes::{Configuracoes, EstadoRa, Pedido};
use crate::depurador;
use crate::desenho::{Quadro, encurtar, largura_do_texto};
use crate::entrada::{Acao, Entrada, Leitor};
use crate::gamepad::Gamepads;
use crate::hub::{Escolha, Hub};
use crate::idioma::{self, t};
use crate::janela;
use crate::menu::{self, Menu, Resultado};
use crate::nes::Nes;
use crate::notificacoes::Notificacoes;
use crate::ppu::{ALTURA, LARGURA};
use crate::ra::{self, Evento, RetroConquistas};
use crate::sessao::Sessao;
use crate::tempo::TempoDeJogo;
use minifb::{InputCallback, Key, KeyRepeat, ScaleMode, Window, WindowOptions};
use std::cell::RefCell;
use std::error::Error;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Recebe do minifb o texto digitado (já com acentos e maiúsculas), para os
/// campos de usuário e senha. `Rc<RefCell>`: o minifb fica com uma ponta e a
/// janela com a outra, as duas na mesma thread.
struct Digitado(Rc<RefCell<String>>);

impl InputCallback for Digitado {
    fn add_char(&mut self, c: u32) {
        if let Some(c) = char::from_u32(c).filter(|c| !c.is_control()) {
            self.0.borrow_mut().push(c);
        }
    }
}

const ESCALA: usize = 3;
/// A barra do tempo, em cima da tela do jogo.
const BARRA: usize = 12;

pub struct Opcoes {
    pub rom: Option<PathBuf>,
    /// Linhas escondidas em cima e embaixo (o overscan da TV).
    pub corte: usize,
    pub som: bool,
    pub rastrear: bool,
}

enum Tela {
    Hub,
    Jogo(Box<Sessao>),
}

struct App {
    janela: Window,
    leitor: Leitor,
    som: Option<Som>,
    ra: Option<RetroConquistas>,
    config: Config,
    corte: usize,
    rastrear: bool,
    tela: Tela,
    hub: Option<Hub>,
    /// O que o RetroAchievements sabe das fitas (None com ele desligado).
    catalogo: Option<Catalogo>,
    menu: Option<Menu>,
    configuracoes: Option<Configuracoes>,
    ra_estado: EstadoRa,
    digitado: Rc<RefCell<String>>,
    avisos: Avisos,
    notificacoes: Notificacoes,
    ver_tiles: bool,
    buffer_jogo: Vec<u32>,
    buffer_hub: Vec<u32>,
    buffer_tiles: Vec<u32>,
}

pub fn rodar(op: Opcoes) -> Result<(), Box<dyn Error>> {
    calar_panicos_das_capas();
    let config = Config::carregar();

    let gamepads = match Gamepads::abrir(&config.perfis_controle) {
        Ok(g) => Some(g),
        Err(e) => {
            eprintln!("controle USB: {e}");
            None
        }
    };
    let som = if op.som {
        Som::abrir(config.volume).map_err(|e| eprintln!("sem som: {e}")).ok()
    } else {
        None
    };
    let (l, a) = (LARGURA, BARRA + ALTURA - 2 * op.corte);
    // Redimensionável: a imagem estica até o tamanho da janela sem distorcer,
    // com faixas pretas onde sobra. Abre do tamanho que você deixou da última vez.
    let opcoes = WindowOptions { resize: true, scale_mode: ScaleMode::AspectRatioStretch, ..Default::default() };
    let mut janela = Window::new("rustnes", config.janela_largura, config.janela_altura, opcoes)?;
    janela.set_target_fps(60);
    janela.set_background_color(0, 0, 0);
    janela::permitir_tela_cheia(janela.get_window_handle());
    if config.tela_cheia {
        janela::alternar_tela_cheia(janela.get_window_handle());
    }
    let digitado = Rc::new(RefCell::new(String::new()));
    janela.set_input_callback(Box::new(Digitado(Rc::clone(&digitado))));

    let mut app = App {
        janela,
        leitor: Leitor::novo(gamepads),
        som,
        ra: None,
        config,
        corte: op.corte,
        rastrear: op.rastrear,
        tela: Tela::Hub,
        hub: None,
        menu: None,
        configuracoes: None,
        ra_estado: EstadoRa::default(),
        digitado,
        avisos: Avisos::default(),
        catalogo: None,
        notificacoes: Notificacoes::default(),
        ver_tiles: false,
        buffer_jogo: vec![0; l * a],
        buffer_hub: vec![0; l * ESCALA * a * ESCALA],
        buffer_tiles: vec![0; LARGURA * ALTURA],
    };
    if app.config.ra_ligado {
        app.ligar_ra();
    }
    match op.rom {
        Some(rom) => app.abrir_jogo(rom),
        None => app.ir_para_o_hub(None),
    }
    app.laco();
    app.encerrar();
    Ok(())
}

/// Jogos com ROM danificada podem travar a CPU emulada. Nas threads que tiram
/// capas isso é esperado: o pânico é capturado e não precisa sujar o terminal.
fn calar_panicos_das_capas() {
    let padrao = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if !std::thread::current().name().is_some_and(|n| n.starts_with("capas")) {
            padrao(info);
        }
    }));
}

impl App {
    fn laco(&mut self) {
        while self.janela.is_open() {
            let digitando = self
                .configuracoes
                .as_ref()
                .is_some_and(|c| c.digitando(self.config.ra_ligado, &self.ra_estado));
            let mut entrada = self.leitor.ler(&self.janela, digitando);
            // Nas fitas não há jogo para receber o Select: sozinho, ele abre (e
            // fecha) o menu, como o P. No jogo, o Select é do NES, e o menu
            // continua sendo Start+Select.
            if matches!(self.tela, Tela::Hub) && entrada.tem(Acao::Select) && !entrada.tem(Acao::Menu) {
                entrada.acoes.push(Acao::Menu);
            }
            let texto = std::mem::take(&mut *self.digitado.borrow_mut());
            let apagar = digitando && self.janela.is_key_pressed(Key::Backspace, KeyRepeat::Yes);

            if entrada.tem(Acao::TelaCheia) {
                janela::alternar_tela_cheia(self.janela.get_window_handle());
            }
            if self.configuracoes.is_some() {
                self.quadro_de_configuracoes(&entrada, &texto, apagar);
            }

            // L/R no controle ou - e = no teclado: volume a qualquer momento.
            if self.menu.is_none() && self.configuracoes.is_none() {
                let passos = entrada.tem(Acao::VolumeMais) as i32 - entrada.tem(Acao::VolumeMenos) as i32;
                if passos != 0 {
                    self.config.volume = menu::mudar_volume(self.config.volume, passos);
                    self.aplicar_volume();
                    let barra = menu::barra_de_volume(self.config.volume);
                    self.avisos.trocar(format!("{} {barra}", t().volume.to_uppercase()));
                }
            }

            // Cada notificação de conquista toca o som no quadro em que aparece.
            if self.notificacoes.atualizar(Instant::now())
                && let Some(som) = &self.som
            {
                som.tocar_efeito(&audio::som_de_conquista(som.taxa));
            }

            let continuar = match self.tela {
                Tela::Hub => self.quadro_do_hub(&entrada),
                Tela::Jogo(_) => self.quadro_do_jogo(&entrada),
            };
            self.tratar_eventos_do_ra();
            if !continuar {
                break;
            }
        }
    }

    fn encerrar(&mut self) {
        if let Tela::Jogo(s) = &mut self.tela
            && let Err(e) = s.salvar()
        {
            eprintln!("não consegui salvar: {e}");
        }
        // Lembra a janela como você deixou: em tela cheia ou do tamanho que
        // arrastou (o tamanho da tela cheia não conta).
        self.config.tela_cheia = janela::em_tela_cheia(self.janela.get_window_handle());
        if !self.config.tela_cheia {
            let (l, a) = self.janela.get_size();
            if l >= 256 && a >= 236 {
                (self.config.janela_largura, self.config.janela_altura) = (l, a);
            }
        }
        if let Err(e) = self.config.salvar() {
            eprintln!("não consegui salvar a configuração: {e}");
        }
    }

    fn aplicar_volume(&self) {
        if let Some(som) = &self.som {
            som.mudar_volume(self.config.volume);
        }
    }

    /// Liga o RetroAchievements. Com um token guardado, já entra na conta; sem
    /// ele, o cliente só nasce quando você entrar pela tela de Configurações.
    fn ligar_ra(&mut self) {
        let Some((usuario, token)) = ra::credenciais_salvas() else { return };
        let mut cliente = RetroConquistas::novo();
        cliente.entrar_com_token(&usuario, &token);
        if let Tela::Jogo(s) = &self.tela {
            cliente.carregar_jogo(&s.rom);
        }
        self.ra = Some(cliente);
        self.ra_estado = EstadoRa { entrando: true, ..Default::default() };
    }

    fn abrir_configuracoes(&mut self) {
        self.configuracoes = Some(Configuracoes::nova(&self.config.ra_usuario));
    }

    fn quadro_de_configuracoes(&mut self, entrada: &Entrada, texto: &str, apagar: bool) {
        let Some(c) = &mut self.configuracoes else { return };
        let pedido =
            c.atualizar(entrada, texto, apagar, &mut self.config.volume, self.config.ra_ligado, &self.ra_estado);
        self.aplicar_volume();
        match pedido {
            Pedido::Nada => {}
            Pedido::Fechar => self.configuracoes = None,
            Pedido::MudarIdioma(passos) => {
                let novo = idioma::atual().proximo(passos);
                idioma::definir(novo);
                self.config.idioma = novo;
            }
            Pedido::AlternarTelaCheia => janela::alternar_tela_cheia(self.janela.get_window_handle()),
            Pedido::AlternarConquistas => {
                self.config.ra_ligado = !self.config.ra_ligado;
                self.ra = None;
                self.ra_estado = EstadoRa::default();
                self.catalogo = None;
                if self.config.ra_ligado {
                    self.ligar_ra();
                    self.ligar_catalogo();
                }
            }
            Pedido::Entrar { usuario, senha } => {
                let cliente = self.ra.get_or_insert_with(RetroConquistas::novo);
                cliente.entrar_com_senha(&usuario, &senha);
                // O rcheevos espera o login terminar antes de identificar o jogo.
                if let Tela::Jogo(s) = &self.tela {
                    cliente.carregar_jogo(&s.rom);
                }
                self.config.ra_usuario = usuario;
                self.ra_estado = EstadoRa { entrando: true, ..Default::default() };
            }
            Pedido::SairDaConta => {
                if let Err(e) = ra::esquecer_credenciais() {
                    eprintln!("não consegui apagar o token: {e}");
                }
                self.ra = None;
                self.ra_estado = EstadoRa::default();
                if let Some(c) = &self.catalogo {
                    c.recarregar_progresso(); // sem token: as fitas voltam a só "TEM RA"
                }
                self.avisos.enfileirar(t().aviso_saiu_da_conta, 2.5, avisos::BRANCO);
            }
        }
    }

    fn ir_para_o_hub(&mut self, selecionar: Option<PathBuf>) {
        if let Some(ra) = &mut self.ra {
            // O que você desbloqueou nesta partida já aparece na fita.
            if let (Some(c), Some(jogo), Some((feitas, total))) = (&self.catalogo, ra.jogo_id(), ra.progresso()) {
                c.anotar(jogo, feitas, total);
            }
            ra.descarregar_jogo();
        }
        let hub = self.hub.get_or_insert_with(|| Hub::abrir(&self.config.pasta_roms));
        if let Some(rom) = selecionar {
            hub.selecionar(&rom);
        }
        hub.pausar_capas(false);
        self.tela = Tela::Hub;
        self.janela.set_title("rustnes");
        self.ligar_catalogo();
    }

    /// Com o RetroAchievements ligado, começa a descobrir quais fitas têm conquistas.
    fn ligar_catalogo(&mut self) {
        if self.config.ra_ligado
            && self.catalogo.is_none()
            && let Some(hub) = &self.hub
        {
            self.catalogo = Some(Catalogo::abrir(hub.jogos.iter().map(|j| j.rom.clone()).collect()));
        }
    }

    fn abrir_jogo(&mut self, rom: PathBuf) {
        match Sessao::abrir(&rom) {
            Ok(mut sessao) => {
                sessao.nes.rastrear = self.rastrear;
                if let Some(hub) = &self.hub {
                    hub.pausar_capas(true);
                }
                if let Some(ra) = &mut self.ra {
                    ra.carregar_jogo(&rom);
                }
                self.janela.set_title(&format!("rustnes · {}", sessao.nome));
                self.tela = Tela::Jogo(Box::new(sessao));
            }
            Err(e) => {
                self.avisos.enfileirar((t().aviso_nao_abriu)(&e.to_string()), 3.0, avisos::VERMELHO);
                self.ir_para_o_hub(Some(rom));
            }
        }
    }

    /// O que o RetroAchievements contou neste quadro vira aviso na tela. A
    /// conquista do tipo "vitória" (a de zerar o jogo) para o relógio.
    fn tratar_eventos_do_ra(&mut self) {
        let Some(ra) = &mut self.ra else { return };
        for evento in ra.eventos() {
            match evento {
                Evento::Entrou(Ok(nome)) => {
                    // Guarda (ou renova) o token: da próxima vez entra sozinho.
                    if let Some((usuario, token)) = ra.credenciais() {
                        if let Err(e) = ra::salvar_credenciais(&usuario, &token) {
                            eprintln!("não consegui guardar o token: {e}");
                        }
                        self.config.ra_usuario = usuario;
                    }
                    self.ra_estado = EstadoRa { conta: ra.conta(), entrando: false, erro: None };
                    // Um login novo (pelas Configurações): as fitas passam a
                    // mostrar o progresso desta conta.
                    if let Some(c) = &self.catalogo
                        && c.sem_conta()
                    {
                        c.recarregar_progresso();
                    }
                    self.avisos.enfileirar((t().aviso_ola)(&nome), 2.5, avisos::BRANCO);
                }
                Evento::Entrou(Err(e)) => {
                    eprintln!("RetroAchievements: {e}");
                    self.ra_estado = EstadoRa { conta: None, entrando: false, erro: Some(e) };
                    self.avisos.enfileirar(t().aviso_ra_nao_entrou, 3.0, avisos::VERMELHO);
                }
                Evento::JogoCarregado(Ok(_)) => {
                    let texto = match ra.progresso() {
                        Some((feitas, total)) => (t().aviso_ra_progresso)(feitas, total),
                        None => t().aviso_ra_sem_conquistas.to_string(),
                    };
                    self.avisos.enfileirar(texto, 3.0, avisos::BRANCO);
                }
                Evento::JogoCarregado(Err(e)) => {
                    eprintln!("RetroAchievements: {e}");
                    // A ROM não bate com nenhuma conhecida: danificada, hack ou tradução.
                    self.avisos.enfileirar(t().aviso_rom_nao_reconhecida, 3.0, avisos::VERMELHO);
                }
                Evento::Conquista { titulo, descricao, pontos, vitoria } => {
                    println!("conquista: {titulo} ({pontos} pontos): {descricao}");
                    self.ra_estado.conta = ra.conta(); // os pontos mudaram
                    self.notificacoes.conquista(&titulo, &descricao, pontos);
                    if vitoria
                        && let Tela::Jogo(sessao) = &mut self.tela
                        && !sessao.tempo.zerado
                    {
                        sessao.tempo.zerado = true;
                        let _ = sessao.salvar();
                        let texto = (t().aviso_zerado_em)(&sessao.tempo.texto());
                        self.avisos.enfileirar(texto, 5.0, avisos::OURO);
                    }
                }
                Evento::Maestria => {
                    let jogo = if let Tela::Jogo(s) = &self.tela { s.nome.clone() } else { String::new() };
                    self.notificacoes.maestria(&jogo);
                }
                Evento::Conexao(c) => {
                    let texto = match c {
                        ra::Conexao::ErroDoServidor => t().aviso_erro_do_servidor,
                        ra::Conexao::Desconectado => t().aviso_desconectado,
                        ra::Conexao::Reconectado => t().aviso_reconectado,
                    };
                    self.avisos.enfileirar(texto, 3.0, avisos::BRANCO);
                }
            }
        }
    }

    /// Um quadro no hub. Devolve false para fechar o rustnes.
    fn quadro_do_hub(&mut self, entrada: &Entrada) -> bool {
        if let Some(ra) = &mut self.ra {
            ra.ocioso();
        }
        if self.configuracoes.is_some() {
            // A tela de configurações já cuidou da entrada neste quadro.
        } else if let Some(m) = &mut self.menu {
            match m.atualizar(entrada, &mut self.config.volume) {
                Resultado::Fechar => self.menu = None,
                Resultado::Configuracoes => self.abrir_configuracoes(),
                Resultado::Sair => return false,
                _ => {}
            }
            self.aplicar_volume();
        } else {
            let hub = self.hub.as_mut().expect("o hub existe nesta tela");
            match hub.atualizar(entrada) {
                Escolha::Jogar(rom) => {
                    self.abrir_jogo(rom);
                    return true;
                }
                Escolha::Menu => self.menu = Some(Menu::do_hub()),
                Escolha::Sair => return false,
                Escolha::Nada => {}
            }
        }

        let controles = self.leitor.gamepads.as_ref().map(|g| g.conectados()).unwrap_or_default();
        let tela_cheia = janela::em_tela_cheia(self.janela.get_window_handle());
        let (l, a) = (LARGURA * ESCALA, (BARRA + ALTURA - 2 * self.corte) * ESCALA);
        let mut q = Quadro::novo(&mut self.buffer_hub, l, a);
        if let Some(hub) = &mut self.hub {
            hub.desenhar(&mut q, &controles, self.catalogo.as_ref());
        }
        if let Some(c) = &self.configuracoes {
            c.desenhar(&mut q, 3, self.config.volume, tela_cheia, self.config.ra_ligado, &self.ra_estado);
        } else if let Some(m) = &self.menu {
            m.desenhar(&mut q, 3, self.config.volume, false);
        }
        self.avisos.desenhar(&mut q, 3);
        self.notificacoes.desenhar(&mut q, 3, 0);
        let _ = self.janela.update_with_buffer(&self.buffer_hub, l, a);
        true
    }

    /// Um quadro com um jogo aberto. Devolve false para fechar o rustnes.
    fn quadro_do_jogo(&mut self, entrada: &Entrada) -> bool {
        let Tela::Jogo(sessao) = &mut self.tela else { return true };

        if self.configuracoes.is_some() {
            // Jogo pausado: a tela de configurações já cuidou da entrada.
            if let Some(ra) = &mut self.ra {
                ra.ocioso();
            }
        } else if let Some(m) = &mut self.menu {
            if let Some(ra) = &mut self.ra {
                ra.ocioso();
            }
            let resultado = m.atualizar(entrada, &mut self.config.volume);
            // Não dá para chamar self.aplicar_volume() aqui: ele pede o `self`
            // inteiro, e a sessão (dentro de self.tela) está emprestada. Campos
            // diferentes, o compilador aceita.
            if let Some(som) = &self.som {
                som.mudar_volume(self.config.volume);
            }
            match resultado {
                Resultado::Nada => {}
                Resultado::Fechar => self.menu = None,
                Resultado::AlternarZerado => {
                    sessao.tempo.zerado = !sessao.tempo.zerado;
                    let _ = sessao.salvar();
                    let texto = if sessao.tempo.zerado {
                        (t().aviso_zerado_em)(&sessao.tempo.texto())
                    } else {
                        t().aviso_tempo_voltou.to_string()
                    };
                    self.menu = None;
                    self.avisos.enfileirar(texto, 3.0, avisos::OURO);
                }
                Resultado::Configuracoes => {
                    // Abre por cima; ao fechar, o menu de pausa continua ali embaixo.
                    self.configuracoes = Some(Configuracoes::nova(&self.config.ra_usuario));
                }
                Resultado::Reiniciar => {
                    if let Err(e) = sessao.reiniciar() {
                        eprintln!("não consegui reiniciar: {e}");
                    }
                    self.menu = None;
                }
                Resultado::Biblioteca => {
                    let _ = sessao.salvar();
                    let rom = sessao.rom.clone();
                    self.menu = None;
                    self.ir_para_o_hub(Some(rom));
                    return true;
                }
                Resultado::Sair => return false,
            }
        } else if entrada.tem(Acao::Menu) || self.janela.is_key_pressed(Key::Escape, KeyRepeat::No) {
            self.menu = Some(Menu::do_jogo());
        } else {
            if self.janela.is_key_pressed(Key::Tab, KeyRepeat::No) {
                self.ver_tiles = !self.ver_tiles;
            }
            // Um jogo com a ROM danificada pode travar a CPU. Em vez de fechar
            // o rustnes, avisa e volta para as fitas.
            let [j1, j2] = entrada.nes;
            if let Err(panico) = catch_unwind(AssertUnwindSafe(|| sessao.quadro(j1, j2))) {
                let motivo = panico
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| panico.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_default();
                eprintln!("o jogo travou: {motivo}");
                let _ = sessao.tempo.salvar();
                let rom = sessao.rom.clone();
                self.ir_para_o_hub(Some(rom));
                self.avisos.enfileirar(t().aviso_travou, 4.0, avisos::VERMELHO);
                return true;
            }
            if let Some(ra) = &mut self.ra {
                ra.quadro(&sessao.nes);
            }
            if let Some(som) = &self.som {
                tocar(som, &mut sessao.nes);
            }
        }

        let Tela::Jogo(sessao) = &self.tela else { return true };
        let imagem: &[u32] = if self.ver_tiles {
            depurador::pattern_tables(sessao.nes.bus.cartucho.as_ref(), &mut self.buffer_tiles);
            &self.buffer_tiles
        } else {
            sessao.nes.tela()
        };
        let progresso = self.ra.as_ref().and_then(|r| r.progresso());
        let tela_cheia = janela::em_tela_cheia(self.janela.get_window_handle());
        // Com as configurações abertas, o menu de pausa fica escondido embaixo.
        let menu = if self.configuracoes.is_some() { None } else { self.menu.as_ref() };
        let (l, a) = compor_jogo(
            &mut self.buffer_jogo,
            imagem,
            self.corte,
            &sessao.nome,
            &sessao.tempo,
            progresso,
            menu,
            self.config.volume,
            &mut self.avisos,
            &self.notificacoes,
        );
        if let Some(c) = &self.configuracoes {
            let mut q = Quadro::novo(&mut self.buffer_jogo, l, a);
            c.desenhar(&mut q, 1, self.config.volume, tela_cheia, self.config.ra_ligado, &self.ra_estado);
        }
        let _ = self.janela.update_with_buffer(&self.buffer_jogo, l, a);
        true
    }
}

/// Monta o que aparece com um jogo aberto: a barra do tempo, a tela do NES
/// sem o overscan e, por cima, o menu, os avisos e as notificações de conquista. Devolve (largura, altura).
/// O modo de captura sem janela usa a mesma função.
#[allow(clippy::too_many_arguments)]
pub fn compor_jogo(
    buffer: &mut Vec<u32>,
    imagem: &[u32],
    corte: usize,
    nome: &str,
    tempo: &TempoDeJogo,
    conquistas: Option<(u32, u32)>,
    menu: Option<&Menu>,
    volume: f32,
    avisos: &mut Avisos,
    notificacoes: &Notificacoes,
) -> (usize, usize) {
    let (l, a) = (LARGURA, BARRA + ALTURA - 2 * corte);
    buffer.resize(l * a, 0);
    buffer[BARRA * LARGURA..].copy_from_slice(&imagem[corte * LARGURA..(ALTURA - corte) * LARGURA]);
    let mut q = Quadro::novo(buffer, l, a);
    desenhar_barra(&mut q, nome, tempo, conquistas);
    if let Some(m) = menu {
        m.desenhar(&mut q, 1, volume, tempo.zerado);
    }
    avisos.desenhar(&mut q, 1);
    notificacoes.desenhar(&mut q, 1, BARRA as i32);
    (l, a)
}

/// Monta o hub sem janela, para conferir: espera as capas das fitas visíveis.
/// `cursor`: a posição da fita escolhida, ou o começo do nome do jogo.
pub fn capturar_hub(arquivo: &std::path::Path, cursor: &str) -> Result<(), Box<dyn Error>> {
    calar_panicos_das_capas();
    let config = Config::carregar();
    let mut hub = Hub::abrir(&config.pasta_roms);
    let posicao = cursor.parse().ok().or_else(|| {
        let nome = cursor.to_lowercase();
        hub.jogos.iter().position(|j| j.nome.to_lowercase().starts_with(&nome))
    });
    if let Some(j) = posicao.and_then(|i| hub.jogos.get(i)) {
        let rom = j.rom.clone();
        hub.selecionar(&rom);
    }
    let (l, a) = (LARGURA * ESCALA, (BARRA + ALTURA - 16) * ESCALA);
    let mut buffer = vec![0u32; l * a];
    let inicio = Instant::now();
    while !hub.capas_visiveis_prontas() && inicio.elapsed() < Duration::from_secs(90) {
        std::thread::sleep(Duration::from_millis(100));
    }
    // Com o RA ligado, espera também o catálogo das conquistas.
    let catalogo = config.ra_ligado.then(|| Catalogo::abrir(hub.jogos.iter().map(|j| j.rom.clone()).collect()));
    while catalogo.as_ref().is_some_and(|c| !c.pronto()) && inicio.elapsed() < Duration::from_secs(90) {
        std::thread::sleep(Duration::from_millis(100));
    }
    let mut q = Quadro::novo(&mut buffer, l, a);
    hub.desenhar(&mut q, &[], catalogo.as_ref());
    depurador::salvar_bmp(arquivo, &buffer, l, a)?;
    Ok(())
}

/// Manda o som do quadro para a placa e ajusta a taxa para a fila não secar.
/// A janela anda a 60 quadros por segundo e o NES a 60,1: sem ajuste, a fila
/// secaria aos poucos. Mexer na taxa em até 0,5% é imperceptível.
fn tocar(som: &Som, nes: &mut Nes) {
    if nes.bus.apu.taxa == 0.0 {
        nes.bus.apu.taxa = som.taxa as f64;
    }
    som.enviar(&nes.bus.apu.amostras);
    nes.bus.apu.amostras.clear();
    let alvo = som.taxa as f64 / 20.0;
    let ajuste = ((alvo - som.na_fila() as f64) / alvo * 0.005).clamp(-0.005, 0.005);
    nes.bus.apu.taxa = som.taxa as f64 * (1.0 + ajuste);
}

/// A barra do topo: o tempo de jogo à esquerda; à direita, as conquistas do
/// RetroAchievements (se o jogo tiver) ou o nome do jogo.
fn desenhar_barra(q: &mut Quadro, nome: &str, tempo: &TempoDeJogo, conquistas: Option<(u32, u32)>) {
    q.retangulo(0, 0, q.largura as i32, BARRA as i32, 0x0C0C16);
    q.retangulo(0, BARRA as i32 - 1, q.largura as i32, 1, 0x2C2C48);
    let (rotulo, cor) = if tempo.zerado { (t().zerado, 0xFFD040) } else { (t().tempo, 0x80E0A0) };
    let usado = q.texto(4, 2, &format!("{rotulo} {}", tempo.texto()), cor, 1);
    let (direita, cor) = match conquistas {
        Some((feitas, total)) => (format!("RA {feitas}/{total}"), 0xFFD040),
        None => {
            let espaco = (q.largura as i32 - usado - 16) / 8;
            (encurtar(nome, espaco.max(0) as usize), 0x8890B0)
        }
    };
    let l = largura_do_texto(&direita, 1);
    q.texto(q.largura as i32 - 4 - l, 2, &direita, cor, 1);
}
