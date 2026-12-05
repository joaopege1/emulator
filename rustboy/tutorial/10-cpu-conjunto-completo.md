# Capítulo 10 — A CPU: o conjunto completo

> **Neste capítulo:** as ~500 instruções do SM83. Mas você **não** vai escrever
> 500 casos — vai escrever uns 40, explorando a estrutura que o exercício 1.3
> revelou. No fim, a CPU está completa e testável contra as ROMs do Blargg.
>
> Este é o capítulo mais longo em código e o mais curto em conceitos novos.

---

## 10.1 O insight

Volte ao exercício 1.3. Descobrimos que `LD B, C` = `0x41` se decompõe assim:

```
0x41 = 0100 0001
        │  │   │
        │  │   └── sss = 001 = C     (origem)
        │  └────── ddd = 000 = B     (destino)
        └───────── xx  = 01  = "LD r, r"
```

Isso não vale só para `LD`. **O conjunto inteiro do SM83 é organizado nesses três
campos:**

```rust
let x = op >> 6;        // 2 bits — o grupo
let y = (op >> 3) & 7;  // 3 bits — geralmente o destino, ou a operação
let z = op & 7;         // 3 bits — geralmente a origem
```

E os quatro grupos de `x` são:

| `x` | Faixa         | O que tem ali                                     | Instruções |
| --- | ------------- | ------------------------------------------------- | ---------- |
| 0   | `0x00`–`0x3F` | O grupo bagunçado: LD imediato, INC/DEC, saltos relativos, rotações de A | ~60 |
| 1   | `0x40`–`0x7F` | **`LD r, r`** — 64 combinações uniformes           | 63 + HALT  |
| 2   | `0x80`–`0xBF` | **ALU `A, r`** — 8 operações × 8 origens           | 64         |
| 3   | `0xC0`–`0xFF` | Saltos, chamadas, pilha, I/O, o prefixo CB         | ~60        |

**Metade da tabela (x=1 e x=2) são 128 opcodes que cabem em duas linhas de
código.** É por isso que ninguém escreve 500 casos à mão.

E a tabela de registradores é a mesma em todo lugar:

```
000 = B    001 = C    010 = D    011 = E
100 = H    101 = L    110 = (HL) 111 = A
```

---

## 10.2 As duas funções que mudam tudo

```rust
fn ler_r(&self, bus: &Bus, i: u8) -> u8 {
    match i {
        0 => self.regs.b,
        1 => self.regs.c,
        2 => self.regs.d,
        3 => self.regs.e,
        4 => self.regs.h,
        5 => self.regs.l,
        6 => bus.read(self.regs.hl()),   // ← o "registrador" que é memória
        _ => self.regs.a,
    }
}

fn escrever_r(&mut self, bus: &mut Bus, i: u8, v: u8) {
    match i {
        0 => self.regs.b = v,
        // ...
        6 => bus.write(self.regs.hl(), v),
        _ => self.regs.a = v,
    }
}
```

Com elas, `LD r, r` — 63 instruções — vira isto:

```rust
1 => {
    if op == 0x76 { self.halted = true; return 4; }
    let v = self.ler_r(bus, z);
    self.escrever_r(bus, y, v);
    4 + Self::custo_r(y) + Self::custo_r(z)
}
```

E a ALU inteira — outras 64 — vira isto:

```rust
2 => {
    let v = self.ler_r(bus, z);
    self.alu(y, v);
    4 + Self::custo_r(z)
}

fn alu(&mut self, i: u8, v: u8) {
    match i {
        0 => self.add(v),  1 => self.adc(v),
        2 => self.sub(v),  3 => self.sbc(v),
        4 => self.and(v),  5 => self.xor(v),
        6 => self.or(v),   _ => self.cp(v),
    }
}
```

**128 opcodes, quinze linhas.** A ordem das oito operações da ALU não é
arbitrária — é a ordem em que o hardware as numera, e `ADD=0, ADC=1, SUB=2,
SBC=3, AND=4, XOR=5, OR=6, CP=7` é uma tabela que vale conferir na documentação
e copiar.

### O custo do `(HL)`

```rust
/// Acessar (HL) custa 4 ciclos a mais que um registrador.
#[inline]
fn custo_r(i: u8) -> u32 {
    if i == 6 { 4 } else { 0 }
}
```

`LD B, C` custa 4 ciclos. `LD B, (HL)` custa 8, porque tem um acesso à memória —
e todo acesso à memória é um M-cycle, que são 4 T-cycles.

`LD (HL), B` também custa 8. E `INC (HL)` custa 12, porque **lê e escreve**: é
por isso que aparece `Self::custo_r(y) * 2` nas instruções de leitura-modificação-
escrita.

Esse detalhe é fácil de ignorar e importa: os ciclos alimentam o timer e a PPU.

---

## 10.3 A pegadinha do `0x76`

Repare na primeira linha do grupo `x = 1`:

```rust
if op == 0x76 { self.halted = true; return 4; }
```

`0x76` é `01 110 110` — na estrutura, isso seria `LD (HL), (HL)`: copiar a
memória apontada por HL para... ela mesma. Uma instrução sem sentido.

Os projetistas aproveitaram esse buraco para o **`HALT`**. É o mesmo raciocínio
que você viu no exercício 1.3, e o resultado é que o `HALT` mora bem no meio da
região mais uniforme da tabela, parecendo um `LD`.

**Se você esquecer esse caso especial, o emulador escreve `(HL)` em si mesmo e
segue em frente.** Nenhum erro, nenhum sintoma imediato. E depois o jogo trava,
porque o laço que esperava o VBlank nunca para de girar.

O teste `halt_nao_e_confundido_com_ld` cobre exatamente isso.

---

## 10.4 O grupo bagunçado (x = 0)

Este é o único que exige paciência. Não tem uma regra única; tem oito
sub-grupos, escolhidos por `z`:

```rust
0 => match z {
    0 => match y {
        0 => 4,                                      // NOP
        1 => { /* LD (nn), SP */ }
        2 => { self.fetch8(bus); 4 }                 // STOP
        3 => { self.jr(bus); 12 }                    // JR e
        _ => self.jr_se(bus, self.condicao(y - 4)),  // JR cc, e
    },
    1 => { /* LD rr,nn  ou  ADD HL,rr  — depende do bit 0 de y */ }
    2 => { /* LD indireto: (BC), (DE), (HL+), (HL-) */ }
    3 => { /* INC rr / DEC rr */ }
    4 => { /* INC r */ }
    5 => { /* DEC r */ }
    6 => { /* LD r, n */ }
    _ => { /* rotações de A, DAA, CPL, SCF, CCF */ }
},
```

Três coisas dele merecem destaque.

### `INC rr` não mexe em flag nenhuma

```rust
3 => {
    let i = y >> 1;
    let v = self.ler_rr(i);
    let r = if y & 1 == 0 { v.wrapping_add(1) } else { v.wrapping_sub(1) };
    self.escrever_rr(i, r);
    8
}
```

`INC BC` de 16 bits **não toca em Z, N, H nem C** — nem mesmo quando dá a volta
de `0xFFFF` para `0x0000`. Diferente do `INC B` de 8 bits, que mexe em três das
quatro.

Por quê? Porque `INC rr` é usado para andar com ponteiros dentro de laços, e um
laço quase sempre precisa preservar as flags entre as iterações. O teste
`inc_rr_nao_mexe_em_flag_nenhuma` garante.

### As rotações de A zeram o Z

```rust
_ => {
    match y {
        0 => { let a = self.regs.a; let r = self.rlc(a); self.regs.a = r;
               self.regs.set_flag(FLAG_Z, false); }
        // ... mesma coisa para RRCA, RLA, RRA
        4 => self.daa(),
        5 => self.cpl(),
        6 => self.scf(),
        _ => self.ccf(),
    }
    4
}
```

Aquele `set_flag(FLAG_Z, false)` depois de cada rotação é a exceção da tabela do
capítulo 8: **`RLCA`, `RRCA`, `RLA` e `RRA` sempre zeram Z**, mesmo com resultado
zero. As versões do prefixo CB (`RLC B`, `RL C`, …) calculam Z normalmente.

Mesma operação, flags diferentes, dependendo do opcode. Reusamos a função da ALU
e corrigimos a flag depois — o teste `rlca_zera_o_z_mas_rlc_b_nao` guarda as duas.

### `LD (HL+), A` e a família

```rust
2 => {
    let hl = self.regs.hl();
    match y {
        0 => { bus.write(self.regs.bc(), self.regs.a); }
        1 => { self.regs.a = bus.read(self.regs.bc()); }
        2 => { bus.write(self.regs.de(), self.regs.a); }
        3 => { self.regs.a = bus.read(self.regs.de()); }
        4 => { bus.write(hl, self.regs.a); self.regs.set_hl(hl.wrapping_add(1)); }
        5 => { self.regs.a = bus.read(hl); self.regs.set_hl(hl.wrapping_add(1)); }
        6 => { bus.write(hl, self.regs.a); self.regs.set_hl(hl.wrapping_sub(1)); }
        _ => { self.regs.a = bus.read(hl); self.regs.set_hl(hl.wrapping_sub(1)); }
    }
    8
}
```

`LD (HL+), A` escreve **e** incrementa HL numa instrução só. É exclusividade do
SM83 (nem o Z80 tem) e é a instrução mais usada do Game Boy inteiro: copiar um
bloco de memória vira um laço de duas instruções.

É por isso que ela existe: preencher a VRAM durante o VBlank é a operação mais
crítica em tempo, e cada ciclo economizado conta.

---

## 10.5 O grupo dos saltos (x = 3)

Aqui mora a única instrução que não é uma instrução: o **prefixo CB**.

```rust
3 => match y {
    0 => { self.regs.pc = self.fetch16(bus); 16 }              // JP nn
    1 => { let cb = self.fetch8(bus); self.executar_cb(bus, cb) }  // ← prefixo
    6 => { self.ime = false; self.ime_pendente = false; 4 }    // DI
    7 => { self.ime_pendente = true; 4 }                       // EI
    _ => 4,
},
```

`0xCB` não faz nada sozinho: ele diz "a próxima instrução vem de **outra tabela**
de 256". É assim que o SM83 tem mais de 256 instruções com opcodes de um byte.

E essa segunda tabela é perfeitamente regular — a mais regular do conjunto todo:

```rust
fn executar_cb(&mut self, bus: &mut Bus, op: u8) -> u32 {
    let x = op >> 6;
    let y = (op >> 3) & 7;
    let z = op & 7;
    let v = self.ler_r(bus, z);

    match x {
        0 => {   // rotações e deslocamentos
            let r = match y {
                0 => self.rlc(v),  1 => self.rrc(v),
                2 => self.rl(v),   3 => self.rr(v),
                4 => self.sla(v),  5 => self.sra(v),
                6 => self.swap(v), _ => self.srl(v),
            };
            self.escrever_r(bus, z, r);
            8 + Self::custo_r(z) * 2
        }
        1 => { self.bit(y, v); 8 + Self::custo_r(z) }       // BIT n, r
        2 => { let r = Self::res(y, v); self.escrever_r(bus, z, r); 8 + Self::custo_r(z) * 2 }
        _ => { let r = Self::set(y, v); self.escrever_r(bus, z, r); 8 + Self::custo_r(z) * 2 }
    }
}
```

**256 instruções em trinta linhas.** Aqui `y` é o número do bit (0–7) para
`BIT`/`RES`/`SET`, e a operação para as rotações.

Note que `BIT` não escreve nada — só lê e ajusta flags — então custa 4 ciclos a
menos quando o operando é `(HL)`.

### `RST`: a chamada barata

```rust
_ => {
    let retorno = self.regs.pc;
    self.push(bus, retorno);
    self.regs.pc = (y as u16) * 8;
    16
}
```

`RST` é um `CALL` de **um byte só**, para um de oito endereços fixos: `0x00`,
`0x08`, `0x10`, … `0x38`.

Por que existe? Economia. Um `CALL` normal ocupa 3 bytes e 24 ciclos; um `RST`
ocupa 1 byte e 16. Jogos colocam as rotinas mais chamadas nesses oito endereços.

E é por isso que os vetores de interrupção ficam em `0x40`, `0x48`, `0x50`,
`0x58`, `0x60` — logo depois da área de `RST`, no mesmo espaçamento de 8 bytes.

### `LDH`: acesso rápido a I/O

```rust
4 => { let n = self.fetch8(bus); bus.write(0xFF00 + n as u16, self.regs.a); 12 }
6 => { let n = self.fetch8(bus); self.regs.a = bus.read(0xFF00 + n as u16); 12 }
```

`LDH (n), A` escreve em `0xFF00 + n` com um operando de **um byte** em vez de
dois. Como todos os registradores de hardware moram em `0xFF00`–`0xFF7F`, essa
instrução é a mais usada para falar com a PPU, o som e o joypad.

Mais curta e mais rápida que o `LD (nn), A` equivalente. Outra exclusividade do
SM83, e outro sinal de que o chip foi desenhado para este caso de uso.

---

## 10.6 Os opcodes que não existem

Onze valores de byte não correspondem a instrução nenhuma:

```
0xD3  0xDB  0xDD  0xE3  0xE4  0xEB  0xEC  0xED  0xF4  0xFC  0xFD
```

No hardware real, executar um deles **trava a CPU permanentemente** — só um reset
resolve.

No emulador, a escolha é sua:

```rust
_ => 4,                                          // ignorar e seguir
_ => panic!("opcode ilegal ${op:02X}"),          // avisar alto
```

**Recomendo o `panic!` enquanto está desenvolvendo.** Se o seu emulador chegou a
um opcode ilegal, um bug anterior fez o PC ir parar no meio de dados. Falhar alto
te dá o endereço; ignorar silenciosamente transforma isso em "o jogo se comporta
de forma estranha" três mil instruções depois.

Nosso código devolve 4 nesses casos porque os testes de cobertura varrem os 256
valores. Num emulador para uso, troque por `panic!`.

---

## 10.7 Testes de cobertura

Dois testes garantem que nenhum opcode ficou de fora:

```rust
#[test]
fn nenhum_opcode_valido_entra_em_panico() {
    const INEXISTENTES: [u8; 11] = [
        0xD3, 0xDB, 0xDD, 0xE3, 0xE4, 0xEB, 0xEC, 0xED, 0xF4, 0xFC, 0xFD,
    ];
    for op in 0x00..=0xFFu8 {
        if INEXISTENTES.contains(&op) || op == 0x10 || op == 0xCB {
            continue;
        }
        let (mut cpu, mut bus) = montar(&[op, 0x00, 0x00]);
        let ciclos = cpu.step(&mut bus);
        assert!(ciclos > 0, "opcode ${op:02X} devolveu 0 ciclos");
    }
}

#[test]
fn todos_os_256_opcodes_cb_funcionam() {
    for op in 0x00..=0xFFu8 {
        let (mut cpu, mut bus) = montar(&[0xCB, op]);
        let ciclos = cpu.step(&mut bus);
        assert!(ciclos >= 8, "CB ${op:02X} devolveu {ciclos} ciclos");
    }
}
```

Eles não verificam se a instrução faz a coisa **certa** — verificam que ela
**existe** e devolve ciclos plausíveis. É uma rede de segurança barata: qualquer
buraco na tabela aparece na hora, em vez de como um `panic!` no meio de um jogo.

A correção fica por conta do Blargg.

---

## 10.8 O teste de verdade: Blargg

Baixe a suíte `cpu_instrs` (os links estão no [capítulo 20](20-testar-e-depurar.md)).
São onze ROMs individuais mais uma que roda todas.

```bash
cargo run -- cpu_instrs/individual/01-special.gb
```

Graças ao truque da porta serial do capítulo 6, o resultado sai no terminal:

```
01-special


Passed
```

Ou, quando algo está errado:

```
01-special

24:  Failed
```

**A ordem recomendada** — cada uma depende do que veio antes:

| # | ROM                      | Testa                                    |
| - | ------------------------ | ---------------------------------------- |
| 1 | `01-special`             | `DAA`, `POP AF` — as duas pegadinhas     |
| 2 | `03-op sp,hl`            | Pilha e `ADD SP, e8`                     |
| 3 | `04-op r,imm`            | ALU com imediato                         |
| 4 | `05-op rp`               | Operações de 16 bits                     |
| 5 | `06-ld r,r`              | O bloco `LD r, r` inteiro                |
| 6 | `08-misc instrs`         | `SCF`, `CCF`, `CPL`                      |
| 7 | `09-op r,r`              | ALU registrador a registrador            |
| 8 | `10-bit ops`             | Todo o prefixo CB                        |
| 9 | `11-op a,(hl)`           | Tudo com `(HL)`                          |
| — | `02-interrupts`          | **Capítulo 11**                          |
| — | `07-jr,jp,call,ret,rst`  | Precisa do timer — **capítulo 12**       |

Se o `01-special` passa, o seu `DAA` e o seu `POP AF` estão corretos — as duas
coisas mais fáceis de errar do capítulo inteiro.

> ⚠️ **Sem timer, algumas travam.** A ROM `07` e a combinada `cpu_instrs.gb`
> dependem do timer para medir. Elas vão parecer travar. **Isso é esperado**, e
> some no capítulo 12. Rode as individuais por enquanto.

---

## Checkpoint 10

```bash
cargo test
```

```
running 66 tests
..................................................................
test result: ok. 66 passed; 0 failed
```

Vinte testes novos, cobrindo cada exceção deste capítulo:

```rust
#[test]
fn hl_como_operando_custa_4_ciclos_a_mais() {
    let (mut cpu, mut bus) = montar(&[0x46]);   // LD B, (HL)
    cpu.regs.set_hl(0xC500);
    bus.write(0xC500, 0x77);
    let ciclos = cpu.step(&mut bus);
    assert_eq!(cpu.regs.b, 0x77);
    assert_eq!(ciclos, 8, "LD r,(HL) custa 8, não 4");
}

#[test]
fn rst_salta_para_o_vetor_fixo() {
    let (mut cpu, mut bus) = montar(&[0xDF]);   // RST 18h
    cpu.step(&mut bus);
    assert_eq!(cpu.regs.pc, 0x0018);
    assert_eq!(bus.read16(cpu.regs.sp), 0xC001, "empilhou o retorno");
}
```

E o do exercício 1.3, fechando o ciclo:

```rust
// LD D, C = 0x51, do exercício 1.3.
let (mut cpu, mut bus) = montar(&[0x51]);
cpu.regs.c = 0x42;
cpu.step(&mut bus);
assert_eq!(cpu.regs.d, 0x42);
```

Você deduziu esse opcode no capítulo 1 a partir do padrão de bits. Agora o seu
emulador o executa — e executa os outros 62 da família pela mesma regra, sem que
você os tenha escrito um por um.

---

## Exercícios

### 10.1 — Contar instruções

Quantos opcodes de um byte o SM83 tem de verdade? Conte.

<details><summary><b>Resposta</b></summary>

```
256 valores possíveis
 -11 inexistentes
 -1  o prefixo CB (não é instrução)
────
244 instruções na tabela principal
+256 na tabela CB
────
500 no total
```

Mas o número de *casos que você escreveu* é muito menor — umas 40 linhas de
`match`, porque `x=1` (63), `x=2` (64) e a tabela CB inteira (256) são tratados
por regra, não caso a caso. **383 dos 500 opcodes saem de sete linhas de código.**

É a diferença entre transcrever uma tabela e entender a estrutura que a gerou.
</details>

### 10.2 — O `STOP`

`STOP` (`0x10`) é seguido de um byte que é sempre `0x00` e sempre ignorado.
Nosso código faz `self.fetch8(bus); 4`. Por que gastar um fetch num byte inútil?

<details><summary><b>Resposta</b></summary>

Porque o byte **ocupa espaço na ROM**, e o PC precisa pular por cima dele. Se
você não consumir, a CPU vai ler `0x00` como o próximo opcode — um `NOP`
fantasma.

Nesse caso específico é inofensivo (um `NOP` a mais não quebra nada), mas o
hábito importa: **toda instrução tem que consumir exatamente os bytes que ocupa.**

Por que existe um byte inútil? Ninguém sabe ao certo. A teoria mais aceita é que
o decodificador do SM83 trata `STOP` como se fosse um `LD` de dois bytes por um
acidente de projeto, e a documentação passou a exigir `0x00` para garantir
comportamento previsível.

`STOP` de verdade desliga o clock principal e é usado para economizar bateria. O
jogo sai com um apertar de botão. Nós tratamos como `NOP` — praticamente nenhum
jogo depende, e o Game Boy Color o reaproveitou para trocar a velocidade do
processador.
</details>

### 10.3 — `LD B, B` como ponto de parada

`LD B, B` (`0x40`) copia B para B: não faz absolutamente nada, e existe só porque
a estrutura `01 ddd sss` a gera automaticamente.

Desenvolvedores usam isso como "ponto de parada mágico" em emuladores. Implemente.

<details><summary><b>Resposta</b></summary>

```rust
1 => {
    if op == 0x76 { self.halted = true; return 4; }

    if op == 0x40 && self.parar_em_ld_b_b {
        println!("⏸  ponto de parada em ${:04X}", self.regs.pc.wrapping_sub(1));
        println!("   {}", self.regs);
        self.rastrear = true;   // liga o rastro daqui em diante
    }

    let v = self.ler_r(bus, z);
    self.escrever_r(bus, y, v);
    4 + Self::custo_r(y) + Self::custo_r(z)
}
```

A graça: um desenvolvedor de homebrew coloca `LD B, B` no ponto suspeito do
código-fonte, roda no emulador, e o rastro liga exatamente ali. No hardware real
a instrução é inofensiva, então o mesmo binário funciona nos dois lugares.

Vários emuladores populares implementam exatamente isso, e a convenção se
espalhou o bastante para que assemblers de Game Boy tenham uma diretiva para ela.
</details>

### 10.4 — Por que não uma tabela de ponteiros?

Uma alternativa ao `match` aninhado é uma tabela de 256 ponteiros de função,
indexada pelo opcode. É mais rápida?

<details><summary><b>Resposta</b></summary>

**Não, e provavelmente é mais lenta.**

Um `match` em Rust sobre um `u8` denso compila para uma tabela de saltos —
literalmente a mesma coisa que a tabela de ponteiros, sem a indireção da chamada
de função. O compilador também consegue *inlinear* os braços pequenos, que uma
tabela de ponteiros impediria.

Além disso:

- O `match` é **verificado**: se um caso não for coberto e você remover o `_`, o
  compilador reclama. Uma tabela de ponteiros pode ter uma entrada esquecida
  apontando para `unimplemented` e você só descobre rodando.
- O `match` é **legível**: `0x76 => HALT` é óbvio; `tabela[0x76]` exige procurar.
- Uma tabela de ponteiros em Rust exige que todas as funções tenham a mesma
  assinatura, o que acaba forçando parâmetros artificiais.

**A regra geral:** num emulador de Game Boy, o gargalo nunca é a decodificação.
O SM83 roda a 4 MHz; um laptop moderno emula isso com folga de ordens de
grandeza. Otimize legibilidade — o capítulo 19 mostra onde o tempo realmente vai
(alocação e sincronização de áudio).
</details>

---

**← [Capítulo 9](09-cpu-o-laco.md) · [Índice](../TUTORIAL.md) · [Capítulo 11: Interrupções →](11-interrupcoes.md)**
