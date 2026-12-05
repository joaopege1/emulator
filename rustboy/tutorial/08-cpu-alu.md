# Capítulo 8 — A CPU: a ALU

> **Neste capítulo:** a unidade aritmética e lógica. Somar, subtrair, comparar,
> rotacionar, testar bits — e acertar as flags de cada uma.
>
> **Este é o capítulo que o Blargg vai testar impiedosamente.** Cada exceção
> listada aqui corresponde a um teste que falha se você a ignorar. Não tem
> nenhuma dificuldade conceitual; tem muitos detalhes, e os detalhes são o
> conteúdo.

---

## 8.1 O que é a ALU

A ALU é o circuito que faz contas. Ela recebe um ou dois números, produz um
resultado, e — o que importa tanto quanto — **descreve** esse resultado nas
quatro flags.

No SM83, quase toda operação aritmética tem a forma `A = A ⊕ v`, onde `v` pode
vir de um registrador, da memória via `(HL)`, ou do byte seguinte à instrução.
O destino é sempre `A`. Por isso ele se chama **acumulador**.

Vamos escrever a ALU separada do decodificador de instruções. O decodificador do
capítulo 9 vai descobrir *de onde vem* o operando; a ALU só se preocupa com
*o que fazer* com ele. Essa separação é o que evita duplicar a lógica de flags
em cinquenta lugares.

`src/cpu/alu.rs`:

```rust
use super::registers::*;
use super::Cpu;

impl Cpu {
    // ...
}
```

> 🦀 **Rust — `impl` em outro arquivo.** A `struct Cpu` é declarada em
> `src/cpu/mod.rs`, mas os métodos dela podem ficar em qualquer arquivo do mesmo
> crate. `impl super::Cpu` continua o mesmo tipo.
>
> Isso é o que permite quebrar as centenas de métodos da CPU em arquivos
> temáticos — `alu.rs`, `mod.rs` — sem inventar tipos intermediários. Não existe
> "classe parcial"; existe `impl`, e você pode ter quantos quiser.

---

## 8.2 Somar

```rust
pub fn add(&mut self, v: u8) {
    let a = self.regs.a;
    let r = a.wrapping_add(v);
    self.regs.set_flags(
        r == 0,                             // Z
        false,                              // N — não foi subtração
        (a & 0xF) + (v & 0xF) > 0xF,        // H
        a as u16 + v as u16 > 0xFF,         // C
    );
    self.regs.a = r;
}
```

Leia na ordem em que está escrito, porque a ordem importa:

1. **Guarde `a` numa variável local.** Precisamos do valor *original* para
   calcular as flags, e vamos sobrescrever `self.regs.a` no fim.
2. **Calcule o resultado com `wrapping_add`.** Nunca `+`.
3. **Calcule as quatro flags a partir dos operandos originais.**
4. **Só então guarde o resultado.**

Se você inverter 3 e 4, as flags são calculadas a partir do valor já
sobrescrito, e tudo fica errado de um jeito sutil. É um bug real e comum.

As duas fórmulas de carry são as do capítulo 4:

```rust
(a & 0xF) + (v & 0xF) > 0xF     // half-carry: os nibbles estouraram?
a as u16 + v as u16 > 0xFF      // carry: alarga para 16 e compara
```

> ⚠️ **Lembrete da armadilha silenciosa:** `(a + v) as u16 > 0xFF` **nunca é
> verdade**, porque a soma já deu a volta em 8 bits antes da conversão. Converta
> primeiro, some depois.

### Com carry

```rust
pub fn adc(&mut self, v: u8) {
    let a = self.regs.a;
    let c = self.regs.flag(FLAG_C) as u8;
    let r = a.wrapping_add(v).wrapping_add(c);
    self.regs.set_flags(
        r == 0,
        false,
        (a & 0xF) + (v & 0xF) + c > 0xF,
        a as u16 + v as u16 + c as u16 > 0xFF,
    );
    self.regs.a = r;
}
```

`ADC` soma o carry anterior junto. É assim que se soma números de 16 bits (ou de
qualquer tamanho) numa máquina de 8: soma os bytes de baixo com `ADD`, os de
cima com `ADC`, e o vai-um se propaga.

> 🦀 **Rust — `bool as u8`.** `self.regs.flag(FLAG_C) as u8` converte `true` em
> `1` e `false` em `0`. É um idioma limpo e frequente. O `c` tem que entrar nas
> **duas** fórmulas de carry — esquecer numa delas é um bug que o Blargg pega.

---

## 8.3 Subtrair

```rust
pub fn sub(&mut self, v: u8) {
    let a = self.regs.a;
    let r = a.wrapping_sub(v);
    self.regs.set_flags(
        r == 0,                 // Z
        true,                   // N — foi subtração
        (a & 0xF) < (v & 0xF),  // H — o nibble de baixo precisou pedir emprestado?
        a < v,                  // C — o byte inteiro precisou pedir emprestado?
    );
    self.regs.a = r;
}
```

Na subtração, carry significa **empréstimo**, e a lógica se inverte: em vez de
"passou do limite?", é "faltou?".

- `a < v` → o resultado seria negativo, então houve empréstimo → C liga.
- `(a & 0xF) < (v & 0xF)` → o nibble de baixo precisou pedir ao de cima → H liga.

E `N` liga sempre, marcando "a última operação foi subtração". Quem lê isso? Só
o `DAA` (seção 8.8).

### Comparar

```rust
pub fn cp(&mut self, v: u8) {
    let a = self.regs.a;
    self.sub(v);
    self.regs.a = a; // desfaz
}
```

`CP` é **exatamente** um `SUB` que joga o resultado fora e fica só com as flags.

Isso não é um truque de implementação: é literalmente o que o hardware faz — o
mesmo circuito, com a escrita do resultado desabilitada. É assim que `if` existe
em assembly:

```
CP  B        ; A == B?
JR  Z, iguais ; se Z ligou, eram iguais
```

Escrever `cp` reusando `sub` é a implementação certa, porque garante que as
flags nunca divirjam entre as duas.

---

## 8.4 Lógicas, e a esquisitice do `AND`

```rust
pub fn and(&mut self, v: u8) {
    self.regs.a &= v;
    let z = self.regs.a == 0;
    self.regs.set_flags(z, false, true, false);   // ← H sempre LIGADA
}

pub fn or(&mut self, v: u8) {
    self.regs.a |= v;
    let z = self.regs.a == 0;
    self.regs.set_flags(z, false, false, false);
}

pub fn xor(&mut self, v: u8) {
    self.regs.a ^= v;
    let z = self.regs.a == 0;
    self.regs.set_flags(z, false, false, false);
}
```

> ⚠️ **`AND` liga a flag H. `OR` e `XOR` desligam.**
>
> Não tem lógica. Não há "vai-um" nenhum numa operação lógica. É assim porque o
> circuito do SM83 é assim — provavelmente um efeito colateral de como a ALU foi
> desenhada, aproveitado ou tolerado.
>
> É um dos primeiros testes do Blargg. Se você implementar "as três zeram as
> flags menos Z", parece razoável e falha.

O SM83 tem várias dessas. **A regra de sobrevivência é: não deduza o
comportamento das flags — consulte a tabela.** O capítulo 20 lista as fontes
confiáveis (e o Pan Docs é a principal).

---

## 8.5 `INC` e `DEC`: a pegadinha do carry

```rust
pub fn inc8(&mut self, v: u8) -> u8 {
    let r = v.wrapping_add(1);
    self.regs.set_flag(FLAG_Z, r == 0);
    self.regs.set_flag(FLAG_N, false);
    self.regs.set_flag(FLAG_H, (v & 0xF) == 0xF);
    // C NÃO é tocada — é a pegadinha do INC/DEC.
    r
}

pub fn dec8(&mut self, v: u8) -> u8 {
    let r = v.wrapping_sub(1);
    self.regs.set_flag(FLAG_Z, r == 0);
    self.regs.set_flag(FLAG_N, true);
    self.regs.set_flag(FLAG_H, (v & 0xF) == 0);
    r
}
```

Repare em três coisas:

**1. Elas recebem e devolvem um valor**, em vez de operar sobre `A`. Isso porque
`INC` funciona em qualquer registrador e também em `(HL)`. O decodificador do
capítulo 9 vai fazer `self.regs.b = self.inc8(self.regs.b)`.

**2. Usam `set_flag` individual, não `set_flags`.** De propósito: `set_flags`
escreveria as quatro, e precisamos deixar `C` intacta.

**3. `INC` e `DEC` não mexem no carry.** Esta é a pegadinha.

Por que o hardware faz isso? Porque `INC`/`DEC` são as instruções de contador de
laço, e um laço frequentemente precisa preservar o carry de uma conta anterior
entre iterações. Preservar é mais útil que sobrescrever.

> 🔬 **Preveja:** `A = 0xFF`, carry **ligado**. Depois de `INC A`, quanto vale A
> e como ficam Z e C?
>
> <details><summary>Resposta</summary>
>
> `A = 0x00`, `Z` liga (o resultado é zero), `C` **continua ligada** — apesar de
> a operação ter dado a volta.
>
> Isso parece errado e está certo. O carry não foi "preservado por engano": o
> hardware simplesmente não conecta a saída de vai-um do incrementador ao
> registrador de flags.
>
> É o teste `inc_nao_toca_no_carry` no fim do arquivo:
>
> ```rust
> assert!(c.regs.flag(FLAG_C), "INC preserva C mesmo dando a volta!");
> ```
> </details>

E o half-carry delas tem uma fórmula própria, que vale entender:

```rust
(v & 0xF) == 0xF    // no INC: só estoura o nibble se ele já estava no máximo
(v & 0xF) == 0      // no DEC: só pede emprestado se ele já estava em zero
```

---

## 8.6 Dezesseis bits

```rust
pub fn add16(&mut self, v: u16) {
    let hl = self.regs.hl();
    let r = hl.wrapping_add(v);
    self.regs.set_flag(FLAG_N, false);
    self.regs.set_flag(FLAG_H, (hl & 0x0FFF) + (v & 0x0FFF) > 0x0FFF);
    self.regs.set_flag(FLAG_C, hl as u32 + v as u32 > 0xFFFF);
    // Z NÃO é tocada.
    self.regs.set_hl(r);
}
```

Três diferenças em relação à versão de 8 bits, e as três são pegadinhas:

**1. `Z` não é tocada.** `ADD HL, BC` preserva o zero de uma operação anterior.
(Já `ADD A, r` de 8 bits mexe normalmente. As duas convivem.)

**2. O half-carry é do bit 11, não do 3.** Em 16 bits, "meio" é a metade do
*byte alto*: a máscara é `0x0FFF` e o limite é `0x0FFF`. É a mesma ideia — o
vai-um que cruza a fronteira do meio — só que numa posição diferente.

**3. O carry precisa de `u32`.** Para detectar o estouro de 16 bits, você alarga
para 32. Mesmo raciocínio de sempre: um tipo maior que o resultado.

### `ADD SP, e8`

Esta é a mais esquisita do conjunto inteiro:

```rust
pub fn add_sp(&mut self, e: i8) -> u16 {
    let sp = self.regs.sp;
    let v = e as u16; // estende o sinal
    let r = sp.wrapping_add(v);
    self.regs.set_flags(
        false,                          // Z sempre desligada
        false,                          // N sempre desligada
        (sp & 0xF) + (v & 0xF) > 0xF,   // H dos 8 bits de BAIXO
        (sp & 0xFF) + (v & 0xFF) > 0xFF,// C dos 8 bits de BAIXO
    );
    r
}
```

É uma soma de 16 bits, mas **as flags são calculadas como se fosse de 8**. `H` no
bit 3, `C` no bit 7 — não no 11 e no 15.

Por quê? Porque o hardware faz a conta em duas etapas de 8 bits e só reporta as
flags da primeira. É arbitrário, é testado, e a documentação é a única fonte.

E `Z` é sempre desligada, mesmo que o resultado dê zero. A mesma regra vale para
`LD HL, SP+e8`, que usa exatamente esta função.

> 🦀 **Rust — `e as u16` com `e: i8`.** Converter de `i8` para `u16` **estende o
> sinal**: `-4` vira `0xFFFC`. Depois, `wrapping_add` em 16 bits produz
> exatamente uma subtração de 4. É a mesma mecânica do `JR` do capítulo 4.
>
> Repare que o parâmetro já é `i8` — a conversão de `u8` para `i8` acontece no
> decodificador, quando o byte é lido. **Converta o quanto antes e carregue o
> tipo certo**, em vez de passar `u8` e converter em cada uso.

---

## 8.7 Rotações e deslocamentos

Oito variantes, e a diferença entre elas é *o que entra pelo lado vazio*.

```rust
pub fn rlc(&mut self, v: u8) -> u8 {      // Rotate Left Circular
    let c = v >> 7;
    let r = v.rotate_left(1);             // o bit 7 volta pelo bit 0
    self.regs.set_flags(r == 0, false, false, c != 0);
    r
}

pub fn rl(&mut self, v: u8) -> u8 {       // Rotate Left through carry
    let entra = self.regs.flag(FLAG_C) as u8;
    let c = v >> 7;
    let r = (v << 1) | entra;             // o CARRY anterior entra pelo bit 0
    self.regs.set_flags(r == 0, false, false, c != 0);
    r
}

pub fn sla(&mut self, v: u8) -> u8 {      // Shift Left Arithmetic
    let c = v >> 7;
    let r = v << 1;                       // entra ZERO
    self.regs.set_flags(r == 0, false, false, c != 0);
    r
}
```

Visualmente:

```
RLC:  ┌──────────────┐          o bit que sai volta pelo outro lado
      └─ [7......0] ←┘

RL:   C ← [7......0] ← C        o carry participa do círculo

SLA:  C ← [7......0] ← 0        entra zero, o bit 7 vira carry
```

E a diferença que mais importa, do lado direito:

```rust
pub fn sra(&mut self, v: u8) -> u8 {      // aritmético: preserva o SINAL
    let c = v & 1;
    let r = ((v as i8) >> 1) as u8;       // ← o truque
    self.regs.set_flags(r == 0, false, false, c != 0);
    r
}

pub fn srl(&mut self, v: u8) -> u8 {      // lógico: entra ZERO
    let c = v & 1;
    let r = v >> 1;
    self.regs.set_flags(r == 0, false, false, c != 0);
    r
}
```

> 🦀 **Rust — o truque do `as i8`.** Em Rust, `>>` num tipo **sem sinal** entra
> com zero; num tipo **com sinal**, repete o bit de sinal. Então
> `((v as i8) >> 1) as u8` é exatamente um deslocamento aritmético, de graça,
> sem escrever a lógica à mão.
>
> `0b1000_0000` vira `0b1100_0000` no `SRA` (o bit 7 se repete) e `0b0100_0000`
> no `SRL` (entra zero). É o teste `sra_preserva_o_sinal_srl_nao`.

E o `SWAP`, exclusividade do SM83:

```rust
pub fn swap(&mut self, v: u8) -> u8 {
    let r = v.rotate_left(4);    // rotacionar 8 bits por 4 = trocar nibbles
    self.regs.set_flags(r == 0, false, false, false);
    r
}
```

---

## 8.8 As esquisitas

### `BIT`, `RES`, `SET`

```rust
pub fn bit(&mut self, n: u8, v: u8) {
    self.regs.set_flag(FLAG_Z, v & (1 << n) == 0);   // ← INVERTIDO
    self.regs.set_flag(FLAG_N, false);
    self.regs.set_flag(FLAG_H, true);
    // C não é tocada.
}

pub fn res(n: u8, v: u8) -> u8 { v & !(1 << n) }
pub fn set(n: u8, v: u8) -> u8 { v | (1 << n) }
```

A lógica do `BIT` é **invertida** e isso é fácil de errar: `Z` liga quando o bit
está **desligado**. Faz sentido se você pensar em `Z` como "o resultado do AND
deu zero" — que é literalmente o que o circuito calcula.

`RES` e `SET` não são métodos de `self`: são funções puras, sem flags. Por isso
não recebem `&mut self` — chame como `Cpu::res(3, valor)`.

### `DAA`

```rust
pub fn daa(&mut self) {
    let mut a = self.regs.a;
    let mut ajuste = 0u8;
    let mut carry = self.regs.flag(FLAG_C);

    if self.regs.flag(FLAG_H) || (!self.regs.flag(FLAG_N) && (a & 0xF) > 9) {
        ajuste |= 0x06;
    }
    if carry || (!self.regs.flag(FLAG_N) && a > 0x99) {
        ajuste |= 0x60;
        carry = true;
    }

    a = if self.regs.flag(FLAG_N) {
        a.wrapping_sub(ajuste)
    } else {
        a.wrapping_add(ajuste)
    };

    self.regs.a = a;
    self.regs.set_flag(FLAG_Z, a == 0);
    self.regs.set_flag(FLAG_H, false);
    self.regs.set_flag(FLAG_C, carry);
}
```

**Esta é a razão pela qual as flags N e H existem.** Nenhuma outra instrução as
lê.

O que ela faz: corrige o resultado de uma conta para **BCD** (*binary-coded
decimal*), onde cada nibble guarda um dígito decimal. `0x42` representa o número
quarenta e dois, não sessenta e seis.

Por que alguém quer isso? Porque converter binário para decimal exige divisão,
e o SM83 não tem instrução de divisão. Para mostrar um placar na tela, é muito
mais barato manter o número já em BCD e corrigir depois de cada soma. Relógios,
placares e contadores de vidas usam isso.

```
  0x09          nove, em BCD
+ 0x01          mais um
= 0x0A          ← mas 0x0A não é um dígito decimal válido!
  DAA → 0x10    ← dez, em BCD ✓
```

**Copie esta implementação.** Ela é notoriamente difícil de acertar por dedução,
e é testada com rigor pelo Blargg. A versão acima é a forma canônica, e os dois
testes no fim do arquivo cobrem soma e subtração.

### `CPL`, `SCF`, `CCF`

```rust
pub fn cpl(&mut self) {          // complementa A
    self.regs.a = !self.regs.a;
    self.regs.set_flag(FLAG_N, true);
    self.regs.set_flag(FLAG_H, true);
}

pub fn scf(&mut self) {          // Set Carry Flag
    self.regs.set_flag(FLAG_N, false);
    self.regs.set_flag(FLAG_H, false);
    self.regs.set_flag(FLAG_C, true);
}

pub fn ccf(&mut self) {          // Complement Carry Flag
    let c = self.regs.flag(FLAG_C);
    self.regs.set_flag(FLAG_N, false);
    self.regs.set_flag(FLAG_H, false);
    self.regs.set_flag(FLAG_C, !c);
}
```

Repare que as três mexem em `N` e `H` de formas arbitrárias e **não** mexem em
`Z`. Mais uma vez: consulte, não deduza.

---

## 8.9 A tabela de exceções

Guarde esta tabela. Cada linha dela é um teste do Blargg:

| Instrução     | Z              | N   | H                    | C                    |
| ------------- | -------------- | --- | -------------------- | -------------------- |
| `ADD A,r`     | resultado      | 0   | bit 3                | bit 7                |
| `SUB r`       | resultado      | 1   | empréstimo           | empréstimo           |
| `AND r`       | resultado      | 0   | **1 sempre**         | 0                    |
| `OR`/`XOR r`  | resultado      | 0   | 0                    | 0                    |
| `INC r`       | resultado      | 0   | bit 3                | **intocada**         |
| `DEC r`       | resultado      | 1   | empréstimo           | **intocada**         |
| `ADD HL,rr`   | **intocada**   | 0   | **bit 11**           | bit 15               |
| `ADD SP,e8`   | **0 sempre**   | 0   | **bit 3**            | **bit 7**            |
| `BIT n,r`     | **invertida**  | 0   | 1                    | **intocada**         |
| `RLCA`/`RLA`  | **0 sempre**   | 0   | 0                    | bit que saiu         |
| `RLC r` (CB)  | resultado      | 0   | 0                    | bit que saiu         |
| `DAA`         | resultado      | intocada | **0 sempre**    | condicional          |
| `SCF`         | intocada       | 0   | 0                    | 1                    |
| `CCF`         | intocada       | 0   | 0                    | invertida            |

A penúltima linha das rotações merece nota: **as versões sem prefixo CB
(`RLCA`, `RLA`, `RRCA`, `RRA`, que operam em `A`) sempre zeram Z**, enquanto as
versões com prefixo CB (`RLC B`, `RL C`, …) calculam Z normalmente.

É a mesma operação, com flags diferentes, dependendo de qual opcode você usou.
Não tem justificativa elegante; é história de projeto de chip. Você trata isso no
capítulo 9, onde o decodificador chama `rlc` e depois zera `Z` à mão nos quatro
casos especiais.

---

## Checkpoint 8

```bash
cargo test
```

Vinte testes novos em `src/cpu/alu.rs`, 38 no total. Eles não testam "a soma
funciona" — testam **cada exceção da tabela acima**:

```rust
#[test]
fn and_liga_h_sempre() {
    let mut c = cpu();
    c.regs.a = 0xFF;
    c.and(0x0F);
    assert!(c.regs.flag(FLAG_H), "AND liga H — é uma esquisitice do SM83");
}

#[test]
fn inc_nao_toca_no_carry() {
    let mut c = cpu();
    c.regs.set_flag(FLAG_C, true);
    c.regs.a = 0xFF;
    c.regs.a = c.inc8(c.regs.a);
    assert!(c.regs.flag(FLAG_C), "INC preserva C mesmo dando a volta!");
}

#[test]
fn add16_half_carry_e_no_bit_11() {
    let mut c = cpu();
    c.regs.set_hl(0x0FFF);
    c.add16(0x0001);
    assert!(c.regs.flag(FLAG_H), "H em 16 bits é o vai-um do bit 11");
}

#[test]
fn add_sp_usa_flags_de_8_bits() {
    let mut c = cpu();
    c.regs.sp = 0xFFF8;
    let r = c.add_sp(0x08);
    assert_eq!(r, 0x0000);
    assert!(c.regs.flag(FLAG_C), "0xF8 + 0x08 estoura 8 bits");
}
```

**Esse é o retorno do investimento deste capítulo.** Cada um desses testes
corresponde a horas que você não vai gastar no capítulo 10 perguntando por que
o `cpu_instrs` falha no teste 09.

> 💀 **Quebre de propósito.** Faça os três e veja qual teste pega:
>
> 1. No `and`, troque o `true` do H por `false`.
> 2. No `inc8`, troque os três `set_flag` por um `set_flags(r == 0, false, ..., false)`.
> 3. No `add16`, troque `0x0FFF` por `0xFF`.
>
> Nenhum causa erro de compilação. Todos causam jogos travando de formas
> misteriosas, semanas depois — se não fosse pelos testes.

---

## Exercícios

### 8.1 — `SBC`

Implemente `sbc` (subtrair com empréstimo), o par do `adc`. Cuidado com o
half-carry.

<details><summary><b>Resposta</b></summary>

```rust
pub fn sbc(&mut self, v: u8) {
    let a = self.regs.a;
    let c = self.regs.flag(FLAG_C) as u8;
    let r = a.wrapping_sub(v).wrapping_sub(c);
    self.regs.set_flags(
        r == 0,
        true,
        (a & 0xF) < (v & 0xF) + c,
        (a as u16) < v as u16 + c as u16,
    );
    self.regs.a = r;
}
```

O detalhe é somar `c` do **lado direito** das comparações, não subtrair do
esquerdo. Se você escrever `(a & 0xF) - c < (v & 0xF)`, a subtração em `u8` pode
dar a volta e a comparação fica errada quando `a & 0xF` é zero.

O mesmo vale para o carry: `(a as u16) < v as u16 + c as u16` alarga para 16 bits
justamente para que `v + c` não dê a volta quando `v` for `0xFF`.

Já está no arquivo, junto com os outros.
</details>

### 8.2 — Por que `cp` não é `sub` com outro nome?

O código de `cp` chama `sub` e depois restaura `A`. Por que não copiar o corpo
do `sub` sem a linha final?

<details><summary><b>Resposta</b></summary>

Funcionaria, mas **duplicaria a lógica de flags**. Se um dia você descobrir um
erro no half-carry do `sub`, teria que lembrar de corrigir nos dois lugares — e
não lembraria.

Reusar garante que as flags de `CP` e `SUB` **nunca** divirjam, que é uma
propriedade real do hardware (é o mesmo circuito).

O custo é uma escrita e uma restauração de `A`, que o compilador provavelmente
elimina. Mesmo que não eliminasse, seria irrelevante: um emulador de Game Boy em
Rust tem folga de ordens de grandeza.

**Reuso que codifica uma verdade sobre o domínio vale mais que a micro-otimização
que ele custa.**
</details>

### 8.3 — O caso do `ADD SP, -1`

`SP = 0x0000` e a instrução é `ADD SP, -1`. Qual o resultado, e como ficam H e C?

<details><summary><b>Resposta</b></summary>

```
sp = 0x0000
e  = -1  →  v = 0xFFFF (sinal estendido)
r  = 0x0000 + 0xFFFF com volta = 0xFFFF
```

E as flags, calculadas sobre os 8 bits de baixo:

```
H: (0x0 & 0xF) + (0xF & 0xF) = 0 + 15 = 15, não é > 0xF  →  DESLIGADA
C: (0x00 & 0xFF) + (0xFF & 0xFF) = 0 + 255 = 255, não é > 0xFF  →  DESLIGADA
```

**Resultado: `SP = 0xFFFF`, H e C desligadas.**

Isso surpreende: o `SP` "deu a volta" para baixo, mas nenhuma flag de carry
acusou. Está certo — as flags descrevem a soma dos bytes **de baixo**, e
`0x00 + 0xFF` não estoura oito bits.

É o tipo de caso que você jamais deduziria e que o `mooneye` testa.
</details>

### 8.4 — A instrução que não existe

O SM83 tem `ADD`, `ADC`, `SUB`, `SBC`, `AND`, `OR`, `XOR`, `CP`. Falta uma
operação aritmética básica óbvia. Qual, e como os jogos fazem sem ela?

<details><summary><b>Resposta</b></summary>

**Multiplicação.** (E divisão.) O SM83 não tem nenhuma das duas.

Os jogos fazem na mão:

- **Multiplicar por potência de 2** é só `SLA` repetido — uma instrução por bit.
  É por isso que tanta coisa no Game Boy tem tamanho potência de dois: tiles de
  8×8, mapas de 32×32, sprites de 16 bytes. Multiplicar por 8 é barato;
  multiplicar por 10 não é.
- **Multiplicar por um número qualquer** é o algoritmo de deslocar-e-somar, um
  laço de 8 iterações.
- **Dividir** é ainda pior — subtração repetida, ou tabelas na ROM.

Isso explica várias escolhas de design que você já viu no capítulo 2. O endereço
de um tile na VRAM é `0x8000 + n * 16`: multiplicar por 16 são quatro `SLA`. Se
tiles tivessem 20 bytes, a conta custaria dez vezes mais.

**A forma do hardware molda a forma do software.** Quando você vir uma escolha
estranha num jogo de Game Boy, pergunte quais instruções ele *não* tinha.
</details>

---

**← [Capítulo 7](07-cpu-registradores.md) · [Índice](../TUTORIAL.md) · [Capítulo 9: A CPU — buscar, decodificar, executar →](09-cpu-o-laco.md)**
