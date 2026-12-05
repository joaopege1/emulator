# Construindo um Game Boy do zero, em Rust

Um curso prático de emulação e programação de baixo nível. Começa em "o que é um
emulador, afinal?" e termina com Tetris, Dr. Mario e Pokémon Red rodando numa
janela que você escreveu.

**Não assumo que você saiba Rust.** Não assumo que você saiba o que é um
registrador, um barramento ou um ciclo de clock. Assumo que você já programou
alguma coisa, em alguma linguagem, e que tem paciência para ler.

---

## Como este curso funciona

Cada capítulo acrescenta **uma peça** ao emulador e termina num **checkpoint** —
uma coisa concreta que passa a funcionar e que você consegue verificar. Se o
checkpoint passa, pode seguir em frente. Se não passa, o bug está no capítulo
atual e não espalhado pelo projeto inteiro.

Dentro dos capítulos você vai encontrar quatro tipos de caixa:

> 🦀 **Rust:** um conceito da linguagem, explicado na hora em que você precisa
> dele pela primeira vez. Nada de teoria antecipada.

> 🔬 **Experimente:** um programa pequeno para rodar e observar. Quase sempre com
> uma pergunta antes: *preveja o resultado, depois rode.* Prever e errar ensina
> muito mais do que ler a resposta pronta.

> 💀 **Quebre de propósito:** introduza um bug específico e veja o sintoma. É
> assim que você aprende a ler sintomas ao contrário quando o bug for de verdade.

> ⚠️ **Armadilha:** um erro que praticamente todo mundo comete aqui. Está marcado
> porque você vai cometer também.

E no fim de cada capítulo, exercícios com resposta escondida. Tente antes de abrir.

---

## Os arquivos deste repositório

| Arquivo                          | O que é                                              |
| -------------------------------- | ---------------------------------------------------- |
| **TUTORIAL.md**                  | este índice                                          |
| **[tutorial/](tutorial/)**       | os capítulos, um arquivo cada                        |
| **[RUST.md](RUST.md)**           | referência da linguagem, organizada por assunto      |
| **[REFERENCIA.md](REFERENCIA.md)** | a versão condensada de tudo, para consultar depois |
| **`src/`**                       | **o emulador — você escreve aqui**                   |
| `examples/`                      | programinhas de experimentação de cada capítulo      |
| [`gabarito/`](gabarito/)         | a versão pronta e testada. Para conferir, não para copiar |

Use o **RUST.md** como dicionário: quando um capítulo usar uma construção da
linguagem que você não reconhece, procure lá. Use a **REFERENCIA.md** depois de
terminar, quando quiser reencontrar um detalhe sem reler a explicação toda.

### Sobre o `gabarito/`

O `src/` começa quase vazio: tem a janela do capítulo 3 e os arquivos dos
módulos em branco. **O código é seu.** Escreva cada capítulo à mão — é onde o
aprendizado acontece, e os capítulos mostram todo o código de que você precisa.

O `gabarito/` é um projeto Cargo separado com o emulador pronto. Ele existe para
provar que o livro funciona (cada saída de terminal publicada aqui foi gerada de
verdade a partir dele) e para te desencalhar quando um capítulo não fechar.

Quando travar, a ordem que funciona é:

1. Releia o erro do compilador **inteiro** — ele quase sempre diz a correção.
2. Olhe o **teste** do capítulo. Ele diz o comportamento esperado sem entregar
   a implementação, e costuma ser suficiente.
3. Só então abra o arquivo correspondente no `gabarito/`.

```bash
cd gabarito && cargo test    # 73 testes, capítulos 1 a 12
```

---

## Índice

### Parte I — Entender o problema

Nenhuma linha de emulador ainda. Primeiro é preciso saber o que estamos fazendo.

| #   | Capítulo                                                                | O que você ganha                                    |
| --- | ----------------------------------------------------------------------- | --------------------------------------------------- |
| 1   | [O que é emular](tutorial/01-o-que-e-emular.md)                          | Entender a ideia central; decodificar bytes à mão    |
| 2   | [O Game Boy por dentro](tutorial/02-o-game-boy-por-dentro.md)            | Saber quais peças existem e o que cada uma faz       |
| 3   | [Rust e o projeto](tutorial/03-rust-e-o-projeto.md)                      | Projeto compilando, janela abrindo                   |
| 4   | [Bits, bytes e números](tutorial/04-bits-e-bytes.md)                     | Falar a língua do hardware sem hesitar               |

### Parte II — Memória e CPU

O cérebro. No fim desta parte o emulador roda código de verdade.

| #   | Capítulo                                                                | O que você ganha                                    |
| --- | ----------------------------------------------------------------------- | --------------------------------------------------- |
| 5   | [O cartucho](tutorial/05-o-cartucho.md)                                  | ROM carregada, cabeçalho lido e validado             |
| 6   | [O barramento](tutorial/06-o-barramento.md)                              | Mapa de memória de 64 KiB funcionando                |
| 7   | [A CPU: registradores e flags](tutorial/07-cpu-registradores.md)         | O estado da CPU, testado                             |
| 8   | [A CPU: a ALU](tutorial/08-cpu-alu.md)                                   | Somar, subtrair e comparar com flags corretas        |
| 9   | [A CPU: buscar, decodificar, executar](tutorial/09-cpu-o-laco.md)        | Primeiras instruções reais executando                |
| 10  | [A CPU: o conjunto completo](tutorial/10-cpu-conjunto-completo.md)       | As ~500 instruções; Blargg 01 e 03 passando          |
| 11  | [Interrupções](tutorial/11-interrupcoes.md)                              | IME, IE, IF, vetores, o bug do HALT                  |
| 12  | [O timer](tutorial/12-timer.md)                                          | DIV, TIMA, TMA, TAC; Blargg 02 passando              |

### Parte III — Imagem

A parte que dá prazer: os primeiros pixels.

| #   | Capítulo                                                                | O que você ganha                                    |
| --- | ----------------------------------------------------------------------- | --------------------------------------------------- |
| 13  | [A PPU: tiles e VRAM](tutorial/13-ppu-tiles.md)                          | Ver os tiles da ROM na tela                          |
| 14  | [A PPU: o fundo](tutorial/14-ppu-fundo.md)                               | A tela-título do Tetris aparece                      |
| 15  | [A PPU: janela e sprites](tutorial/15-ppu-janela-e-sprites.md)           | Peças, personagens, HUD; dmg-acid2 passando          |

### Parte IV — O resto do console

| #   | Capítulo                                                                | O que você ganha                                    |
| --- | ----------------------------------------------------------------------- | --------------------------------------------------- |
| 16  | [O joypad](tutorial/16-joypad.md)                                        | Jogar de verdade                                     |
| 17  | [MBC e saves](tutorial/17-mbc-e-saves.md)                                | Jogos grandes; Pokémon salvando                      |
| 18  | [A APU: som](tutorial/18-apu.md)                                         | A música do Tetris                                   |
| 19  | [Loop principal e sincronização](tutorial/19-loop-e-sincronizacao.md)    | 59,7 fps estáveis, áudio sem estalos                 |

### Parte V — Acabamento

| #   | Capítulo                                                                | O que você ganha                                    |
| --- | ----------------------------------------------------------------------- | --------------------------------------------------- |
| 20  | [Testar e depurar](tutorial/20-testar-e-depurar.md)                      | Método para achar bugs sozinho                       |
| 21  | [Para onde ir depois](tutorial/21-proximos-passos.md)                    | Game Boy Color, precisão de ciclo, netplay           |

---

## O que você vai saber no fim

Não é só "um emulador funciona". É:

- **Como um computador executa código**, no nível do byte. Depois disto, assembly
  deixa de ser mágica e compiladores fazem sentido.
- **Como memória é organizada de verdade** — mapeamento, banking, espelhamento,
  registradores mapeados em memória.
- **Como vídeo é gerado** sem GPU, linha por linha, a partir de bitplanes.
- **Como som digital funciona**, da onda quadrada à amostra que sai na placa.
- **Rust de verdade** — ownership, pattern matching, tipos inteiros, threads —
  aprendido resolvendo problemas reais em vez de exercícios artificiais.

---

## Antes de começar

**Você precisa de:** um computador com [Rust instalado](https://rustup.rs) e um
editor. Mais nada.

**Sobre ROMs:** o curso nunca pede jogos comerciais. Todos os testes usam ROMs
livres — as suítes do Blargg, a dmg-acid2, homebrew. Elas estão linkadas no
capítulo 20 e são download direto. O que você fizer com cartuchos que possui é
problema seu.

**Ritmo sugerido:** um capítulo por sessão. As Partes I e II são as mais densas e
as mais importantes; se você atravessar até o capítulo 12 com os checkpoints
passando, o resto é ladeira abaixo.

---

**→ Comece pelo [Capítulo 1: O que é emular](tutorial/01-o-que-e-emular.md).**
