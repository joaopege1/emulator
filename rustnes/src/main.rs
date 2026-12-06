//! rustnes: um emulador de NES.
//!
//! uso: cargo run                     abre o hub com as fitas da pasta de ROMs
//!      cargo run -- jogo.nes [opções]  abre direto um jogo
//!
//! --info       só imprime o cabeçalho do cartucho e sai
//! --rastrear   imprime cada instrução antes de executar (é muita coisa:
//!              redirecione para um arquivo, `> rastro.txt`)
//! --idioma pt|en|es      o idioma das telas (o padrão é o das Configurações)
//! --sem-corte  mostra as 240 linhas, inclusive as 8 de cima e de baixo que a TV escondia
//! --sem-som    não abre a saída de áudio
//!
//! Sem janela, para depurar:
//! --capturar arquivo.bmp  roda 1 segundo, grava a tela num BMP e sai
//! --quadros N             com --capturar, quantos quadros rodar (padrão 60 = 1 s)
//! --roteiro "START*5,-*60,A+DIREITA*10"  botões a apertar antes da captura
//! --filme arquivo.raw     grava também todos os quadros em RGB cru (240 linhas)
//! --gravar-som som.wav    grava o som gerado num WAV
//! --tiles                 captura as pattern tables em vez do jogo
//! --com-barra, --com-menu, --aviso "texto"   desenha a barra, o menu ou um aviso
//! --notificacao "Título|Descrição|pontos"     desenha a notificação de conquista
//! --capturar-hub arquivo.bmp [--cursor N|nome] desenha o hub das fitas
//! --testar-controle       registra por 20 s os botões dos controles USB, com os tempos
//!
//! RetroAchievements (modo softcore), também pelo terminal:
//! --ra-login   pede usuário e senha e guarda só o token
//! --ra-sair    apaga o token guardado
//! ROM --ra-testar   entra com o token guardado, carrega a ROM e conta o que o RA respondeu
//! --ouvir-conquista  toca o som de conquista
//! --com-configuracoes      com --capturar, desenha a tela de configurações
//!
//! Teclas: setas, X = A, Z = B, Enter = Start, Shift direito = Select,
//! P = menu de pausa (volume, zerei, configurações, voltar às fitas),
//! menos e igual = volume, F = tela cheia, Tab = ver os tiles do jogo,
//! Esc = menu (no hub, sai).
//! Controle USB (universalgamepad): como o NES; L e R = volume;
//! Start+Select = menu (nas fitas, o Select sozinho já abre o menu).
//! A janela pode ser redimensionada à vontade: a imagem acompanha sem distorcer.
//!
//! Configurações (P → Configurações): volume, tela cheia e o RetroAchievements
//! (ligar/desligar, entrar com usuário e senha, sair da conta).
//! As preferências ficam em ~/.rustnes/config.txt, e os saves, o tempo de
//! jogo e as capas das fitas, em ~/.rustnes/.

mod apu;
mod app;
mod audio;
mod avisos;
mod bus;
mod cartucho;
mod catalogo;
mod config;
mod configuracoes;
mod controle;
mod cpu;
mod depurador;
mod desenho;
mod entrada;
mod gamepad;
mod hub;
mod idioma;
mod janela;
mod mapper;
mod menu;
mod nes;
mod notificacoes;
mod pastas;
mod ppu;
mod ra;
mod sessao;
mod tempo;

use cartucho::Cartucho;
use nes::Nes;
use ppu::{ALTURA, LARGURA};
use std::path::{Path, PathBuf};

/// As TVs da época escondiam umas 8 linhas em cima e 8 embaixo (o *overscan*),
/// e os jogos contavam com isso. O Final Fantasy, por exemplo, escreve ali a
/// fileira nova do mapa enquanto rola. Como os emuladores fazem no NTSC,
/// mostramos 256×224; `--sem-corte` mostra as 240 linhas que a PPU gera.
const CORTE: usize = 8;

fn main() {
    // Se `main` devolvesse o Result direto, o Rust imprimiria o erro no formato
    // de depuração ({:?}). Assim sai a mensagem escrita no Display.
    if let Err(erro) = rodar() {
        eprintln!("rustnes: {erro}");
        std::process::exit(1);
    }
}

fn rodar() -> Result<(), Box<dyn std::error::Error>> {
    // Versões antigas do macOS passam "-psn_0_1234" para apps abertos pelo
    // Finder; não é uma ROM.
    let args: Vec<String> = std::env::args().skip(1).filter(|a| !a.starts_with("-psn")).collect();

    if let Some(arquivo) = valor(&args, "--gerar-icone") {
        let lado = 1024;
        depurador::salvar_bmp(Path::new(arquivo), &hub::icone(lado), lado, lado)?;
        println!("Gravei {arquivo}");
        return Ok(());
    }
    // O idioma das telas: o das Configurações, ou --idioma pt|en|es.
    let idioma = valor(&args, "--idioma").and_then(idioma::Idioma::do_codigo);
    idioma::definir(idioma.unwrap_or_else(|| config::Config::carregar().idioma));
    let rom = args.first().filter(|a| !a.starts_with("--")).map(PathBuf::from);
    let corte = if tem(&args, "--sem-corte") { 0 } else { CORTE };

    if tem(&args, "--testar-controle") {
        return testar_controle();
    }
    if tem(&args, "--ra-login") {
        return entrar_no_retroachievements();
    }
    if tem(&args, "--ra-testar") {
        let rom = rom.ok_or("uso: rustnes ROM --ra-testar")?;
        return testar_retroachievements(&rom);
    }
    if tem(&args, "--ouvir-conquista") {
        let som = audio::Som::abrir(config::Config::carregar().volume)?;
        som.tocar_efeito(&audio::som_de_conquista(som.taxa));
        std::thread::sleep(std::time::Duration::from_millis(1200));
        return Ok(());
    }
    if tem(&args, "--ra-sair") {
        ra::esquecer_credenciais()?;
        println!("Credenciais do RetroAchievements apagadas.");
        return Ok(());
    }

    if let Some(arquivo) = valor(&args, "--capturar-hub") {
        app::capturar_hub(Path::new(arquivo), valor(&args, "--cursor").unwrap_or("0"))?;
        println!("Gravei {arquivo}");
        return Ok(());
    }

    if let Some(rom) = &rom
        && (tem(&args, "--info") || tem(&args, "--capturar"))
    {
        let cart = Cartucho::abrir(rom)?;
        println!("{cart}");
        if tem(&args, "--capturar") {
            capturar(rom, cart, &args, corte)?;
        }
        return Ok(());
    }

    app::rodar(app::Opcoes {
        rom,
        corte,
        som: !tem(&args, "--sem-som"),
        rastrear: tem(&args, "--rastrear"),
    })
}

fn tem(args: &[String], opcao: &str) -> bool {
    args.iter().any(|a| a == opcao)
}

/// O argumento logo depois de `opcao` ("--quadros 600" → "600").
fn valor<'a>(args: &'a [String], opcao: &str) -> Option<&'a str> {
    let i = args.iter().position(|a| a == opcao)?;
    args.get(i + 1).map(String::as_str)
}

/// Pergunta o usuário e a senha do RetroAchievements no terminal (a senha sem
/// aparecer), entra e guarda só o token em ~/.rustnes/retroachievements.txt.
fn entrar_no_retroachievements() -> Result<(), Box<dyn std::error::Error>> {
    use std::io::Write;
    print!("Usuário do RetroAchievements: ");
    std::io::stdout().flush()?;
    let mut usuario = String::new();
    std::io::stdin().read_line(&mut usuario)?;
    let usuario = usuario.trim().to_string();

    print!("Senha (não aparece enquanto você digita): ");
    std::io::stdout().flush()?;
    let tty = || std::fs::File::open("/dev/tty").map(std::process::Stdio::from);
    let _ = std::process::Command::new("stty").arg("-echo").stdin(tty()?).status();
    let mut senha = String::new();
    let lido = std::io::stdin().read_line(&mut senha);
    let _ = std::process::Command::new("stty").arg("echo").stdin(tty()?).status();
    println!();
    lido?;
    let senha = senha.trim_end_matches(['\n', '\r']).to_string();

    let mut ra = ra::RetroConquistas::novo();
    ra.entrar_com_senha(&usuario, &senha);
    drop(senha);
    let inicio = std::time::Instant::now();
    while inicio.elapsed() < std::time::Duration::from_secs(30) {
        ra.ocioso();
        for e in ra.eventos() {
            match e {
                ra::Evento::Entrou(Ok(nome)) => {
                    let (u, token) = ra.credenciais().ok_or("login sem token")?;
                    ra::salvar_credenciais(&u, &token)?;
                    println!("Entrou como {nome}. O token ficou guardado; a senha, não.");
                    return Ok(());
                }
                ra::Evento::Entrou(Err(erro)) => return Err(format!("não entrou: {erro}").into()),
                _ => {}
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    Err("o RetroAchievements não respondeu em 30 segundos".into())
}

/// Entra com o token guardado, carrega a ROM e mostra no terminal tudo o que
/// o RetroAchievements respondeu: serve para entender por que um jogo não
/// mostrou o aviso das conquistas.
fn testar_retroachievements(rom: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let (usuario, token) = ra::credenciais_salvas().ok_or("sem token guardado: entre pelas Configurações")?;
    let mut ra = ra::RetroConquistas::novo();
    ra.entrar_com_token(&usuario, &token);
    ra.carregar_jogo(rom);
    let inicio = std::time::Instant::now();
    while inicio.elapsed() < std::time::Duration::from_secs(30) {
        ra.ocioso();
        for e in ra.eventos() {
            match e {
                ra::Evento::Entrou(r) => println!("login: {r:?}"),
                ra::Evento::JogoCarregado(r) => {
                    println!("jogo: {r:?}");
                    println!("progresso: {:?}", ra.progresso());
                    return Ok(());
                }
                outro => println!("evento: {outro:?}"),
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    Err("o RetroAchievements não respondeu em 30 segundos".into())
}

/// Mostra no terminal, por 20 segundos, cada mudança nos botões dos controles
/// USB, com o tempo em milissegundos e os bytes crus do relatório. No fim, um
/// resumo por botão: toques curtos demais ou buracos no meio de um botão
/// segurado denunciam mau contato. Serve para conferir a calibração do
/// universalgamepad.
fn testar_controle() -> Result<(), Box<dyn std::error::Error>> {
    use gamepad::{Botao, Estado, TODOS};
    use std::time::{Duration, Instant};

    /// Abaixo disso, um toque ou uma soltura não foi feito por um dedo.
    const SUSPEITO: Duration = Duration::from_millis(30);

    #[derive(Default)]
    struct Resumo {
        toques: u32,
        menor_toque: Option<Duration>,
        menor_soltura: Option<Duration>,
        desceu: Option<Instant>,
        subiu: Option<Instant>,
    }
    let menor = |atual: Option<Duration>, d: Duration| Some(atual.map_or(d, |a| a.min(d)));

    let config = config::Config::carregar();
    println!("perfis: {}", config.perfis_controle.display());
    println!("Nos próximos 20 segundos: aperte ← 5 vezes, → 5 vezes, depois segure ← e → por 2 segundos cada.\n");
    let mut g = gamepad::Gamepads::abrir(&config.perfis_controle)?;
    g.registro = Some(Vec::new());
    let mut anterior = [Estado::default(); 2];
    let mut resumo: Vec<(Botao, Resumo)> = TODOS.iter().map(|b| (*b, Resumo::default())).collect();
    let inicio = Instant::now();
    while inicio.elapsed() < Duration::from_secs(20) {
        g.ler();
        for lido in g.registro.as_mut().map(std::mem::take).unwrap_or_default() {
            let (j, e) = (lido.jogador, lido.estado);
            if e == anterior[j] {
                continue;
            }
            let nomes: Vec<String> = TODOS.iter().filter(|b| e.tem(**b)).map(|b| format!("{b:?}")).collect();
            println!(
                "{:>6} ms  P{}  {:?}  {}",
                (lido.quando - inicio).as_millis(),
                j + 1,
                lido.bytes,
                if nomes.is_empty() { "-".into() } else { nomes.join(" ") }
            );
            if j == 0 {
                for (b, r) in &mut resumo {
                    match (anterior[0].tem(*b), e.tem(*b)) {
                        (false, true) => {
                            r.toques += 1;
                            if let Some(s) = r.subiu {
                                r.menor_soltura = menor(r.menor_soltura, lido.quando - s);
                            }
                            r.desceu = Some(lido.quando);
                        }
                        (true, false) => {
                            if let Some(d) = r.desceu {
                                r.menor_toque = menor(r.menor_toque, lido.quando - d);
                            }
                            r.subiu = Some(lido.quando);
                        }
                        _ => {}
                    }
                }
            }
            anterior[j] = e;
        }
        std::thread::sleep(Duration::from_millis(2));
    }

    println!("\nResumo do controle 1 (menor toque = botão apertado; menor soltura = entre dois toques):");
    let ms = |d: Option<Duration>| d.map_or("-".to_string(), |d| format!("{} ms", d.as_millis()));
    for (b, r) in resumo.iter().filter(|(_, r)| r.toques > 0) {
        let suspeito = r.menor_toque.is_some_and(|d| d < SUSPEITO) || r.menor_soltura.is_some_and(|d| d < SUSPEITO);
        println!(
            "  {:<9} {:>3} toques   menor toque {:>7}   menor soltura {:>7}{}",
            format!("{b:?}"),
            r.toques,
            ms(r.menor_toque),
            ms(r.menor_soltura),
            if suspeito { "   <- rápido demais para um dedo: mau contato?" } else { "" }
        );
    }
    println!("conectados: {:?}", g.conectados());
    Ok(())
}

/// O modo sem janela: roda o jogo (apertando os botões do roteiro, se houver)
/// e grava a tela num BMP, e opcionalmente todos os quadros e o som.
fn capturar(
    rom: &Path,
    cart: Cartucho,
    args: &[String],
    corte: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    let arquivo = Path::new(valor(args, "--capturar").ok_or("--capturar precisa do nome do arquivo")?);
    let mut nes = Nes::novo(cart)?;
    nes.rastrear = tem(args, "--rastrear");

    let passos = valor(args, "--roteiro").map(roteiro).transpose()?.unwrap_or_default();
    let padrao = if passos.is_empty() { 60 } else { 0 };
    let quadros: u32 = valor(args, "--quadros").map(str::parse).transpose()?.unwrap_or(padrao);

    // --filme grava todos os quadros em RGB cru, 256×240×3 bytes cada:
    // ffmpeg -f rawvideo -pix_fmt rgb24 -s 256x240 -r 60 -i filme.raw filme.mp4
    let mut filme = valor(args, "--filme").map(std::fs::File::create).transpose()?;
    let wav = valor(args, "--gravar-som");
    const TAXA_WAV: u32 = 44_100;
    if wav.is_some() {
        nes.bus.apu.taxa = TAXA_WAV as f64;
    }
    let mut rodar_quadro = |nes: &mut Nes| -> std::io::Result<()> {
        nes.quadro();
        if let Some(f) = filme.as_mut() {
            let rgb: Vec<u8> =
                nes.tela().iter().flat_map(|&p| [(p >> 16) as u8, (p >> 8) as u8, p as u8]).collect();
            std::io::Write::write_all(f, &rgb)?;
        }
        Ok(())
    };
    for (botoes, n) in passos {
        nes.bus.controle1.botoes = botoes;
        for _ in 0..n {
            rodar_quadro(&mut nes)?;
        }
    }
    nes.bus.controle1.botoes = 0;
    for _ in 0..quadros {
        rodar_quadro(&mut nes)?;
    }

    if let Some(wav) = wav {
        depurador::salvar_wav(Path::new(wav), &nes.bus.apu.amostras, TAXA_WAV)?;
        println!("Gravei {wav}");
    }
    let mut tiles_px = vec![0u32; LARGURA * ALTURA];
    let tela: &[u32] = if tem(args, "--tiles") {
        depurador::pattern_tables(nes.bus.cartucho.as_ref(), &mut tiles_px);
        &tiles_px
    } else {
        nes.tela()
    };
    let com_algo = ["--com-barra", "--com-menu", "--com-configuracoes", "--notificacao"];
    if com_algo.iter().any(|a| tem(args, a)) {
        // Como aparece na janela: a barra do tempo em cima e, se pedido, o menu.
        let menu = tem(args, "--com-menu").then(menu::Menu::do_jogo);
        let tempo = tempo::TempoDeJogo::carregar(&pastas::tempo(rom));
        let mut avisos = avisos::Avisos::default();
        if let Some(t) = valor(args, "--aviso") {
            avisos.enfileirar(t, 3.0, avisos::OURO);
        }
        // --notificacao "Título|Descrição|pontos": a notificação já inteira na tela.
        let mut notificacoes = notificacoes::Notificacoes::default();
        if let Some(t) = valor(args, "--notificacao") {
            let mut partes = t.splitn(3, '|');
            let titulo = partes.next().unwrap_or_default();
            let descricao = partes.next().unwrap_or_default();
            let pontos = partes.next().and_then(|p| p.parse().ok()).unwrap_or(0);
            notificacoes.conquista(titulo, descricao, pontos);
            let t0 = std::time::Instant::now();
            notificacoes.atualizar(t0);
            notificacoes.atualizar(t0 + std::time::Duration::from_secs(1));
        }
        // --conquistas 3/25 simula o progresso do RetroAchievements na barra.
        let conquistas = valor(args, "--conquistas").and_then(|t| {
            let (a, b) = t.split_once('/')?;
            Some((a.parse().ok()?, b.parse().ok()?))
        });
        let mut buffer = Vec::new();
        let config = config::Config::carregar();
        let (l, a) = app::compor_jogo(
            &mut buffer,
            tela,
            corte,
            &sessao::nome_do_jogo(rom),
            &tempo,
            conquistas,
            menu.as_ref(),
            config.volume,
            &mut avisos,
            &notificacoes,
        );
        if tem(args, "--com-configuracoes") {
            let c = configuracoes::Configuracoes::nova(&config.ra_usuario);
            let mut q = desenho::Quadro::novo(&mut buffer, l, a);
            let ra = configuracoes::EstadoRa::default();
            c.desenhar(&mut q, 1, config.volume, false, config.ra_ligado, &ra);
        }
        depurador::salvar_bmp(arquivo, &buffer, l, a)?;
    } else {
        let visivel = &tela[corte * LARGURA..(ALTURA - corte) * LARGURA];
        depurador::salvar_bmp(arquivo, visivel, LARGURA, ALTURA - 2 * corte)?;
    }
    println!("Gravei {}", arquivo.display());
    Ok(())
}

/// Lê um roteiro de botões: "START*5,-*60,A+DIREITA*10" aperta Start por 5
/// quadros, solta por 60 e segura A com a seta para a direita por 10.
fn roteiro(texto: &str) -> Result<Vec<(u8, u32)>, String> {
    texto
        .split(',')
        .map(|passo| {
            let (botoes, quadros) =
                passo.trim().split_once('*').ok_or(format!("passo sem '*': {passo}"))?;
            let quadros = quadros.parse().map_err(|_| format!("quadros inválidos em {passo}"))?;
            let mut bits = 0;
            for nome in botoes.split('+') {
                bits |= match nome {
                    "-" => 0,
                    "A" => controle::A,
                    "B" => controle::B,
                    "SELECT" => controle::SELECT,
                    "START" => controle::START,
                    "CIMA" => controle::CIMA,
                    "BAIXO" => controle::BAIXO,
                    "ESQUERDA" => controle::ESQUERDA,
                    "DIREITA" => controle::DIREITA,
                    outro => return Err(format!("botão desconhecido: {outro}")),
                };
            }
            Ok((bits, quadros))
        })
        .collect()
}
