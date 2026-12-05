# Capítulo 11 — Interrupções

> **Neste capítulo:** o mecanismo que faz o hardware interromper a CPU. Sem ele,
> todo jogo de Game Boy trava num laço esperando um aviso que nunca chega.
>
> É um capítulo de **pouquíssimo código e muita sutileza de ordem**. Três
> detalhes de sequenciamento decidem se funciona.

---

## 11.1 O problema

Um jogo precisa saber quando a tela terminou de desenhar. Existem dois jeitos.

**Sondagem** (*polling*): perguntar em laço.

```
espere:
    LDH A, ($44)     ; qual linha a PPU está desenhando?
    CP  144          ; já chegou na área invisível?
    JR  NZ, espere   ; não? pergunta de novo
```

Funciona, e alguns jogos usam. Mas desperdiça a CPU inteira girando, e você não
pode fazer mais nada enquanto espera.

**Interrupção:** o hardware avisa.

```
    EI               ; habilita interrupções
laco_principal:
    ...              ; faça o que quiser
    JR laco_principal

; em 0x0040, o vetor do VBlank:
    ; a CPU desvia pra cá sozinha quando a tela termina
    ...              ; atualize os gráficos
    RETI             ; volte para onde estava
```

A CPU trabalha normalmente; quando o evento acontece, ela **é desviada**, trata,
e volta exatamente de onde parou. É o mesmo conceito de um sinal do sistema
operacional, ou de um manipulador de eventos.

---

## 11.2 As cinco, e as três chaves

O Game Boy tem cinco fontes de interrupção:

| Bit | Nome      | Vetor    | Dispara quando                          |
| --- | --------- | -------- | --------------------------------------- |
| 0   | VBlank    | `0x0040` | A PPU entrou na linha 144               |
| 1   | LCD STAT  | `0x0048` | Eventos da PPU (linha específica, modo) |
| 2   | Timer     | `0x0050` | `TIMA` estourou                          |
| 3   | Serial    | `0x0058` | Transferência do cabo link terminou      |
| 4   | Joypad    | `0x0060` | Um botão foi pressionado                 |

**O bit mais baixo tem a maior prioridade.** Se VBlank e Timer estiverem
pendentes ao mesmo tempo, VBlank é servida primeiro e o Timer continua esperando.

E três coisas precisam ser verdadeiras simultaneamente:

```
   IME               a chave mestra, dentro da CPU
    ×
   IE  (0xFFFF)      quais das cinco estão habilitadas
    ×
   IF  (0xFF0F)      quais estão pendentes agora
    ↓
   desvio
```

- **IME** (*Interrupt Master Enable*) não é um endereço de memória — é um
  biestável interno da CPU. Liga com `EI`, desliga com `DI`.
- **IE** é o jogo dizendo "me interessam estas".
- **IF** é o hardware dizendo "estas aconteceram".

O desvio só ocorre quando `IME && (IE & IF & bit)`.

---

## 11.3 O que acontece no desvio

Cinco passos, nesta ordem:

```rust
fn servir_interrupcao(&mut self, bus: &mut Bus) -> Option<u32> {
    let pedidas = bus.iflag & bus.ie & 0x1F;
    if pedidas == 0 || !self.ime {
        return None;
    }

    // Prioridade: o bit mais baixo ganha.
    let bit = pedidas.trailing_zeros() as u8;
    let mascara = 1u8 << bit;
    let vetor = 0x0040u16 + 0x08 * bit as u16;

    self.ime = false;             // 1. desliga o IME
    bus.iflag &= !mascara;        // 2. limpa o bit pendente
    let pc = self.regs.pc;
    self.push(bus, pc);           // 3. empilha o endereço de retorno
    self.regs.pc = vetor;         // 4. salta para o vetor
    Some(20)                      // 5. custa 20 T-cycles
}
```

Cada linha merece nota:

**`self.ime = false`** — servir uma interrupção **desabilita** as interrupções.
Isso evita que a rotina de tratamento seja interrompida por outra e a pilha
cresça sem controle. É o `RETI` no fim da rotina que religa.

**`bus.iflag &= !mascara`** — limpa **só** o bit que estamos servindo. Os outros
continuam pendentes e serão servidos depois. Zerar o `IF` inteiro é um bug que
faz interrupções desaparecerem.

**`self.push(bus, pc)`** — o endereço de retorno vai para a pilha, igual a um
`CALL`. É por isso que um `SP` errado (a armadilha do capítulo 7) produz caos.

**`0x0040 + 0x08 * bit`** — os vetores são espaçados de 8 bytes. Oito bytes não
dão para nada, então na prática cada vetor contém só um `JP` para a rotina real.

> 🦀 **Rust — `trailing_zeros()`.** Conta os bits zero a partir do menos
> significativo. Para `0b0001_0100`, devolve 2 — que é o índice do bit ligado
> mais baixo.
>
> É exatamente "a interrupção de maior prioridade pendente", em uma chamada, e
> compila para uma única instrução de máquina. A alternativa seria um laço de 0 a
> 4 testando cada bit.

---

## 11.4 O atraso do `EI`

Aqui está a primeira sutileza, e ela é testada pelo Blargg.

**`EI` não liga o IME imediatamente.** Ele liga *depois da próxima instrução*.

```
EI            ; o IME ainda está desligado aqui
NOP           ; e aqui também — esta instrução AINDA executa
              ; agora sim o IME está ligado
```

Por que? Porque o padrão universal de fim de rotina de interrupção é:

```
    EI
    RET
```

Se o `EI` ligasse na hora, uma interrupção poderia disparar **entre** o `EI` e o
`RET`, empilhando mais um endereço antes de o anterior ser desempilhado. Em
código que faz isso com frequência, a pilha cresce até estourar.

O atraso de uma instrução garante que o `RET` sempre execute.

No código, isso vira um campo e uma ordem específica:

```rust
pub struct Cpu {
    pub ime: bool,
    /// EI só liga o IME depois da PRÓXIMA instrução.
    ime_pendente: bool,
    // ...
}

pub fn step(&mut self, bus: &mut Bus) -> u32 {
    // 1. Desviar, usando o IME ATUAL — um EI pendente ainda não conta.
    if let Some(c) = self.servir_interrupcao(bus) {
        self.halted = false;
        return c;
    }

    // 2. Só agora o EI pendente toma efeito: depois da checagem desta
    //    instrução, valendo a partir da próxima.
    if self.ime_pendente {
        self.ime = true;
        self.ime_pendente = false;
    }

    // 3. HALT ...
    // 4. Executar ...
}
```

> ⚠️ **A ordem dos passos 1 e 2 é o capítulo inteiro.**
>
> Se você aplicar o `ime_pendente` **antes** da checagem de interrupção, o `EI`
> passa a valer imediatamente e o atraso desaparece.
>
> Eu escrevi na ordem errada na primeira vez. O teste
> `ei_so_tem_efeito_depois_da_proxima_instrucao` pegou na hora — e sem ele, o
> sintoma seria "o Blargg 02 falha" ou, pior, "alguns jogos travam depois de
> muito tempo".

E o `DI` cancela um `EI` pendente:

```rust
6 => { self.ime = false; self.ime_pendente = false; 4 }   // DI
7 => { self.ime_pendente = true; 4 }                      // EI
```

---

## 11.5 `RETI`

```rust
1 => { self.regs.pc = self.pop(bus); self.ime = true; 16 }   // RETI
```

`RETI` é `RET` + `EI`, numa instrução só — e **sem o atraso**. O IME liga na
hora.

Faz sentido: você está saindo da rotina de tratamento, o `PC` já voltou para o
código interrompido, e não há risco de reentrada imediata.

Toda rotina de interrupção termina em `RETI`. Se você implementar como um `RET`
comum e esquecer de religar o IME, **a primeira interrupção do jogo é também a
última** — e o sintoma é "o jogo roda um pouco e congela".

---

## 11.6 `HALT`: a segunda sutileza

`HALT` para a CPU até chegar uma interrupção. Serve para economizar bateria: um
jogo que terminou o trabalho do quadro dá `HALT` e deixa o processador dormir até
o próximo VBlank.

A sutileza: **qualquer interrupção pendente acorda do `HALT`, mesmo com o IME
desligado** — mas nesse caso a CPU acorda e **não desvia**, continuando na
instrução seguinte.

```rust
// 3. Parado num HALT? Qualquer interrupção PENDENTE acorda, mesmo com
//    o IME desligado — mas acordar gasta um ciclo e não executa nada.
if self.halted {
    if bus.iflag & bus.ie & 0x1F != 0 {
        self.halted = false;
    }
    return 4;
}
```

Isso permite o padrão:

```
    DI            ; sem desvios
    HALT          ; durma até algo acontecer
    ; acordou — e continua daqui, sem ter ido para nenhum vetor
```

Note que o `return 4` acontece **mesmo quando acorda**. Acordar custa um ciclo e
não executa instrução nenhuma; o `step` seguinte é que executa.

> 💀 **Eu errei isto também.** Na primeira versão, o mesmo `step` acordava **e**
> executava a instrução seguinte, o que fazia o `HALT` custar zero ciclos de
> despertar. O teste `halt_acorda_mesmo_com_ime_desligado` pegou pela diferença
> de um no `PC`.
>
> Dois bugs de ordenação neste capítulo, ambos achados por testes, ambos
> invisíveis sem eles. **É o capítulo que mais justifica a disciplina de testar.**

### O bug do `HALT`

Existe um defeito conhecido no hardware: se `HALT` é executado com `IME`
desligado **e** já existe interrupção pendente, a CPU não entra em `HALT` — e a
instrução seguinte é **executada duas vezes**. O `PC` não avança.

É um bug de verdade do chip, e alguns jogos (incluindo títulos comerciais)
dependem dele por acidente.

```rust
// Implementação opcional — só se o Blargg 02 reclamar.
if !self.ime && (bus.iflag & bus.ie & 0x1F) != 0 {
    self.bug_do_halt = true;   // não avança o PC na próxima instrução
} else {
    self.halted = true;
}
```

**Deixe para depois.** Implemente o `HALT` normal, rode o Blargg 02, e só volte
aqui se ele reclamar. É o tipo de precisão que vale perseguir quando o resto está
de pé.

---

## 11.7 Quem gera as interrupções

Até aqui só tratamos. Quem *pede*?

Os periféricos, escrevendo no `IF`. É para isso que o barramento tem:

```rust
#[inline]
pub fn pedir_interrupcao(&mut self, bit: u8) {
    self.iflag |= bit;
}
```

E é por isso que `Timer::step` e `Ppu::step` recebem `&mut u8`:

```rust
pub fn tick(&mut self, ciclos: u32) {
    self.timer.step(ciclos, &mut self.iflag);
    self.ppu.step(ciclos, &mut self.iflag);
    self.apu.step(ciclos);
}
```

Os esqueletos do capítulo 6 já tinham essa assinatura justamente por isso. No
capítulo 12 o timer começa a usar; no 13, a PPU.

**As constantes** ficam em `bus.rs`:

```rust
pub const IRQ_VBLANK: u8 = 0b0000_0001;
pub const IRQ_STAT:   u8 = 0b0000_0010;
pub const IRQ_TIMER:  u8 = 0b0000_0100;
pub const IRQ_SERIAL: u8 = 0b0000_1000;
pub const IRQ_JOYPAD: u8 = 0b0001_0000;
```

Declaradas no capítulo 6, sem uso até agora. Aquele aviso de "nunca usado" que
você vem ignorando desaparece neste capítulo.

---

## Checkpoint 11

```bash
cargo test
```

Sete testes novos. Os três que codificam as sutilezas:

```rust
#[test]
fn ei_so_tem_efeito_depois_da_proxima_instrucao() {
    let (mut cpu, mut bus) = montar(&[0xFB, 0x00, 0x00]); // EI ; NOP ; NOP
    bus.ie = IRQ_VBLANK;
    bus.iflag = IRQ_VBLANK;

    cpu.step(&mut bus);                        // EI
    assert!(!cpu.ime, "o EI ainda não ligou o IME");

    cpu.step(&mut bus);                        // NOP — o IME liga, mas roda
    assert!(cpu.ime);
    assert_eq!(cpu.regs.pc, 0xC002, "o NOP executou");

    cpu.step(&mut bus);                        // agora sim, desvia
    assert_eq!(cpu.regs.pc, 0x0040);
}

#[test]
fn halt_acorda_mesmo_com_ime_desligado() {
    let (mut cpu, mut bus) = montar(&[0x76, 0x3C]); // HALT ; INC A
    cpu.ime = false;
    cpu.step(&mut bus);
    assert!(cpu.halted);

    bus.ie = IRQ_VBLANK;
    bus.iflag = IRQ_VBLANK;
    cpu.step(&mut bus);
    assert!(!cpu.halted, "a interrupção acorda do HALT");
    assert_eq!(cpu.regs.pc, 0xC001, "mas NÃO desvia, porque o IME está off");
}

#[test]
fn interrupcao_respeita_a_prioridade() {
    let (mut cpu, mut bus) = montar(&[0x00]);
    cpu.ime = true;
    bus.ie = 0x1F;
    bus.iflag = IRQ_TIMER | IRQ_VBLANK;        // as duas pendentes
    cpu.step(&mut bus);
    assert_eq!(cpu.regs.pc, 0x0040, "VBlank tem prioridade sobre Timer");
    assert_eq!(bus.iflag, IRQ_TIMER, "a outra continua pendente");
}
```

E, se você tiver as ROMs:

```bash
cargo run -- cpu_instrs/individual/02-interrupts.gb
```
```
02-interrupts


Passed
```

> ⚠️ Se o `02` falhar com `EI` no relatório, confira a ordem dos passos 1 e 2 do
> `step`. Se falhar mencionando `HALT`, provavelmente é o bug do `HALT` da seção
> 11.6.

---

## Exercícios

### 11.1 — Por que `IF` lê com os bits de cima ligados?

No capítulo 6 escrevemos `0xFF0F => self.iflag | 0xE0`. Por quê?

<details><summary><b>Resposta</b></summary>

Porque `IF` só tem 5 bits físicos. Os três de cima não existem e leem 1.

Importa por causa do padrão mais comum de mexer num registrador de bits:

```
LDH A, ($0F)     ; lê o IF
OR  $04          ; liga o bit do timer
LDH ($0F), A     ; escreve de volta
```

Se a leitura devolvesse `0x00` em vez de `0xE0`, a escrita de volta gravaria
zeros onde o hardware tem uns. Num emulador isolado isso não teria efeito — mas o
Blargg **lê** o `IF` e confere o valor exato.

A mesma lógica vale para vários registradores. A regra geral: **bits que não
existem leem 1.** Está na tabela do Pan Docs para cada registrador.
</details>

### 11.2 — O que acontece se o vetor não tiver `RETI`?

Suponha uma rotina de VBlank que termina em `RET` comum em vez de `RETI`.

<details><summary><b>Resposta</b></summary>

O `PC` volta corretamente para onde estava, mas o **IME continua desligado**
(foi zerado ao servir). A partir daí, nenhuma interrupção é servida nunca mais.

Sintoma: **o jogo roda o primeiro quadro e congela.** A tela mostra a primeira
imagem e nada mais se move.

Se você vir isso no seu emulador, suspeite de duas coisas, nesta ordem:
1. `RETI` implementado como `RET` (não religa o IME).
2. `servir_interrupcao` não desligando o IME (a rotina é reentrada infinitamente
   e a pilha estoura — este dá um sintoma diferente, de corrupção).

Nada disso é problema do jogo: jogos de verdade sempre usam `RETI`.
</details>

### 11.3 — Um registro de interrupções

Acrescente um contador por tipo de interrupção e imprima no fim. Para que serve?

<details><summary><b>Resposta</b></summary>

```rust
// na Cpu:
pub contagem_irq: [u32; 5],

// no servir_interrupcao, depois de calcular `bit`:
self.contagem_irq[bit as usize] += 1;
```

E no fim do `main`:

```rust
for (i, (_, vetor, nome)) in VETORES.iter().enumerate() {
    if cpu.contagem_irq[i] > 0 {
        println!("{nome} (${vetor:04X}): {}", cpu.contagem_irq[i]);
    }
}
```

**Para que serve:** é o primeiro diagnóstico quando um jogo trava.

- **VBlank em zero** → a PPU não está pedindo. O jogo está preso no laço de
  espera. Problema no capítulo 13.
- **VBlank contando mas o jogo congelado** → as interrupções chegam mas a rotina
  não volta. Suspeite do `RETI`.
- **Números absurdos** (centenas de milhares) → alguém está pedindo em laço.
  Provavelmente um bit do `IF` não está sendo limpo.

Num quadro normal você deve ver **uma** VBlank a cada 70.224 ciclos. Se o número
for muito diferente disso, você já sabe onde procurar.
</details>

---

**← [Capítulo 10](10-cpu-conjunto-completo.md) · [Índice](../TUTORIAL.md) · [Capítulo 12: O timer →](12-timer.md)**
