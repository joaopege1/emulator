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
//!
//! Teclas: setas, X = A, Z = B, Enter = Start, Shift direito = Select,
//! Tab troca a visão (jogo ou tiles), Esc sai.

mod apu;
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
use std::path::Path;

const ESCALA: usize = 3;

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
    // As telas de depuração desenham aqui; a do jogo vem pronta da PPU.
    let mut depuracao = vec![0u32; LARGURA * ALTURA];

    if tem("--capturar") {
        let arquivo = valor("--capturar").ok_or("--capturar precisa do nome do arquivo")?;
        let quadros: u32 = valor("--quadros").map(|n| n.parse()).transpose()?.unwrap_or(60);
        for _ in 0..quadros {
            nes.quadro();
        }
        let tela = imagem(visao, &nes, &mut depuracao);
        depurador::salvar_bmp(Path::new(arquivo), tela, LARGURA, ALTURA)?;
        println!("Gravei {arquivo}");
        return Ok(());
    }

    let mut janela = Window::new(
        visao.titulo(),
        LARGURA * ESCALA,
        ALTURA * ESCALA,
        WindowOptions::default(),
    )?;
    janela.set_target_fps(60);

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
        let tela = imagem(visao, &nes, &mut depuracao);
        janela.update_with_buffer(tela, LARGURA, ALTURA)?;
    }

    Ok(())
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
