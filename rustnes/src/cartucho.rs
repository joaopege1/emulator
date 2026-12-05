//! Passo 1: o arquivo .nes (formato iNES).
//!
//! Um .nes é o conteúdo do cartucho com 16 bytes de cabeçalho na frente:
//!
//!   0-3   "NES" + 0x1A               assinatura
//!   4     PRG-ROM em blocos de 16 KB (o código)
//!   5     CHR-ROM em blocos de 8 KB  (os desenhos; 0 = o cartucho usa CHR-RAM)
//!   6     bit 0 espelhamento, bit 1 bateria, bit 2 trainer,
//!         bit 3 quatro telas, bits 4-7 nibble baixo do mapper
//!   7     bits 4-7 nibble alto do mapper (bits 2-3 = 10 indica NES 2.0)
//!   8-15  extensões que ignoramos por enquanto
//!
//! Depois do cabeçalho vêm o trainer (512 bytes, raro), o PRG e o CHR.

use std::error::Error;
use std::fmt;
use std::path::Path;

pub const KB: usize = 1024;
const CABECALHO: usize = 16;
const TRAINER: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Espelhamento {
    Horizontal,
    Vertical,
    QuatroTelas,
    /// As 4 nametables mostram o mesmo 1 KB: o primeiro (A) ou o segundo (B).
    /// Só o mapper escolhe isso (MMC1, AxROM); o cabeçalho não tem como dizer.
    UmaTelaA,
    UmaTelaB,
}

/// O conteúdo do arquivo, já separado. Quem dá vida a ele é o mapper.
pub struct Cartucho {
    pub mapper: u8,
    pub prg: Vec<u8>,
    /// Os desenhos. Se o cabeçalho diz 0 KB, vem com 8 KB zerados e `chr_ram` ligado:
    /// o próprio jogo desenha os tiles em tempo de execução.
    pub chr: Vec<u8>,
    pub chr_ram: bool,
    pub espelhamento: Espelhamento,
    /// PRG-RAM com bateria: é onde fica o save. O nosso RPG vai precisar disso.
    pub bateria: bool,
}

#[derive(Debug, PartialEq)]
pub enum ErroCartucho {
    /// Outro formato de ROM, comum em cartuchos não licenciados. Não é arquivo estragado.
    Unif,
    SemAssinatura,
    SemPrg,
    Truncado { esperado: usize, tem: usize },
}

impl fmt::Display for ErroCartucho {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Unif => write!(f, "arquivo no formato UNIF, que o rustnes ainda não lê"),
            Self::SemAssinatura => write!(f, "não é um arquivo iNES: faltou \"NES\\x1A\" no começo"),
            Self::SemPrg => write!(f, "o cabeçalho diz 0 KB de PRG: não há código para rodar"),
            Self::Truncado { esperado, tem } => write!(
                f,
                "arquivo cortado: o cabeçalho pede {esperado} bytes, o arquivo tem {tem}"
            ),
        }
    }
}

impl Error for ErroCartucho {}

impl Cartucho {
    pub fn abrir(caminho: &Path) -> Result<Self, Box<dyn Error>> {
        let bytes = std::fs::read(caminho)?;
        Ok(Self::de_bytes(&bytes)?)
    }

    pub fn de_bytes(bytes: &[u8]) -> Result<Self, ErroCartucho> {
        if bytes.starts_with(b"UNIF") {
            return Err(ErroCartucho::Unif);
        }
        if bytes.len() < CABECALHO || &bytes[0..4] != b"NES\x1A" {
            return Err(ErroCartucho::SemAssinatura);
        }

        let tam_prg = bytes[4] as usize * 16 * KB;
        let tam_chr = bytes[5] as usize * 8 * KB;
        let flags6 = bytes[6];
        let flags7 = bytes[7];

        if tam_prg == 0 {
            return Err(ErroCartucho::SemPrg);
        }

        // Dumps antigos gravavam lixo (como "DiskDude!") nos bytes 7 a 15. Se o
        // arquivo não é NES 2.0 e os bytes 12-15 não são zero, o byte 7 não é confiável.
        let nes2 = (flags7 & 0x0C) == 0x08;
        let byte7_confiavel = nes2 || bytes[12..16].iter().all(|&b| b == 0);
        let nibble_alto = if byte7_confiavel { flags7 & 0xF0 } else { 0 };
        let mapper = nibble_alto | (flags6 >> 4);

        let espelhamento = if flags6 & 0b1000 != 0 {
            Espelhamento::QuatroTelas
        } else if flags6 & 0b0001 != 0 {
            Espelhamento::Vertical
        } else {
            Espelhamento::Horizontal
        };

        let tem_trainer = flags6 & 0b0100 != 0;
        let inicio_prg = CABECALHO + if tem_trainer { TRAINER } else { 0 };
        let inicio_chr = inicio_prg + tam_prg;
        let fim = inicio_chr + tam_chr;

        if bytes.len() < fim {
            return Err(ErroCartucho::Truncado { esperado: fim, tem: bytes.len() });
        }

        // Slices (&bytes[a..b]) são janelas sobre o arquivo; .to_vec() copia
        // para um Vec que passa a ser nosso.
        let prg = bytes[inicio_prg..inicio_chr].to_vec();
        let chr_ram = tam_chr == 0;
        let chr = if chr_ram { vec![0; 8 * KB] } else { bytes[inicio_chr..fim].to_vec() };

        Ok(Self {
            mapper,
            prg,
            chr,
            chr_ram,
            espelhamento,
            bateria: flags6 & 0b0010 != 0,
        })
    }

    pub fn nome_mapper(&self) -> &'static str {
        match self.mapper {
            0 => "NROM",
            1 => "MMC1",
            2 => "UxROM",
            3 => "CNROM",
            4 => "MMC3",
            7 => "AxROM",
            11 => "Color Dreams",
            66 => "GxROM",
            71 => "Camerica",
            79 => "NINA",
            _ => "desconhecido",
        }
    }
}

/// "mapper 0 (NROM), PRG 32 KB, CHR 8 KB, vertical": o checkpoint do passo 1.
impl fmt::Display for Cartucho {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let chr = if self.chr_ram { "CHR-RAM" } else { "CHR" };
        let espelhamento = match self.espelhamento {
            Espelhamento::Horizontal => "horizontal",
            Espelhamento::Vertical => "vertical",
            Espelhamento::QuatroTelas => "quatro telas",
            Espelhamento::UmaTelaA | Espelhamento::UmaTelaB => "uma tela",
        };
        write!(
            f,
            "mapper {} ({}), PRG {} KB, {chr} {} KB, {espelhamento}",
            self.mapper,
            self.nome_mapper(),
            self.prg.len() / KB,
            self.chr.len() / KB,
        )?;
        if self.bateria {
            write!(f, ", bateria")?;
        }
        Ok(())
    }
}

/// Fábrica de cartuchos para os testes dos outros módulos.
#[cfg(test)]
pub mod teste {
    use super::*;

    /// Os bytes de um .nes vazio: cabeçalho + PRG + CHR zerados.
    pub fn ines(blocos_prg: u8, blocos_chr: u8, flags6: u8) -> Vec<u8> {
        let mut b = vec![0u8; CABECALHO];
        b[0..4].copy_from_slice(b"NES\x1A");
        b[4] = blocos_prg;
        b[5] = blocos_chr;
        b[6] = flags6;
        b.resize(CABECALHO + blocos_prg as usize * 16 * KB + blocos_chr as usize * 8 * KB, 0);
        b
    }

    /// Um NROM de 32 KB com `programa` em $8000 e o vetor de RESET apontando para lá.
    pub fn com_programa(programa: &[u8]) -> Cartucho {
        let mut b = ines(2, 1, 0b0001);
        let prg = CABECALHO; // onde o PRG começa no arquivo; ele aparece em $8000
        b[prg..prg + programa.len()].copy_from_slice(programa);
        b[prg + 0x7FFC] = 0x00; // $FFFC: byte baixo do RESET
        b[prg + 0x7FFD] = 0x80; // $FFFD: byte alto
        Cartucho::de_bytes(&b).unwrap()
    }
}

#[cfg(test)]
mod testes {
    use super::teste::ines;
    use super::*;

    #[test]
    fn le_nrom_de_32kb_vertical() {
        let cart = Cartucho::de_bytes(&ines(2, 1, 0b0001)).unwrap();
        assert_eq!(cart.mapper, 0);
        assert_eq!(cart.prg.len(), 32 * KB);
        assert_eq!(cart.chr.len(), 8 * KB);
        assert_eq!(cart.espelhamento, Espelhamento::Vertical);
        assert!(!cart.chr_ram);
        assert!(!cart.bateria);
        assert_eq!(cart.to_string(), "mapper 0 (NROM), PRG 32 KB, CHR 8 KB, vertical");
    }

    #[test]
    fn chr_zero_vira_chr_ram() {
        // flags6 = $12: mapper 1 no nibble alto, bit 1 = bateria, horizontal.
        let cart = Cartucho::de_bytes(&ines(8, 0, 0x12)).unwrap();
        assert!(cart.chr_ram);
        assert_eq!(cart.chr.len(), 8 * KB);
        assert_eq!(
            cart.to_string(),
            "mapper 1 (MMC1), PRG 128 KB, CHR-RAM 8 KB, horizontal, bateria"
        );
    }

    #[test]
    fn mapper_junta_os_dois_nibbles() {
        let mut b = ines(2, 1, 0x40); // nibble baixo = 4
        b[7] = 0x10; //                  nibble alto  = 1
        assert_eq!(Cartucho::de_bytes(&b).unwrap().mapper, 0x14);
    }

    #[test]
    fn lixo_no_cabecalho_nao_muda_o_mapper() {
        let mut b = ines(2, 1, 0x40);
        b[7..16].copy_from_slice(b"DiskDude!");
        assert_eq!(Cartucho::de_bytes(&b).unwrap().mapper, 4);
    }

    #[test]
    fn quatro_telas_vence_o_bit_de_espelhamento() {
        let cart = Cartucho::de_bytes(&ines(1, 1, 0b1001)).unwrap();
        assert_eq!(cart.espelhamento, Espelhamento::QuatroTelas);
    }

    #[test]
    fn pula_o_trainer() {
        let mut b = ines(1, 1, 0b0100);
        b.splice(CABECALHO..CABECALHO, [0xAA; TRAINER]);
        b[CABECALHO + TRAINER] = 0x42;
        assert_eq!(Cartucho::de_bytes(&b).unwrap().prg[0], 0x42);
    }

    #[test]
    fn recusa_arquivo_sem_assinatura() {
        assert_eq!(Cartucho::de_bytes(b"oi").err(), Some(ErroCartucho::SemAssinatura));
    }

    #[test]
    fn reconhece_unif() {
        let mut b = b"UNIF".to_vec();
        b.resize(64, 0);
        assert_eq!(Cartucho::de_bytes(&b).err(), Some(ErroCartucho::Unif));
    }

    #[test]
    fn recusa_arquivo_cortado() {
        let mut b = ines(2, 1, 0);
        b.truncate(1000);
        assert_eq!(
            Cartucho::de_bytes(&b).err(),
            Some(ErroCartucho::Truncado { esperado: 16 + 40 * KB, tem: 1000 })
        );
    }
}
