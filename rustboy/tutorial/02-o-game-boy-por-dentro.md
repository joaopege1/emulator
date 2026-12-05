# Capítulo 2 — O Game Boy por dentro

> **Neste capítulo:** o mapa do território. Que peças existem dentro de um DMG-01,
> como elas conversam, e quais números você vai ter que decorar sem perceber.
> Ainda sem código — mas este é o capítulo que você vai voltar a consultar a cada
> duas semanas.

---

## 2.1 A máquina

O Game Boy original, lançado em 1989, tem nome de código **DMG-01** — *Dot Matrix
Game*. É esse o aparelho que vamos construir: cinza, sem cor, sem retroiluminação,
quatro pilhas AA, trinta horas de bateria.

Não vamos fazer Game Boy Color (CGB), nem Super Game Boy, nem Game Boy Advance.
Cada um deles é um projeto próprio, e o DMG é de longe o melhor ponto de partida:
é o mais simples, o melhor documentado, e roda a maior parte da biblioteca
clássica. O capítulo 21 fala sobre o caminho para o CGB depois.

A ficha técnica inteira cabe em oito linhas:

```
CPU          Sharp SM83 @ 4.194304 MHz   (parente do Intel 8080 e do Z80)
RAM          8 KiB de trabalho (WRAM) + 127 bytes rápidos (HRAM)
Vídeo        8 KiB de VRAM, 160×144 pixels, 4 tons de cinza
Sprites      40 no total, 10 por linha
Som          4 canais (2 ondas quadradas, 1 onda arbitrária, 1 ruído)
Cartucho     até 8 MiB de ROM e 128 KiB de RAM, via chip de banking (MBC)
Endereços    16 bits → 65.536 posições no total
Tela         2,6 polegadas, verde-acinzentada, ~59,73 quadros por segundo
```

Para comparar: o computador em que você está lendo isto tem, por baixo, algo
entre 100 mil e 1 milhão de vezes mais memória. O Game Boy inteiro — código,
gráficos, som, estado — cabia em menos espaço do que este arquivo de texto ocupa.

---

## 2.2 O diagrama

Tudo no Game Boy se comunica por um único **barramento** (*bus*) de 16 bits de
endereço e 8 bits de dado. Um fio só, compartilhado por todo mundo:

```
                        ┌──────────────────────┐
                        │      CPU SM83        │
                        │   4.194304 MHz       │
                        │                      │
                        │  A F   B C   D E     │
                        │  H L   SP    PC      │
                        └──────────┬───────────┘
                                   │
   ┌───────────────────────────────┴────────────────────────────────┐
   │              BARRAMENTO  (16 bits de endereço, 8 de dado)       │
   └─┬──────────┬──────────┬──────────┬──────────┬──────────┬────────┘
     │          │          │          │          │          │
 ┌───┴────┐ ┌───┴────┐ ┌───┴────┐ ┌───┴────┐ ┌───┴────┐ ┌───┴────┐
 │CARTUCHO│ │  VRAM  │ │  WRAM  │ │  OAM   │ │  I/O   │ │  HRAM  │
 │        │ │ 8 KiB  │ │ 8 KiB  │ │160 byt.│ │        │ │127 byt.│
 │ ROM +  │ │        │ │        │ │        │ │ PPU    │ │        │
 │ RAM +  │ │ tiles  │ │ estado │ │sprites │ │ APU    │ │ pilha  │
 │ MBC    │ │ mapas  │ │do jogo │ │        │ │ timer  │ │ rápida │
 └────────┘ └───┬────┘ └────────┘ └───┬────┘ │ joypad │ └────────┘
                │                     │      │ IE/IF  │
                └──────────┬──────────┘      └────┬───┘
                           │                      │
                      ┌────┴─────┐          ┌─────┴────┐
                      │   PPU    │          │  TIMER   │
                      │  vídeo   │          │  APU     │
                      └────┬─────┘          │  JOYPAD  │
                           │                └──────────┘
                      ┌────┴─────┐
                      │   TELA   │
                      │ 160×144  │
                      └──────────┘
```

A observação mais importante desse diagrama: **a CPU não tem acesso especial a
nada.** Ela não tem um canal privado com a tela nem um comando "desenhe um
sprite". Tudo o que ela faz é **ler e escrever bytes em endereços**. Escrever
`0xE4` no endereço `0xFF47` muda a paleta de cores; escrever `0x91` em `0xFF40`
liga a tela. Do ponto de vista da CPU, essas escritas são idênticas a guardar um
número na RAM.

Isso se chama **I/O mapeado em memória**, e é a razão pela qual o capítulo 6 — o
barramento — é tão central. O barramento é quem olha o endereço e decide se
aquilo era RAM, vídeo, som ou nada.

---

## 2.3 A CPU: Sharp SM83

O processador do Game Boy é um chip customizado da Sharp, frequentemente chamado
de "LR35902" (que na verdade é o nome do chip inteiro, incluindo periféricos).

Ele é frequentemente descrito como "um Z80" ou "um 8080". Nenhum dos dois é
verdade, e a diferença vai te morder se você consultar documentação errada:

| Recurso                       | Intel 8080 | Zilog Z80 | **Sharp SM83** |
| ----------------------------- | ---------- | --------- | -------------- |
| Registradores A,B,C,D,E,H,L   | sim        | sim       | **sim**        |
| Registradores IX, IY          | não        | sim       | **não**        |
| Conjunto alternativo (A', B'…) | não       | sim       | **não**        |
| Flags de paridade e overflow  | sim        | sim       | **não** (só Z, N, H, C) |
| Instruções de bloco (LDIR)    | não        | sim       | **não**        |
| `LD (nn), SP`                 | não        | não       | **sim**        |
| `LDH A, (n)` — acesso rápido a I/O | não   | não       | **sim**        |
| `LD (HL+), A` — carga com auto-incremento | não | não  | **sim**        |
| `STOP`, `SWAP`                | não        | não       | **sim**        |

> ⚠️ **Armadilha:** se você pesquisar "Z80 instruction set" e implementar a
> partir daquela tabela, vai errar. Flags diferentes, instruções que não existem,
> instruções que existem só aqui. **Use documentação de Game Boy**, não de Z80. O
> capítulo 20 lista as fontes confiáveis.

### Os registradores

Um registrador é uma gaveta de memória *dentro* do processador. É muito mais
rápida que a RAM — e, no Game Boy, "muito mais rápida" significa que usar um
registrador é de graça, enquanto ler da memória custa 4 ciclos.

O SM83 tem oito de 8 bits, que também funcionam como quatro de 16 bits:

```
   8 bits   8 bits        16 bits
  ┌──────┬──────┐
  │  A   │  F   │   →      AF        A = acumulador; F = flags
  ├──────┼──────┤
  │  B   │  C   │   →      BC        uso geral / contador
  ├──────┼──────┤
  │  D   │  E   │   →      DE        uso geral / ponteiro de origem
  ├──────┼──────┤
  │  H   │  L   │   →      HL        "High/Low" — o ponteiro principal
  └──────┴──────┘
  ┌─────────────┐
  │     SP      │            stack pointer — topo da pilha
  ├─────────────┤
  │     PC      │            program counter — próxima instrução
  └─────────────┘
```

O que cada um significa na prática:

**A — acumulador.** Quase toda operação aritmética é `A = A alguma-coisa X`.
Não existe "some B em C"; existe "some X em A". Se você quer somar B e C, carrega
B em A, soma C, guarda o resultado. Isso parece limitado — e é — mas economiza
bits no opcode, porque o destino é sempre implícito.

**F — flags.** Não é um registrador de dados: é um conjunto de quatro bits que a
ALU liga e desliga para descrever o último resultado. Detalhado na próxima seção.

**B, C, D, E** — uso geral. Por convenção, B costuma ser contador de laço e DE
ponteiro de origem em cópias, mas o hardware não impõe nada.

**H, L — o ponteiro.** Juntos formam um endereço de 16 bits, e existe uma
notação especial: `(HL)` significa "o byte que está no endereço que HL aponta".
Metade das instruções do SM83 aceita `(HL)` no lugar de um registrador. É assim
que o Game Boy acessa memória sem ter modos de endereçamento complicados.

**SP — stack pointer.** Aponta para o topo da pilha. Começa em `0xFFFE` (o topo
da HRAM) e **cresce para baixo**: empilhar subtrai 2, desempilhar soma 2. É onde
ficam os endereços de retorno das chamadas de função.

**PC — program counter.** O endereço da próxima instrução. Começa em `0x0100`.
Cada instrução executada o avança; saltos o alteram diretamente. Se você tivesse
que escolher um único registrador para chamar de "o programa", seria este.

### As flags

O registrador F usa só os **quatro bits de cima**:

```
  bit:   7     6     5     4     3    2    1    0
       ┌─────┬─────┬─────┬─────┬────┬────┬────┬────┐
       │  Z  │  N  │  H  │  C  │ 0  │ 0  │ 0  │ 0  │
       └──┬──┴──┬──┴──┬──┴──┬──┴────┴────┴────┴────┘
          │     │     │     └── Carry:      "vai-um" saiu do bit 7
          │     │     └──────── Half-carry: "vai-um" saiu do bit 3
          │     └────────────── Negative:   a última operação foi subtração
          └──────────────────── Zero:       o resultado deu zero
```

**Z (zero)** é a mais usada de longe. Toda comparação no Game Boy é uma subtração
que joga o resultado fora e só olha as flags: `CP B` faz `A − B`, descarta, e
liga Z se deram iguais. Depois um `JR Z` ou `JR NZ` decide o caminho. É assim que
se faz `if` em assembly.

**C (carry)** é o nono bit que não coube. `255 + 1` em 8 bits dá 0 com carry
ligado — o "1" que sobrou. Usado para aritmética de 16 bits em duas etapas e para
comparações de "maior que".

**N (negative)** e **H (half-carry)** existem por um motivo só: a instrução
`DAA`, que corrige o resultado de somas em decimal codificado em binário. Nenhuma
outra instrução lê essas duas flags. Você vai implementá-las com cuidado, elas
vão ser testadas pelo Blargg, e depois vão viver em paz sem ninguém olhar.

> ⚠️ **Armadilha, e ela é famosa:** os quatro bits de baixo de F são **sempre
> zero**, fisicamente. Não existem no chip. Se um programa escreve `0xFF` em F —
> o que dá para fazer com `POP AF` — e depois lê F de volta, tem que vir `0xF0`.
> Isso é testado pelo Blargg e derruba quase todo mundo na primeira tentativa.
> Vamos resolver no capítulo 7, com uma linha.

---

## 2.4 O mapa de memória

A CPU tem 16 bits de endereço, o que dá 65.536 posições — `0x0000` a `0xFFFF`.
Essas posições estão divididas assim:

```
0xFFFF  ┌────────────────────────────┐
        │ IE — registrador de        │  1 byte
0xFFFF  │      habilitação de IRQ    │
0xFFFE  ├────────────────────────────┤
        │ HRAM                       │  127 bytes — RAM rápida, dentro do chip
0xFF80  ├────────────────────────────┤
        │ (não usado)                │
0xFF4C  ├────────────────────────────┤
        │ REGISTRADORES DE I/O       │  PPU, APU, timer, joypad, serial
0xFF00  ├────────────────────────────┤
        │ (proibido)                 │  lê 0xFF, escrita ignorada
0xFEA0  ├────────────────────────────┤
        │ OAM — atributos de sprites │  160 bytes = 40 sprites × 4 bytes
0xFE00  ├────────────────────────────┤
        │ ECHO RAM                   │  espelho de C000–DDFF (esquisitice do HW)
0xE000  ├────────────────────────────┤
        │ WRAM — RAM de trabalho     │  8 KiB — o estado do jogo mora aqui
0xC000  ├────────────────────────────┤
        │ RAM EXTERNA (do cartucho)  │  0 a 128 KiB, com bateria = save
0xA000  ├────────────────────────────┤
        │ VRAM — memória de vídeo    │  8 KiB — tiles e mapas
0x8000  ├────────────────────────────┤
        │ ROM — banco chaveável      │  16 KiB — troca via MBC
0x4000  ├────────────────────────────┤
        │ ROM — banco 0 (fixo)       │  16 KiB — sempre o começo do cartucho
0x0000  └────────────────────────────┘
```

Vale a pena olhar demoradamente para esse mapa. Ele explica várias decisões de
design do Game Boy:

**Metade do espaço é cartucho.** `0x0000`–`0x7FFF` são 32 KiB de ROM. Mas
cartuchos de Pokémon têm 1 MiB. Como? Os primeiros 16 KiB são fixos (o banco 0,
que sempre tem o código de arranque), e os 16 KiB seguintes são uma **janela**
que o jogo move: ele escreve num endereço especial e a janela passa a mostrar
outro pedaço do cartucho. Esse é o trabalho do **MBC**, capítulo 17.

**A ECHO RAM é um acidente de fábrica.** Os endereços `0xE000`–`0xFDFF` são um
espelho de `0xC000`–`0xDDFF`: escrever num lê no outro. Ninguém projetou isso de
propósito; é consequência de economizar um fio na decodificação de endereços — o
bit 13 simplesmente não é checado nessa faixa. A Nintendo dizia aos
desenvolvedores para não usar. Alguns jogos usaram. Seu emulador precisa suportar,
e custa uma linha.

**A HRAM é rápida e tem uma instrução só dela.** Esses 127 bytes ficam dentro do
próprio chip da CPU, e existe uma instrução (`LDH`) que acessa a faixa `0xFF00`–
`0xFFFF` com um byte de endereço em vez de dois — mais curta e mais rápida. Jogos
guardam ali as variáveis mais quentes e as rotinas que precisam rodar durante o
DMA. A pilha também começa aqui.

**`0xFF00`–`0xFF7F` não é memória.** São os registradores dos periféricos. Ler
`0xFF44` não lê um byte guardado; pergunta à PPU em que linha ela está. Escrever
`0xFF47` não guarda um byte; reconfigura a paleta. Essa faixa é onde o jogo
"conversa" com o hardware, e é por isso que o barramento não pode ser um vetor
simples de 65.536 bytes.

> 🔬 **Preveja:** um jogo escreve `0x42` no endereço `0xC000`. Depois lê o
> endereço `0xE000`. O que vem?
>
> <details><summary>Resposta</summary>
>
> `0x42`. São o mesmo byte físico, por causa da ECHO RAM. Se o seu emulador
> devolver `0x00` aqui, o checkpoint do capítulo 6 falha.
> </details>

---

## 2.5 A PPU: como a imagem existe

**PPU** é *Picture Processing Unit*. Ela é o componente mais complicado do Game
Boy e o que dá mais trabalho no emulador — os capítulos 13, 14 e 15 são dela.

A ideia central: **o Game Boy não tem memória de quadro.**

Isso merece ser dito de novo, porque é contraintuitivo para quem cresceu com
computadores modernos. Não existe, em lugar nenhum, um vetor de 160×144 pixels
que o jogo preenche. Não haveria RAM para isso — 160×144 pixels a 2 bits cada
seriam 5.760 bytes, quase toda a VRAM, só para uma cópia.

Em vez disso, a imagem é **descrita** e montada na hora, linha por linha, enquanto
o feixe varre a tela. A VRAM guarda a descrição:

### Tiles: os blocos de montar

Toda imagem no Game Boy é feita de quadradinhos de 8×8 pixels chamados **tiles**.
Cada pixel tem 2 bits — quatro valores possíveis, que a paleta traduz em quatro
tons de cinza.

Um tile ocupa 16 bytes: 2 bytes por linha, 8 linhas. E os 2 bits de cada pixel
**não ficam juntos** — ficam em bytes separados, um plano de bits para o bit de
baixo e outro para o de cima:

```
byte 0 (plano baixo):  0 0 1 1 1 1 0 0
byte 1 (plano alto):   0 1 1 1 1 1 1 0
                       │ │ │ │ │ │ │ │
cor de cada pixel:     0 2 3 3 3 3 2 0
                       ↑ ↑ ↑
                       │ │ └── baixo=1, alto=1 → cor 3
                       │ └──── baixo=0, alto=1 → cor 2
                       └────── baixo=0, alto=0 → cor 0
```

Essa organização em *bitplanes* é padrão em hardware da época, porque permite ao
circuito ler os dois bits em paralelo. Para nós, significa uma linha de código
que você vai escrever no capítulo 13 e que causa confusão universal na primeira
vez.

### Mapas: onde os blocos vão

A VRAM guarda até 384 tiles e dois **mapas** de 32×32. Cada posição do mapa
guarda um byte: o número do tile que vai ali.

32×32 tiles = 256×256 pixels. A tela mostra só 160×144 dessa área — uma janelinha
que os registradores `SCX`/`SCY` movem. **É assim que rolagem funciona no Game
Boy**: o jogo não move nada, só muda dois números, e o hardware passa a ler o
mapa a partir de outro ponto.

### As três camadas

| Camada         | O que é                                            | Capítulo |
| -------------- | -------------------------------------------------- | -------- |
| **Fundo** (BG) | O mapa de 256×256 com rolagem                      | 14       |
| **Janela**     | Um segundo mapa, fixo, que cobre o fundo — usado para HUD, caixa de diálogo, placar | 15 |
| **Sprites**    | Até 40 tiles que se movem livremente, posição em pixel | 15    |

### O ritmo da tela

A PPU percorre 154 linhas, e cada linha leva exatos 456 T-cycles:

```
linha 0   ┐
   …      │  144 linhas visíveis — a PPU desenha
linha 143 ┘
linha 144 ┐
   …      │  10 linhas de VBlank — nada é desenhado
linha 153 ┘

154 linhas × 456 T-cycles = 70.224 T-cycles por quadro
4.194.304 ÷ 70.224 = 59,7275 quadros por segundo
```

Dentro de uma linha visível, a PPU passa por três modos:

```
│← modo 2 →│←──── modo 3 ────→│←──── modo 0 ────→│
│  80 T    │    172–289 T     │    87–204 T      │   = 456 T
│  busca   │     desenha      │     HBlank       │
│  sprites │     pixels       │    (descanso)    │
```

E as 10 linhas finais são o **modo 1, VBlank** — 4.560 T-cycles em que a PPU não
toca na VRAM.

**O VBlank é o momento mais importante do Game Boy**, e vale entender por quê.
Durante o modo 3 a PPU está lendo a VRAM intensamente, e o barramento é um só —
se a CPU tentar escrever na VRAM nessa hora, a escrita é ignorada. Ou seja: o
jogo só pode atualizar os gráficos durante o VBlank. Por isso todo jogo de Game
Boy tem a mesma estrutura:

```
para sempre:
    calcule a lógica do jogo (física, IA, entrada)
    espere o VBlank
    despeje os gráficos novos na VRAM o mais rápido possível
```

Aqueles 4.560 ciclos são o orçamento de tudo que aparece na tela. É por isso que
jogos de Game Boy têm tanta coisa acontecendo em tão pouco: o VBlank é curto e
caríssimo.

---

## 2.6 Os outros periféricos

### O timer

Quatro registradores que contam tempo e avisam a CPU periodicamente:

| Endereço | Nome   | O que faz                                                    |
| -------- | ------ | ------------------------------------------------------------ |
| `0xFF04` | `DIV`  | Conta sempre, a 16.384 Hz. Escrever qualquer coisa **zera**.  |
| `0xFF05` | `TIMA` | Conta na frequência escolhida. Ao estourar, dispara interrupção. |
| `0xFF06` | `TMA`  | O valor que `TIMA` assume depois de estourar                  |
| `0xFF07` | `TAC`  | Liga/desliga e escolhe a frequência                           |

O par `TIMA`/`TMA` é o que permite uma interrupção em qualquer frequência: se
`TMA` for 0, `TIMA` conta 256 passos por interrupção; se for 192, conta 64. Jogos
usam isso para música e para efeitos que precisam de ritmo próprio.

O `DIV` tem um uso secundário charmoso: como ele conta livremente e ninguém sabe
em que ponto está, jogos o usam como **gerador de números aleatórios**. O bloco
que cai no Tetris pode literalmente depender de quantos ciclos se passaram desde
que você ligou o aparelho.

### As interrupções

Uma interrupção é o hardware batendo no ombro da CPU: *"pare o que está fazendo,
isto aqui é mais urgente"*. A CPU guarda onde estava, desvia para um endereço
fixo, executa a rotina de tratamento, e volta.

O Game Boy tem cinco, em ordem de prioridade:

| Bit | Nome      | Vetor    | Quando dispara                          |
| --- | --------- | -------- | --------------------------------------- |
| 0   | VBlank    | `0x0040` | A PPU entrou na linha 144               |
| 1   | LCD STAT  | `0x0048` | Eventos da PPU (linha específica, mudança de modo) |
| 2   | Timer     | `0x0050` | `TIMA` estourou                          |
| 3   | Serial    | `0x0058` | Transferência do cabo link terminou      |
| 4   | Joypad    | `0x0060` | Um botão foi pressionado                 |

Três coisas controlam se uma interrupção acontece:

- **IME** — uma chave mestra interna da CPU. `DI` desliga, `EI` liga.
- **IE** (`0xFFFF`) — quais das cinco estão habilitadas.
- **IF** (`0xFF0F`) — quais estão pendentes agora.

A interrupção dispara quando `IME` está ligada **e** o bit está em `IE` **e** o
bit está em `IF`. Capítulo 11.

### O joypad

Um único registrador, `0xFF00`, e ele é mais esquisito do que você espera: oito
botões não cabem em oito bits porque quatro bits são usados para *selecionar*
qual grupo você quer ler.

```
bit 5 = 0  →  os bits 0–3 passam a mostrar Start / Select / B / A
bit 4 = 0  →  os bits 0–3 passam a mostrar Baixo / Cima / Esquerda / Direita
```

E o detalhe que pega todo mundo: **0 significa pressionado**. Lógica invertida,
porque o circuito é um botão que aterra um fio com resistor de *pull-up*.
Capítulo 16.

### A APU

Quatro canais, cada um com timbre próprio:

| Canal | Tipo                    | Usado para                          |
| ----- | ----------------------- | ----------------------------------- |
| 1     | Onda quadrada + sweep   | Melodia principal, efeitos que deslizam |
| 2     | Onda quadrada           | Segunda voz, harmonia                |
| 3     | Onda arbitrária (32 amostras de 4 bits) | Baixo, timbres estranhos |
| 4     | Ruído (LFSR)            | Percussão, explosões                 |

Nenhum deles toca samples. Tudo é gerado por circuito, e a "música" é o jogo
reescrevendo registradores de frequência dezenas de vezes por segundo. Capítulo 18.

---

## 2.7 A sequência de arranque

Quando você liga um Game Boy de verdade, acontece isto:

1. A CPU começa em `0x0000`, executando uma **boot ROM** de 256 bytes gravada
   dentro do próprio chip.
2. A boot ROM desliza o logotipo da Nintendo de cima para baixo e toca aquele
   "pling".
3. Ela **compara** o logotipo desenhado com uma cópia gravada no cartucho. Se não
   baterem, ela trava de propósito, para sempre.
4. Ela confere o checksum do cabeçalho do cartucho. Se não bater, trava também.
5. Se tudo passou, ela se desliga do mapa de memória (escrevendo em `0xFF50`) e
   salta para `0x0100` — o começo do jogo.

Os passos 3 e 4 eram proteção legal, não técnica: para um cartucho funcionar, ele
precisava conter o logotipo da Nintendo, e reproduzir o logotipo sem licença era
violação de marca registrada. Engenhoso.

**Neste curso vamos pular a boot ROM.** Em vez de executá-la, começamos com os
registradores já nos valores em que ela os deixa:

```
A = 0x01    F = 0xB0    (Z ligada, N desligada, H e C ligadas)
B = 0x00    C = 0x13
D = 0x00    E = 0xD8
H = 0x01    L = 0x4D
SP = 0xFFFE
PC = 0x0100
```

Por que pular? Porque a boot ROM é software protegido por direitos autorais, e
porque não é necessária: esses dez números dão exatamente o mesmo estado. Você
perde a animação do logotipo — que dá para acrescentar depois, se quiser, e o
capítulo 21 explica como.

> 💀 **Quebre de propósito (guarde para o capítulo 10):** troque `SP = 0xFFFE`
> por `SP = 0x0000`. O jogo carrega, roda algumas instruções, e no primeiro
> `CALL` grava o endereço de retorno em `0xFFFE`–`0xFFFF`... que é o registrador
> IE. Interrupções aleatórias passam a disparar. O sintoma não tem relação
> aparente com a causa — e é assim que a maioria dos bugs de emulador se
> apresenta.

---

## 2.8 Os números para decorar

Você não precisa memorizar agora — vai decorar por repetição. Mas volte aqui
quando precisar.

```
CLOCK
  4.194.304 Hz          clock principal (T-cycles por segundo)
  4 T-cycles            = 1 M-cycle (um acesso à memória)
  456 T-cycles          uma linha de tela
  70.224 T-cycles       um quadro (154 linhas)
  59,7275 Hz            quadros por segundo

TELA
  160 × 144             pixels visíveis
  256 × 256             tamanho do mapa de fundo
  8 × 8                 tamanho de um tile
  16 bytes              tamanho de um tile na VRAM
  4                     tons de cinza
  40                    sprites no total
  10                    sprites por linha (o 11º some)

MEMÓRIA
  0x0100                onde o jogo começa
  0xFFFE                onde a pilha começa
  0x8000                começo da VRAM
  0xC000                começo da WRAM
  0xFE00                começo da OAM
  0xFF00                começo dos registradores de I/O
  0xFFFF                registrador IE

CABEÇALHO DO CARTUCHO
  0x0104–0x0133         logotipo da Nintendo
  0x0134–0x0143         título
  0x0147                tipo de cartucho (qual MBC)
  0x0148                tamanho da ROM
  0x0149                tamanho da RAM
  0x014D                checksum do cabeçalho
```

---

## 2.9 O que vem primeiro, e por quê

Agora que você viu todas as peças, a ordem do curso deve fazer mais sentido:

```
   cartucho  →  os bytes têm que vir de algum lugar
      ↓
   barramento →  a CPU precisa de um jeito de ler e escrever
      ↓
   CPU       →  o coração; testável isoladamente via porta serial
      ↓
   interrupções + timer  →  sem isso o jogo trava esperando um aviso
      ↓
   PPU       →  pixels; a recompensa
      ↓
   joypad, MBC, APU, timing  →  o console completo
```

Cada seta é uma dependência real: você **não consegue** testar a CPU sem
barramento, e não adianta fazer PPU antes de a CPU estar correta, porque uma
instrução com bug corrompe a VRAM e você vai culpar a PPU.

---

## Checkpoint 2

De novo, sem código. Responda de cabeça:

1. Por que o Game Boy não tem uma memória de quadro (framebuffer)?
2. O que significa `(HL)` e por que existe?
3. Quantos bytes ocupa um tile, e por que os 2 bits de um pixel ficam em bytes
   separados?
4. O que é ECHO RAM e de onde ela veio?
5. Por que um jogo só atualiza os gráficos durante o VBlank?
6. Quais três condições precisam ser verdadeiras para uma interrupção disparar?
7. No joypad, o que significa um bit valendo 0?

<details>
<summary><b>Respostas</b></summary>

1. Não havia RAM suficiente. 160×144 a 2 bits = 5.760 bytes, e a VRAM inteira tem
   8.192. A imagem é descrita (tiles + mapas) e montada linha a linha na varredura.
2. "O byte de memória no endereço que o par HL contém." Existe porque o SM83 não
   tem modos de endereçamento ricos; `(HL)` ocupa o lugar de um registrador na
   codificação `01 ddd sss` (o valor `110`) e dá acesso à memória de graça em
   metade das instruções.
3. 16 bytes — 8 linhas × 2 bytes. Os bits ficam em planos separados porque o
   circuito lê os dois bytes em paralelo e monta o pixel na saída.
4. `0xE000`–`0xFDFF` espelhando `0xC000`–`0xDDFF`. Veio de economia: o bit 13 do
   endereço não é decodificado naquela faixa.
5. Porque durante o modo 3 a PPU está usando o barramento da VRAM e escritas da
   CPU são ignoradas. O VBlank é a única janela segura — 4.560 ciclos.
6. `IME` ligada, o bit habilitado em `IE` (`0xFFFF`), e o bit pendente em `IF`
   (`0xFF0F`).
7. Pressionado. A lógica é invertida por causa do pull-up no circuito.
</details>

---

**← [Capítulo 1](01-o-que-e-emular.md) · [Índice](../TUTORIAL.md) · [Capítulo 3: Rust e o projeto →](03-rust-e-o-projeto.md)**
