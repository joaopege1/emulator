# Capítulo 3 — Rust e o projeto

> **Neste capítulo:** instalar Rust, entender a linguagem o suficiente para
> começar, e montar o projeto até uma janela abrir na sua tela. É o primeiro
> capítulo com código.
>
> **Se você já sabe Rust:** pule para a 3.8. O [RUST.md](../RUST.md) é a
> referência completa.

---

## 3.1 Por que Rust

Vou ser honesto sobre as razões, porque "porque é moderno" não é uma delas.

**Velocidade sem esforço.** Emulador é um laço apertado executando milhões de
vezes por segundo. Rust compila para código nativo, sem coletor de lixo e sem
máquina virtual. Um emulador de Game Boy em Rust roda dezenas de vezes mais
rápido que o necessário, e você consegue isso escrevendo código direto.

**Os tipos inteiros são explícitos.** Em Rust você escreve `u8` e tem um número
de 8 bits sem sinal, com regras definidas. Em C, `char` pode ter sinal ou não,
dependendo do compilador; `int` pode ter 16, 32 ou 64 bits. Para emular um chip
de 8 bits, essa precisão importa muito.

**O `match` é exaustivo.** Você vai escrever um decodificador de 256 opcodes.
Em Rust, se você esquecer um caso, o programa não compila. Essa única propriedade
economiza dias.

**Overflow é detectado.** `255u8 + 1` derruba o programa em modo debug, com a
linha exata. Isso te obriga a ser explícito sobre onde a aritmética dá a volta —
que é precisamente a semântica de um processador de 8 bits.

**O compilador ensina.** As mensagens de erro do Rust são as melhores de qualquer
compilador em uso hoje. Elas dizem o que está errado, por quê, e quase sempre
mostram a correção literal. Aprender Rust é em grande parte aprender a ler essas
mensagens.

A contrapartida honesta: Rust tem uma curva. A parte chamada *borrow checker*
vai te irritar. Mas — e isso importa para este projeto — **a arquitetura natural
de um emulador se dá muito bem com o borrow checker.** Não há grafo de objetos,
não há ponteiros circulares. Há uma árvore de propriedade simples, e vamos montá-la
de forma a nunca brigar.

---

## 3.2 Instalar

Uma linha, no terminal:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Aceite os padrões. Depois feche e reabra o terminal, e confira:

```bash
rustc --version     # rustc 1.9x.x
cargo --version     # cargo 1.9x.x
```

Se os dois responderem, acabou. Rust vem com tudo: compilador, gerenciador de
pacotes, formatador, sistema de testes, documentação offline.

> 💡 Rode `rustup doc` a qualquer momento para abrir a documentação completa —
> incluindo o livro oficial inteiro — no navegador, sem internet.

---

## 3.3 O `cargo`

`cargo` é o comando que você vai usar o dia inteiro. Os seis que importam:

```bash
cargo check       # só verifica se compila. RÁPIDO. É o que você mais usa.
cargo run         # compila e roda
cargo test        # roda os testes
cargo fmt         # formata o código. Não discuta com ele.
cargo clippy      # aponta problemas reais, não só estilo
cargo build --release   # compila otimizado
```

**Crie o hábito do `cargo check`.** Ele pula a geração de código e só faz a
análise de tipos, o que o deixa várias vezes mais rápido que `cargo build`.
Rodar `cargo check` depois de cada punhado de linhas te dá um ciclo de
retroalimentação curtíssimo, que é a melhor forma de aprender a linguagem.

---

## 3.4 Criar o projeto

```bash
cargo new gb
cd gb
```

Isso gera:

```
gb/
├── Cargo.toml       ← nome, versão, dependências
├── .gitignore
└── src/
    └── main.rs      ← o programa
```

Rode:

```bash
cargo run
```

Saiu `Hello, world!`. Você tem um projeto Rust funcionando.

### O `Cargo.toml`

```toml
[package]
name = "gb"
version = "0.1.0"
edition = "2024"

[dependencies]
```

`edition` não é a versão do compilador — é o "dialeto" da linguagem. A edição
2024 é a mais recente e é a que este curso usa.

---

## 3.5 Rust em vinte minutos

Existe um arquivo pronto neste repositório com tudo desta seção junto. Rode agora
e deixe a saída ao lado enquanto lê:

```bash
cargo run --example 01-primeiros-passos
```

```
x = 10, y = 15
byte=255 endereco=0xC000 indice=3
dobro(21) = 42
maior(3, 9) = 9
o byte é grande
1+2+3+4+5 = 15
o while parou em n = 3
depois de INC: a = 0x10
o par BC vale 0x1234
0x0100 é cartucho (ROM)
0x8000 é VRAM
0xC000 é WRAM
0xFFFF é registrador IE
```

Agora a explicação, pedaço por pedaço. O arquivo é
[`examples/01-primeiros-passos.rs`](../examples/01-primeiros-passos.rs) — abra
num editor ao lado.

### Variáveis

```rust
let x = 10;              // imutável
let mut y = 10;          // mutável
y += 5;
```

**Em Rust, uma variável é imutável por padrão.** Para poder mudá-la, você escreve
`mut`. Isso é o contrário da maioria das linguagens, e é deliberado: o compilador
te faz declarar a intenção, e depois sabe que nada mais muda `x` — o que ajuda a
otimizar e ajuda você a ler.

> 🔬 **Experimente:** descomente a linha `// x = 20;` no arquivo e rode.
>
> ```
> error[E0384]: cannot assign twice to immutable variable `x`
>   |
>   |     let x = 10;
>   |         - first assignment to `x`
>   |     x = 20;
>   |     ^^^^^^ cannot assign twice to immutable variable
>   |
> help: consider making this binding mutable
>   |     let mut x = 10;
>   |         +++
> ```
>
> Leia a mensagem inteira. Ela aponta a linha, explica o motivo, e mostra a
> correção. **Esse é o padrão de todo erro em Rust** — e é por isso que a
> estratégia certa quando você travar é ler o erro com calma, não tentar coisas
> ao acaso.

### Tipos

```rust
let byte: u8 = 255;
let endereco: u16 = 0xC000;
let indice: usize = 3;
```

Os tipos que importam para nós:

| Tipo    | Faixa            | Uso no emulador                          |
| ------- | ---------------- | ---------------------------------------- |
| `u8`    | 0 a 255          | Todo byte: registradores, memória, opcodes |
| `u16`   | 0 a 65.535       | Endereços, `PC`, `SP`, pares como `HL`     |
| `u32`   | 0 a ~4 bilhões   | Contadores de ciclos, pixels coloridos     |
| `usize` | do tamanho do ponteiro | **Só** para indexar vetores          |
| `i8`    | −128 a 127       | O salto com sinal do `JR`                  |
| `bool`  | `true` / `false` | Flags                                      |

Na maior parte do tempo o compilador deduz o tipo e você não escreve nada. Quando
precisa dizer, é `let nome: tipo = valor`.

### Funções

```rust
fn dobro(n: u32) -> u32 {
    n * 2
}
```

Tipos de entrada e de saída são **obrigatórios** — Rust nunca adivinha assinatura
de função. E repare: `n * 2` não tem ponto e vírgula. Em Rust, **a última
expressão sem ponto e vírgula é o valor de retorno.**

Isso confunde no começo. A regra é: ponto e vírgula transforma uma expressão em
comando (que não devolve nada). Então:

```rust
fn dobro(n: u32) -> u32 { n * 2 }      // devolve n*2  ✓
fn dobro(n: u32) -> u32 { n * 2; }     // devolve NADA — erro de compilação
fn dobro(n: u32) -> u32 { return n * 2; }   // também funciona, mas não é idiomático
```

### `if` é uma expressão

```rust
let tamanho = if byte > 128 { "grande" } else { "pequeno" };

fn maior(a: u32, b: u32) -> u32 {
    if a > b { a } else { b }
}
```

Em Rust, `if` **devolve um valor**. Não existe operador ternário (`? :`) porque
não é necessário. Os dois ramos têm que devolver o mesmo tipo.

### Laços

```rust
for i in 1..=5 { soma += i; }    // 1,2,3,4,5 — inclusive no fim
for i in 0..5  { }               // 0,1,2,3,4 — exclusivo no fim
while n < 3    { n += 1; }
loop           { break; }        // infinito, sai com break
```

`0..5` é exclusivo, `0..=5` é inclusivo. Essa diferença de um caractere vai
aparecer o tempo todo no mapa de memória, e trocar um pelo outro é um bug de
um byte.

### `struct` e `impl`

Aqui chegamos no que o emulador realmente é.

```rust
struct Cpu {
    a: u8,
    b: u8,
    c: u8,
}
```

Uma `struct` é um punhado de campos com nome — o equivalente a um `struct` de C
ou a uma classe sem métodos. Os métodos ficam separados, num bloco `impl`:

```rust
impl Cpu {
    fn nova() -> Self {
        Self { a: 0, b: 0x12, c: 0x34 }
    }

    fn incrementar_a(&mut self) {
        self.a = self.a.wrapping_add(1);
    }

    fn bc(&self) -> u16 {
        ((self.b as u16) << 8) | self.c as u16
    }
}
```

Três coisas para entender aqui, e elas valem para o projeto inteiro:

**1. `Self` com maiúscula é o tipo; `self` com minúscula é a instância.**
`fn nova() -> Self` significa "devolve um `Cpu`". Como não recebe `self`, é uma
função associada — o construtor. Rust não tem `new` mágico nem `constructor`; é
convenção chamar de `new` (ou, aqui, `nova`) e ponto.

**2. `&self` versus `&mut self` é a decisão mais importante que você toma.**
- `&self` = "vou só ler". Vários podem acontecer ao mesmo tempo.
- `&mut self` = "vou modificar". Só um por vez, e mais nenhum `&self` junto.

Peça `&mut` só quando realmente escrever. Isso vai poupar horas de briga com o
compilador mais adiante — e o capítulo 6 tem uma seção só sobre isso.

**3. `wrapping_add` em vez de `+`.** Esta é a linha mais importante do arquivo:

```rust
self.a = self.a.wrapping_add(1);
```

Em Rust, `255u8 + 1` **derruba o programa** em modo debug:

```
thread 'main' panicked at 'attempt to add with overflow'
```

O processador do Game Boy não faz isso — ele dá a volta silenciosamente, de 255
para 0. `wrapping_add` é exatamente essa semântica. **Toda** aritmética do
emulador vai usar `wrapping_add`, `wrapping_sub` ou equivalente. Se você um dia
vir um panic de overflow, é porque esqueceu um — e o rastro de pilha diz a linha.

É por isso que a saída mostra `0x0F + 1 = 0x10`: o `wrapping_add` funciona
normalmente quando não há estouro.

### `match`

```rust
fn onde_fica(endereco: u16) -> &'static str {
    match endereco {
        0x0000..=0x7FFF => "cartucho (ROM)",
        0x8000..=0x9FFF => "VRAM",
        0xC000..=0xDFFF => "WRAM",
        0xFFFF => "registrador IE",
        _ => "outra coisa",
    }
}
```

Este é o formato exato do barramento que você vai escrever no capítulo 6.

`match` compara um valor contra padrões, de cima para baixo, e o **primeiro que
casa vence**. `..=` é uma faixa inclusiva. `_` é o curinga.

E a propriedade que faz o `match` valer ouro num emulador: **ele é exaustivo.**
Se você remover a linha do `_` e deixar de cobrir algum valor de `u16`, o
programa não compila:

```
error[E0004]: non-exhaustive patterns: `0x8000_u16..=0xBFFF_u16` not covered
```

Num decodificador de 256 opcodes, isso quer dizer que **é impossível esquecer uma
instrução silenciosamente**. O compilador te dá a lista do que falta.

> 🔬 **Experimente:** no arquivo de exemplo, apague a linha `_ => "outra coisa",`
> e rode `cargo check`. Leia o erro. Depois ponha de volta.

O `&'static str` no tipo de retorno significa "um texto que existe durante todo o
programa" — literais de texto são assim. Você não precisa entender isso agora; o
[RUST.md §14](../RUST.md#14-strings-e-formatação) explica.

### Formatação

```rust
println!("x = {x}");                   // pega a variável pelo nome
println!("0x{endereco:04X}");          // hex maiúsculo, 4 dígitos, com zeros
println!("a = 0x{:02X}", cpu.a);       // posicional
```

Os formatos que você vai usar até o fim do curso:

```
{:02X}   →  FF          hex, 2 dígitos     (um byte)
{:04X}   →  00FF        hex, 4 dígitos     (um endereço)
{:08b}   →  10110000    binário, 8 dígitos (flags)
{:?}     →  Some(3)     modo "debug"
```

Um log de CPU no capítulo 20 vai ser literalmente:

```rust
println!("{:04X}: {:02X}  A={:02X} F={:08b}", pc, op, a, f);
```

---

## 3.6 Deixe o compilador te ensinar

Esta é a técnica mais eficiente para aprender Rust, e quero que você a use
deliberadamente durante o curso: **quebre o código de propósito e leia o erro.**

Abra `examples/01-primeiros-passos.rs` e faça, um de cada vez:

| Mude isto                                    | Erro que aparece | O que você aprende            |
| -------------------------------------------- | ---------------- | ----------------------------- |
| `let mut y` → `let y`                        | E0384            | mutabilidade é explícita      |
| `let byte: u8 = 255;` → `= 256;`             | overflow literal | o compilador checa faixa      |
| `n * 2` → `n * 2;` em `dobro`                | E0308            | ponto e vírgula descarta o valor |
| `fn bc(&self)` → `fn bc(self)`               | E0507            | mover vs emprestar            |
| `((self.b as u16) << 8)` → `((self.b << 8) as u16)` | overflow  | converta **antes** de deslocar |
| apague `_ => "outra coisa",`                 | E0004            | `match` é exaustivo           |

Aquela penúltima merece atenção especial, porque é um bug real que você pode
cometer no capítulo 7:

```rust
((self.b as u16) << 8)     // certo: alarga para 16 bits, DEPOIS desloca
((self.b << 8) as u16)     // errado: desloca um u8 por 8 — todos os bits caem fora
```

O compilador pega esse caso específico. Mas o primo dele passa batido:

```rust
a as u16 + v as u16 > 0xFF    // certo: detecta o "vai-um"
(a + v) as u16 > 0xFF         // errado: a soma já deu a volta em u8
```

Esse compila e mente calado. **Regra: converta primeiro, opere depois.** Volta no
capítulo 8.

---

## 3.7 Ajustar o `Cargo.toml`

Duas mudanças antes de seguir. Abra `Cargo.toml` e deixe assim:

```toml
[package]
name = "gb"
version = "0.1.0"
edition = "2024"

[dependencies]
minifb = "0.27"   # janela + framebuffer + teclado

# Sem isto, o emulador roda a 5 fps em modo debug.
[profile.dev]
opt-level = 1

[profile.dev.package."*"]
opt-level = 3
```

**A dependência.** `minifb` é uma biblioteca minúscula que faz exatamente três
coisas: abre uma janela, despeja um vetor de pixels nela, e diz quais teclas
estão pressionadas. É tudo que precisamos — nada de OpenGL, nada de engine.

**O perfil de compilação**, e este é o ajuste que mais importa no arquivo inteiro.

Por padrão, `cargo run` compila sem nenhuma otimização. Para a maioria dos
programas isso é irrelevante. Para um emulador — que executa milhões de
instruções por segundo — é a diferença entre 60 fps e 5 fps. Injogável.

A solução ingênua seria sempre usar `--release`, mas aí você perde os panics de
overflow e os `assert!`, que são as suas melhores ferramentas de depuração.

Então fazemos o meio-termo:

- `opt-level = 1` **no seu código**: rápido o bastante para jogar, e mantém todas
  as checagens de depuração ligadas.
- `opt-level = 3` **nas dependências**: `minifb` otimizado ao máximo, já que você
  nunca vai depurar dentro dele.

> ⚠️ Se em algum momento do curso o emulador ficar absurdamente lento, confira
> este bloco primeiro. É a explicação em nove de cada dez casos.

---

## 3.8 A janela

Hora de ver alguma coisa. Substitua `src/main.rs` inteiro por:

```rust
use minifb::{Key, Window, WindowOptions};

const LARGURA: usize = 160;
const ALTURA: usize = 144;
const ESCALA: usize = 4;

/// Os quatro tons do DMG, em 0xRRGGBB.
const PALETA: [u32; 4] = [0x9BBC0F, 0x8BAC0F, 0x306230, 0x0F380F];

fn main() {
    // Um pixel por posição, no formato 0x00RRGGBB.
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
```

```bash
cargo run
```

Deve abrir uma janela de 640×576 com um xadrez em quatro tons de verde.
**Isso é 160×144 pixels ampliados 4×** — a resolução exata do Game Boy.

### O que cada parte faz

```rust
const PALETA: [u32; 4] = [0x9BBC0F, 0x8BAC0F, 0x306230, 0x0F380F];
```

`[u32; 4]` é um vetor de tamanho fixo: quatro números de 32 bits. Esses são os
quatro tons verde-acinzentados da tela original do Game Boy, em `0xRRGGBB`.
Toda a saída de vídeo do emulador vai ser um número de 0 a 3 que indexa esta
tabela.

```rust
let mut buffer = vec![PALETA[0]; LARGURA * ALTURA];
```

`vec![valor; n]` cria um vetor de `n` cópias. 160 × 144 = 23.040 pixels, todos
começando no tom mais claro.

> 🦀 **Rust:** `Vec<T>` é um vetor que cresce, alocado no heap. `[T; N]` é um
> vetor de tamanho fixo, conhecido em tempo de compilação. Usamos `Vec` para o
> buffer da janela e `[u8; 0x2000]` para a WRAM, cujo tamanho nunca muda.
> Detalhe em [RUST.md §9](../RUST.md#9-arrays-vec-e-slices).

```rust
buffer[y * LARGURA + x] = PALETA[tom];
```

**Esta linha vai aparecer dezenas de vezes no curso.** A tela é bidimensional,
mas a memória é linear: o pixel `(x, y)` mora na posição `y * largura + x`. Errar
essa fórmula produz o sintoma mais visualmente característico de todo o projeto —
a imagem sai cortada na diagonal.

> 💀 **Quebre de propósito:** troque para `buffer[y * LARGURA + x + 1]` e rode.
> A imagem inclina. Agora troque para `buffer[x * ALTURA + y]` — a imagem
> transpõe e embaralha. **Grave esses dois sintomas.** Quando a sua PPU produzir
> exatamente isso no capítulo 14, você vai saber em dez segundos que o problema é
> aritmética de índice, não decodificação de tile.

```rust
.expect("não consegui abrir a janela");
```

`Window::new` pode falhar. Em Rust, uma operação que pode falhar devolve um
`Result`, e você é **obrigado** a lidar com ele. `.expect("...")` diz: "se falhou,
derrube o programa com esta mensagem". Para abrir a janela isso é apropriado — se
não há janela, não há emulador. Para carregar uma ROM não será, e o capítulo 5
mostra a forma correta.

---

## 3.9 A estrutura final do projeto

Enquanto você está aqui, crie os arquivos vazios dos módulos que vamos preencher.
Ter o esqueleto pronto ajuda a se localizar:

```bash
mkdir -p src/cpu
touch src/cartridge.rs src/bus.rs src/ppu.rs src/timer.rs src/joypad.rs src/apu.rs
touch src/cpu/mod.rs src/cpu/registers.rs src/cpu/alu.rs
```

```
src/
├── main.rs          ← o laço principal e a janela
├── cartridge.rs     ← cap 5:  ler a ROM, MBC (cap 17)
├── bus.rs           ← cap 6:  o mapa de memória
├── cpu/
│   ├── mod.rs       ← cap 9:  buscar-decodificar-executar
│   ├── registers.rs ← cap 7:  A, F, B, C, D, E, H, L, SP, PC
│   └── alu.rs       ← cap 8:  somar, subtrair, flags
├── ppu.rs           ← cap 13-15: vídeo
├── timer.rs         ← cap 12: DIV, TIMA, TMA, TAC
├── joypad.rs        ← cap 16: botões
└── apu.rs           ← cap 18: som
```

> 🦀 **Rust:** um arquivo `.rs` é um **módulo**, mas ele só existe se alguém o
> declarar. Criar `src/ppu.rs` e esquecer de escrever `mod ppu;` no `main.rs` faz
> o compilador **ignorar o arquivo por completo** — sem erro, sem aviso. É a
> confusão número um de quem vem de outras linguagens. Vamos declarar cada
> módulo no capítulo em que ele ganha conteúdo.

---

## Checkpoint 3

Três coisas têm que valer antes de seguir:

**1.** `cargo run` abre uma janela com um xadrez verde em quatro tons, e ela
fecha com Esc ou no botão de fechar.

**2.** `cargo run --example 01-primeiros-passos` imprime as treze linhas da
seção 3.5.

**3.** Você quebrou o exemplo de propósito pelo menos três vezes, pela tabela da
seção 3.6, e leu os erros.

O item 3 não é enfeite. O erro do compilador é a sua principal fonte de
aprendizado nos próximos capítulos, e se acostumar a lê-los com calma agora —
enquanto os programas são pequenos e os erros são óbvios — é o que vai te salvar
quando o emulador tiver dois mil linhas.

---

## Exercícios

### 3.1 — Degradê

Mude o xadrez para um degradê horizontal: o tom de cada pixel depende só de `x`,
variando de 0 a 3 da esquerda para a direita.

<details><summary><b>Resposta</b></summary>

```rust
for y in 0..ALTURA {
    for x in 0..LARGURA {
        let tom = x * 4 / LARGURA;   // 0..159 → 0..3
        buffer[y * LARGURA + x] = PALETA[tom];
    }
}
```

O detalhe é a ordem: `x * 4 / LARGURA` e não `x / LARGURA * 4`. Divisão de
inteiros trunca, então a segunda forma dá zero para todo `x < 160`. Multiplicar
antes de dividir é uma regra geral que volta na conversão de amostras de áudio no
capítulo 18.
</details>

### 3.2 — Faixas de memória

Escreva uma função que receba um `u16` e devolva o tamanho em bytes da região de
memória em que ele cai, usando o mapa do capítulo 2. Por exemplo, `0x8500` está
na VRAM, que tem 8192 bytes.

<details><summary><b>Resposta</b></summary>

```rust
fn tamanho_da_regiao(endereco: u16) -> usize {
    match endereco {
        0x0000..=0x3FFF => 0x4000,   // ROM banco 0    — 16 KiB
        0x4000..=0x7FFF => 0x4000,   // ROM banco N    — 16 KiB
        0x8000..=0x9FFF => 0x2000,   // VRAM           — 8 KiB
        0xA000..=0xBFFF => 0x2000,   // RAM externa    — 8 KiB
        0xC000..=0xDFFF => 0x2000,   // WRAM           — 8 KiB
        0xE000..=0xFDFF => 0x1E00,   // echo           — 7,5 KiB
        0xFE00..=0xFE9F => 0xA0,     // OAM            — 160 bytes
        0xFEA0..=0xFEFF => 0x60,     // proibida       — 96 bytes
        0xFF00..=0xFF7F => 0x80,     // I/O            — 128 bytes
        0xFF80..=0xFFFE => 0x7F,     // HRAM           — 127 bytes
        0xFFFF => 1,                 // IE             — 1 byte
    }
}
```

Repare que **não há `_`**. Todas as faixas juntas cobrem os 65.536 valores
possíveis de `u16`, e o compilador verifica isso. Se você errar um limite por
um — escrever `0xFDFE` em vez de `0xFDFF` — o programa não compila, e o erro diz
exatamente qual valor ficou de fora:

```
error[E0004]: non-exhaustive patterns: `0xFDFF_u16` not covered
```

Essa é a propriedade do `match` que vai te salvar no decodificador de opcodes.
</details>

### 3.3 — O par de registradores

Escreva `set_bc(&mut self, v: u16)` para a struct `Cpu` do exemplo: ela deve
fazer o inverso de `bc()`, quebrando um valor de 16 bits nos dois campos de 8.

<details><summary><b>Resposta</b></summary>

```rust
fn set_bc(&mut self, v: u16) {
    self.b = (v >> 8) as u8;   // byte alto
    self.c = v as u8;          // byte baixo — o `as u8` trunca de graça
}
```

Duas coisas que voltam no capítulo 7:

- `(v >> 8) as u8` — desloca primeiro em 16 bits, depois trunca. Os 8 bits de
  cima viram os 8 de baixo.
- `v as u8` — converter `u16` para `u8` **descarta silenciosamente** o byte alto.
  Aqui isso é exatamente o que queremos. Em outros lugares é um bug. É a mesma
  operação; muda só a intenção.

Verifique com `assert_eq!`:

```rust
let mut cpu = Cpu::nova();
cpu.set_bc(0xABCD);
assert_eq!(cpu.b, 0xAB);
assert_eq!(cpu.c, 0xCD);
assert_eq!(cpu.bc(), 0xABCD);
```
</details>

---

**← [Capítulo 2](02-o-game-boy-por-dentro.md) · [Índice](../TUTORIAL.md) · [Capítulo 4: Bits, bytes e números →](04-bits-e-bytes.md)**
