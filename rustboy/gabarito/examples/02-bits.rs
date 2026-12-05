//! Capítulo 4 — bits, bytes, complemento de dois e endianness.
//! Rode com:  cargo run --example 02-bits

fn main() {
    titulo("1. O MESMO NÚMERO, TRÊS ROUPAS");
    let v: u8 = 0xB0;
    println!("  decimal: {v}");
    println!("  hex:     0x{v:02X}");
    println!("  binário: 0b{v:08b}");

    titulo("2. AS OPERAÇÕES DE BIT");
    let a: u8 = 0b1100_1010;
    let b: u8 = 0b1010_0110;
    println!("  a        = 0b{a:08b}  (0x{a:02X})");
    println!("  b        = 0b{b:08b}  (0x{b:02X})");
    println!("  a & b    = 0b{:08b}   ← AND: 1 só se os DOIS forem 1", a & b);
    println!("  a | b    = 0b{:08b}   ← OR:  1 se QUALQUER um for 1", a | b);
    println!("  a ^ b    = 0b{:08b}   ← XOR: 1 se forem DIFERENTES", a ^ b);
    println!("  !a       = 0b{:08b}   ← NOT: inverte tudo", !a);
    println!("  a << 1   = 0b{:08b}   ← desloca à esquerda (o bit 7 cai fora)", a << 1);
    println!("  a >> 1   = 0b{:08b}   ← desloca à direita", a >> 1);

    titulo("3. OS CINCO IDIOMAS QUE VOCÊ VAI REPETIR MIL VEZES");
    const FLAG_Z: u8 = 0b1000_0000;
    let mut f: u8 = 0b0011_0000;
    println!("  f inicial          = 0b{f:08b}");
    println!("  Z está ligada?       {}", f & FLAG_Z != 0);
    f |= FLAG_Z;
    println!("  f |= FLAG_Z        → 0b{f:08b}   (ligar)");
    f &= !FLAG_Z;
    println!("  f &= !FLAG_Z       → 0b{f:08b}   (desligar)");
    f ^= FLAG_Z;
    println!("  f ^= FLAG_Z        → 0b{f:08b}   (inverter)");
    println!("  f & 0xF0           → 0b{:08b}   (só o nibble de cima)", f & 0xF0);
    println!("  f >> 4             → 0b{:08b}   (nibble de cima, movido para baixo)", f >> 4);

    titulo("4. JUNTAR E SEPARAR 16 BITS");
    let h: u8 = 0xC0;
    let l: u8 = 0x42;
    let hl: u16 = ((h as u16) << 8) | l as u16;
    println!("  h = 0x{h:02X}, l = 0x{l:02X}");
    println!("  hl = ((h as u16) << 8) | l as u16 = 0x{hl:04X}");
    println!("  de volta: alto = 0x{:02X}, baixo = 0x{:02X}", (hl >> 8) as u8, hl as u8);
    println!("  ERRADO:   (h << 8) as u16 nem compila — deslocar u8 por 8 perde tudo");

    titulo("5. COMPLEMENTO DE DOIS: O MESMO BYTE, COM E SEM SINAL");
    println!("   byte  | sem sinal (u8) | com sinal (i8)");
    println!("  -------|----------------|----------------");
    for byte in [0x00u8, 0x01, 0x7F, 0x80, 0xFE, 0xFF] {
        println!("   0x{byte:02X}  |      {:3}       |      {:4}", byte, byte as i8);
    }
    println!();
    println!("  A regra: se o bit 7 está ligado, o número é negativo.");
    println!("  0xFF é -1 porque -1 + 1 = 0 dá a volta exatamente.");

    titulo("6. O SALTO RELATIVO DO 'JR' — ONDE TODO MUNDO ERRA");
    let pc: u16 = 0x0108;
    let byte_lido: u8 = 0xFC;
    println!("  pc (depois de ler a instrução) = 0x{pc:04X}");
    println!("  byte do deslocamento           = 0x{byte_lido:02X}");
    println!();
    let certo = pc.wrapping_add(byte_lido as i8 as u16);
    let errado = pc.wrapping_add(byte_lido as u16);
    println!("  CERTO:  pc.wrapping_add(byte as i8 as u16) = 0x{certo:04X}   (voltou 4)");
    println!("  ERRADO: pc.wrapping_add(byte as u16)       = 0x{errado:04X}   (andou 252!)");
    println!();
    println!("  Por quê: `0xFC as i8` = -4; `-4 as u16` = 0x{:04X}, que somado", 0xFCu8 as i8 as u16);
    println!("  em 16 bits com volta dá exatamente uma subtração de 4.");

    titulo("7. CARRY E HALF-CARRY");
    for (a, v) in [(0x0Fu8, 0x01u8), (0xFF, 0x01), (0x08, 0x08), (0x12, 0x34)] {
        let r = a.wrapping_add(v);
        let h = (a & 0xF) + (v & 0xF) > 0xF;
        let c = a as u16 + v as u16 > 0xFF;
        println!("  0x{a:02X} + 0x{v:02X} = 0x{r:02X}   H={}  C={}",
                 if h {"sim"} else {"não"}, if c {"sim"} else {"não"});
    }
    println!();
    println!("  H  = saiu um vai-um do bit 3 para o bit 4 (só o DAA usa)");
    println!("  C  = saiu um vai-um do bit 7 (o nono bit que não coube)");

    titulo("8. ENDIANNESS: O GAME BOY É LITTLE-ENDIAN");
    let memoria: [u8; 3] = [0xC3, 0x50, 0x01];
    println!("  Bytes na memória:  {:02X} {:02X} {:02X}", memoria[0], memoria[1], memoria[2]);
    println!("  (C3 = 'JP nn', seguido do endereço em 2 bytes)");
    let endereco = (memoria[1] as u16) | ((memoria[2] as u16) << 8);
    println!();
    println!("  CERTO:  byte BAIXO primeiro → 0x{endereco:04X}");
    println!("  ERRADO: byte alto primeiro  → 0x{:04X}",
             ((memoria[1] as u16) << 8) | memoria[2] as u16);
    println!();
    println!("  A instrução salta para 0x0150. Se você inverter, salta para 0x5001");
    println!("  e o jogo despenca em memória vazia.");

    titulo("9. WRAPPING: A ARITMÉTICA DO HARDWARE");
    println!("  255u8.wrapping_add(1) = {}", 255u8.wrapping_add(1));
    println!("  0u8.wrapping_sub(1)   = {}", 0u8.wrapping_sub(1));
    println!("  255u8.saturating_add(1) = {}  (trava no limite — NÃO é o que o SM83 faz)",
             255u8.saturating_add(1));
    println!("  255u8.checked_add(1)  = {:?}  (None = estourou)", 255u8.checked_add(1));
    println!();
    println!("  E o `255u8 + 1` simples? Derruba o programa em modo debug.");
    println!("  É por isso que TODA aritmética do emulador usa wrapping_*.");
}

fn titulo(t: &str) {
    println!("\n╔══ {t}");
}
