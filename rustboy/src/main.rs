// Capítulo 3. A partir daqui, o código é seu.
//
// Se travar, o gabarito/ tem a versão pronta e testada — mas tente antes.

use minifb::{Key, Window, WindowOptions};

const LARGURA: usize = 160;
const ALTURA: usize = 144;
const ESCALA: usize = 4;

/// Os quatro tons do DMG, em 0xRRGGBB.
const PALETA: [u32; 4] = [0x9BBC0F, 0x8BAC0F, 0x306230, 0x0F380F];

fn main() {
    let mut buffer = vec![PALETA[0]; LARGURA * ALTURA];

    let mut janela = Window::new(
        "gb",
        LARGURA * ESCALA,
        ALTURA * ESCALA,
        WindowOptions::default(),
    )
    .expect("não consegui abrir a janela");

    janela.set_target_fps(60);

    // Um xadrez, só para provar que os pixels chegam onde devem.
    for y in 0..ALTURA {
        for x in 0..LARGURA {
            let tom = ((x / 8) + (y / 8)) % 4;
            buffer[y * LARGURA + x] = PALETA[tom];
        }
    }

    while janela.is_open() && !janela.is_key_down(Key::Escape) {
        janela.update_with_buffer(&buffer, LARGURA, ALTURA).unwrap();
    }
}
