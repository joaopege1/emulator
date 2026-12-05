# Capítulo 12 — O timer

> **Neste capítulo:** quatro registradores que contam tempo. Parece o componente
> mais simples do Game Boy e é um dos mais sutis — o segredo é que ele **não é
> um contador, é um detector de borda**.
>
> No fim deste capítulo a CPU está completa e validada, e a Parte II acaba.

---

## 12.1 Para que serve

Três usos, todos reais:

**Ritmo próprio.** Música e efeitos precisam de uma base de tempo independente da
tela. O VBlank acontece 59,7 vezes por segundo; uma música pode precisar de 256.

**Números aleatórios.** O `DIV` conta livremente desde que o aparelho foi ligado,
e ninguém sabe em que ponto está. Ler o `DIV` é o gerador de aleatoriedade padrão
do Game Boy — **a peça que cai no Tetris depende literalmente de quantos ciclos
se passaram desde que você ligou**.

**Medir tempo.** As ROMs do Blargg usam o timer para medir quantos ciclos uma
instrução gasta. É por isso que `07-jr,jp,call,ret,rst` trava sem ele.

---

## 12.2 Os quatro registradores

| Endereço | Nome   | O que é                                          |
| -------- | ------ | ------------------------------------------------ |
| `0xFF04` | `DIV`  | Conta sempre, a 16.384 Hz. Escrever **zera**.     |
| `0xFF05` | `TIMA` | Conta na frequência escolhida. Ao estourar, interrompe. |
| `0xFF06` | `TMA`  | O valor que `TIMA` assume depois de estourar      |
| `0xFF07` | `TAC`  | Liga/desliga e escolhe a frequência               |

O `TAC` usa três bits:

```
  bit:  7 6 5 4 3   2    1 0
        - - - - -   │    └─┴── frequência
                    └──────── 1 = timer ligado

  00 →   4096 Hz  (a cada 1024 T-cycles)
  01 → 262144 Hz  (a cada   16 T-cycles)  ← a mais rápida
  10 →  65536 Hz  (a cada   64 T-cycles)
  11 →  16384 Hz  (a cada  256 T-cycles)
```

Repare que a ordem **não é crescente**. `01` é a mais rápida, `00` a mais lenta.
Não é engano de digitação; a próxima seção explica de onde vem.

E o par `TIMA`/`TMA` permite qualquer período: se `TMA` for 0, `TIMA` conta 256
passos por interrupção; se for 192, conta 64. Combinando as quatro frequências
com 256 valores de `TMA`, o jogo consegue praticamente qualquer ritmo.

---

## 12.3 O insight: um contador só

A implementação ingênua seria dois contadores separados — um para o `DIV`, outro
para o `TIMA`. **Funciona mal e não passa nos testes.**

O hardware real tem **um contador de 16 bits**, e tudo sai dele:

```
        contador interno de 16 bits
  ┌───────────────────────────────────────┐
  │ 15 14 13 12 11 10  9  8 │ 7 6 5 4 3 2 1 0 │
  └──────────┬──────────────┴──┬──┬──┬──┬─────┘
             │                 │  │  │  │
             └── DIV = os 8 bits de cima
                               │  │  │  │
             bit 9 ────────────┘  │  │  └── bit 3   (TAC=01, 16 ciclos)
             bit 7 ───────────────┘  └───── bit 5   (TAC=10, 64 ciclos)
                    (TAC=11, 256)
                                          bit 9     (TAC=00, 1024 ciclos)
```

O contador incrementa **a cada T-cycle**. O `DIV` que o jogo lê são os 8 bits de
cima — que mudam a cada 256 incrementos, dando os 16.384 Hz.

E o `TIMA` incrementa quando um **bit específico** do contador cai de 1 para 0:

| `TAC` | Bit vigiado | Período       |
| ----- | ----------- | ------------- |
| `00`  | 9           | 1024 ciclos   |
| `01`  | 3           | 16 ciclos     |
| `10`  | 5           | 64 ciclos     |
| `11`  | 7           | 256 ciclos    |

Um bit de índice `n` cai de 1 para 0 a cada `2^(n+1)` incrementos. Bit 3 → a
cada 16. Bit 9 → a cada 1024. **A "frequência" não é programada em lugar nenhum:
é uma consequência de qual fio foi escolhido.**

E a ordem estranha do `TAC` agora faz sentido — ela reflete a ordem dos fios no
circuito, não uma numeração lógica.

```rust
fn bit_vigiado(&self, contador: u16) -> bool {
    if self.tac & 0x04 == 0 {
        return false;   // timer desligado
    }
    let bit = match self.tac & 0x03 {
        0 => 9,  // 4096 Hz   — a cada 1024 ciclos
        1 => 3,  // 262144 Hz — a cada 16
        2 => 5,  // 65536 Hz  — a cada 64
        _ => 7,  // 16384 Hz  — a cada 256
    };
    contador & (1 << bit) != 0
}
```

Note que a função já combina o bit de habilitação: com o timer desligado, ela
devolve `false` sempre — e "sempre falso" nunca tem borda de descida, então o
`TIMA` para. Elegante, e é exatamente como o circuito faz (uma porta AND).

---

## 12.4 O laço

```rust
pub fn step(&mut self, ciclos: u32, iflag: &mut u8) {
    for _ in 0..ciclos {
        // A recarga do TIMA acontece 4 ciclos depois do estouro.
        if self.recarga_pendente > 0 {
            self.recarga_pendente -= 1;
            if self.recarga_pendente == 0 {
                self.tima = self.tma;
                *iflag |= IRQ_TIMER;
            }
        }

        let antes = self.bit_vigiado(self.contador);
        self.contador = self.contador.wrapping_add(1);
        let depois = self.bit_vigiado(self.contador);

        // O TIMA incrementa na BORDA DE DESCIDA do bit vigiado.
        if antes && !depois {
            self.incrementar_tima();
        }
    }
}
```

Um laço ciclo a ciclo. Poderia ser otimizado com aritmética — mas a 4 milhões de
iterações por segundo de emulação, isso é irrelevante num computador moderno, e
a versão literal é obviamente correta.

> 🦀 **Rust — `*iflag |= IRQ_TIMER`.** O parâmetro é `&mut u8`, uma referência
> mutável. O `*` desreferencia para chegar no valor.
>
> É o empréstimo dividido do capítulo 6 em ação: `bus.tick` passa
> `&mut self.iflag` enquanto `self.timer` também está emprestado, e o compilador
> aceita porque são campos distintos.

---

## 12.5 O limbo de quatro ciclos

Quando `TIMA` estoura, ele **não** recarrega imediatamente:

```
ciclo 0:  TIMA vai de 0xFF para 0x00
ciclos 1-3: TIMA continua em 0x00     ← o limbo
ciclo 4:  TIMA = TMA, e a interrupção é pedida
```

Durante esses quatro ciclos o `TIMA` lê zero, não o `TMA`. E se o jogo escrever
em `TIMA` nesse intervalo, **a recarga é cancelada**:

```rust
fn incrementar_tima(&mut self) {
    let (r, estourou) = self.tima.overflowing_add(1);
    self.tima = r;
    if estourou {
        // NÃO recarrega agora: fica 4 ciclos em zero antes.
        self.recarga_pendente = 4;
    }
}

// e no write:
0xFF05 => {
    self.tima = v;
    self.recarga_pendente = 0;   // escrever cancela a recarga
}
```

**Por que se importar com quatro ciclos?** Porque o Blargg testa. E porque um
jogo que escreve no `TIMA` dentro da própria rotina de interrupção do timer —
padrão razoável — se comporta diferente se você recarregar cedo demais.

> 🦀 **Rust — `overflowing_add`.** Devolve uma tupla: `(resultado, estourou)`.
> É a família do capítulo 4, escolhendo a variante que dá as duas informações de
> uma vez.
>
> `let (r, estourou) = ...` é **desestruturação**: quebra a tupla em duas
> variáveis numa linha.

---

## 12.6 As esquisitices que o Blargg testa

Três comportamentos que só fazem sentido pelo modelo de borda de descida.

### Zerar o `DIV` pode incrementar o `TIMA`

```rust
0xFF04 => {
    let antes = self.contador;
    self.contador = 0;
    // Se o bit vigiado caiu de 1 para 0, o TIMA incrementa.
    if self.bit_vigiado(antes) {
        self.incrementar_tima();
    }
}
```

Se o bit vigiado estava em 1 e o contador é zerado, esse bit **cai para 0** —
e o circuito não tem como saber que a queda veio de uma escrita em vez de uma
contagem. Ele conta.

Resultado prático: um jogo que zera o `DIV` com frequência pode fazer o `TIMA`
correr mais rápido do que a frequência configurada. Isso é um bug conhecido do
hardware que alguns jogos exploram para gerar aleatoriedade.

### Mudar o `TAC` também pode

```rust
0xFF07 => {
    let antes = self.bit_vigiado(self.contador);
    self.tac = v & 0x07;
    let depois = self.bit_vigiado(self.contador);
    if antes && !depois {
        self.incrementar_tima();
    }
}
```

Trocar a frequência troca **qual bit é vigiado**. Se o bit antigo estava em 1 e o
novo está em 0, o circuito enxerga uma borda de descida. Desligar o timer tem o
mesmo efeito, porque a função passa a devolver `false`.

### O contador não começa em zero

```rust
pub fn novo() -> Self {
    Self {
        // O valor em que a boot ROM deixa o contador.
        contador: 0xABCC,
        // ...
    }
}
```

Mesma lógica do estado pós-boot do capítulo 7: a boot ROM rodou por um tempo, e o
contador já andou. `0xABCC` é o valor medido em hardware real.

**E isso importa de verdade.** Como jogos usam o `DIV` para aleatoriedade, começar
em zero faz o Tetris dar exatamente a mesma sequência de peças toda vez que você
abre o emulador.

---

## Checkpoint 12

```bash
cargo test
```

```
running 73 tests
.........................................................................
test result: ok. 73 passed; 0 failed
```

Sete testes novos, um para cada comportamento:

```rust
#[test]
fn as_quatro_frequencias() {
    // (bits do TAC, ciclos por incremento do TIMA)
    for (tac, periodo) in [(0u8, 1024u32), (1, 16), (2, 64), (3, 256)] {
        let mut t = timer_ligado(tac);
        avancar(&mut t, periodo - 1);
        assert_eq!(t.read(0xFF05), 0, "TAC={tac}: cedo demais");
        avancar(&mut t, 1);
        assert_eq!(t.read(0xFF05), 1, "TAC={tac}: deveria ter contado");
    }
}

#[test]
fn estouro_recarrega_com_tma_e_pede_interrupcao() {
    let mut t = timer_ligado(1);   // a cada 16 ciclos
    t.write(0xFF06, 0xAB);         // TMA
    t.write(0xFF05, 0xFF);         // TIMA a um passo de estourar

    let iflag = avancar(&mut t, 16);
    assert_eq!(t.read(0xFF05), 0x00, "fica em zero durante o limbo");
    assert_eq!(iflag, 0, "a interrupção ainda não veio");

    let iflag = avancar(&mut t, 4);
    assert_eq!(t.read(0xFF05), 0xAB, "recarregou com o TMA");
    assert_eq!(iflag, IRQ_TIMER, "e pediu a interrupção");
}

#[test]
fn zerar_div_pode_incrementar_o_tima() {
    let mut t = timer_ligado(3);   // vigia o bit 7
    t.contador = 0x0080;           // bit 7 ligado
    assert_eq!(t.read(0xFF05), 0);
    t.write(0xFF04, 0);
    assert_eq!(t.read(0xFF05), 1, "zerar o DIV incrementou o TIMA");
}
```

### E agora, o Blargg inteiro

Com o timer funcionando, as duas ROMs que faltavam passam a rodar:

```bash
cargo run -- cpu_instrs/individual/07-jr,jp,call,ret,rst.gb
cargo run -- cpu_instrs/cpu_instrs.gb
```

```
cpu_instrs

01:ok  02:ok  03:ok  04:ok  05:ok  06:ok  07:ok  08:ok  09:ok  10:ok  11:ok

Passed all tests
```

> 🏁 **Este é o marco mais importante do curso.**
>
> `Passed all tests` significa que as ~500 instruções do SM83 estão corretas,
> com todas as flags, em todos os casos de borda, incluindo `DAA`, `POP AF`, o
> `HALT` e o timing dos condicionais.
>
> A partir daqui, **quando algo der errado, o problema não é a CPU.** Isso
> elimina metade do espaço de busca de todo bug futuro — que é exatamente por que
> o curso insistiu em fazer a CPU antes da tela.

Se você tem a suíte `instr_timing` também:

```bash
cargo run -- instr_timing/instr_timing.gb
```
```
instr_timing


Passed
```

Essa valida os **ciclos** de cada instrução, não só o resultado. Se ela passar, a
sua contagem de ciclos está correta — e a PPU do próximo capítulo vai depender
disso.

---

## Exercícios

### 12.1 — A frequência do `DIV`

O contador incrementa a 4.194.304 Hz e o `DIV` são os 8 bits de cima. Mostre que
isso dá 16.384 Hz.

<details><summary><b>Resposta</b></summary>

Os 8 bits de cima mudam a cada 2⁸ = 256 incrementos do contador completo.

```
4.194.304 ÷ 256 = 16.384 Hz  ✓
```

E é o mesmo raciocínio das frequências do `TIMA`. O bit `n` cai de 1 para 0 a
cada 2^(n+1) incrementos:

```
bit 3 → 2⁴ = 16       → 4.194.304 ÷ 16   = 262.144 Hz  ✓
bit 5 → 2⁶ = 64       → 4.194.304 ÷ 64   =  65.536 Hz  ✓
bit 7 → 2⁸ = 256      → 4.194.304 ÷ 256  =  16.384 Hz  ✓
bit 9 → 2¹⁰ = 1024    → 4.194.304 ÷ 1024 =   4.096 Hz  ✓
```

As quatro frequências da tabela, saindo de quatro fios. **Nenhuma divisão
acontece em lugar nenhum** — é tudo contagem binária, que é a única coisa que
circuitos digitais fazem bem.
</details>

### 12.2 — Aleatoriedade

Escreva um programa de Game Boy (via o gerador do capítulo 5) que leia o `DIV` e
guarde o valor. Rode duas vezes. Os valores são iguais?

<details><summary><b>Resposta</b></summary>

```rust
let programa: &[u8] = &[
    0xF0, 0x04,  // LDH A, ($04)   — lê o DIV
    0xEA, 0x00, 0xC0,  // LD ($C000), A
    0x76,        // HALT
];
```

**Os dois valores são iguais**, porque o nosso emulador é determinístico: começa
sempre em `contador = 0xABCC` e executa exatamente as mesmas instruções.

Num Game Boy real seriam diferentes, porque o tempo entre ligar o aparelho e
apertar Start varia.

Isso tem uma consequência prática que você vai notar: **o Tetris no seu emulador
dá sempre a mesma sequência de peças.** Não é bug — é determinismo, e é uma
propriedade desejável para depurar (o mesmo problema se reproduz sempre).

Se quiser variedade, semeie o contador com o relógio na inicialização. Mas guarde
a opção de desligar isso: reprodutibilidade vale muito mais do que variedade
enquanto você está caçando bugs.
</details>

### 12.3 — Por que um laço ciclo a ciclo?

O `step` faz `for _ in 0..ciclos`. Para uma instrução de 24 ciclos, são 24
iterações. Dá para calcular direto?

<details><summary><b>Resposta</b></summary>

Dá, mas fica mais difícil de acertar e o ganho é nulo.

A versão em aritmética precisaria calcular **quantas bordas de descida** do bit
vigiado ocorrem no intervalo:

```rust
let periodo = 1u32 << (bit + 1);
let antes = self.contador as u32;
let depois = antes + ciclos;
let bordas = (depois / periodo) - (antes / periodo);
for _ in 0..bordas { self.incrementar_tima(); }
```

Correto, mas agora você precisa tratar separadamente: o limbo de 4 ciclos (que
pode cair no meio do intervalo), a mudança de `TAC` durante o intervalo, e o
estouro do contador de 16 bits.

**E o ganho é zero.** Um Game Boy gasta 4,19 milhões de ciclos por segundo de
emulação; um laço vazio de 4,19 milhões de iterações leva poucos milissegundos
num processador moderno. Você tem centenas de vezes mais orçamento do que
precisa.

Otimize quando medir que precisa. O capítulo 19 mostra onde o tempo realmente
vai — e não é aqui.
</details>

---

## 🏁 Fim da Parte II

Você tem, neste ponto:

- Um cartucho carregado e validado
- Um mapa de memória de 64 KiB completo, com as esquisitices
- Uma CPU com as ~500 instruções, **validada pelo Blargg**
- Interrupções com o atraso do `EI` e o despertar do `HALT`
- Um timer preciso na borda

E **73 testes** guardando tudo isso.

O que você **não** tem: um único pixel. Os jogos ainda travam no laço de espera
do VBlank, porque `0xFF44` nunca muda.

É o que a Parte III resolve — e é onde o trabalho vira imagem.

---

**← [Capítulo 11](11-interrupcoes.md) · [Índice](../TUTORIAL.md) · [Capítulo 13: A PPU — tiles e VRAM →](13-ppu-tiles.md)**
