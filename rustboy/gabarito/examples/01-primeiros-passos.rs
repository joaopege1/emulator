//! Capítulo 3 — os primeiros conceitos de Rust, num arquivo só.
//! Rode com:  cargo run --example 01-primeiros-passos

fn main() {
    // ---------- variáveis ----------
    let x = 10;              // imutável
    let mut y = 10;          // mutável
    y += 5;
    println!("x = {x}, y = {y}");

    // x = 20;               // ← descomente: o compilador recusa

    // ---------- tipos ----------
    let byte: u8 = 255;      // 0 a 255
    let endereco: u16 = 0xC000;
    let indice: usize = 3;
    println!("byte={byte} endereco=0x{endereco:04X} indice={indice}");

    // ---------- funções ----------
    println!("dobro(21) = {}", dobro(21));
    println!("maior(3, 9) = {}", maior(3, 9));

    // ---------- if é uma expressão ----------
    let tamanho = if byte > 128 { "grande" } else { "pequeno" };
    println!("o byte é {tamanho}");

    // ---------- laços ----------
    let mut soma = 0;
    for i in 1..=5 {         // 1, 2, 3, 4, 5
        soma += i;
    }
    println!("1+2+3+4+5 = {soma}");

    let mut n = 0;
    while n < 3 {
        n += 1;
    }
    println!("o while parou em n = {n}");

    // ---------- struct ----------
    let mut cpu = Cpu::nova();
    cpu.a = 0x0F;
    cpu.incrementar_a();
    println!("depois de INC: a = 0x{:02X}", cpu.a);
    println!("o par BC vale 0x{:04X}", cpu.bc());

    // ---------- match ----------
    for endereco in [0x0100u16, 0x8000, 0xC000, 0xFFFF] {
        println!("0x{endereco:04X} é {}", onde_fica(endereco));
    }
}

/// Uma função: tipos obrigatórios na entrada e na saída.
/// A última expressão SEM ponto e vírgula é o valor de retorno.
fn dobro(n: u32) -> u32 {
    n * 2
}

fn maior(a: u32, b: u32) -> u32 {
    if a > b { a } else { b }
}

/// Uma struct: um punhado de campos com nome.
struct Cpu {
    a: u8,
    b: u8,
    c: u8,
}

/// Os métodos ficam num bloco `impl` separado.
impl Cpu {
    /// Sem `self` = função associada. É o construtor.
    fn nova() -> Self {
        Self { a: 0, b: 0x12, c: 0x34 }
    }

    /// `&mut self` = "vou modificar a instância".
    fn incrementar_a(&mut self) {
        self.a = self.a.wrapping_add(1);
    }

    /// `&self` = "só vou ler a instância".
    fn bc(&self) -> u16 {
        ((self.b as u16) << 8) | self.c as u16
    }
}

/// `match` com faixas — o formato exato do mapa de memória do capítulo 6.
fn onde_fica(endereco: u16) -> &'static str {
    match endereco {
        0x0000..=0x7FFF => "cartucho (ROM)",
        0x8000..=0x9FFF => "VRAM",
        0xA000..=0xBFFF => "RAM do cartucho",
        0xC000..=0xDFFF => "WRAM",
        0xFE00..=0xFE9F => "OAM",
        0xFF00..=0xFF7F => "registradores de I/O",
        0xFF80..=0xFFFE => "HRAM",
        0xFFFF => "registrador IE",
        _ => "outra coisa",
    }
}
