# Capítulo 1 — O que é emular

> **Neste capítulo:** nenhuma linha de Rust. Vamos entender o que é um emulador,
> por que ele é possível, e decodificar instruções de Game Boy com lápis e papel.
> No fim você vai ter executado um programa de Game Boy com a própria cabeça — o
> que é, literalmente, ser um emulador.

---

## 1.1 A pergunta

Você tem um arquivo chamado `tetris.gb`. São 32.768 bytes. Em 1989 esses mesmos
bytes estavam gravados num chip de plástico cinza que você enfiava na parte de
cima de um aparelho.

Pergunta: **o que exatamente precisa acontecer para esses bytes virarem um jogo
na tela do seu computador?**

A resposta honesta é surpreendentemente simples, e é o assunto deste capítulo.

---

## 1.2 Primeiro: o que é um programa?

Esqueça o Game Boy por um minuto. Vamos falar de qualquer computador.

Um processador — qualquer processador, de 1975 ou de hoje — faz uma coisa só, em
laço, para sempre:

1. Lê um número da memória.
2. Olha para esse número e decide o que ele manda fazer.
3. Faz.
4. Volta ao passo 1.

É isso. Não tem mais nada. O número lido no passo 1 se chama **opcode** (código
de operação), e a tabela que diz o que cada número significa é o **conjunto de
instruções** daquele processador.

Um programa, então, não é texto. É uma sequência de números que, lidos nessa
ordem por esse processador específico, produzem um comportamento.

### Um programa de Game Boy de verdade

Olhe estes seis bytes, em hexadecimal:

```
3E 05 06 03 80 76
```

Para o processador do Game Boy — que se chama **SM83** — esses seis números
significam, exatamente:

| Bytes   | Significa                                    |
| ------- | -------------------------------------------- |
| `3E 05` | Coloque o valor 5 no registrador A           |
| `06 03` | Coloque o valor 3 no registrador B           |
| `80`    | Some B em A (A vira 8)                       |
| `76`    | Pare                                          |

E é isso o que acontece. Não tem interpretação, não tem ambiguidade, não tem
camada escondida. `0x3E` *é* "carregue o próximo byte em A", da mesma forma que
o número 65 *é* a letra A em ASCII: porque alguém decidiu em 1989 e gravou em
silício.

> 🔬 **Experimente (com a cabeça):** o que acontece se o processador começar a
> ler a partir do **segundo** byte, `05 06 03 80 76`? Ele não sabe que está no
> meio de uma instrução. Ele vai ler `05` como opcode — que no SM83 é
> "decremente B" — e tudo desanda a partir daí. Isso não é um bug teórico: é
> exatamente o que acontece quando o seu emulador calcula mal o tamanho de uma
> instrução. Guarde esse sintoma.

---

## 1.3 A ideia central, em oito linhas

Se um processador é um laço que lê números e age, então **emular um processador é
escrever esse laço**.

Em pseudocódigo, um emulador completo de CPU é isto:

```
pc = 0x0100                      // por onde começar
para sempre:
    opcode = memoria[pc]         // 1. ler
    pc = pc + 1
    escolha opcode:              // 2. decidir
        0x3E: A = memoria[pc]; pc = pc + 1      // 3. fazer
        0x06: B = memoria[pc]; pc = pc + 1
        0x80: A = A + B
        0x76: parar
        ...
```

**Esse é o emulador.** Tudo o que vem nos próximos vinte capítulos é detalhe,
volume e fidelidade — mas a ideia não fica mais complicada do que isso.

É importante você sentir o peso dessa frase, porque emulação tem uma reputação
de magia negra que ela não merece. Não existe truque. Existe um `switch` grande,
escrito com cuidado.

> 🦀 **Rust:** aquele `escolha` do pseudocódigo se chama `match` em Rust, e é a
> construção mais importante do projeto inteiro. A diferença para o `switch` do C
> é que o compilador de Rust **exige** que você trate todos os casos possíveis —
> num decodificador de 256 opcodes, isso deixa de ser burocracia e vira uma rede
> de segurança. Veremos no capítulo 9.

---

## 1.4 Por que isso funciona

Um pensamento que incomoda muita gente no começo: *como pode um programa escrito
para um chip de 4 MHz de 1989 rodar dentro de um programa num chip de 3 GHz de
hoje, se são chips completamente diferentes?*

Porque o programa nunca falou com o chip. **O programa fala com um contrato.**

O contrato do Game Boy diz coisas como:

- "O byte `0x80` soma B em A."
- "Escrever no endereço `0xFF47` muda a paleta de cores."
- "O endereço `0xFF44` contém o número da linha que a tela está desenhando agora."

O cartucho não sabe nem se importa se do outro lado desse contrato tem silício da
Sharp ou um `match` em Rust. Ele escreve `0x80` e espera que A vire A+B. Se o seu
programa honra o contrato, o cartucho não tem como perceber a diferença.

É a mesma razão pela qual você consegue trocar o motor de um carro e o volante
continua funcionando: o volante fala com um contrato ("girar para a direita vira
as rodas para a direita"), não com o motor.

**Emular é implementar o contrato de uma máquina usando outra máquina.** Só isso.

---

## 1.5 Emular, simular, e por que a diferença importa

As duas palavras são usadas como sinônimo na conversa do dia a dia, mas aqui a
distinção é útil:

**Simular** é reproduzir o *comportamento observável*. Um simulador de voo faz
você sentir que está voando. Ele não tem asas, não tem ar, não calcula a pressão
em cada centímetro da fuselagem. Ele produz a experiência.

**Emular** é reproduzir o *mecanismo*, de modo que software feito para o original
funcione sem modificação. Não basta Tetris parecer Tetris: os bytes originais,
intocados, têm que rodar.

A diferença aparece no primeiro jogo que faz algo esperto. Imagine que você
"simulou" o Tetris entendendo o que ele faz e reimplementando em Rust. Beleza.
Agora carregue Dr. Mario: não funciona, porque você não fez um Game Boy, fez um
Tetris. Já um emulador que honra o contrato roda os dois — e roda também os mil
jogos que você nunca viu, inclusive os que usam o hardware de formas que ninguém
documentou.

É por isso que emuladores são difíceis de fazer *bem* e fáceis de fazer *mal*: um
emulador 90% correto roda talvez 40% da biblioteca.

---

## 1.6 Quão fiel é fiel o bastante?

Aqui está o eixo em que todo emulador se posiciona. Do mais grosseiro ao mais
fiel:

### Nível 1 — Alto nível (HLE)

Você não emula o hardware; você intercepta as chamadas de sistema e reimplementa
o que elas deveriam fazer usando recursos do seu computador. "O jogo pediu para
tocar um som? Vou tocar esse arquivo .wav."

Rápido, e péssimo em compatibilidade. Usado em consoles complexas demais para
emular de verdade com o hardware disponível na época.

### Nível 2 — Precisão de instrução

Você executa uma instrução por vez até o fim, depois atualiza os periféricos
pelo tempo que ela levou. É como se o mundo ficasse congelado durante a
instrução e desse um salto no fim dela.

**É aqui que este curso vai ficar.** Roda a biblioteca comercial quase inteira.

### Nível 3 — Precisão de M-cycle

Você avança o mundo em passos de 4 ciclos de clock, no meio das instruções. Uma
instrução que lê da memória no seu terceiro passo vê o mundo como ele estava
naquele exato momento, não no fim.

Isso importa porque no hardware real a CPU e a tela dividem o mesmo barramento.
Alguns jogos — e todas as demos técnicas — dependem de mudar um registrador da
tela *no meio* de uma linha sendo desenhada.

### Nível 4 — Precisão de T-cycle, e abaixo

Cada um dos 4.194.304 ciclos por segundo é simulado separadamente. Abaixo disso
ainda existe simulação em nível de porta lógica e de transistor, que é território
de pesquisa e de FPGA.

### Onde ficar

| Nível          | Compatibilidade DMG | Dificuldade       |
| -------------- | ------------------- | ----------------- |
| Instrução      | ~95% dos jogos      | alta, mas viável  |
| M-cycle        | ~99,9%              | 2× mais trabalho  |
| T-cycle        | ~100%               | 5× mais trabalho  |

95% significa que Tetris, Dr. Mario, Zelda, Pokémon, Mario Land, Kirby e a
esmagadora maioria do catálogo funcionam. Os 5% que faltam são demos de
*demoscene*, alguns efeitos de rolagem e jogos que fazem coisas exóticas com o
timing da tela.

> **A decisão de projeto deste curso:** ficamos em precisão de instrução e
> **estruturamos o código para que subir de nível depois seja possível**. Isso
> quer dizer, concretamente, que a CPU sempre vai reportar quantos ciclos gastou
> e o resto do sistema sempre vai avançar por esse número — em vez de "um passo
> por instrução". Você vai ver isso aparecer no capítulo 9 e vai entender a
> importância no 12.

---

## 1.7 O que precisa ser emulado num Game Boy

Um Game Boy não é só um processador. É um processador cercado de periféricos, e
cada um deles precisa da sua atenção. Aqui está a lista completa, com o que
acontece se você ignorar cada um:

| Peça                   | Função                                | Se você não fizer                                     |
| ---------------------- | ------------------------------------- | ----------------------------------------------------- |
| **CPU (SM83)**         | Executa o código                      | Nada acontece. É o coração.                            |
| **Memória / barramento** | Dá acesso a ROM, RAM, registradores | Nada acontece.                                         |
| **Cartucho / MBC**     | Fornece o código, troca bancos        | Jogos maiores que 32 KiB travam ao sair do banco 0     |
| **PPU (vídeo)**        | Desenha 160×144 pixels                | Tela preta — e a maioria dos jogos **trava**, esperando o sinal de fim de quadro |
| **Timer**              | Conta tempo, gera interrupções        | Jogos que dependem dele travam ou rodam rápido demais  |
| **Interrupções**       | Avisam a CPU que algo aconteceu       | O jogo trava num laço esperando um aviso que não vem   |
| **Joypad**             | Lê os botões                          | Roda, mas você é espectador                            |
| **APU (som)**          | Gera áudio                            | Silêncio. É o único item desta lista que é 100% opcional |
| **Serial**             | Cabo link                             | Nada, a não ser que queira multiplayer                 |

Repare em duas coisas nessa tabela.

**Primeira:** a PPU não é opcional, e não pelo motivo óbvio. Não é só que você
não vê nada — é que praticamente todo jogo de Game Boy tem, no começo, um laço
assim:

```
espere:
    leia o endereço 0xFF44       ; qual linha a tela está desenhando?
    compare com 144              ; já chegou na área invisível?
    se não for igual, volte para "espere"
```

Se o seu `0xFF44` não muda, esse laço nunca termina, e o jogo congela antes de
desenhar um único pixel. **Um emulador sem PPU não é um emulador com tela preta;
é um emulador travado.** Esse é o primeiro grande obstáculo do projeto e vamos
enfrentá-lo no capítulo 13.

**Segunda:** o som é o único item genuinamente descartável. É por isso que ele
está no capítulo 18 e não no 5 — dá para ter um emulador excelente e mudo, e é
muito melhor ter um emulador mudo que roda Pokémon do que uma onda quadrada
perfeita e nenhuma imagem.

---

## 1.8 A parte difícil não é a que você imagina

Quem nunca escreveu um emulador acha que o desafio é a CPU: "são quinhentas
instruções, deve ser um inferno".

Não é. A CPU é volumosa, mas é trabalho mecânico e — o que importa mais — é
**testável com precisão cirúrgica**. Existem ROMs de teste que exercitam cada
instrução e cada flag e imprimem "passou" ou "falhou" com o nome do que quebrou.
Você não fica adivinhando.

A parte difícil é o **tempo**.

No Game Boy real, tudo acontece ao mesmo tempo. Enquanto a CPU executa uma
instrução, a PPU está desenhando pixels, o timer está contando e a APU está
gerando som. Tudo isso é regido por um único clock de 4.194.304 Hz e tudo isso é
*genuinamente simultâneo*, porque são circuitos físicos distintos.

No seu emulador, não é. Você tem uma thread e executa uma coisa de cada vez. Você
precisa **fingir** simultaneidade, executando um pouquinho de cada coisa em
rodízio, rápido o bastante para que ninguém perceba.

E a peça que decide se isso vai funcionar é a moeda de troca entre os
componentes: **o ciclo**.

### A unidade de tudo: o ciclo

Existem dois nomes que você vai ver a vida inteira:

- **T-cycle** (ou T-state): um tique do clock principal. 4.194.304 por segundo.
- **M-cycle** (machine cycle): quatro T-cycles. É a granularidade em que a CPU
  realmente faz alguma coisa — um acesso à memória leva exatamente um M-cycle.

```
1 M-cycle = 4 T-cycles
1 segundo = 4.194.304 T-cycles = 1.048.576 M-cycles
1 quadro  =    70.224 T-cycles  (154 linhas × 456 T-cycles por linha)
```

De onde sai a taxa de quadros do Game Boy:

```
4.194.304 ÷ 70.224 = 59,7275 quadros por segundo
```

Não é 60. É 59,7275. Essa diferença de 0,45% é o motivo pelo qual, se você
sincronizar seu emulador com os 60 Hz da sua tela, o áudio vai dessincronizar
lentamente e estalar de vez em quando. Voltaremos a isso no capítulo 19.

**Neste curso vamos contar em T-cycles**, porque é a unidade que a PPU e o timer
usam naturalmente. A CPU vai devolver um número de T-cycles gastos a cada
instrução, e esse número vai alimentar todo o resto:

```
ciclos = cpu.executar_uma_instrucao()
ppu.avancar(ciclos)
timer.avancar(ciclos)
apu.avancar(ciclos)
```

Guarde essas quatro linhas. Elas são o esqueleto do emulador inteiro, e você vai
escrevê-las de verdade no capítulo 9.

> ⚠️ **Armadilha:** muita gente começa contando M-cycles na CPU e T-cycles na
> PPU, e mistura os dois. O resultado é um emulador que roda a 4× ou a ¼ da
> velocidade correta, com um bug que parece vir de todo lugar ao mesmo tempo.
> **Escolha uma unidade e escreva num comentário no topo do arquivo.** Neste
> curso: T-cycles, sempre.

---

## 1.9 Interpretar ou recompilar?

Existem duas famílias de emulador, e vale saber que a outra existe.

**Interpretador** — o que vamos fazer. Lê um opcode, executa, lê o próximo. Cada
instrução do Game Boy custa umas dezenas de instruções do seu processador.

**Recompilador dinâmico (JIT)** — traduz blocos inteiros de código do Game Boy
para código nativo do seu processador, na hora, e guarda a tradução em cache. Da
segunda vez que aquele trecho rodar, ele executa nativo.

JIT é dramaticamente mais rápido e dramaticamente mais complicado: você precisa
gerar código de máquina em tempo de execução, invalidar o cache quando o programa
modifica a si mesmo, lidar com saltos para o meio de blocos já traduzidos.

**Para Game Boy, JIT é desperdício de esforço.** O SM83 roda a 4 MHz; um
interpretador ingênuo em Rust emula o Game Boy dezenas de vezes mais rápido que o
tempo real num laptop moderno. O gargalo do seu emulador nunca vai ser a CPU
emulada — vai ser alocação de memória desnecessária e sincronização de áudio.

JIT começa a fazer sentido em PlayStation 2, GameCube, Xbox — máquinas onde a
razão entre o hardware emulado e o seu não é confortável.

---

## 1.10 O contrato completo, em uma página

Então, concretamente, o que o seu programa precisa fazer?

**Entrada:**
- Um arquivo de bytes (a ROM do cartucho).
- O estado dos botões, lido a qualquer momento.

**Saída, 59,7275 vezes por segundo:**
- Uma grade de 160×144 pixels, cada um com um de 4 tons de cinza.
- Um fluxo contínuo de amostras de áudio.

**Regra interna:**
- Para cada uma das 4.194.304 unidades de tempo por segundo, o estado interno
  (registradores, memória, contadores) precisa evoluir como o hardware evoluiria.

E é tudo. O emulador inteiro é uma função gigante de (ROM, botões) para (pixels,
som), com estado interno. Os próximos vinte capítulos são sobre construir essa
função por dentro.

---

## 1.11 Como você vai saber que está certo

Esta é a parte que separa um projeto que termina de um projeto que morre no
capítulo 14 com um bug que você não consegue achar.

Você **não** vai validar seu emulador rodando Tetris e olhando. Se a tela ficar
torta, você não vai ter a menor ideia de onde começar a procurar — pode ser uma
flag errada numa instrução de subtração que só é usada uma vez a cada dez mil.

Você vai validar com **ROMs de teste**: programas de Game Boy escritos de
propósito para exercitar o hardware e reportar o que está errado, com nome e
sobrenome.

As três suítes que importam:

**Blargg's test ROMs** — a referência para CPU e timer. `cpu_instrs` testa todas
as instruções e imprime, literalmente:

```
01:ok  02:ok  03:ok  04:ok  05:ok  06:ok  07:ok  08:ok  09:ok  10:ok  11:ok
Passed all tests
```

Ou, quando algo está errado, o número do teste que falhou. Isso é um relatório de
bug com endereço.

**dmg-acid2** — a referência para a PPU. Desenha um rosto. Se a sua PPU estiver
certa, o rosto está certo. Se estiver errada, a *deformação específica* do rosto
diz qual funcionalidade quebrou — a página do projeto tem uma tabela de "orelha
faltando = tal coisa, boca torta = tal outra".

**Mooneye Test Suite** — precisão de ciclo, bem mais exigente. Você não vai passar
nela neste curso e tudo bem; ela existe para quando quiser subir para precisão de
M-cycle.

> **Um truque que muda tudo, e que vamos montar no capítulo 6:** as ROMs do
> Blargg imprimem o resultado pela **porta serial** (o cabo link). Emular a porta
> serial "de verdade" é trabalhoso, mas capturar os bytes que o jogo escreve nela
> e jogar no terminal é uma linha de código. Isso te dá saída de texto — um
> console de depuração — **antes de você ter um único pixel na tela**. É por isso
> que conseguimos validar a CPU inteira no capítulo 10, muito antes da PPU existir.

---

## 1.12 Exercício: seja o emulador

Hora de fazer com a cabeça o que o seu código vai fazer daqui a algumas semanas.

Aqui está uma tabela reduzida de opcodes do SM83 — de verdade, estes são os
valores reais:

| Opcode | Bytes a mais | Significado                                              |
| ------ | ------------ | -------------------------------------------------------- |
| `3E`   | 1            | `LD A, n` — carrega o próximo byte em A                   |
| `06`   | 1            | `LD B, n` — carrega o próximo byte em B                   |
| `0E`   | 1            | `LD C, n` — carrega o próximo byte em C                   |
| `80`   | 0            | `ADD A, B` — A = A + B                                    |
| `81`   | 0            | `ADD A, C` — A = A + C                                    |
| `90`   | 0            | `SUB B` — A = A − B                                       |
| `3C`   | 0            | `INC A` — A = A + 1                                       |
| `05`   | 0            | `DEC B` — B = B − 1                                       |
| `C3`   | 2            | `JP nn` — salta para o endereço (byte baixo, byte alto)   |
| `20`   | 1            | `JR NZ, e` — se o último resultado **não** foi zero, pula `e` bytes (com sinal) |
| `76`   | 0            | `HALT` — para                                             |

Duas regras que você precisa para executar isto:

1. Depois de ler o opcode, o `pc` avança 1. Se a instrução tem bytes extras, o
   `pc` avança mais um por byte extra.
2. A "flag Z" liga quando uma operação dá resultado zero e desliga quando não dá.
   `JR NZ` salta quando ela está **desligada**.

### Exercício 1.1 — execução simples

Esta é a memória, começando no endereço `0x0100`:

```
endereço:  0100 0101 0102 0103 0104 0105 0106
byte:       3E   0A   06   04   90   3C   76
```

Execute na mão. Qual o valor de A quando a CPU parar?

<details>
<summary><b>Resposta</b></summary>

```
pc=0100: lê 3E → LD A, n. Lê n=0A em 0101. A = 0x0A (10). pc → 0102
pc=0102: lê 06 → LD B, n. Lê n=04 em 0103. B = 0x04 (4).  pc → 0104
pc=0104: lê 90 → SUB B.   A = 10 − 4 = 6.                  pc → 0105
pc=0105: lê 3C → INC A.   A = 7.                           pc → 0106
pc=0106: lê 76 → HALT.    Para.
```

**A = 7** (`0x07`).

Repare que `3E 0A` ocupou dois endereços e que a CPU nunca leu `0A` como opcode —
ela sabia, por causa do `3E`, que o próximo byte era um dado. Essa é a única
diferença entre código e dado num computador: **a intenção de quem está lendo.**
</details>

### Exercício 1.2 — um laço

Mesma tabela. Agora com salto:

```
endereço:  0100 0101 0102 0103 0104 0105 0106 0107
byte:       3E   00   06   03   3C   05   20   FC
```

Dicas: `20 FC` é `JR NZ, -4`. O byte `FC`, lido como número **com sinal**, vale
−4. E o salto é relativo ao endereço **depois** da instrução inteira — ou seja, a
partir de `0x0108`.

Quantas vezes o laço roda, e com que valor de A ele termina?

<details>
<summary><b>Resposta</b></summary>

```
pc=0100: LD A, 00  → A=0.            pc → 0102
pc=0102: LD B, 03  → B=3.            pc → 0104

--- volta 1 ---
pc=0104: INC A     → A=1. (Z desliga)   pc → 0105
pc=0105: DEC B     → B=2. Não é zero, Z desliga. pc → 0106
pc=0106: JR NZ,-4  → lê FC em 0107, pc → 0108.
                     Z está desligada, então salta: 0108 − 4 = 0104.

--- volta 2 ---
0104: INC A → A=2.  0105: DEC B → B=1, Z desligada.  salta para 0104.

--- volta 3 ---
0104: INC A → A=3.  0105: DEC B → B=0, **Z LIGA**.
0106: JR NZ,-4 → Z está ligada, NÃO salta. pc segue em 0108.
```

**O laço roda 3 vezes e A termina valendo 3.** O programa conta de 1 a 3 — é um
`for` de três voltas, escrito em bytes.

Duas coisas para guardar:

1. **O salto é relativo ao fim da instrução**, não ao começo. Se você calcular a
   partir de `0x0106`, o destino dá `0x0102` e o laço fica infinito. Esse é um
   bug clássico que vamos evitar no capítulo 9 escrevendo o código na ordem
   certa: primeiro lê o operando (avançando o `pc`), só depois calcula o destino.

2. **`FC` vale −4 porque é lido como número com sinal.** O mesmo byte, lido sem
   sinal, vale 252. Se você errar isso, todo salto para trás vira um salto para
   frente e o jogo despenca em memória vazia. É o assunto do capítulo 4.
</details>

### Exercício 1.3 — descobrindo o formato

Olhe estes opcodes de carga entre registradores, em binário:

```
LD B, B  = 0x40 = 01 000 000
LD B, C  = 0x41 = 01 000 001
LD B, D  = 0x42 = 01 000 010
LD C, B  = 0x48 = 01 001 000
LD D, B  = 0x50 = 01 010 000
LD A, B  = 0x78 = 01 111 000
```

Os bits estão agrupados de propósito. Que padrão você vê? E, a partir dele, qual
o opcode de `LD D, C`?

<details>
<summary><b>Resposta</b></summary>

O byte se divide em três campos: `01 ddd sss`.

- Os dois bits de cima (`01`) dizem "esta é uma carga registrador-a-registrador".
- Os três do meio (`ddd`) dizem o **destino**.
- Os três de baixo (`sss`) dizem a **origem**.

E a numeração dos registradores é sempre a mesma tabela:

```
000 = B    001 = C    010 = D    011 = E
100 = H    101 = L    110 = (HL) 111 = A
```

Então `LD D, C` = `01` + `010` (D) + `001` (C) = `01010001` = **`0x51`**.

**Isto não é coincidência, é economia de transistores.** Decodificar
`01 ddd sss` em 1989 custava alguns fios; uma tabela arbitrária de 256 entradas
custaria uma ROM inteira dentro do chip. Praticamente todo conjunto de instruções
de 8 bits tem essa estrutura.

E é uma boa notícia para você: significa que **não** vai precisar escrever 500
casos à mão. Um punhado de padrões cobre a maior parte da tabela. É exatamente a
estratégia do capítulo 10.

Repare também no `110 = (HL)`: onde deveria haver um sétimo registrador, o SM83
coloca "o byte de memória apontado por HL". É por isso que `LD B, (HL)` existe e
tem cara de carga entre registradores. E é por isso que `01 110 110` — que
"deveria" ser `LD (HL), (HL)`, uma instrução sem sentido — foi reaproveitado
para ser o `HALT`, o `0x76` que você já viu.
</details>

---

## 1.13 O plano

Você já sabe o que é um emulador. O resto do curso é encher essa ideia de
detalhe, nesta ordem:

```
  cap 2   entender que peças existem no Game Boy
  cap 3   montar o projeto Rust, abrir uma janela
  cap 4   dominar bits, bytes e números com sinal
     │
  cap 5   ler o cartucho ──────────────┐
  cap 6   montar o mapa de memória ────┤  a CPU precisa de algo para ler
     │                                  │
  cap 7-10 a CPU  ←────────────────────┘
     │    (checkpoint: Blargg cpu_instrs passa — a CPU está CORRETA)
     │
  cap 11  interrupções ─────┐
  cap 12  timer ────────────┤ o jogo para de travar
     │
  cap 13-15 a PPU  →  PIXELS. Tetris na tela.
     │
  cap 16  joypad   →  você joga
  cap 17  MBC      →  jogos grandes, saves
  cap 18  APU      →  som
  cap 19  timing   →  velocidade certa
     │
  cap 20-21  depurar e continuar
```

Duas observações sobre essa ordem, porque ela foi escolhida e não é a única
possível:

**Por que a CPU vem antes da tela?** Porque a CPU é testável isoladamente (via
porta serial) e a PPU não é. Se você fizer a PPU primeiro e a tela sair torta,
não vai saber se o bug é da PPU ou de uma instrução mal implementada que corrompe
a VRAM. Fazendo a CPU primeiro e validando com o Blargg, quando chegar na PPU
você já sabe que o chão é firme.

**Por que interrupções e timer vêm entre a CPU e a tela?** Porque sem eles o jogo
não chega a pedir para desenhar nada. É a diferença entre um emulador que trava
no logo e um que trava na tela-título.

---

## Checkpoint 1

Não tem código para rodar. O checkpoint é você conseguir responder, sem consultar:

1. Quais são os três passos do laço de um processador?
2. Por que um jogo de Game Boy trava se você não emular a PPU, mesmo que você não
   se importe com a imagem?
3. Quantos T-cycles tem um quadro, e por que a taxa de quadros não é 60 Hz
   redondos?
4. Se `JR` salta relativo a um endereço, é relativo a qual — o do opcode, ou o do
   fim da instrução?
5. Por que vamos validar a CPU com ROMs de teste em vez de rodar Tetris e olhar?

Se alguma resposta não veio, releia a seção correspondente antes de seguir. Este
é o único capítulo puramente conceitual do curso; o investimento se paga.

---

**← [Índice](../TUTORIAL.md) · [Capítulo 2: O Game Boy por dentro →](02-o-game-boy-por-dentro.md)**
