# Capítulo 5 — O cartucho

> **Neste capítulo:** o primeiro código de emulador de verdade. Ler um arquivo
> `.gb`, entender o cabeçalho, validar o checksum e expor os bytes para o resto
> do sistema. E, de quebra, criar uma ROM de teste própria — para você não
> depender de download nenhum.
>
> **Rust novo:** `Result` e o operador `?`, `Vec<u8>`, fatias, iteradores,
> testes com `#[test]`.

---

## 5.1 O que é um arquivo `.gb`

Não tem mistério: **é uma cópia byte a byte do chip de ROM dentro do cartucho.**
Sem compressão, sem cabeçalho de arquivo, sem metadados. O byte 0 do arquivo é o
byte que o Game Boy lê no endereço `0x0000`.

Por isso o tamanho é sempre uma potência de dois: 32 KiB, 64 KiB, 128 KiB, até
8 MiB. Um cartucho de Tetris tem 32.768 bytes — exatamente o espaço de ROM que
a CPU consegue endereçar sem troca de bancos.

E por isso, também, carregar uma ROM em Rust é literalmente uma linha:

```rust
let rom = std::fs::read(caminho)?;   // Vec<u8>
```

O resto deste capítulo é sobre entender o que tem dentro desses bytes.

---

## 5.2 Faça a sua ROM

Antes de escrever o carregador, vamos fabricar o que carregar. Tem um gerador
pronto no repositório:

```bash
cargo run --example 03-fazer-rom
```

```
Gravei teste.gb — 32768 bytes

  título:            TESTE
  entrada:           0x0100 → JP 0x0150
  checksum cabeçalho: 0x62
  checksum global:    0x1A5B
```

Isso é uma ROM de Game Boy **de verdade** — válida, com cabeçalho correto e um
programinha dentro. Você acabou de escrever software para Game Boy.

Abra [`examples/03-fazer-rom.rs`](../examples/03-fazer-rom.rs). A parte que
interessa:

```rust
let programa: &[u8] = &[
    0x3E, 0x00, // LD A, $00
    0x06, 0x03, // LD B, $03
    0x3C, //       INC A        ← volta do laço
    0x05, //       DEC B
    0x20, 0xFC, // JR NZ, -4    ← salta de volta para o INC A
    0x76, //       HALT
];
rom[0x0150..0x0150 + programa.len()].copy_from_slice(programa);
```

**É o programa do exercício 1.2**, o que conta de 1 a 3. Aquele que você executou
na mão no capítulo 1 agora está gravado num arquivo, e no capítulo 9 o seu
emulador vai executá-lo de verdade. Guarde esse arquivo.

E o ponto de entrada:

```rust
rom[0x0100] = 0x00; // NOP
rom[0x0101] = 0xC3; // JP $0150
rom[0x0102] = 0x50; //   byte baixo  ← little-endian!
rom[0x0103] = 0x01; //   byte alto
```

Repare no `50` antes do `01` — o capítulo 4 em ação. Confira com um visualizador
hexadecimal:

```bash
xxd -s 0x100 -l 16 teste.gb
```
```
00000100: 00c3 5001 ceed 6666 cc0d 000b 0373 0083
          ↑  ↑  ↑ ↑  └──────── o logotipo da Nintendo começa aqui
          │  │  └─┴─ 0x0150, little-endian
          │  └────── JP nn
          └───────── NOP
```

---

## 5.3 O cabeçalho

Entre `0x0100` e `0x014F` mora um cabeçalho de tamanho fixo. Todo cartucho tem
este, no mesmo lugar:

| Endereço        | Tam. | Conteúdo                                       |
| --------------- | ---- | ---------------------------------------------- |
| `0x0100`–`0x0103` | 4  | Ponto de entrada — quase sempre `NOP; JP nnnn`  |
| `0x0104`–`0x0133` | 48 | **Logotipo da Nintendo**, bit a bit             |
| `0x0134`–`0x0143` | 16 | Título, em ASCII maiúsculo, preenchido com zeros |
| `0x0144`–`0x0145` | 2  | Código do fabricante                            |
| `0x0146`        | 1    | Flag de Super Game Boy                          |
| `0x0147`        | 1    | **Tipo do cartucho** — qual MBC tem dentro      |
| `0x0148`        | 1    | **Tamanho da ROM**                              |
| `0x0149`        | 1    | **Tamanho da RAM**                              |
| `0x014A`        | 1    | Destino (0 = Japão, 1 = resto do mundo)         |
| `0x014B`        | 1    | Código antigo de fabricante                     |
| `0x014C`        | 1    | Versão do jogo                                  |
| `0x014D`        | 1    | **Checksum do cabeçalho**                       |
| `0x014E`–`0x014F` | 2  | Checksum global                                 |

Os quatro em negrito são os que o seu emulador precisa. O resto é informação.

### O ponto de entrada tem 4 bytes só

`0x0100`–`0x0103` é onde a boot ROM salta. Quatro bytes não dão para nada, então
a convenção universal é `NOP` seguido de um `JP` para o programa de verdade —
que costuma começar em `0x0150`, logo depois do cabeçalho.

### O logotipo era proteção jurídica

Aqueles 48 bytes em `0x0104` são o logotipo da Nintendo, comprimido em tiles. A
boot ROM **compara** esses bytes com uma cópia gravada dentro do console e se
recusa a arrancar se não baterem.

Isso não era proteção técnica — qualquer um pode copiar 48 bytes. Era proteção
**legal**: para o cartucho funcionar, ele precisava conter o logotipo da
Nintendo, e reproduzir a marca sem licença era violação de marca registrada. A
Nintendo transformou um problema de contrato num problema de direito marcário.

Como pulamos a boot ROM, o seu emulador não precisa verificar nada disso. Mas
vale saber que está lá.

### O checksum do cabeçalho

Este é conferido de verdade pela boot ROM, e o algoritmo é curioso:

```rust
let mut soma: u8 = 0;
for i in 0x0134..=0x014C {
    soma = soma.wrapping_sub(rom[i]).wrapping_sub(1);
}
```

Subtrai cada byte **e mais 1**, com volta em 8 bits. Não é uma soma; é uma
subtração acumulada. Se o resultado não bater com `rom[0x014D]`, um Game Boy real
trava para sempre na tela do logotipo.

> 🦀 **Rust:** `0x0134..=0x014C` é uma faixa **inclusiva** — o `=` inclui o
> último valor. Sem o `=`, `0x014C` ficaria de fora e o checksum daria errado.
> Esse é um erro de um byte que custa uma hora se você não estiver atento.

O seu emulador não precisa se recusar a rodar ROMs com checksum errado — muita
ROM caseira tem — mas **avisar** é útil: se o checksum falha, ou o arquivo está
corrompido, ou você está lendo o cabeçalho no lugar errado.

---

## 5.4 A struct

Crie `src/cartridge.rs`:

```rust
use std::path::Path;

pub struct Cartridge {
    rom: Vec<u8>,
    ram: Vec<u8>,
    pub titulo: String,
    pub tipo: u8,
}
```

> 🦀 **Rust — `pub` e visibilidade.** Campos de struct são **privados por
> padrão**: só o próprio módulo os enxerga. `pub` abre.
>
> Note que `rom` e `ram` ficaram privados de propósito. Ninguém de fora deve
> indexar o vetor diretamente — todo acesso passa por `read`/`write`, porque no
> capítulo 17 essas funções vão aplicar troca de bancos. Se outro módulo
> escrevesse `cart.rom[0x5000]`, o banking seria contornado silenciosamente.
> Privado por padrão é o que torna esse tipo de erro impossível.

> 🦀 **Rust — `Vec<u8>` vs `[u8; N]`.** `Vec` é um vetor que cresce, alocado no
> heap, tamanho decidido em execução. `[u8; N]` tem tamanho fixo conhecido na
> compilação. A ROM é `Vec` porque cada jogo tem um tamanho; a WRAM do capítulo 6
> vai ser `[u8; 0x2000]` porque são sempre 8 KiB.

---

## 5.5 Carregar, e a questão dos erros

```rust
impl Cartridge {
    pub fn carregar(caminho: &Path) -> std::io::Result<Self> {
        let rom = std::fs::read(caminho)?;

        if rom.len() < 0x8000 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("ROM pequena demais: {} bytes (mínimo 32768)", rom.len()),
            ));
        }
        // ...
    }
}
```

> 🦀 **Rust — `Result` e o `?`.** Este é um dos conceitos centrais da linguagem.
>
> Rust **não tem exceções**. Uma função que pode falhar devolve um `Result`, que
> é ou `Ok(valor)` ou `Err(erro)`. Quem chama é obrigado a lidar com os dois
> casos — não existe "esqueci de tratar".
>
> Isso poderia ficar verborrágico:
>
> ```rust
> let rom = match std::fs::read(caminho) {
>     Ok(bytes) => bytes,
>     Err(e) => return Err(e),
> };
> ```
>
> O operador `?` é açúcar para exatamente isso:
>
> ```rust
> let rom = std::fs::read(caminho)?;
> ```
>
> "Se deu erro, saia da função devolvendo esse erro. Se deu certo, me dê o
> valor." Um caractere. É por isso que tratar erros em Rust não dói.
>
> `std::io::Result<Self>` é só um apelido para `Result<Self, std::io::Error>`.

### Por que não `.unwrap()` aqui?

No capítulo 3 abrimos a janela com `.expect("não consegui abrir a janela")`, que
derruba o programa se falhar. Por que não fazer igual aqui?

Porque são situações diferentes:

- **Janela não abre** = o ambiente está quebrado. Não há emulador possível.
  Derrubar com mensagem clara é a resposta certa.
- **ROM não existe** = o usuário digitou o nome errado. Isso é esperado, e o
  programa deve dizer o que houve e sair com elegância.

**Regra do projeto:** `expect` para invariantes do programa; `?` para erros que
vêm do usuário ou do mundo exterior.

---

## 5.6 Ler o título

```rust
let titulo = rom[0x0134..=0x0143]
    .iter()
    .take_while(|&&b| b != 0)
    .map(|&b| b as char)
    .collect::<String>()
    .trim()
    .to_string();
```

O título ocupa 16 bytes, em ASCII maiúsculo, completado com zeros. `"TETRIS"`
fica gravado como `54 45 54 52 49 53 00 00 00 00 00 00 00 00 00 00`.

Vamos por partes:

| Pedaço                        | O que faz                                    |
| ----------------------------- | -------------------------------------------- |
| `rom[0x0134..=0x0143]`        | fatia de 16 bytes                            |
| `.iter()`                     | percorre, produzindo `&u8`                   |
| `.take_while(\|&&b\| b != 0)` | para no primeiro zero                        |
| `.map(\|&b\| b as char)`      | byte → caractere                             |
| `.collect::<String>()`        | junta tudo numa `String`                     |
| `.trim()`                     | tira espaços das pontas                      |
| `.to_string()`                | `&str` → `String`                            |

> 🦀 **Rust — iteradores e o `|&&b|`.** Um **iterador** é uma sequência
> preguiçosa: nada acontece até alguém pedir os valores. `collect()` é quem pede.
>
> O `|...|` é uma **closure** — uma função anônima. `|x| x + 1` é "uma função que
> recebe x e devolve x+1".
>
> E aquele `|&&b|` com dois `&` confunde todo mundo na primeira vez. É simples:
> `.iter()` sobre bytes produz `&u8`; `take_while` passa uma *referência ao item*
> para a closure, então chega `&&u8`. O padrão `&&b` desfaz os dois níveis e te
> entrega um `u8` limpo. Se preferir, `.take_while(|b| **b != 0)` faz o mesmo.
>
> Não se prenda a isso agora. É idioma, você vai copiar e depois de três vezes
> vira natural. [RUST.md §13](../RUST.md#13-iteradores-e-closures) detalha.

---

## 5.7 Os tamanhos

```rust
let tamanho_ram = match rom[0x0149] {
    0x02 => 8 * 1024,
    0x03 => 32 * 1024,
    0x04 => 128 * 1024,
    0x05 => 64 * 1024,
    _ => 0,
};
```

Sim, a ordem é essa mesmo: `0x04` é 128 KiB e `0x05` é 64 KiB. Não é engano de
digitação, é engano da Nintendo — a tabela cresceu fora de ordem ao longo dos
anos. Copie como está.

O tamanho da ROM (`0x0148`) nós não usamos: já sabemos o tamanho real, é o
tamanho do arquivo. Vale conferir se batem — se não baterem, a ROM foi truncada
ou tem lixo colado no fim.

O tipo (`0x0147`) diz qual chip de banking o cartucho tem:

```rust
fn nome_do_tipo(t: u8) -> &'static str {
    match t {
        0x00 => "ROM only",
        0x01..=0x03 => "MBC1",
        0x05..=0x06 => "MBC2",
        0x0F..=0x13 => "MBC3",
        0x19..=0x1E => "MBC5",
        _ => "desconhecido",
    }
}
```

Por enquanto só imprimimos. O capítulo 17 faz cada um funcionar.

---

## 5.8 Ler e escrever

```rust
pub fn read(&self, addr: u16) -> u8 {
    match addr {
        // Banco 0: sempre o começo da ROM.
        0x0000..=0x3FFF => self.rom[addr as usize],
        // Banco chaveável: por enquanto fixo no banco 1 (cap. 17 muda isto).
        0x4000..=0x7FFF => *self.rom.get(addr as usize).unwrap_or(&0xFF),
        // RAM do cartucho.
        0xA000..=0xBFFF => {
            let off = addr as usize - 0xA000;
            *self.ram.get(off).unwrap_or(&0xFF)
        }
        _ => 0xFF,
    }
}
```

Duas formas diferentes de indexar aqui, e a diferença é deliberada:

**`self.rom[addr as usize]`** — indexação direta. Se sair da faixa, o programa
morre. Usamos onde o `match` já garantiu que o índice é válido: `addr` está entre
`0x0000` e `0x3FFF`, e a ROM tem no mínimo `0x8000` bytes (checamos ao carregar).

**`*self.rom.get(off).unwrap_or(&0xFF)`** — acesso tolerante. Se sair da faixa,
devolve `0xFF` em vez de morrer. Usamos onde o cálculo pode estourar — no
capítulo 17, `off` vai depender do banco selecionado, e um jogo pode pedir um
banco que não existe.

**E `0xFF` não é um valor arbitrário:** é o que o hardware real devolve. Quando a
CPU lê um endereço que nenhum chip está respondendo, o barramento fica flutuando
em nível alto e todos os bits leem 1. Emular isso importa — alguns jogos leem
memória inexistente de propósito para detectar o tipo de console.

> 🦀 **Rust — o `*` e o `unwrap_or`.** `get()` devolve `Option<&u8>`: ou
> `Some(referência)` ou `None`. `unwrap_or(&0xFF)` escolhe um padrão, mas o tipo
> ainda é `&u8` (uma referência). O `*` na frente **desreferencia**, extraindo o
> `u8`. Daí a forma estranha `*algo.get(i).unwrap_or(&0xFF)`.

```rust
pub fn write(&mut self, addr: u16, valor: u8) {
    match addr {
        // Escrever na ROM não grava nada: fala com o MBC. Capítulo 17.
        0x0000..=0x7FFF => {}
        0xA000..=0xBFFF => { /* ... */ }
        _ => {}
    }
}
```

**Escrever na ROM.** Parece absurdo — ROM é *read-only memory*. Mas jogos fazem
isso o tempo todo, e não por engano: é como se conversa com o MBC. O chip de
banking fica no caminho entre a CPU e o chip de ROM, e ele **escuta** as
escritas. Escrever `0x05` no endereço `0x2000` não grava nada em lugar nenhum —
manda o MBC trocar para o banco 5.

Por isso o caso `0x0000..=0x7FFF => {}` não é "ignorar"; é "ainda não implementado".
O capítulo 17 preenche.

> 🦀 **Rust — braço vazio.** Um braço de `match` que não faz nada precisa de
> `{}`. Não dá para deixar em branco.

---

## 5.9 Testes

Ponha isto no fim do mesmo arquivo:

```rust
#[cfg(test)]
mod testes {
    use super::*;

    /// Monta um cabeçalho mínimo em memória, sem tocar no disco.
    fn rom_falsa() -> Vec<u8> {
        let mut rom = vec![0u8; 0x8000];
        rom[0x0134..0x0139].copy_from_slice(b"TESTE");
        rom[0x0147] = 0x00;
        rom[0x0149] = 0x00;
        rom[0x014D] = checksum_cabecalho(&rom);
        rom
    }

    #[test]
    fn checksum_bate_consigo_mesmo() {
        let rom = rom_falsa();
        assert_eq!(checksum_cabecalho(&rom), rom[0x014D]);
    }

    #[test]
    fn checksum_pega_um_byte_trocado() {
        let mut rom = rom_falsa();
        rom[0x0134] = b'X'; // muda o título sem recalcular
        assert_ne!(checksum_cabecalho(&rom), rom[0x014D]);
    }

    #[test]
    fn titulo_para_no_primeiro_byte_nulo() {
        let rom = rom_falsa();
        let titulo = rom[0x0134..=0x0143]
            .iter()
            .take_while(|&&b| b != 0)
            .map(|&b| b as char)
            .collect::<String>();
        assert_eq!(titulo, "TESTE");
    }
}
```

```bash
cargo test
```
```
running 3 tests
...
test result: ok. 3 passed; 0 failed
```

> 🦀 **Rust — testes.** `#[cfg(test)]` significa "só compile isto durante
> `cargo test`" — o código de teste não entra no binário final. `mod testes`
> cria um módulo, e `use super::*;` traz tudo do módulo pai para dentro dele.
>
> A consequência importante: **um módulo de teste dentro do arquivo enxerga os
> campos privados.** É por isso que testes ficam junto do código em Rust, não
> numa pasta separada. Você pode testar `self.rom` diretamente, o que seria
> impossível de fora.
>
> `assert_eq!(a, b)` falha e imprime os dois lados. `assert_ne!` é o contrário.

O segundo teste merece uma nota: ele verifica que o checksum **detecta** uma
alteração. Um teste que só confirma o caminho feliz não prova quase nada — um
checksum que sempre devolvesse `0` passaria no primeiro teste e falharia no
segundo.

---

## 5.10 Ligar no `main`

```rust
mod cartridge;

use cartridge::Cartridge;
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let caminho = std::env::args()
        .nth(1)
        .ok_or("uso: cargo run -- <rom.gb>")?;

    let cart = Cartridge::carregar(Path::new(&caminho))?;

    // Prova de vida: os primeiros bytes do ponto de entrada.
    print!("Em 0x0100:");
    for i in 0..8 {
        print!(" {:02X}", cart.read(0x0100 + i));
    }
    println!();

    Ok(())
}
```

> 🦀 **Rust — `mod cartridge;`.** Esta linha é o que faz o arquivo
> `src/cartridge.rs` existir para o compilador. **Sem ela, o arquivo é
> completamente ignorado** — sem erro, sem aviso, como se não estivesse lá. É a
> pegadinha número um para quem vem de linguagens onde arquivos são descobertos
> automaticamente. Se você criar um módulo e o compilador disser "cannot find",
> confira se declarou.

> 🦀 **Rust — `Box<dyn Error>` no `main`.** A `main` pode devolver `Result`, e aí
> o `?` funciona nela também. `Box<dyn std::error::Error>` é a "caixa-preta de
> erros": engole `io::Error`, engole `&str`, engole qualquer coisa que seja um
> erro. Cada `?` converte automaticamente.
>
> `.ok_or("uso: ...")` transforma um `Option` em `Result` — se não veio
> argumento, o erro é aquela mensagem. Se a `main` devolve `Err`, o Rust imprime
> e sai com código 1.
>
> Para um projeto pessoal isso basta. Bibliotecas sérias definem um enum de erro
> próprio.

---

## Checkpoint 5

```bash
cargo run --example 03-fazer-rom
cargo run -- teste.gb
```

```
┌─ Cartucho ────────────────────────
│ Título:   TESTE
│ Tipo:     $00 (ROM only)
│ ROM:      32 KiB (2 bancos)
│ RAM:      0 KiB
│ Checksum: $62 ✓
└───────────────────────────────────
Em 0x0100: 00 C3 50 01 CE ED 66 66
```

E `cargo test` com 3 testes passando.

Confira também os casos de erro:

```bash
cargo run              # → Error: "uso: cargo run -- <rom.gb>"
cargo run -- nada.gb   # → Error: Os { code: 2, kind: NotFound, ... }
```

Se você tiver uma ROM de teste do Blargg à mão (o capítulo 20 tem os links),
experimente nela — deve aparecer `CPU_INSTRS` como título.

> 💡 **Sobre o aviso `method 'write' is never used`.** O compilador está certo:
> nada chama `write` ainda. Isso é normal em um projeto sendo construído em
> camadas, e o aviso some no próximo capítulo. **Não apague código por causa de
> avisos de código não usado** — mas leia todos os outros avisos, porque
> normalmente são bugs.

---

## Exercícios

### 5.1 — Conferir o tamanho declarado

O byte `0x0148` declara o tamanho da ROM: o valor `n` significa
`32 KiB << n`. Acrescente um aviso quando o declarado não bate com o real.

<details><summary><b>Resposta</b></summary>

```rust
let declarado = 32 * 1024usize << rom[0x0148];
if declarado != rom.len() {
    println!(
        "│ AVISO: cabeçalho diz {} KiB, arquivo tem {} KiB",
        declarado / 1024,
        rom.len() / 1024
    );
}
```

Quando isso dispara na vida real: ROMs truncadas por download interrompido, ROMs
com um cabeçalho de 512 bytes colado na frente (formato de alguns copiadores
antigos), e *homebrew* que não preencheu o campo.

O `<<` aqui é deslocamento à esquerda funcionando como multiplicação por
potência de dois: `32 KiB << 3` é `32 × 8 = 256 KiB`.
</details>

### 5.2 — O checksum global

O checksum em `0x014E`–`0x014F` é a soma de **todos** os bytes da ROM exceto
esses dois, em 16 bits com volta, big-endian. Escreva a função e compare com o
que está gravado em `teste.gb`.

<details><summary><b>Resposta</b></summary>

```rust
pub fn checksum_global(rom: &[u8]) -> u16 {
    rom.iter()
        .enumerate()
        .filter(|(i, _)| *i != 0x014E && *i != 0x014F)
        .map(|(_, &b)| b as u16)
        .fold(0u16, |acc, b| acc.wrapping_add(b))
}
```

Ou, sem iteradores, se preferir mais direto:

```rust
pub fn checksum_global(rom: &[u8]) -> u16 {
    let mut soma = 0u16;
    for (i, &b) in rom.iter().enumerate() {
        if i != 0x014E && i != 0x014F {
            soma = soma.wrapping_add(b as u16);
        }
    }
    soma
}
```

Em `teste.gb` deve dar `0x1A5B`, que é o que o gerador imprimiu.

Note o **big-endian** aqui: `0x014E` guarda o byte alto. É a única exceção no
Game Boy inteiro — todo o resto é little-endian. Ninguém sabe por quê.

E note também que o hardware **não confere** este checksum. Só o do cabeçalho é
verificado. Este existe para ferramentas.
</details>

### 5.3 — Um programa seu

Modifique `03-fazer-rom.rs` para gravar um programa diferente: carregue `0x42` em
A, copie A para B, e pare. Use a tabela do exercício 1.3 para descobrir o opcode
de `LD B, A`.

<details><summary><b>Resposta</b></summary>

`LD B, A` é `01 ddd sss` com `ddd` = 000 (B) e `sss` = 111 (A):
`01 000 111` = `0x47`.

```rust
let programa: &[u8] = &[
    0x3E, 0x42, // LD A, $42
    0x47, //       LD B, A
    0x76, //       HALT
];
```

Confira o que você gravou:

```bash
cargo run --example 03-fazer-rom
xxd -s 0x150 -l 8 teste.gb
```
```
00000150: 3e42 4776 0000 0000
```

No capítulo 9 você vai executar exatamente esses bytes e ver `A = 0x42` e
`B = 0x42` no fim.
</details>

### 5.4 — Detectar o cabeçalho deslocado

Alguns despejos antigos têm 512 bytes extras no começo do arquivo. Escreva uma
checagem que detecte isso e diga ao usuário.

<details><summary><b>Resposta</b></summary>

A assinatura mais confiável é o logotipo da Nintendo, que tem que estar em
`0x0104`:

```rust
const LOGO_INICIO: [u8; 4] = [0xCE, 0xED, 0x66, 0x66];

if rom[0x0104..0x0108] != LOGO_INICIO {
    if rom.len() > 0x0308 && rom[0x0304..0x0308] == LOGO_INICIO {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "esta ROM tem um cabeçalho de 512 bytes na frente; remova-o",
        ));
    }
    println!("│ AVISO: logotipo da Nintendo ausente ou corrompido");
}
```

`0x0304` é `0x0104 + 512`. Comparar vetores com `==` funciona direto em Rust
para tipos que implementam igualdade.

Um Game Boy real se recusaria a rodar uma ROM sem o logotipo correto. O seu
emulador deve avisar e seguir — *homebrew* legítimo às vezes tem o logotipo
errado, e recusar seria menos útil que avisar.
</details>

---

**← [Capítulo 4](04-bits-e-bytes.md) · [Índice](../TUTORIAL.md) · [Capítulo 6: O barramento →](06-o-barramento.md)**
