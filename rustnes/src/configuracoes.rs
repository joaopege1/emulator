//! A tela de Configurações: volume, idioma, tela cheia e o RetroAchievements
//! (ligar ou desligar, entrar com usuário e senha, sair da conta).
//!
//! Nos campos de texto, é só digitar: o cursor parado num campo faz as letras
//! virarem texto (veja `digitando`). A senha não é guardada: só serve para
//! pedir o token ao servidor, e some daqui assim que o pedido sai.

use crate::desenho::{Quadro, encurtar, quebrar};
use crate::entrada::{Acao, Entrada};
use crate::idioma::{self, t};
use crate::menu;

/// O que a tela precisa saber do RetroAchievements para se desenhar.
#[derive(Default)]
pub struct EstadoRa {
    /// Nome e pontos (softcore) de quem está conectado.
    pub conta: Option<(String, u32)>,
    pub entrando: bool,
    pub erro: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Linha {
    Volume,
    Idioma,
    TelaCheia,
    Conquistas,
    Usuario,
    Senha,
    Entrar,
    Conta,
    SairDaConta,
    Voltar,
}

#[derive(Debug, PartialEq)]
pub enum Pedido {
    Nada,
    Fechar,
    /// ← volta um idioma; → e Enter vão para o próximo.
    MudarIdioma(i32),
    AlternarTelaCheia,
    AlternarConquistas,
    Entrar { usuario: String, senha: String },
    SairDaConta,
}

pub struct Configuracoes {
    cursor: usize,
    pub usuario: String,
    senha: String,
}

const MAX_CAMPO: usize = 64;

impl Configuracoes {
    pub fn nova(usuario: &str) -> Self {
        Self { cursor: 0, usuario: usuario.to_string(), senha: String::new() }
    }

    fn linhas(ra_ligado: bool, ra: &EstadoRa) -> Vec<Linha> {
        use Linha::*;
        let mut v = vec![Volume, Idioma, TelaCheia, Conquistas];
        if ra_ligado {
            if ra.conta.is_some() {
                v.extend([Conta, SairDaConta]);
            } else {
                v.extend([Usuario, Senha, Entrar]);
            }
        }
        v.push(Voltar);
        v
    }

    fn atual(&self, ra_ligado: bool, ra: &EstadoRa) -> Linha {
        let linhas = Self::linhas(ra_ligado, ra);
        linhas[self.cursor.min(linhas.len() - 1)]
    }

    /// O cursor está num campo de texto: as letras do teclado viram texto.
    pub fn digitando(&self, ra_ligado: bool, ra: &EstadoRa) -> bool {
        matches!(self.atual(ra_ligado, ra), Linha::Usuario | Linha::Senha)
    }

    /// `texto`: o que foi digitado neste quadro. `apagar`: Backspace.
    pub fn atualizar(
        &mut self,
        entrada: &Entrada,
        texto: &str,
        apagar: bool,
        volume: &mut f32,
        ra_ligado: bool,
        ra: &EstadoRa,
    ) -> Pedido {
        let linhas = Self::linhas(ra_ligado, ra);
        self.cursor = self.cursor.min(linhas.len() - 1);
        if entrada.tem(Acao::Cima) {
            self.cursor = (self.cursor + linhas.len() - 1) % linhas.len();
        }
        if entrada.tem(Acao::Baixo) {
            self.cursor = (self.cursor + 1) % linhas.len();
        }
        if entrada.tem(Acao::Voltar) || entrada.tem(Acao::Menu) {
            return Pedido::Fechar;
        }
        let lado = entrada.tem(Acao::Esquerda) || entrada.tem(Acao::Direita);
        let ok = entrada.tem(Acao::Confirmar);

        match linhas[self.cursor] {
            Linha::Volume => {
                let passos = entrada.tem(Acao::Direita) as i32 - entrada.tem(Acao::Esquerda) as i32;
                *volume = menu::mudar_volume(*volume, passos);
            }
            Linha::Idioma if ok || lado => {
                return Pedido::MudarIdioma(if entrada.tem(Acao::Esquerda) { -1 } else { 1 });
            }
            Linha::TelaCheia if ok || lado => return Pedido::AlternarTelaCheia,
            Linha::Conquistas if ok || lado => return Pedido::AlternarConquistas,
            Linha::Usuario => {
                editar(&mut self.usuario, texto, apagar);
                if ok {
                    self.cursor += 1; // Enter passa para a senha
                }
            }
            Linha::Senha => {
                editar(&mut self.senha, texto, apagar);
                if ok {
                    return self.pedir_entrada(ra);
                }
            }
            Linha::Entrar if ok => return self.pedir_entrada(ra),
            Linha::SairDaConta if ok => return Pedido::SairDaConta,
            Linha::Voltar if ok => return Pedido::Fechar,
            _ => {}
        }
        Pedido::Nada
    }

    fn pedir_entrada(&mut self, ra: &EstadoRa) -> Pedido {
        let usuario = self.usuario.trim().to_string();
        if ra.entrando || usuario.is_empty() || self.senha.is_empty() {
            return Pedido::Nada;
        }
        // A senha sai daqui e não fica guardada em lugar nenhum.
        Pedido::Entrar { usuario, senha: std::mem::take(&mut self.senha) }
    }

    pub fn desenhar(&self, q: &mut Quadro, e: i32, volume: f32, tela_cheia: bool, ra_ligado: bool, ra: &EstadoRa) {
        q.escurecer(0, 0, q.largura as i32, q.altura as i32, 0.3);
        let colunas = (q.largura as i32 / (8 * e) - 2).min(30);
        let largura_texto = (colunas - 4) as usize;
        let linhas = Self::linhas(ra_ligado, ra);
        let cursor = self.cursor.min(linhas.len() - 1);

        let t = t();
        let mut info: Vec<(String, u32)> = Vec::new();
        if ra_ligado {
            for l in quebrar(t.softcore, largura_texto + 1) {
                info.push((l, 0x8890B0));
            }
            if ra.entrando {
                info.push((t.entrando.into(), 0xFFD040));
            } else if let Some(erro) = &ra.erro {
                for l in quebrar(erro, largura_texto).into_iter().take(3) {
                    info.push((l, 0xFF8080));
                }
            }
        }
        let dica = if self.digitando(ra_ligado, ra) { t.dica_digitando } else { t.dica };
        // Usuário e senha alinhados; o campo fica com o que sobra da linha.
        let rotulo = t.usuario.chars().count().max(t.senha.chars().count());
        let largura_campo = largura_texto.saturating_sub(rotulo + 3).max(4);

        let l = colunas * 8 * e;
        let a = (30 + (linhas.len() as i32 + 1) * 12 + info.len() as i32 * 10 + 16) * e;
        let x = (q.largura as i32 - l) / 2;
        let y = ((q.altura as i32 - a) / 2).max(0);
        q.retangulo(x, y, l, a, 0x101030);
        q.moldura(x, y, l, a, e, 0xF0F0F0);
        q.texto_centrado(x + l / 2, y + 6 * e, t.titulo_configuracoes, 0xFFD040, e);

        let mut ly = y + 22 * e;
        for (i, linha) in linhas.iter().enumerate() {
            if *linha == Linha::Conquistas {
                q.texto(x + 6 * e, ly + 2 * e, &"─".repeat(colunas as usize - 2), 0x404068, e);
                q.texto_centrado(x + l / 2, ly, " RETROACHIEVEMENTS ", 0xFFD040, e);
                ly += 12 * e;
            }
            let escolhido = i == cursor;
            if escolhido {
                q.retangulo(x + 2 * e, ly - 2 * e, l - 4 * e, 12 * e, 0x3050A0);
                q.texto(x + 6 * e, ly, ">", 0xFFFFFF, e);
            }
            let texto = match linha {
                Linha::Volume => format!("{} {}", t.volume, menu::barra_de_volume(volume)),
                Linha::Idioma => format!("{}   < {} >", t.idioma, idioma::atual().nome()),
                Linha::TelaCheia => format!("{}   {}", t.tela_cheia, if tela_cheia { t.sim } else { t.nao }),
                Linha::Conquistas => format!("{}   {}", t.conquistas, if ra_ligado { t.ligadas } else { t.desligadas }),
                Linha::Usuario => {
                    format!("{:<rotulo$} {}", t.usuario, campo(&self.usuario, escolhido, false, largura_campo))
                }
                Linha::Senha => format!("{:<rotulo$} {}", t.senha, campo(&self.senha, escolhido, true, largura_campo)),
                Linha::Entrar => if ra.entrando { t.entrando } else { t.entrar }.to_string(),
                Linha::Conta => match &ra.conta {
                    Some((nome, pontos)) => (t.conta)(nome, *pontos),
                    None => String::new(),
                },
                Linha::SairDaConta => t.sair_da_conta.to_string(),
                Linha::Voltar => t.voltar.to_string(),
            };
            let cor = if escolhido { 0xFFFFFF } else { 0xB0B0C0 };
            q.texto(x + 18 * e, ly, &encurtar(&texto, largura_texto), cor, e);
            ly += 12 * e;
        }

        ly += 4 * e;
        for (texto, cor) in &info {
            q.texto(x + 10 * e, ly, &encurtar(texto, largura_texto + 1), *cor, e);
            ly += 10 * e;
        }
        q.texto_centrado(x + l / 2, y + a - 12 * e, dica, 0x7078A0, e);
    }
}

/// Aplica ao campo o que foi digitado e o Backspace.
fn editar(campo: &mut String, texto: &str, apagar: bool) {
    if apagar {
        campo.pop();
    }
    for c in texto.chars().filter(|c| !c.is_control()) {
        if campo.chars().count() < MAX_CAMPO {
            campo.push(c);
        }
    }
}

/// "[joaopege_     ]": o fim do texto, com o cursor quando em foco.
fn campo(valor: &str, foco: bool, segredo: bool, largura: usize) -> String {
    let mut visivel: String = if segredo { "*".repeat(valor.chars().count()) } else { valor.to_string() };
    if foco {
        visivel.push('_');
    }
    let n = visivel.chars().count();
    let fim: String = visivel.chars().skip(n.saturating_sub(largura)).collect();
    format!("[{fim:<largura$}]")
}

#[cfg(test)]
mod testes {
    use super::*;

    fn entrada(acoes: &[Acao]) -> Entrada {
        Entrada { nes: [0, 0], acoes: acoes.to_vec() }
    }

    fn ir_para(c: &mut Configuracoes, linha: Linha, ra: &EstadoRa) {
        c.cursor = Configuracoes::linhas(true, ra).iter().position(|l| *l == linha).unwrap();
    }

    #[test]
    fn digita_usuario_e_senha_e_pede_para_entrar() {
        let ra = EstadoRa::default();
        let mut c = Configuracoes::nova("");
        let mut v = 0.5;
        ir_para(&mut c, Linha::Usuario, &ra);
        assert!(c.digitando(true, &ra));
        c.atualizar(&entrada(&[]), "joaox", false, &mut v, true, &ra);
        c.atualizar(&entrada(&[]), "", true, &mut v, true, &ra); // Backspace
        assert_eq!(c.usuario, "joao");
        c.atualizar(&entrada(&[Acao::Confirmar]), "", false, &mut v, true, &ra);
        c.atualizar(&entrada(&[]), "segredo", false, &mut v, true, &ra);
        let pedido = c.atualizar(&entrada(&[Acao::Confirmar]), "", false, &mut v, true, &ra);
        assert_eq!(pedido, Pedido::Entrar { usuario: "joao".into(), senha: "segredo".into() });
        assert!(c.senha.is_empty(), "a senha não fica guardada");
    }

    #[test]
    fn conectado_mostra_a_conta_e_sair() {
        let ra = EstadoRa { conta: Some(("joao".into(), 42)), ..Default::default() };
        let linhas = Configuracoes::linhas(true, &ra);
        assert!(linhas.contains(&Linha::SairDaConta));
        assert!(!linhas.contains(&Linha::Senha));
    }

    #[test]
    fn conquistas_desligadas_escondem_o_login() {
        let linhas = Configuracoes::linhas(false, &EstadoRa::default());
        assert!(!linhas.contains(&Linha::Usuario));
    }

    #[test]
    fn idioma_anda_para_os_dois_lados() {
        let ra = EstadoRa::default();
        let mut c = Configuracoes::nova("");
        let mut v = 0.5;
        ir_para(&mut c, Linha::Idioma, &ra);
        assert_eq!(c.atualizar(&entrada(&[Acao::Confirmar]), "", false, &mut v, true, &ra), Pedido::MudarIdioma(1));
        assert_eq!(c.atualizar(&entrada(&[Acao::Direita]), "", false, &mut v, true, &ra), Pedido::MudarIdioma(1));
        assert_eq!(c.atualizar(&entrada(&[Acao::Esquerda]), "", false, &mut v, true, &ra), Pedido::MudarIdioma(-1));
    }

    #[test]
    fn senha_aparece_como_asteriscos() {
        assert_eq!(campo("abc", false, true, 6), "[***   ]");
        assert_eq!(campo("abc", true, false, 6), "[abc_  ]");
        assert_eq!(campo("abcdefgh", false, false, 4), "[efgh]");
    }

    #[test]
    fn quebra_nas_palavras() {
        assert_eq!(quebrar("Usuário ou senha inválidos", 12), vec!["Usuário ou", "senha", "inválidos"]);
    }
}
