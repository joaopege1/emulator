//! rustnes: um emulador de NES.
//!
//! uso: cargo run -- jogo.nes [--info] [--rastrear] [--tiles] [--capturar arquivo.bmp]
//!
//! --info      só imprime o cabeçalho do cartucho e sai
//! --rastrear  imprime cada instrução antes de executar (é muita coisa:
//!             redirecione para um arquivo, `> rastro.txt`)
//! --tiles     abre direto na visão das pattern tables
//! --capturar  sem abrir janela: roda 1 segundo, grava a visão num BMP e sai
//! --quadros   com --capturar, quantos quadros rodar antes (padrão 60 = 1 s)
//! --roteiro   com --capturar, botões a apertar antes: "START*5,-*60,A+DIREITA*10"
//! --filme     com --capturar, grava também todos os quadros em RGB cru (240 linhas)
//! --sem-corte mostra as 240 linhas, inclusive as 8 de cima e de baixo que a TV escondia
//! --sem-som   não abre a saída de áudio
//! --gravar-som com --capturar, grava o som gerado num WAV
//!
//! Teclas: setas, X = A, Z = B, Enter = Start, Shift direito = Select,
//! Tab troca a visão (jogo ou tiles), Esc sai.
//!
//! Jogos com bateria guardam o save em ~/.rustnes/saves/ ao fechar a janela.

mod apu;
mod audio;
mod bus;
mod cartucho;
mod controle;
mod cpu;
mod depurador;
mod mapper;
mod nes;
mod ppu;

use cartucho::Cartucho;
use minifb::{Key, KeyRepeat, Window, WindowOptions};
use nes::Nes;
use ppu::{ALTURA, LARGURA};
use std::path::{Path, PathBuf};

const ESCALA: usize = 3;

/// As TVs da época escondiam umas 8 linhas em cima e 8 embaixo (o *overscan*),
/// e os jogos contavam com isso. O Final Fantasy, por exemplo, escreve ali a
/// fileira nova do mapa enquanto rola. Como os emuladores fazem no NTSC,
/// mostramos 256×224; `--sem-corte` mostra as 240 linhas que a PPU gera.
const CORTE: usize = 8;

const TECLAS: [(Key, u8); 8] = [
    (Key::X, controle::A),
    (Key::Z, controle::B),
    (Key::RightShift, controle::SELECT),
    (Key::Enter, controle::START),
    (Key::Up, controle::CIMA),
    (Key::Down, controle::BAIXO),
    (Key::Left, controle::ESQUERDA),
    (Key::Right, controle::DIREITA),
];

/// O que a janela mostra. Tab passa para a próxima.
#[derive(Clone, Copy)]
enum Visao {
    Jogo,
    Tiles,
}

impl Visao {
    fn proxima(self) -> Self {
        match self {
            Visao::Jogo => Visao::Tiles,
            Visao::Tiles => Visao::Jogo,
        }
    }

    fn titulo(self) -> &'static str {
        match self {
            Visao::Jogo => "rustnes",
            Visao::Tiles => "rustnes · pattern tables (Tab volta ao jogo)",
        }
    }
}

fn main() {
    // Se `main` devolvesse o Result direto, o Rust imprimiria o erro no formato
    // de depuração ({:?}). Assim sai a mensagem escrita no Display.
    if let Err(erro) = rodar() {
        eprintln!("rustnes: {erro}");
        std::process::exit(1);
    }
}

fn rodar() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let caminho = args.next().ok_or(
        "uso: cargo run -- <jogo.nes> [--info] [--rastrear] [--tiles] [--capturar arquivo.bmp]",
    )?;
    let opcoes: Vec<String> = args.collect();
    let tem = |opcao: &str| opcoes.iter().any(|a| a == opcao);
    let valor = |opcao: &str| {
        let i = opcoes.iter().position(|a| a == opcao)?;
        opcoes.get(i + 1)
    };

    let cart = Cartucho::abrir(Path::new(&caminho))?;
    println!("{cart}");
    if tem("--info") {
        return Ok(());
    }

    let mut nes = Nes::novo(cart)?;
    nes.rastrear = tem("--rastrear");
    println!("RESET → ${:04X}", nes.cpu.pc);

    let mut visao = if tem("--tiles") { Visao::Tiles } else { Visao::Jogo };
    let corte = if tem("--sem-corte") { 0 } else { CORTE };
    // As telas de depuração desenham aqui; a do jogo vem pronta da PPU.
    let mut depuracao = vec![0u32; LARGURA * ALTURA];

    if tem("--capturar") {
        let arquivo = valor("--capturar").ok_or("--capturar precisa do nome do arquivo")?;
        let passos = valor("--roteiro").map(|r| roteiro(r)).transpose()?.unwrap_or_default();
        let padrao = if passos.is_empty() { 60 } else { 0 };
        let quadros: u32 = valor("--quadros").map(|n| n.parse()).transpose()?.unwrap_or(padrao);
        // --filme grava todos os quadros em RGB cru, 256×240×3 bytes cada:
        // ffmpeg -f rawvideo -pix_fmt rgb24 -s 256x240 -r 60 -i filme.raw filme.mp4
        let mut filme = valor("--filme").map(std::fs::File::create).transpose()?;
        let wav = valor("--gravar-som");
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
        let tela = visivel(imagem(visao, &nes, &mut depuracao), corte);
        depurador::salvar_bmp(Path::new(arquivo), tela, LARGURA, ALTURA - 2 * corte)?;
        println!("Gravei {arquivo}");
        return Ok(());
    }

    // O save só existe em cartuchos com bateria (Zelda, Final Fantasy, Dragon Warrior...).
    let save = arquivo_de_save(Path::new(&caminho))
        .filter(|_| nes.bus.cartucho.ram_salva().is_some());
    if let Some(s) = &save {
        match std::fs::read(s) {
            Ok(dados) => {
                nes.bus.cartucho.carregar_ram(&dados);
                println!("save carregado: {}", s.display());
            }
            Err(_) => println!("save novo: {}", s.display()),
        }
    }

    let mut janela = Window::new(
        visao.titulo(),
        LARGURA * ESCALA,
        (ALTURA - 2 * corte) * ESCALA,
        WindowOptions::default(),
    )?;
    janela.set_target_fps(60);

    // Sem placa de som (ou com --sem-som), o jogo roda calado.
    let som = if tem("--sem-som") {
        None
    } else {
        match audio::Som::abrir() {
            Ok(som) => {
                nes.bus.apu.taxa = som.taxa as f64;
                Some(som)
            }
            Err(erro) => {
                eprintln!("sem som: {erro}");
                None
            }
        }
    };

    while janela.is_open() && !janela.is_key_down(Key::Escape) {
        if janela.is_key_pressed(Key::Tab, KeyRepeat::No) {
            visao = visao.proxima();
            janela.set_title(visao.titulo());
        }

        nes.bus.controle1.botoes = TECLAS
            .iter()
            .filter(|(tecla, _)| janela.is_key_down(*tecla))
            .fold(0, |botoes, (_, bit)| botoes | bit);

        nes.quadro();

        if let Some(som) = &som {
            som.enviar(&nes.bus.apu.amostras);
            nes.bus.apu.amostras.clear();
            // A janela anda a 60 quadros por segundo e o NES a 60,1: sem ajuste,
            // a fila de som secaria aos poucos (ou encheria, em outra máquina).
            // Mantemos uns 50 ms na fila mexendo na taxa em até 0,5%, uma
            // diferença de afinação que o ouvido não percebe.
            let alvo = som.taxa as f64 / 20.0;
            let ajuste = ((alvo - som.na_fila() as f64) / alvo * 0.005).clamp(-0.005, 0.005);
            nes.bus.apu.taxa = som.taxa as f64 * (1.0 + ajuste);
        }

        let tela = visivel(imagem(visao, &nes, &mut depuracao), corte);
        janela.update_with_buffer(tela, LARGURA, ALTURA - 2 * corte)?;
    }

    if let Some(s) = &save
        && let Some(ram) = nes.bus.cartucho.ram_salva()
    {
        if let Some(pasta) = s.parent() {
            std::fs::create_dir_all(pasta)?;
        }
        std::fs::write(s, ram)?;
        println!("save gravado: {}", s.display());
    }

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

/// `~/.rustnes/saves/<nome da ROM>.sav`: longe da pasta das ROMs, para não
/// misturar com os arquivos do RetroArch.
fn arquivo_de_save(rom: &Path) -> Option<PathBuf> {
    let casa = std::env::var_os("HOME")?;
    // Não dá para usar with_extension: em "Dr. Mario", o Rust acharia que a
    // extensão é " Mario" e trocaria o nome para "Dr.sav".
    let mut nome = rom.file_stem()?.to_os_string();
    nome.push(".sav");
    Some(PathBuf::from(casa).join(".rustnes").join("saves").join(nome))
}

/// O pedaço da imagem que aparece: sem as `corte` linhas de cima e de baixo.
/// As linhas de um buffer 256 de largura ficam seguidas na memória, então o
/// corte é só uma fatia, sem copiar nada.
fn visivel(tela: &[u32], corte: usize) -> &[u32] {
    &tela[corte * LARGURA..(ALTURA - corte) * LARGURA]
}

/// A imagem da visão escolhida. O `'a` diz ao compilador que a fatia devolvida
/// vem de um dos dois empréstimos (o NES ou o buffer) e vive enquanto eles viverem.
fn imagem<'a>(visao: Visao, nes: &'a Nes, depuracao: &'a mut [u32]) -> &'a [u32] {
    match visao {
        Visao::Jogo => nes.tela(),
        Visao::Tiles => {
            depurador::pattern_tables(nes.bus.cartucho.as_ref(), depuracao);
            depuracao
        }
    }
}
