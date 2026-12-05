# Capítulo 9 — A CPU: buscar, decodificar, executar

> **Neste capítulo:** o laço. Aquele pseudocódigo de oito linhas do capítulo 1
> vira código de verdade, e no fim **o emulador executa o programa que você
> gravou no capítulo 5** — o mesmo que você executou com lápis e papel no
> exercício 1.2.
>
> É o capítulo com a maior recompensa por linha escrita de todo o curso.

---

## 9.1 O laço, finalmente

Lembre do capítulo 1:

```
para sempre:
    opcode = memoria[pc]
    pc = pc + 1
    escolha opcode:
        ...
```

Em Rust, com tipos e com a contagem de ciclos:

```rust
/// Executa UMA instrução. Devolve quantos T-cycles ela gastou.
pub fn step(&mut self, bus: &mut Bus) -> u32 {
    if self.halted {
        return 4;   // parado: gasta tempo sem fazer nada
    }

    let opcode = self.fetch8(bus);
    self.executar(bus, opcode)
}
```

Três decisões nessas seis linhas, e as três importam:

**1. `step` executa uma instrução, não um quadro.** O laço de verdade fica no
`main`. Isso mantém a CPU ignorante do resto do mundo e testável isoladamente.

**2. Devolve `u32` — os ciclos gastos.** Como estabelecido no capítulo 1, esta é
a moeda de troca de todo o emulador. Sem isso, não há sincronização possível.

**3. Recebe `&mut Bus` emprestado.** A CPU não é dona do barramento. É o padrão
de propriedade do capítulo 6, e é o que faz o borrow checker ficar quieto.

---

## 9.2 Buscar

```rust
/// Lê o byte em PC e avança o PC.
#[inline]
fn fetch8(&mut self, bus: &Bus) -> u8 {
    let b = bus.read(self.regs.pc);
    self.regs.pc = self.regs.pc.wrapping_add(1);
    b
}

/// Lê 16 bits em PC (little-endian) e avança o PC em 2.
#[inline]
fn fetch16(&mut self, bus: &Bus) -> u16 {
    let v = bus.read16(self.regs.pc);
    self.regs.pc = self.regs.pc.wrapping_add(2);
    v
}
```

**O `fetch8` sempre avança o PC.** Sempre. Não tem exceção, não tem caso
especial. Essa disciplina é o que faz instruções de tamanhos diferentes
funcionarem sem você contar bytes à mão.

`LD A, n` é `0x3E` seguido de um byte:

```rust
0x3E => { self.regs.a = self.fetch8(bus); 8 }
```

Dois `fetch8` aconteceram — um para o opcode no `step`, um para o operando aqui —
e o PC avançou dois. Correto, sem nenhuma conta.

> ⚠️ **Nunca escreva `self.regs.pc += 2`** para "pular o operando". Use
> `fetch8`. No momento em que você começa a contar bytes manualmente, um erro de
> um vira inevitável, e o sintoma é a CPU lendo o meio de uma instrução como se
> fosse um opcode — aquele cenário do capítulo 1, seção 1.2.

`wrapping_add` porque o PC dá a volta em `0xFFFF`. Raro, mas acontece.

---

## 9.3 A pilha

```rust
fn push(&mut self, bus: &mut Bus, v: u16) {
    self.regs.sp = self.regs.sp.wrapping_sub(2);   // decrementa ANTES
    bus.write16(self.regs.sp, v);
}

fn pop(&mut self, bus: &Bus) -> u16 {
    let v = bus.read16(self.regs.sp);
    self.regs.sp = self.regs.sp.wrapping_add(2);   // incrementa DEPOIS
    v
}
```

A pilha do Game Boy **cresce para baixo**: `SP` começa em `0xFFFE` e diminui a
cada `push`.

A ordem importa e é assimétrica:
- `push` decrementa **antes** de escrever.
- `pop` lê **antes** de incrementar.

Isso garante que `SP` sempre aponta para o último valor empilhado, não para o
espaço livre seguinte.

O `write16` já cuida do little-endian (capítulo 6), então o byte alto acaba no
endereço mais alto — exatamente como o exercício 4.5 previu.

---

## 9.4 Decodificar

O `match`. Vamos começar com o punhado de instruções que o nosso programa de
teste usa e crescer no capítulo 10.

```rust
fn executar(&mut self, bus: &mut Bus, opcode: u8) -> u32 {
    match opcode {
        // ---- controle ----
        0x00 => 4,                              // NOP
        0x76 => { self.halted = true; 4 }       // HALT

        // ---- LD r, n8 ----
        0x3E => { self.regs.a = self.fetch8(bus); 8 }
        0x06 => { self.regs.b = self.fetch8(bus); 8 }
        0x0E => { self.regs.c = self.fetch8(bus); 8 }
        // ...

        // ---- LD rr, n16 ----
        0x01 => { let v = self.fetch16(bus); self.regs.set_bc(v); 12 }
        0x21 => { let v = self.fetch16(bus); self.regs.set_hl(v); 12 }
        0x31 => { self.regs.sp = self.fetch16(bus); 12 }

        // ---- INC / DEC ----
        0x3C => { self.regs.a = self.inc8(self.regs.a); 4 }
        0x05 => { self.regs.b = self.dec8(self.regs.b); 4 }
        // ...

        outro => panic!(
            "opcode ${outro:02X} ainda não implementado, em PC=${:04X}",
            self.regs.pc.wrapping_sub(1)
        ),
    }
}
```

Alguns pontos:

**Cada braço devolve os ciclos.** O número no fim do bloco é o valor de retorno
— aquela regra do capítulo 3 sobre a última expressão sem ponto e vírgula. Ter os
ciclos ali, ao lado do código, deixa muito difícil esquecer de atualizá-los.

**`let v = self.fetch16(bus); self.regs.set_bc(v);`** — duas linhas em vez de
`self.regs.set_bc(self.fetch16(bus))`. O motivo é o borrow checker: `fetch16`
precisa de `&mut self` e `set_bc` também; aninhar cria dois empréstimos mutáveis
simultâneos. A variável local encerra o primeiro antes de começar o segundo.
**É o mesmo padrão do DMA no capítulo 6**, e você vai usá-lo dezenas de vezes.

**O `panic!` no fim.** Enquanto a tabela está incompleta, um opcode desconhecido
derruba o programa com o valor e o endereço. Isso é uma *ferramenta*: você roda
um jogo, ele morre com `opcode $AF ainda não implementado, em PC=$0234`, você
implementa o `$AF`. É a lista de tarefas do capítulo 10 se escrevendo sozinha.

> 🦀 **Rust — `outro => panic!(...)`.** Um padrão que é só um nome captura o
> valor numa variável. `outro` aqui vale o opcode que não casou com nada.
>
> Note que precisamos deste braço: sem ele o `match` não é exaustivo, porque nem
> todos os 256 valores de `u8` estão cobertos. **No capítulo 10, quando todos
> estiverem, poderíamos remover — e o compilador passaria a exigir a tabela
> completa.** Manteremos o `panic!` mesmo assim, porque o SM83 tem onze opcodes
> que genuinamente não existem.

---

## 9.5 Os saltos, e a armadilha do capítulo 4

```rust
/// JR e8 — salto relativo. O deslocamento é relativo ao endereço DEPOIS
/// da instrução inteira, o que sai de graça porque fetch8 já avançou o PC.
fn jr(&mut self, bus: &Bus) {
    let e = self.fetch8(bus) as i8;
    self.regs.pc = self.regs.pc.wrapping_add(e as u16);
}
```

**Três linhas que concentram tudo o que o capítulo 4 ensinou.**

1. `fetch8` lê o byte **e avança o PC**. Agora o PC aponta para a instrução
   seguinte — que é exatamente a base do salto relativo. **O problema do
   exercício 1.2 se resolve sozinho** porque escrevemos na ordem natural.

2. `as i8` reinterpreta o byte como número com sinal: `0xFC` vira `-4`.

3. `e as u16` estende o sinal para 16 bits (`-4` vira `0xFFFC`), e
   `wrapping_add` em 16 bits faz exatamente uma subtração de 4.

Se você escrever `self.fetch8(bus) as u16` — sem passar por `i8` — todo salto
para trás vira um salto para frente e o jogo despenca. É o bug que o capítulo 4
te preparou para não cometer.

### Saltos condicionais custam preços diferentes

```rust
/// JR condicional. Devolve o custo: 12 se saltou, 8 se não.
fn jr_se(&mut self, bus: &Bus, condicao: bool) -> u32 {
    if condicao {
        self.jr(bus);
        12
    } else {
        self.regs.pc = self.regs.pc.wrapping_add(1); // pula o operando
        8
    }
}
```

Aqui aparece uma sutileza de **timing**: quando a condição é falsa, a instrução
gasta 8 ciclos; quando é verdadeira, 12. O hardware precisa de um ciclo extra
para recalcular o endereço.

Isso vale para todos os condicionais: `JR cc`, `JP cc`, `CALL cc`, `RET cc`. E
não é detalhe acadêmico — jogos contam ciclos para sincronizar com a tela, e um
laço com a contagem errada dessincroniza.

E repare no ramo falso: ainda assim precisamos avançar o PC, para pular o
operando que não vamos usar. Esquecer isso faz a CPU ler o deslocamento como se
fosse o próximo opcode.

```rust
0x20 => self.jr_se(bus, !self.regs.flag(FLAG_Z)),  // JR NZ
0x28 => self.jr_se(bus,  self.regs.flag(FLAG_Z)),  // JR Z
0x30 => self.jr_se(bus, !self.regs.flag(FLAG_C)),  // JR NC
0x38 => self.jr_se(bus,  self.regs.flag(FLAG_C)),  // JR C
```

Quatro instruções, uma função. É o padrão que vai economizar centenas de linhas
no capítulo 10.

---

## 9.6 Chamadas

```rust
0xCD => {                               // CALL nn
    let destino = self.fetch16(bus);
    self.push(bus, self.regs.pc);       // empilha o ENDEREÇO DE RETORNO
    self.regs.pc = destino;
    24
}
0xC9 => { self.regs.pc = self.pop(bus); 16 }   // RET
```

A ordem no `CALL` é crucial:

1. `fetch16` lê o destino **e avança o PC** — agora o PC aponta para a
   instrução depois do `CALL`.
2. Esse é o endereço de retorno. Empilhe.
3. Só então salte.

Se você empilhar antes de ler o destino, empilha um endereço no meio da
instrução, e o `RET` volta para o meio de um operando.

É a mesma lição do `JR`: **a ordem natural das operações produz o comportamento
correto**, contanto que `fetch` sempre avance o PC.

---

## 9.7 Rastreio

Um campo na struct e três linhas no `step`:

```rust
pub struct Cpu {
    pub regs: Registers,
    pub halted: bool,
    /// Imprime cada instrução executada. Ligue para depurar.
    pub rastrear: bool,
}

// dentro do step, antes do fetch:
if self.rastrear {
    println!("{}  [{:02X}]", self.regs, bus.read(self.regs.pc));
}
```

Isso usa o `Display` do capítulo 7 e é, de longe, **a ferramenta de depuração
mais valiosa do projeto**. No capítulo 20 você vai comparar esse rastro com o de
um emulador conhecidamente correto para achar a primeira instrução que diverge.

---

## 9.8 O momento

```bash
cargo run -- teste.gb --rastrear
```

```
┌─ Cartucho ────────────────────────
│ Título:   TESTE
│ Tipo:     $00 (ROM only)
│ ROM:      32 KiB (2 bancos)
│ RAM:      0 KiB
│ Checksum: $62 ✓
└───────────────────────────────────

A:01 F:Z-HC BC:0013 DE:00D8 HL:014D SP:FFFE PC:0100  [00]
A:01 F:Z-HC BC:0013 DE:00D8 HL:014D SP:FFFE PC:0101  [C3]
A:01 F:Z-HC BC:0013 DE:00D8 HL:014D SP:FFFE PC:0150  [3E]
A:00 F:Z-HC BC:0013 DE:00D8 HL:014D SP:FFFE PC:0152  [06]
A:00 F:Z-HC BC:0313 DE:00D8 HL:014D SP:FFFE PC:0154  [3C]
A:01 F:---C BC:0313 DE:00D8 HL:014D SP:FFFE PC:0155  [05]
A:01 F:-N-C BC:0213 DE:00D8 HL:014D SP:FFFE PC:0156  [20]
A:01 F:-N-C BC:0213 DE:00D8 HL:014D SP:FFFE PC:0154  [3C]
A:02 F:---C BC:0213 DE:00D8 HL:014D SP:FFFE PC:0155  [05]
A:02 F:-N-C BC:0113 DE:00D8 HL:014D SP:FFFE PC:0156  [20]
A:02 F:-N-C BC:0113 DE:00D8 HL:014D SP:FFFE PC:0154  [3C]
A:03 F:---C BC:0113 DE:00D8 HL:014D SP:FFFE PC:0155  [05]
A:03 F:ZN-C BC:0013 DE:00D8 HL:014D SP:FFFE PC:0156  [20]
A:03 F:ZN-C BC:0013 DE:00D8 HL:014D SP:FFFE PC:0158  [76]

┌─ Parou ───────────────────────────
│ A:03 F:ZN-C BC:0013 DE:00D8 HL:014D SP:FFFE PC:0159
│ instruções: 14
│ ciclos:     96
│ halted:     true
└───────────────────────────────────
```

**Pare e leia esse rastro linha por linha.** É o exercício 1.2 acontecendo de
verdade, e cada coisa que o curso ensinou está visível nele:

**O estado pós-boot** (capítulo 7): a primeira linha mostra `A:01 F:Z-HC
BC:0013 ... SP:FFFE PC:0100`, exatamente os valores que digitamos em `pos_boot`.

**O little-endian** (capítulo 4): `PC:0101 [C3]` é o `JP`, e a linha seguinte já
está em `PC:0150`. Os bytes na ROM eram `C3 50 01`, lidos como `0x0150`. Se
estivesse invertido, o salto teria ido para `0x5001`.

**O laço**: `PC` alterna entre `0154` (INC A) e `0156` (JR NZ), e `A` sobe
1 → 2 → 3 enquanto `BC` desce `0313` → `0213` → `0113` → `0013`.

**O salto relativo para trás** (capítulo 4): depois do `JR` em `PC:0156`, a
próxima linha está em `PC:0154`. Voltou 4 bytes — o `0xFC` funcionou.

**A flag Z aparecendo na hora certa** (capítulo 8): olhe a coluna `F`. Nas duas
primeiras voltas o `DEC B` produz `-N-C` — sem Z, porque B ainda não é zero. Na
terceira volta vira `ZN-C`, o `JR NZ` não salta, e o programa cai no `HALT`.

**E a prova viva da pegadinha do capítulo 8:** o `C` está ligado em **todas** as
linhas. Ele veio de `F = 0xB0` do estado pós-boot e nunca mudou, porque nenhuma
instrução deste programa mexe no carry — `INC` e `DEC` **não tocam em C**. Se
você tivesse implementado `inc8` com `set_flags` em vez de `set_flag` individual,
essa coluna estaria mudando e o rastro seria diferente.

> 🔬 **Experimente.** Use o gerador do capítulo 5 para mudar o programa e assista
> ao rastro. Troque `0x06, 0x03` (LD B, 3) por `0x06, 0x0A` e veja o laço rodar
> dez vezes. Troque o `0xFC` do `JR` por `0xFE` e veja um laço infinito — o
> emulador para no limite de um milhão de instruções.

---

## Checkpoint 9

```bash
cargo test
```

```
running 46 tests
..............................................
test result: ok. 46 passed; 0 failed
```

Oito testes novos em `src/cpu/mod.rs`. Dois merecem destaque.

**O programa do capítulo 1, agora executado:**

```rust
#[test]
fn o_programa_do_capitulo_1() {
    // 3E 00  06 03  3C  05  20 FC  76
    let (mut cpu, mut bus) = montar(&[
        0x3E, 0x00, 0x06, 0x03, 0x3C, 0x05, 0x20, 0xFC, 0x76,
    ]);
    rodar(&mut cpu, &mut bus);
    assert_eq!(cpu.regs.a, 3, "o laço deve rodar 3 vezes");
    assert_eq!(cpu.regs.b, 0);
    assert!(cpu.halted);
}
```

**E a ROM de verdade, carregada do disco:**

```rust
#[test]
fn a_rom_de_teste_roda_ate_o_halt() {
    let cart = Cartridge::carregar(Path::new("teste.gb")).unwrap();
    let mut bus = Bus::novo(cart);
    let mut cpu = Cpu::nova();

    let mut ciclos = 0u32;
    for _ in 0..10_000 {
        if cpu.halted { break; }
        ciclos += cpu.step(&mut bus);
        bus.tick(ciclos);
    }

    assert!(cpu.halted, "a ROM deve chegar ao HALT");
    assert_eq!(cpu.regs.a, 3, "o programa conta até 3");
    assert_eq!(cpu.regs.pc, 0x0159, "parou logo depois do HALT em 0x0158");
}
```

Este último é um **teste de integração de verdade**: cartucho, barramento, CPU e
ALU trabalhando juntos, partindo de um arquivo no disco. Se ele passa, a espinha
dorsal do emulador está de pé.

> 🦀 **Rust — o auxiliar `montar`.** Os testes gravam o programa na **WRAM**
> (`0xC000`), não na ROM, porque escrever na ROM não funciona (e é exatamente o
> que o teste `escrever_na_rom_nao_muda_nada` do capítulo 6 garante). É um
> truque útil: qualquer região gravável serve como bancada de testes para a CPU.

> 💀 **Quebre de propósito.** Três mudanças, uma de cada vez, e veja qual teste
> pega:
>
> 1. No `jr`, troque `as i8` por nada: `let e = self.fetch8(bus);` e
>    `.wrapping_add(e as u16)`.
> 2. No `jr_se`, apague o `self.regs.pc = self.regs.pc.wrapping_add(1)` do ramo
>    falso.
> 3. No `CALL`, mova o `push` para antes do `fetch16`.
>
> A primeira faz o laço rodar 256 vezes em vez de 3 (ou pior). A segunda faz a
> CPU tentar executar `0x05` — o deslocamento — como opcode. A terceira faz o
> `RET` voltar para o meio da instrução.
>
> **Os três sintomas são "o programa faz algo absurdo"**, e nenhum aponta para a
> causa. É por isso que os testes existem.

---

## Exercícios

### 9.1 — `JP` condicional

Implemente `JP NZ, nn` (`0xC2`), `JP Z, nn` (`0xCA`), `JP NC, nn` (`0xD2`) e
`JP C, nn` (`0xDA`). Custam 16 ciclos se saltarem, 12 se não.

<details><summary><b>Resposta</b></summary>

```rust
fn jp_se(&mut self, bus: &Bus, condicao: bool) -> u32 {
    let destino = self.fetch16(bus);   // sempre lê, mesmo se não saltar
    if condicao {
        self.regs.pc = destino;
        16
    } else {
        12
    }
}

// e no match:
0xC2 => self.jp_se(bus, !self.regs.flag(FLAG_Z)),
0xCA => self.jp_se(bus,  self.regs.flag(FLAG_Z)),
0xD2 => self.jp_se(bus, !self.regs.flag(FLAG_C)),
0xDA => self.jp_se(bus,  self.regs.flag(FLAG_C)),
```

A diferença em relação ao `jr_se`: aqui o `fetch16` acontece **antes** do `if`,
em ambos os caminhos. Como ele já avança o PC em 2, o ramo falso não precisa
fazer nada — o PC já está no lugar certo.

No `jr_se` a estrutura é diferente porque `jr()` faz o fetch **e** o salto
juntos, então o ramo falso precisa avançar à mão. As duas formas estão certas;
a lição é que **o fetch tem que acontecer nos dois caminhos**, de um jeito ou de
outro.
</details>

### 9.2 — `RET` condicional e o ciclo extra

`RET NZ` (`0xC0`) custa 20 ciclos se retornar e 8 se não. Repare que a diferença
é 12, não 4 como nos outros condicionais. Por quê?

<details><summary><b>Resposta</b></summary>

```rust
fn ret_se(&mut self, bus: &Bus, condicao: bool) -> u32 {
    if condicao {
        self.regs.pc = self.pop(bus);
        20
    } else {
        8
    }
}
```

A diferença de 12 ciclos se decompõe assim: 8 ciclos para **ler os dois bytes da
pilha** (dois acessos à memória, 4 cada) mais 4 para **atualizar o PC**.

O `RET` incondicional custa 16, não 20 — porque não precisa do ciclo de avaliar a
condição. Então:

```
RET      = 16   (pop + salto)
RET cc   =  8   se falso (só avaliar)
RET cc   = 20   se verdadeiro (avaliar + pop + salto)
```

Esse é o tipo de detalhe que parece insignificante e não é. No capítulo 12 você
vai ver que o timer conta em T-cycles, e um erro sistemático de 4 ciclos por
`RET` desalinha a música de um jogo.
</details>

### 9.3 — Por que `HALT` devolve 4?

Quando `self.halted` é verdadeiro, o `step` devolve 4 sem executar nada. Por que
não devolver 0?

<details><summary><b>Resposta</b></summary>

Porque **0 travaria o emulador**.

O laço principal é:

```rust
while ciclos < CICLOS_POR_FRAME {
    let c = cpu.step(&mut bus);
    bus.tick(c);
    ciclos += c;
}
```

Se `step` devolvesse 0 durante o `HALT`, `ciclos` nunca cresceria, o laço nunca
terminaria, e — pior — `bus.tick(0)` não avançaria a PPU nem o timer. A
interrupção que tiraria a CPU do `HALT` nunca chegaria.

**Seria um deadlock perfeito**: a CPU esperando uma interrupção que só pode vir
do tempo passando, e o tempo parado porque a CPU está esperando.

Devolver 4 (um M-cycle) modela o que o hardware faz: a CPU parada continua
consumindo clock, os periféricos continuam correndo, e eventualmente o timer ou
a PPU disparam a interrupção que a acorda. O capítulo 11 completa esse ciclo.
</details>

### 9.4 — Um desmontador

Escreva uma função que, dado o barramento e um endereço, imprima a instrução ali
em forma legível (`LD A, $05`) em vez de bytes. Comece com as que já temos.

<details><summary><b>Resposta</b></summary>

```rust
pub fn desmontar(bus: &Bus, addr: u16) -> (String, u16) {
    let op = bus.read(addr);
    let n8 = bus.read(addr.wrapping_add(1));
    let n16 = bus.read16(addr.wrapping_add(1));
    match op {
        0x00 => ("NOP".into(), 1),
        0x76 => ("HALT".into(), 1),
        0x3E => (format!("LD A, ${n8:02X}"), 2),
        0x06 => (format!("LD B, ${n8:02X}"), 2),
        0x21 => (format!("LD HL, ${n16:04X}"), 3),
        0x3C => ("INC A".into(), 1),
        0x05 => ("DEC B".into(), 1),
        0x18 => (format!("JR {}", n8 as i8), 2),
        0x20 => (format!("JR NZ, {}", n8 as i8), 2),
        0xC3 => (format!("JP ${n16:04X}"), 3),
        0xCD => (format!("CALL ${n16:04X}"), 3),
        0xC9 => ("RET".into(), 1),
        _ => (format!("??? ${op:02X}"), 1),
    }
}
```

Devolve o texto **e o tamanho**, para você poder andar pela memória:

```rust
let mut pc = 0x0150;
for _ in 0..10 {
    let (txt, tam) = desmontar(&bus, pc);
    println!("{pc:04X}: {txt}");
    pc += tam;
}
```
```
0150: LD A, $00
0152: LD B, $03
0154: INC A
0155: DEC B
0156: JR NZ, -4
0158: HALT
```

Trocar `[3E]` por `LD A, $00` no rastreio muda completamente a experiência de
depurar. Vale a hora que custa, e o capítulo 20 usa isso.

O `.into()` converte `&str` em `String`, para que todos os braços do `match`
tenham o mesmo tipo.
</details>

---

**← [Capítulo 8](08-cpu-alu.md) · [Índice](../TUTORIAL.md) · [Capítulo 10: A CPU — o conjunto completo →](10-cpu-conjunto-completo.md)**
