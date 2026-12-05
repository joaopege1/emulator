# Capítulo 7 — A CPU: registradores e flags

> **Neste capítulo:** o estado da CPU. Dez registradores, quatro flags, e uma
> esquisitice de hardware que derruba praticamente todo mundo na primeira
> tentativa.
>
> É um capítulo curto, mas o que ele estabelece é usado por **todas** as ~500
> instruções que vêm depois. Vale fazer com calma.
>
> **Rust novo:** `#[derive]`, `macro_rules!`, o trait `Display`.

---

## 7.1 O estado

Um processador, em repouso, é só um punhado de números. Se você conseguisse
congelar um Game Boy no meio de uma instrução e anotar dez valores, teria
capturado a CPU inteira:

```
   8 bits   8 bits           16 bits
  ┌──────┬──────┐
  │  A   │  F   │      →       AF
  ├──────┼──────┤
  │  B   │  C   │      →       BC
  ├──────┼──────┤
  │  D   │  E   │      →       DE
  ├──────┼──────┤
  │  H   │  L   │      →       HL
  └──────┴──────┘
  ┌─────────────┐
  │     SP      │      stack pointer
  ├─────────────┤
  │     PC      │      program counter
  └─────────────┘
```

Tudo o mais — as instruções, os ciclos, as interrupções — é sobre **transformar**
esses dez números. Por isso eles vêm primeiro.

---

## 7.2 A struct

`src/cpu/registers.rs`:

```rust
pub const FLAG_Z: u8 = 0b1000_0000; // resultado deu zero
pub const FLAG_N: u8 = 0b0100_0000; // a última operação foi subtração
pub const FLAG_H: u8 = 0b0010_0000; // vai-um do bit 3 para o 4
pub const FLAG_C: u8 = 0b0001_0000; // vai-um do bit 7 para fora

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Registers {
    pub a: u8, pub f: u8,
    pub b: u8, pub c: u8,
    pub d: u8, pub e: u8,
    pub h: u8, pub l: u8,
    pub sp: u16,
    pub pc: u16,
}
```

Uma decisão de projeto aqui: guardamos **oito registradores de 8 bits**, e
montamos os pares de 16 bits quando precisamos. A alternativa seria guardar
quatro de 16 e extrair os bytes.

As duas funcionam. Escolhemos a primeira porque instruções de 8 bits são a
maioria esmagadora — `LD B, A`, `INC C`, `ADD A, H` — e nessa forma elas são
acesso direto a campo, sem conta nenhuma. Os pares de 16 bits pagam o custo da
montagem, e são mais raros.

> 🦀 **Rust — `#[derive]`.** Aquela linha acima da struct pede ao compilador que
> implemente traits automaticamente. Cada uma dá um poder:
>
> | Derive      | O que ganha                                            |
> | ----------- | ------------------------------------------------------ |
> | `Default`   | `Registers::default()` com todos os campos zerados     |
> | `Clone`     | `.clone()` explícito                                    |
> | `Copy`      | a struct é **copiada** em vez de movida                  |
> | `Debug`     | imprimir com `{:?}`                                     |
> | `PartialEq` | comparar com `==` (e usar em `assert_eq!`)              |
>
> **`Copy` é o que mais importa aqui.** Ele faz `let antes = cpu.regs;` criar uma
> cópia independente em vez de mover o valor — o que permite tirar um retrato do
> estado antes de uma instrução e comparar depois. É uma ferramenta de
> depuração que vale muito no capítulo 20.
>
> `Copy` só funciona em structs cujos campos são todos `Copy`. Dez inteiros são;
> um `Vec` não seria — e por isso o `Bus` não pode derivar `Copy`, nem deve.

---

## 7.3 Os pares, e uma macro

Os três pares `BC`, `DE` e `HL` funcionam exatamente igual:

```rust
pub fn bc(&self) -> u16 {
    ((self.b as u16) << 8) | self.c as u16
}
pub fn set_bc(&mut self, v: u16) {
    self.b = (v >> 8) as u8;
    self.c = v as u8;
}
```

Escrever isso três vezes trocando as letras é o tipo de repetição que convida a
erro de copiar-e-colar — trocar um `d` por um `e` e passar semanas sem perceber.

Então usamos uma macro:

```rust
macro_rules! par {
    ($get:ident, $set:ident, $hi:ident, $lo:ident) => {
        #[inline]
        pub fn $get(&self) -> u16 {
            ((self.$hi as u16) << 8) | self.$lo as u16
        }
        #[inline]
        pub fn $set(&mut self, v: u16) {
            self.$hi = (v >> 8) as u8;
            self.$lo = v as u8;
        }
    };
}

impl Registers {
    par!(bc, set_bc, b, c);
    par!(de, set_de, d, e);
    par!(hl, set_hl, h, l);
    // AF é escrito à mão — veja a próxima seção.
}
```

> 🦀 **Rust — `macro_rules!`.** Uma macro por padrões: gera código em tempo de
> compilação. `$nome:ident` captura um identificador; existem também `:expr`,
> `:ty`, `:literal`.
>
> Duas regras práticas: a macro tem que ser **definida antes do uso** no arquivo
> (diferente de funções), e vale a pena só quando o padrão é literalmente
> idêntico três ou mais vezes.
>
> **Não use macro para o decodificador de opcodes.** Vamos escrever aquele
> `match` gigante à mão no capítulo 10. Ele é chato, mas é depurável, e o
> compilador avisa do que falta — o que uma macro esconderia.

> 🦀 **Rust — `#[inline]`.** Uma dica ao compilador: "cole o corpo desta função
> no lugar da chamada em vez de fazer uma chamada de verdade". Para funções de
> uma linha chamadas milhões de vezes por segundo, é a diferença entre rápido e
> lento. Use nos acessores minúsculos (`flag`, `set_flag`, `bc`, `read`); **não**
> saia salpicando em funções grandes, onde incha o binário e pode piorar.

---

## 7.4 `AF` e a esquisitice

Aqui está a coisa que derruba todo mundo.

O registrador `F` **só tem quatro bits.** Os quatro de baixo não existem
fisicamente no chip — não são "sempre zero por convenção", são fios que não
foram ligados.

Isso normalmente não importa, porque nada escreve em `F` diretamente. Mas existe
uma instrução que escreve: **`POP AF`**, que carrega 16 bits da pilha em `AF` de
uma vez.

Se um programa empilhar `0xFFFF` e depois fizer `POP AF`, o que fica em `F`?
No hardware real, `0xF0`. Os quatro bits de baixo caem no vazio.

```rust
#[inline]
pub fn af(&self) -> u16 {
    ((self.a as u16) << 8) | self.f as u16
}

#[inline]
pub fn set_af(&mut self, v: u16) {
    self.a = (v >> 8) as u8;
    self.f = (v as u8) & 0xF0; // ← os 4 bits de baixo NÃO existem
}
```

**É o `& 0xF0`.** Uma máscara. Sem ela, o Blargg `cpu_instrs` falha no teste 01
e você vai passar uma tarde procurando.

É por isso que `AF` não entra na macro: os outros três pares são simétricos, este
tem uma regra própria. **Forçar o caso especial dentro da macro seria pior do que
repetir código** — uma boa regra geral para quando abstrair e quando não.

> 🔬 **Preveja:** depois de `r.set_af(0xFFFF)`, quanto vale `r.af()`?
>
> <details><summary>Resposta</summary>
>
> `0xFFF0`. O `A` guarda `0xFF` inteiro; o `F` guarda só `0xF0`. Remontar dá
> `0xFFF0`, não `0xFFFF`.
>
> Esse é o teste `nibble_baixo_de_f_e_sempre_zero` no fim do arquivo.
> </details>

---

## 7.5 Mexer nas flags

```rust
#[inline]
pub fn flag(&self, f: u8) -> bool {
    self.f & f != 0
}

#[inline]
pub fn set_flag(&mut self, f: u8, ligada: bool) {
    if ligada { self.f |= f } else { self.f &= !f }
}
```

São os idiomas do capítulo 4, com nome. `flag()` testa, `set_flag()` liga ou
desliga sem tocar nas outras.

E um terceiro, que vai ser o mais usado de todos:

```rust
/// Liga as quatro flags de uma vez.
#[inline]
pub fn set_flags(&mut self, z: bool, n: bool, h: bool, c: bool) {
    self.f = (if z { FLAG_Z } else { 0 })
           | (if n { FLAG_N } else { 0 })
           | (if h { FLAG_H } else { 0 })
           | (if c { FLAG_C } else { 0 });
}
```

Quase toda instrução da ALU define as quatro flags de uma vez. Com `set_flags`,
isso vira uma linha legível:

```rust
self.regs.set_flags(r == 0, false, (a & 0xF) + (v & 0xF) > 0xF, a as u16 + v as u16 > 0xFF);
//                    Z       N              H                            C
```

Em vez de quatro chamadas seguidas. E, mais importante: **força você a decidir
sobre as quatro.** Esquecer de definir uma flag é um bug comum e difícil de ver;
com `set_flags`, o compilador exige os quatro argumentos.

> ⚠️ **Mas atenção:** nem toda instrução mexe nas quatro. `INC` e `DEC` **não
> tocam no carry**; `ADD HL, rr` **não toca no zero**. Para essas, use
> `set_flag` individual e comente o motivo. O capítulo 8 tem a lista.

---

## 7.6 Pular a boot ROM

```rust
/// O estado dos registradores logo depois da boot ROM da DMG.
pub fn pos_boot() -> Self {
    Self {
        a: 0x01, f: 0xB0,   // Z ligada, N desligada, H e C ligadas
        b: 0x00, c: 0x13,
        d: 0x00, e: 0xD8,
        h: 0x01, l: 0x4D,
        sp: 0xFFFE,
        pc: 0x0100,
    }
}
```

Como visto no capítulo 2: em vez de executar os 256 bytes da boot ROM — que são
software protegido por direitos autorais — começamos com os registradores no
estado exato em que ela os deixa.

`f = 0xB0` é `1011 0000`: Z, H e C ligadas, N desligada. (Exercício 4.1, se você
fez, já decodificou isso.)

De onde vêm esses valores? Do próprio código da boot ROM — ela faz contas com os
registradores enquanto desenha o logotipo, e esses são os restos. `HL = 0x014D`,
por exemplo, é o endereço do checksum do cabeçalho, que ela acabou de conferir.

**`SP = 0xFFFE` é o mais importante da lista.** É o topo da HRAM, e a pilha
cresce para baixo a partir dali.

> 💀 **Quebre de propósito (depois do capítulo 10).** Troque `sp: 0xFFFE` por
> `sp: 0x0000` e rode um jogo. O primeiro `CALL` empilha o endereço de retorno
> em `0xFFFF`–`0xFFFE`... e `0xFFFF` é o registrador `IE`. Interrupções que
> ninguém habilitou começam a disparar.
>
> **O sintoma não tem nenhuma relação aparente com a causa.** Guarde isso: é
> como a maioria dos bugs de emulador se apresenta, e é o motivo de este curso
> insistir tanto em testar cada camada antes de empilhar a próxima.

---

## 7.7 Imprimir o estado

Vamos precisar ver os registradores o tempo todo a partir do capítulo 9. Em vez
de montar a string na mão toda vez, implementamos `Display`:

```rust
impl std::fmt::Display for Registers {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(
            f,
            "A:{:02X} F:{}{}{}{} BC:{:04X} DE:{:04X} HL:{:04X} SP:{:04X} PC:{:04X}",
            self.a,
            if self.flag(FLAG_Z) { 'Z' } else { '-' },
            if self.flag(FLAG_N) { 'N' } else { '-' },
            if self.flag(FLAG_H) { 'H' } else { '-' },
            if self.flag(FLAG_C) { 'C' } else { '-' },
            self.bc(), self.de(), self.hl(), self.sp, self.pc
        )
    }
}
```

Agora `println!("{}", cpu.regs)` produz:

```
A:01 F:Z-HC BC:0013 DE:00D8 HL:014D SP:FFFE PC:0100
```

As flags como `Z-HC` em vez de `0xB0` — muito mais fácil de ler de relance num
log de mil linhas. Um traço é flag desligada.

> 🦀 **Rust — traits.** Um **trait** é uma interface: um conjunto de métodos que
> um tipo pode implementar. `Display` é o trait de "sei me imprimir para
> humanos"; implementá-lo é o que faz `{}` funcionar no `println!`.
>
> Existe também `Debug` (o `{:?}`), que derivamos automaticamente. A diferença:
> `Debug` é para programadores e mostra a estrutura; `Display` é para humanos e
> você escolhe o formato.
>
> Este é o único trait que implementamos à mão no projeto inteiro. Rust tem um
> sistema de traits muito mais rico do que um emulador precisa.

---

## Checkpoint 7

```bash
cargo test
```

Cinco testes novos em `src/cpu/registers.rs`. Os dois que realmente importam:

```rust
#[test]
fn nibble_baixo_de_f_e_sempre_zero() {
    let mut r = Registers::default();
    r.set_af(0xFFFF);
    assert_eq!(r.af(), 0xFFF0, "os 4 bits de baixo de F não existem");
    assert_eq!(r.f, 0xF0);
}

#[test]
fn flags_ligam_e_desligam_isoladamente() {
    let mut r = Registers::default();
    r.set_flag(FLAG_Z, true);
    assert_eq!(r.f, 0b1000_0000);

    r.set_flag(FLAG_C, true);
    assert_eq!(r.f, 0b1001_0000, "ligar C não pode mexer em Z");

    r.set_flag(FLAG_Z, false);
    assert_eq!(r.f, 0b0001_0000, "desligar Z não pode mexer em C");
}
```

O segundo parece trivial e não é: se você implementasse `set_flag` como
`self.f = if ligada { f } else { 0 }` — um erro plausível — o primeiro
`assert_eq!` passaria e o segundo pegaria na hora.

> 💀 **Quebre de propósito.** Apague o `& 0xF0` do `set_af` e rode `cargo test`.
> Um teste falha, e a mensagem diz exatamente o quê:
>
> ```
> assertion `left == right` failed: os 4 bits de baixo de F não existem
>   left: 65535
>  right: 65520
> ```
>
> Agora imagine descobrir isso, sem esse teste, no capítulo 10 — como
> "`cpu_instrs` teste 01 falha" e nada mais.

---

## Exercícios

### 7.1 — `SP` também é um par?

`SP` tem 16 bits, mas guardamos como um `u16` único, enquanto `HL` são dois `u8`.
Por quê?

<details><summary><b>Resposta</b></summary>

Porque **nenhuma instrução acessa metade do `SP`.** Não existe `INC SPH`, não
existe `LD SPL, A`. `SP` é sempre usado inteiro: `INC SP`, `ADD HL, SP`,
`LD SP, nn`, `PUSH`, `POP`.

`HL`, ao contrário, é acessado das duas formas o tempo todo: `LD H, A` mexe só na
metade de cima, `INC HL` mexe no par inteiro.

**Guarde o dado na forma em que ele é mais usado.** Se `SP` fosse dois `u8`, todo
`PUSH` pagaria uma montagem desnecessária; se `HL` fosse um `u16`, todo `LD H, A`
pagaria uma extração.

O mesmo raciocínio vale para `PC`, pelo mesmo motivo.
</details>

### 7.2 — Um retrato dos registradores

Escreva uma função que compare dois estados de `Registers` e imprima só o que
mudou. Dica: a struct deriva `PartialEq` e `Copy`.

<details><summary><b>Resposta</b></summary>

```rust
pub fn diferencas(antes: &Registers, depois: &Registers) -> String {
    let mut s = String::new();
    macro_rules! cmp {
        ($campo:ident, $fmt:literal) => {
            if antes.$campo != depois.$campo {
                s.push_str(&format!(
                    concat!(stringify!($campo), ":", $fmt, "→", $fmt, " "),
                    antes.$campo, depois.$campo
                ));
            }
        };
    }
    cmp!(a, "{:02X}");  cmp!(f, "{:02X}");
    cmp!(b, "{:02X}");  cmp!(c, "{:02X}");
    cmp!(d, "{:02X}");  cmp!(e, "{:02X}");
    cmp!(h, "{:02X}");  cmp!(l, "{:02X}");
    cmp!(sp, "{:04X}"); cmp!(pc, "{:04X}");
    s
}
```

Uso:

```rust
let antes = cpu.regs;          // Copy — cópia de verdade, não referência
cpu.add(0x01);
println!("{}", diferencas(&antes, &cpu.regs));
// a:0F→10 f:00→20 
```

A linha `let antes = cpu.regs;` só funciona porque a struct deriva `Copy`. Sem
isso, seria um *move* e `cpu.regs` ficaria inutilizável.

`stringify!` e `concat!` são macros da biblioteca padrão: a primeira transforma
um identificador em texto, a segunda junta literais em tempo de compilação.
Escusado dizer que a versão sem macro, com dez `if` escritos à mão, é igualmente
válida e mais fácil de ler.
</details>

### 7.3 — Validar as flags

Escreva um teste que garanta que `set_flags(false, false, false, false)` zera o
registrador `F` por completo, inclusive se ele estava com lixo nos bits de baixo.

<details><summary><b>Resposta</b></summary>

```rust
#[test]
fn set_flags_limpa_o_lixo() {
    let mut r = Registers::default();
    r.f = 0xFF; // lixo, inclusive nos bits que não existem
    r.set_flags(false, false, false, false);
    assert_eq!(r.f, 0x00);
}
```

Passa, porque `set_flags` **atribui** em vez de fazer OR — ela monta o byte do
zero. Se estivesse implementada como uma sequência de `|=`, este teste pegaria.

Vale notar: na prática `r.f` nunca teria lixo nos bits de baixo, porque `set_af`
mascara. Mas um teste que garante uma propriedade mais forte do que a necessária
é barato, e protege contra uma mudança futura que quebre a suposição.
</details>

---

**← [Capítulo 6](06-o-barramento.md) · [Índice](../TUTORIAL.md) · [Capítulo 8: A CPU — a ALU →](08-cpu-alu.md)**
