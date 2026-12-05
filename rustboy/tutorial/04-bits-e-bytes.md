# Capítulo 4 — Bits, bytes e números

> **Neste capítulo:** a língua do hardware. Hexadecimal, operações de bit,
> complemento de dois, carry, endianness. É o capítulo mais "escolar" do curso e
> o que mais se paga: **cinco dos dez bugs mais comuns de emulador são erros
> desta página.**
>
> Tem um programa acompanhando. Deixe rodando ao lado:
> ```bash
> cargo run --example 02-bits
> ```

---

## 4.1 Por que hexadecimal

Um byte tem 8 bits. Em decimal, um byte vai de 0 a 255 — e 255 não tem relação
visível nenhuma com "todos os bits ligados". Em binário fica claro (`11111111`)
mas é comprido demais para escrever.

Hexadecimal é o meio-termo, e a razão é aritmética: **16 = 2⁴**, então cada
dígito hex representa exatamente 4 bits. Um byte é sempre dois dígitos hex.
Sempre. Sem exceção.

```
0x  B    0
    │    └──── 0000  ← os 4 bits de baixo
    └───────── 1011  ← os 4 bits de cima

0xB0 = 1011 0000 = 176
```

A tabela que você vai decorar sem querer nas próximas semanas:

| Hex | Dec | Binário | Hex | Dec | Binário |
| --- | --- | ------- | --- | --- | ------- |
| 0   | 0   | 0000    | 8   | 8   | 1000    |
| 1   | 1   | 0001    | 9   | 9   | 1001    |
| 2   | 2   | 0010    | A   | 10  | 1010    |
| 3   | 3   | 0011    | B   | 11  | 1011    |
| 4   | 4   | 0100    | C   | 12  | 1100    |
| 5   | 5   | 0101    | D   | 13  | 1101    |
| 6   | 6   | 0110    | E   | 14  | 1110    |
| 7   | 7   | 0111    | F   | 15  | 1111    |

Meia dúzia de valores que vale reconhecer de cara:

```
0x00 = 0000 0000   tudo desligado
0x0F = 0000 1111   nibble de baixo
0xF0 = 1111 0000   nibble de cima  ← o registrador F!
0x80 = 1000 0000   só o bit 7      ← a flag Z
0x7F = 0111 1111   tudo menos o bit 7
0xFF = 1111 1111   tudo ligado
```

**Nibble** é o nome do meio-byte, 4 bits, um dígito hex. A palavra aparece o
tempo todo em documentação de Game Boy — "o nibble alto de F", "o nibble baixo do
opcode" — então vale incorporar ao vocabulário.

Em Rust você escreve números em qualquer base, e pode usar `_` como separador
visual, que o compilador ignora:

```rust
let v = 176;             // decimal
let v = 0xB0;            // hexadecimal
let v = 0b1011_0000;     // binário
let ciclos = 70_224;     // decimal legível
```

**Convenção do curso:** hex para bytes e endereços, binário para máscaras de bit,
decimal para contagens. Você vai ver `0xFF47` para um endereço e `0b1000_0000`
para uma flag, nunca o contrário.

---

## 4.2 As seis operações

Rode a seção 2 do exemplo. A saída:

```
a        = 0b11001010  (0xCA)
b        = 0b10100110  (0xA6)
a & b    = 0b10000010   ← AND: 1 só se os DOIS forem 1
a | b    = 0b11101110   ← OR:  1 se QUALQUER um for 1
a ^ b    = 0b01101100   ← XOR: 1 se forem DIFERENTES
!a       = 0b00110101   ← NOT: inverte tudo
a << 1   = 0b10010100   ← desloca à esquerda (o bit 7 cai fora)
a >> 1   = 0b01100101   ← desloca à direita
```

Acompanhe uma coluna de cada vez. Tome o bit 7: `a` tem 1, `b` tem 1. AND dá 1,
OR dá 1, XOR dá 0 (são iguais). Tome o bit 6: `a` tem 1, `b` tem 0. AND dá 0, OR
dá 1, XOR dá 1 (são diferentes).

**Nomes por função**, que é como você vai pensar neles daqui para frente:

- **AND (`&`) é a tesoura.** Recorta os bits que interessam. `v & 0x0F` fica só
  com o nibble de baixo.
- **OR (`|`) é a caneta.** Liga bits sem tocar nos outros.
- **XOR (`^`) é o interruptor.** Inverte exatamente os bits marcados.
- **NOT (`!`) vira tudo.** Em Rust, `!` funciona tanto em inteiros (inverte os
  bits) quanto em `bool` (nega).
- **`<<` e `>>` deslizam.** Deslocar à esquerda por *n* multiplica por 2ⁿ; à
  direita, divide.

---

## 4.3 Os cinco idiomas

Estas cinco linhas cobrem 90% do código de bits do emulador inteiro. A seção 3 do
exemplo mostra as cinco em sequência:

```rust
const FLAG_Z: u8 = 0b1000_0000;

v & FLAG_Z != 0      // 1. TESTAR   — "o bit está ligado?"
v |= FLAG_Z;         // 2. LIGAR
v &= !FLAG_Z;        // 3. DESLIGAR — NOT da máscara, depois AND
v ^= FLAG_Z;         // 4. INVERTER
v & 0x0F             // 5. EXTRAIR  — recortar um pedaço
```

O terceiro merece parada. `!FLAG_Z` é `0b0111_1111` — todos os bits **menos**
aquele. Fazer AND com isso preserva todo o resto e zera exatamente o bit 7. É o
jeito canônico de desligar um bit sem tocar nos vizinhos, e você vai escrever
isso dezenas de vezes.

Duas variantes úteis:

```rust
(v >> n) & 1         // extrair o bit n como 0 ou 1
v & 0xF0             // nibble de cima, no lugar
v >> 4               // nibble de cima, movido para a posição de baixo
```

Note a diferença entre as duas últimas na saída do exemplo:

```
f & 0xF0    → 0b10110000    o nibble de cima, onde estava
f >> 4      → 0b00001011    o mesmo nibble, agora valendo 11
```

Você usa a primeira quando quer *mascarar* e a segunda quando quer *o valor*.

---

## 4.4 Juntar e separar 16 bits

O Game Boy é um processador de 8 bits com endereços de 16. Então o tempo todo
você monta um valor de 16 bits a partir de dois de 8, e o desmonta de volta.

```rust
// juntar:
let hl: u16 = ((h as u16) << 8) | l as u16;

// separar:
let alto = (hl >> 8) as u8;
let baixo = hl as u8;
```

Leia "juntar" devagar, porque a ordem é tudo:

1. `h as u16` — alarga de 8 para 16 bits: `0xC0` vira `0x00C0`.
2. `<< 8` — desloca oito casas: `0x00C0` vira `0xC000`.
3. `| l as u16` — encaixa o byte de baixo: `0xC000 | 0x0042` = `0xC042`.

> ⚠️ **Armadilha nº 1 do curso.** Esta é a inversão que quebra tudo:
>
> ```rust
> ((h as u16) << 8)     // certo
> ((h << 8) as u16)     // errado
> ```
>
> Na versão errada o deslocamento acontece **enquanto `h` ainda é `u8`**. Deslocar
> um `u8` por 8 empurra todos os bits para fora do tipo. Felizmente o compilador
> de Rust pega este caso específico e recusa a compilar.
>
> **Regra geral: converta primeiro, opere depois.** A operação sempre acontece no
> tipo dos operandos, nunca no tipo do resultado.

E o primo dessa armadilha, que **compila e mente calado**:

```rust
a as u16 + v as u16 > 0xFF     // certo: detecta o vai-um
(a + v) as u16 > 0xFF          // errado: a soma já deu a volta em u8
```

Na versão errada, `0xFF + 0x01` vira `0x00` ainda em 8 bits, e só depois é
alargado. A comparação com `0xFF` nunca é verdadeira, e a sua flag de carry nunca
liga. Esse bug é silencioso, passa despercebido por semanas, e aparece como
"alguns jogos travam". Volta no capítulo 8.

---

## 4.5 Números com sinal: complemento de dois

Um byte guarda 8 bits. Como representar −4 com bits, se não existe bit de "sinal
de menos"?

A resposta — usada por todo computador desde os anos 1960 — é **complemento de
dois**: os números negativos são os que "dão a volta por baixo".

Rode a seção 5 do exemplo:

```
 byte  | sem sinal (u8) | com sinal (i8)
-------|----------------|----------------
 0x00  |        0       |         0
 0x01  |        1       |         1
 0x7F  |      127       |       127
 0x80  |      128       |      -128
 0xFE  |      254       |        -2
 0xFF  |      255       |        -1
```

**São os mesmos bits.** O byte `0xFF` não é "255" nem "−1" intrinsecamente — ele
é `11111111`, e o significado depende de como você escolhe lê-lo.

A regra é simples: **se o bit 7 está ligado, o número é negativo.** A metade de
cima da tabela (`0x80`–`0xFF`) vira a metade negativa (−128 a −1).

Por que `0xFF` é −1? Porque a soma funciona:

```
  0xFF  (-1)
+ 0x01  (+1)
------
 0x100 → dá a volta em 8 bits → 0x00  (zero) ✓
```

O complemento de dois foi escolhido exatamente por isso: **o circuito de soma
não precisa saber se os números têm sinal.** O mesmo somador funciona para os
dois casos. É por isso que a CPU do Game Boy não tem instruções separadas para
aritmética com e sem sinal — a interpretação é problema do programador.

Para achar o negativo de um número à mão: inverta todos os bits e some 1.

```
  4 = 0000 0100
inverte → 1111 1011
soma 1  → 1111 1100 = 0xFC = -4  ✓
```

### Onde isso importa no Game Boy

Em dois lugares, e os dois são armadilhas famosas:

1. **`JR e`** — o salto relativo. O byte do deslocamento tem sinal, permitindo
   pular de −128 a +127 bytes. É como se fazem laços.
2. **`ADD SP, e`** — soma um deslocamento com sinal ao stack pointer, para
   reservar espaço local.

---

## 4.6 O bug do `JR`

Esta seção é a mais importante do capítulo. Rode a seção 6 do exemplo:

```
pc (depois de ler a instrução) = 0x0108
byte do deslocamento           = 0xFC

CERTO:  pc.wrapping_add(byte as i8 as u16) = 0x0104   (voltou 4)
ERRADO: pc.wrapping_add(byte as u16)       = 0x0204   (andou 252!)
```

Você leu um byte da ROM: `0xFC`. Ele representa −4. Você quer somá-lo ao `PC`,
que tem 16 bits. Como?

```rust
// ERRADO
pc.wrapping_add(byte as u16)
// `0xFC as u16` = 0x00FC = 252. O PC anda 252 bytes para FRENTE.

// CERTO
pc.wrapping_add(byte as i8 as u16)
// `0xFC as i8` = -4 (reinterpreta os bits com sinal)
// `-4 as u16`  = 0xFFFC (estende o sinal para 16 bits)
// 0x0108 + 0xFFFC com volta = 0x0104. Voltou 4. ✓
```

A dupla conversão `as i8 as u16` é obrigatória e não é redundante:

- `as i8` **reinterpreta** os mesmos 8 bits como número com sinal.
- `as u16` a partir de `i8` **estende o sinal** — repete o bit 7 nos oito bits
  novos, produzindo `0xFFFC`.

E então a soma com volta em 16 bits faz exatamente uma subtração de 4. Não é
truque: é como o hardware faz.

> 💀 **Quebre de propósito (guarde para o capítulo 9):** implemente `JR` com
> `byte as u16` e rode qualquer jogo. Sintoma: o jogo executa algumas dezenas de
> instruções e para numa região de memória vazia, ou trava num laço infinito. A
> causa não tem *nenhuma* relação aparente com o sintoma. É por isso que estamos
> gastando uma seção inteira nisto agora.

E lembre do exercício 1.2: **o salto é relativo ao endereço depois da instrução
inteira**, não ao do opcode. Se você escrever o código na ordem natural — ler o
operando (o que já avança o `pc`), depois calcular o destino — isso sai de graça.

---

## 4.7 Carry e half-carry

O Game Boy tem duas flags de "vai-um", e a diferença entre elas é a posição.

```
     bit 7 6 5 4 │ 3 2 1 0
           ↑     │   ↑
           │     │   └──── half-carry (H): vai-um do bit 3 para o 4
           └─────┴──────── carry (C): vai-um do bit 7 para fora
```

**Carry (C)** é o nono bit que não coube no byte. Somar `0xFF + 0x01` dá `0x100`,
mas um `u8` só guarda `0x00` — e o `1` que sobrou é o carry.

**Half-carry (H)** é a mesma ideia, mas na fronteira do nibble: liga quando a
soma dos nibbles de baixo passa de `0xF`.

Rode a seção 7:

```
0x0F + 0x01 = 0x10   H=sim  C=não      ← o nibble estourou, o byte não
0xFF + 0x01 = 0x00   H=sim  C=sim      ← os dois estouraram
0x08 + 0x08 = 0x10   H=sim  C=não      ← 8+8=16, passou de 0xF
0x12 + 0x34 = 0x46   H=não  C=não      ← 2+4=6, nada estourou
```

Como calcular cada uma, e por que assim:

```rust
// half-carry: mascare os nibbles de baixo e some.
let h = (a & 0xF) + (v & 0xF) > 0xF;
```

Por que isso não estoura? Porque `0xF + 0xF = 0x1E`, que cabe folgado num `u8`.
A máscara `& 0xF` garante que os operandos nunca passam de 15.

```rust
// carry: alargue para 16 bits e compare.
let c = a as u16 + v as u16 > 0xFF;
```

Aqui a conversão para `u16` é o que preserva o nono bit. Em 16 bits, `0xFF + 0x01`
dá `0x0100`, que é maior que `0xFF`, então há carry. (A alternativa seria
`a.overflowing_add(v).1`, que dá no mesmo; a forma com `u16` é mais legível e o
compilador gera código idêntico.)

**Por que o half-carry existe?** Por uma instrução só: `DAA` (*Decimal Adjust
Accumulator*), que corrige somas feitas em "decimal codificado em binário" —
onde `0x42` representa o número 42 em vez de 66. Relógios e placares usam isso.
Fora do `DAA`, **nada lê a flag H**. Você vai implementá-la com cuidado, o
Blargg vai testá-la, e ela vai viver em paz.

---

## 4.8 Endianness

Quando um número de 16 bits é guardado em dois bytes de memória, em que ordem
eles ficam?

O Game Boy é **little-endian**: o byte **menos** significativo vem primeiro.

Rode a seção 8:

```
Bytes na memória:  C3 50 01
(C3 = 'JP nn', seguido do endereço em 2 bytes)

CERTO:  byte BAIXO primeiro → 0x0150
ERRADO: byte alto primeiro  → 0x5001
```

A instrução `JP 0x0150` é gravada como `C3 50 01`. Primeiro o `50` (byte baixo),
depois o `01` (byte alto). Lendo no sentido humano dá a impressão de estar
trocado — e é exatamente por isso que esse bug é tão comum.

Em Rust:

```rust
// ler 16 bits da memória (little-endian)
fn ler16(&self, addr: u16) -> u16 {
    let baixo = self.ler(addr) as u16;
    let alto = self.ler(addr + 1) as u16;
    (alto << 8) | baixo
}

// escrever
fn escrever16(&mut self, addr: u16, v: u16) {
    self.escrever(addr, v as u8);            // baixo primeiro
    self.escrever(addr + 1, (v >> 8) as u8); // alto depois
}
```

Você vai escrever exatamente essas duas funções no capítulo 6, e elas vão ser
usadas por todo salto, toda chamada e todo `push`/`pop` do emulador.

> 🔬 **Preveja:** a pilha do Game Boy também é little-endian, e cresce para
> baixo. Se `SP = 0xFFFE` e você faz `PUSH BC` com `BC = 0x1234`, quais bytes
> ficam em quais endereços, e quanto passa a valer `SP`?
>
> <details><summary>Resposta</summary>
>
> `PUSH` decrementa **antes** de escrever, e escreve o byte alto primeiro (porque
> está indo para endereços decrescentes, o que deixa o resultado em ordem
> little-endian):
>
> ```
> SP = 0xFFFE − 1 = 0xFFFD → escreve 0x12 (alto)
> SP = 0xFFFD − 1 = 0xFFFC → escreve 0x34 (baixo)
> ```
>
> Resultado: `0xFFFC = 0x34`, `0xFFFD = 0x12`, `SP = 0xFFFC`.
>
> Lendo `0xFFFC` como um valor de 16 bits little-endian: baixo `0x34`, alto
> `0x12` → `0x1234`. ✓ Consistente.
> </details>

---

## 4.9 A aritmética do hardware, em Rust

Já apareceu no capítulo 3, mas agora com contexto. Rode a seção 9:

```
255u8.wrapping_add(1) = 0
0u8.wrapping_sub(1)   = 255
255u8.saturating_add(1) = 255  (trava no limite — NÃO é o que o SM83 faz)
255u8.checked_add(1)  = None  (None = estourou)
```

A família completa:

| Método              | Comportamento em `255u8 + 1`      | Quando usar                |
| ------------------- | --------------------------------- | -------------------------- |
| `+`                 | **derruba o programa** (em debug)  | nunca, no emulador         |
| `wrapping_add`      | `0` — dá a volta                   | **quase sempre**           |
| `overflowing_add`   | `(0, true)` — valor e se estourou  | quando quer o carry junto  |
| `checked_add`       | `None`                             | raramente aqui             |
| `saturating_add`    | `255` — trava                      | volume de áudio, cap 18    |

**`wrapping_*` é o padrão do projeto.** É a semântica literal de um registrador
de 8 bits: o contador de quilometragem de um carro, que passa de 999999 para
000000 sem reclamar.

E o panic de overflow é seu amigo, não seu inimigo. Como o `Cargo.toml` mantém as
checagens ligadas (`opt-level = 1`, não `--release`), se você esquecer um
`wrapping_` o programa para na hora e te dá a linha exata. **Cada panic de
overflow é um bug de emulação que você ainda não conhecia.**

---

## Checkpoint 4

Sem código novo. O checkpoint é o exemplo rodando e estas perguntas respondidas
de cabeça:

1. Quantos bits tem um dígito hexadecimal? Quantos dígitos hex tem um byte?
2. Como você desliga o bit 5 de um byte sem tocar nos outros?
3. O byte `0x80`, lido com sinal, vale quanto? E `0xFF`?
4. Por que `(h << 8) as u16` está errado e `(h as u16) << 8` está certo?
5. Os bytes `C3 50 01` na memória são qual instrução, com qual endereço de
   destino?
6. Qual a diferença entre carry e half-carry, e qual instrução usa a segunda?

---

## Exercícios

### 4.1 — Decodificar flags

O registrador F vale `0xB0`. Quais flags estão ligadas?

<details><summary><b>Resposta</b></summary>

`0xB0` = `1011 0000`.

```
bit 7 (Z) = 1  → ligada
bit 6 (N) = 0  → desligada
bit 5 (H) = 1  → ligada
bit 4 (C) = 1  → ligada
bits 3-0  = 0  → sempre zero
```

**Z, H e C ligadas; N desligada.** Este valor não é aleatório: é exatamente o
estado do registrador F logo depois da boot ROM (capítulo 2, seção 2.7). Você vai
digitá-lo no capítulo 7.
</details>

### 4.2 — Nibbles trocados

A instrução `SWAP` do Game Boy troca os dois nibbles de um byte: `0xAB` vira
`0xBA`. Escreva em Rust.

<details><summary><b>Resposta</b></summary>

```rust
fn swap(v: u8) -> u8 {
    (v >> 4) | (v << 4)
}
```

O `>> 4` traz o nibble de cima para baixo; o `<< 4` empurra o de baixo para cima
(os bits que saem pela esquerda são descartados, que é o que queremos). O OR
junta.

Também existe pronto na biblioteca padrão: `v.rotate_left(4)` faz a mesma coisa,
porque rotacionar 8 bits por 4 é exatamente trocar os nibbles. As duas formas são
aceitáveis; a primeira é mais explícita sobre a intenção.
</details>

### 4.3 — Meia soma

Sem rodar: `0x38 + 0x08` liga a flag H? E a C? Confira depois.

<details><summary><b>Resposta</b></summary>

```
nibbles de baixo: 8 + 8 = 16 = 0x10 > 0xF   → H LIGA
bytes inteiros:   0x38 + 0x08 = 0x40 ≤ 0xFF → C não liga
```

**H liga, C não.** O resultado é `0x40`.

Repare que só os nibbles de baixo importam para o H — o `3` do `0x38` é
irrelevante. É por isso que a fórmula mascara com `& 0xF` antes de somar.
</details>

### 4.4 — O laço do exercício 1.2, agora em bytes

No exercício 1.2 você executou `20 FC` como `JR NZ, -4`. Agora faça o caminho
inverso: você quer gerar um `JR` que salte **para frente** 10 bytes. Que byte de
deslocamento você grava?

<details><summary><b>Resposta</b></summary>

`0x0A`. Saltos para frente são positivos e não precisam de complemento de dois —
`10` em hex é `0x0A`, e o bit 7 está desligado, então lido como `i8` continua
valendo 10.

A pergunta mais interessante é o limite: com um byte com sinal, o alcance é de
**−128 a +127**. Se o destino estiver mais longe que isso, `JR` não serve e o
compilador de assembly tem que usar `JP` (salto absoluto, 3 bytes em vez de 2).
Essa é uma restrição real que os programadores de Game Boy enfrentavam
diariamente.
</details>

### 4.5 — Ler uma palavra

Escreva uma função que receba um vetor de bytes e um índice, e devolva o valor de
16 bits little-endian que começa ali.

<details><summary><b>Resposta</b></summary>

```rust
fn ler16(memoria: &[u8], i: usize) -> u16 {
    (memoria[i] as u16) | ((memoria[i + 1] as u16) << 8)
}
```

Teste:

```rust
let m = [0xC3, 0x50, 0x01];
assert_eq!(ler16(&m, 1), 0x0150);
```

O parâmetro é `&[u8]` — uma *fatia* — e não `&Vec<u8>`. Fatias aceitam tanto
`Vec` quanto vetores de tamanho fixo, sem copiar nada. Regra geral: **funções que
só leem bytes recebem `&[u8]`**. Está em [RUST.md §9](../RUST.md#9-arrays-vec-e-slices).
</details>

---

**← [Capítulo 3](03-rust-e-o-projeto.md) · [Índice](../TUTORIAL.md) · [Capítulo 5: O cartucho →](05-o-cartucho.md)**
