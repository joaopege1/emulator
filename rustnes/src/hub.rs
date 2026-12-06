//! O hub: as fitas de todos os jogos da pasta, num carrossel. A etiqueta de
//! cada fita é a tela de título do próprio jogo, que o emulador tira sozinho
//! numa thread de fundo (rodando o jogo sem janela) e guarda em ~/.rustnes/capas.

use crate::cartucho::Cartucho;
use crate::depurador;
use crate::desenho::{Quadro, encurtar, escurecer};
use crate::entrada::{Acao, Entrada};
use crate::mapper;
use crate::nes::Nes;
use crate::pastas;
use crate::ppu::{ALTURA, LARGURA};
use crate::sessao::nome_do_jogo;
use crate::tempo::TempoDeJogo;
use std::collections::{HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

/// A capa tem a tela do jogo sem as 8 linhas de cima e de baixo (overscan).
pub const CAPA_L: usize = LARGURA;
pub const CAPA_A: usize = ALTURA - 16;

pub struct Jogo {
    pub rom: PathBuf,
    pub nome: String,
    pub mapper: u8,
    pub tempo: TempoDeJogo,
}

enum Capa {
    Pronta(Vec<u32>),
    /// O jogo travou rodando sozinho: provavelmente a ROM está danificada.
    Falhou,
}

pub enum Escolha {
    Nada,
    Jogar(PathBuf),
    Menu,
    Sair,
}

pub struct Hub {
    pub jogos: Vec<Jogo>,
    pub pasta: PathBuf,
    cursor: usize,
    /// Onde o carrossel está desenhado; anda até o cursor aos poucos.
    posicao: f32,
    capas: HashMap<PathBuf, Capa>,
    pedidas: HashSet<PathBuf>,
    fabrica: FabricaDeCapas,
}

impl Hub {
    /// Lê a pasta e fica com os jogos que o rustnes consegue rodar.
    pub fn abrir(pasta: &Path) -> Self {
        let mut jogos = Vec::new();
        if let Ok(entradas) = std::fs::read_dir(pasta) {
            for e in entradas.flatten() {
                let rom = e.path();
                if !rom.is_file() || e.file_name().to_string_lossy().starts_with('.') {
                    continue;
                }
                let Ok(cart) = Cartucho::abrir(&rom) else { continue };
                if !mapper::SUPORTADOS.contains(&cart.mapper) {
                    continue;
                }
                jogos.push(Jogo {
                    nome: nome_do_jogo(&rom),
                    mapper: cart.mapper,
                    tempo: TempoDeJogo::carregar(&pastas::tempo(&rom)),
                    rom,
                });
            }
        }
        jogos.sort_by_key(|j| j.nome.to_lowercase());
        Self {
            jogos,
            pasta: pasta.to_path_buf(),
            cursor: 0,
            posicao: 0.0,
            capas: HashMap::new(),
            pedidas: HashSet::new(),
            fabrica: FabricaDeCapas::nova(2),
        }
    }

    /// Põe o cursor na fita deste jogo (ao voltar de uma partida, por exemplo).
    pub fn selecionar(&mut self, rom: &Path) {
        if let Some(i) = self.jogos.iter().position(|j| j.rom == rom) {
            self.cursor = i;
            self.posicao = i as f32;
            self.jogos[i].tempo = TempoDeJogo::carregar(&pastas::tempo(rom));
        }
    }

    /// Para a fábrica de capas enquanto um jogo roda: a CPU fica para ele.
    pub fn pausar_capas(&self, pausar: bool) {
        self.fabrica.pausada.store(pausar, Ordering::Relaxed);
    }

    pub fn atualizar(&mut self, entrada: &Entrada) -> Escolha {
        if self.jogos.is_empty() {
            return match entrada.acoes.first() {
                Some(Acao::Voltar) => Escolha::Sair,
                Some(Acao::Menu) => Escolha::Menu,
                _ => Escolha::Nada,
            };
        }
        let ultimo = self.jogos.len() - 1;
        for a in &entrada.acoes {
            match a {
                Acao::Esquerda => self.cursor = self.cursor.saturating_sub(1),
                Acao::Direita => self.cursor = (self.cursor + 1).min(ultimo),
                Acao::Cima => self.cursor = self.letra_anterior(),
                Acao::Baixo => self.cursor = self.proxima_letra(),
                Acao::Confirmar => return Escolha::Jogar(self.jogos[self.cursor].rom.clone()),
                Acao::Menu => return Escolha::Menu,
                Acao::Voltar => return Escolha::Sair,
                _ => {}
            }
        }
        Escolha::Nada
    }

    fn inicial(&self, i: usize) -> char {
        self.jogos[i].nome.chars().next().unwrap_or(' ').to_ascii_uppercase()
    }

    /// ↓ pula para a primeira fita da próxima letra.
    fn proxima_letra(&self) -> usize {
        let atual = self.inicial(self.cursor);
        (self.cursor..self.jogos.len()).find(|&i| self.inicial(i) != atual).unwrap_or(self.cursor)
    }

    /// ↑ volta para a primeira fita da letra anterior (ou desta, se não estiver nela).
    fn letra_anterior(&self) -> usize {
        let mut i = self.cursor;
        if i > 0 && self.inicial(i - 1) == self.inicial(i) {
            while i > 0 && self.inicial(i - 1) == self.inicial(self.cursor) {
                i -= 1;
            }
            return i;
        }
        if i == 0 {
            return 0;
        }
        i -= 1;
        let letra = self.inicial(i);
        while i > 0 && self.inicial(i - 1) == letra {
            i -= 1;
        }
        i
    }

    /// Já chegaram as capas das 5 fitas que aparecem na tela?
    pub fn capas_visiveis_prontas(&mut self) -> bool {
        self.cuidar_das_capas();
        let de = self.cursor.saturating_sub(2);
        let ate = (self.cursor + 3).min(self.jogos.len());
        self.jogos[de..ate].iter().all(|j| self.capas.contains_key(&j.rom))
    }

    /// Pede as capas das fitas perto do cursor e recolhe as que ficaram prontas.
    fn cuidar_das_capas(&mut self) {
        while let Ok((rom, capa)) = self.fabrica.prontas.try_recv() {
            self.capas.insert(rom, capa.map_or(Capa::Falhou, Capa::Pronta));
        }
        // As mais distantes primeiro: a fábrica pega do fim da fila, então as
        // mais próximas do cursor saem antes.
        let mut novas = Vec::new();
        for d in (0..=6).rev() {
            for i in [self.cursor as isize - d, self.cursor as isize + d] {
                if let Some(j) = usize::try_from(i).ok().and_then(|i| self.jogos.get(i))
                    && !self.pedidas.contains(&j.rom)
                {
                    self.pedidas.insert(j.rom.clone());
                    novas.push(j.rom.clone());
                }
            }
        }
        if !novas.is_empty() {
            self.fabrica.pedidos.lock().unwrap().extend(novas);
        }
    }

    pub fn desenhar(&mut self, q: &mut Quadro, controles: &[String]) {
        self.cuidar_das_capas();
        self.posicao += (self.cursor as f32 - self.posicao) * 0.25;

        // Fundo: um degradê do azul-noite ao preto.
        for y in 0..q.altura {
            let t = y as f32 / q.altura as f32;
            let cor = escurecer(0x24244A, 1.0 - 0.75 * t);
            q.px[y * q.largura..(y + 1) * q.largura].fill(cor);
        }
        let l = q.largura as i32;

        q.texto_com_sombra(32, 22, "RUSTNES", 0xE84848, 4);
        let contagem = format!("{} FITAS", self.jogos.len());
        q.texto_com_sombra(l - 32 - crate::desenho::largura_do_texto(&contagem, 2), 30, &contagem, 0xC8C8D8, 2);
        let linha_controles = if controles.is_empty() {
            "CONTROLE: TECLADO".to_string()
        } else {
            controles.iter().enumerate().map(|(i, n)| format!("P{}: {}", i + 1, n)).collect::<Vec<_>>().join("  ")
        };
        q.texto(32, 64, &encurtar(&linha_controles.to_uppercase(), 44), 0x8890B0, 2);

        if self.jogos.is_empty() {
            q.texto_centrado(l / 2, 300, "NENHUM JOGO NA PASTA", 0xFFFFFF, 3);
            q.texto_centrado(l / 2, 340, &encurtar(&self.pasta.display().to_string(), 44), 0x9090A0, 2);
            return;
        }

        // O carrossel: da fita mais longe para a mais perto, para a do meio ficar por cima.
        let centro_y = 300;
        let mut ordem: Vec<usize> = (0..self.jogos.len())
            .filter(|&i| (i as f32 - self.posicao).abs() < 3.5)
            .collect();
        ordem.sort_by(|a, b| {
            let da = (*a as f32 - self.posicao).abs();
            let db = (*b as f32 - self.posicao).abs();
            db.partial_cmp(&da).unwrap()
        });
        for i in ordem {
            let d = i as f32 - self.posicao;
            let perto = d.abs().min(1.0);
            let escala = 1.0 - 0.45 * perto;
            let afastamento = if d.abs() <= 1.0 { d * 235.0 } else { d.signum() * (235.0 + (d.abs() - 1.0) * 150.0) };
            let brilho = 1.0 - 0.55 * perto;
            let capa = self.capas.get(&self.jogos[i].rom);
            fita(q, l / 2 + afastamento as i32, centro_y, escala, brilho, capa, &self.jogos[i].nome);
        }

        // As informações da fita escolhida.
        let jogo = &self.jogos[self.cursor];
        q.texto_centrado(l / 2, 506, &encurtar(&jogo.nome, 30), 0xFFFFFF, 3);
        let (texto_tempo, cor) = if jogo.tempo.zerado {
            (format!("ZERADO EM {}", jogo.tempo.texto()), 0xFFD040)
        } else if jogo.tempo.quadros == 0 {
            ("NUNCA JOGADO".to_string(), 0x9090A0)
        } else {
            (format!("TEMPO {}", jogo.tempo.texto()), 0x80E0A0)
        };
        q.texto_centrado(l / 2, 546, &texto_tempo, cor, 2);
        let detalhe = format!("{} DE {}  ·  MAPPER {}", self.cursor + 1, self.jogos.len(), jogo.mapper);
        q.texto_centrado(l / 2, 574, &detalhe, 0x7078A0, 2);

        q.texto_centrado(l / 2, 632, "< > ESCOLHER   ^ v LETRA   ENTER/A JOGAR", 0xA8A8C0, 2);
        q.texto_centrado(l / 2, 660, "P MENU E CONFIGURAÇÕES   F TELA CHEIA", 0xA8A8C0, 2);
    }
}

/// O ícone do app: uma fita com a etiqueta "RUST NES" sobre um fundo
/// azul-noite, em `lado`×`lado`. Os cantos arredondados (com transparência)
/// são feitos depois, no empacotamento.
pub fn icone(lado: usize) -> Vec<u32> {
    let mut etiqueta = vec![0u32; CAPA_L * CAPA_A];
    {
        let mut q = Quadro::novo(&mut etiqueta, CAPA_L, CAPA_A);
        for y in 0..CAPA_A {
            let cor = escurecer(0x2A2A60, 1.0 - 0.5 * y as f32 / CAPA_A as f32);
            q.retangulo(0, y as i32, CAPA_L as i32, 1, cor);
        }
        q.texto_centrado(CAPA_L as i32 / 2, 40, "RUST", 0xF07830, 7);
        q.texto_centrado(CAPA_L as i32 / 2, 124, "NES", 0xF0F0F0, 7);
    }

    let mut px = vec![0u32; lado * lado];
    let mut q = Quadro::novo(&mut px, lado, lado);
    for y in 0..lado {
        let cor = escurecer(0x34346A, 1.0 - 0.6 * y as f32 / lado as f32);
        q.retangulo(0, y as i32, lado as i32, 1, cor);
    }
    let escala = lado as f32 * 0.62 / 370.0;
    fita(&mut q, lado as i32 / 2, lado as i32 / 2, escala, 1.0, Some(&Capa::Pronta(etiqueta)), "");
    px
}

/// Uma fita genérica, desenhada à mão: corpo cinza, ranhuras embaixo e a
/// etiqueta com a tela do jogo. Em escala 1, a etiqueta tem o tamanho real
/// da tela do NES (256×224).
fn fita(q: &mut Quadro, cx: i32, cy: i32, escala: f32, brilho: f32, capa: Option<&Capa>, nome: &str) {
    let s = |v: f32| (v * escala) as i32;
    let (w, h) = (s(304.0), s(370.0));
    let (x, y) = (cx - w / 2, cy - h / 2);
    let cor = |c: u32| escurecer(c, brilho);

    q.retangulo(x, y, w, h, cor(0x9C9CA0));
    q.retangulo(x, y, w, s(16.0), cor(0x8A8A90)); // a "testa" da fita
    q.retangulo(x + s(20.0), y + s(26.0), s(264.0), s(232.0), cor(0x2C2C30)); // moldura da etiqueta
    let (lx, ly, ll, la) = (x + s(24.0), y + s(30.0), s(256.0), s(224.0));
    match capa {
        Some(Capa::Pronta(px)) => {
            q.imagem(lx, ly, px, CAPA_L, CAPA_A, ll, la);
            if brilho < 1.0 {
                q.escurecer(lx, ly, ll, la, brilho);
            }
        }
        Some(Capa::Falhou) => {
            q.retangulo(lx, ly, ll, la, cor(0x501818));
            let e = if escala > 0.8 { 2 } else { 1 };
            q.texto_centrado(cx, ly + la / 2 - 8 * e, "ROM DANIFICADA?", cor(0xFFB0B0), e);
        }
        None => {
            q.retangulo(lx, ly, ll, la, cor(0x18183A));
            let e = if escala > 0.8 { 2 } else { 1 };
            q.texto_centrado(cx, ly + la / 2 - 8 * e, &encurtar(nome, (ll / (8 * e)) as usize - 1), cor(0xC0C0E0), e);
        }
    }
    // Ranhuras de segurar, embaixo da etiqueta.
    for k in 0..5 {
        q.retangulo(x + s(34.0), y + s(278.0 + k as f32 * 15.0), w - s(68.0), s(5.0), cor(0x78787E));
    }
    q.moldura(x, y, w, h, s(3.0).max(1), cor(0x505058));
}

/// Gera as capas em threads separadas, sem travar o hub.
struct FabricaDeCapas {
    pedidos: Arc<Mutex<Vec<PathBuf>>>,
    prontas: mpsc::Receiver<(PathBuf, Option<Vec<u32>>)>,
    pausada: Arc<AtomicBool>,
}

impl FabricaDeCapas {
    fn nova(threads: usize) -> Self {
        let pedidos: Arc<Mutex<Vec<PathBuf>>> = Arc::default();
        let pausada: Arc<AtomicBool> = Arc::default();
        let (tx, prontas) = mpsc::channel();
        for n in 0..threads {
            let (pedidos, pausada, tx) = (Arc::clone(&pedidos), Arc::clone(&pausada), tx.clone());
            std::thread::Builder::new()
                .name(format!("capas-{n}"))
                .spawn(move || {
                    loop {
                        if pausada.load(Ordering::Relaxed) {
                            std::thread::sleep(Duration::from_millis(200));
                            continue;
                        }
                        let rom = pedidos.lock().unwrap().pop();
                        match rom {
                            Some(rom) => {
                                let capa = capa(&rom);
                                if tx.send((rom, capa)).is_err() {
                                    return; // o hub acabou
                                }
                            }
                            None => std::thread::sleep(Duration::from_millis(50)),
                        }
                    }
                })
                .expect("não consegui criar a thread das capas");
        }
        Self { pedidos, prontas, pausada }
    }
}

/// A capa de um jogo: do disco, se já foi feita; senão, rodando o jogo.
fn capa(rom: &Path) -> Option<Vec<u32>> {
    let arquivo = pastas::capa(rom);
    if let Ok((px, l, a)) = depurador::ler_bmp(&arquivo)
        && (l, a) == (CAPA_L, CAPA_A)
    {
        return Some(px);
    }
    // Um jogo com a ROM danificada pode travar a CPU (um opcode JAM, por
    // exemplo). O pânico fica preso aqui e vira "sem capa".
    let px = catch_unwind(AssertUnwindSafe(|| tirar_capa(rom))).ok().flatten()?;
    if let Some(pasta) = arquivo.parent() {
        let _ = std::fs::create_dir_all(pasta);
    }
    let _ = depurador::salvar_bmp(&arquivo, &px, CAPA_L, CAPA_A);
    Some(px)
}

/// Roda o jogo uns 15 segundos sem janela e fica com o quadro mais colorido:
/// em geral é a tela de título.
fn tirar_capa(rom: &Path) -> Option<Vec<u32>> {
    let mut nes = Nes::novo(Cartucho::abrir(rom).ok()?).ok()?;
    let mut melhor: Option<(usize, Vec<u32>)> = None;
    for quadro in 1..=900 {
        nes.quadro();
        if quadro % 90 == 0 {
            let visivel = &nes.tela()[8 * LARGURA..(ALTURA - 8) * LARGURA];
            let cores = cores_distintas(visivel);
            if melhor.as_ref().is_none_or(|(c, _)| cores > *c) {
                melhor = Some((cores, visivel.to_vec()));
            }
        }
    }
    melhor.map(|(_, px)| px)
}

fn cores_distintas(px: &[u32]) -> usize {
    let mut vistas = HashSet::new();
    for &p in px.iter().step_by(7) {
        vistas.insert(p);
    }
    vistas.len()
}
