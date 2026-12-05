'use strict';
// Variáveis passo a passo e o visualizador de inteiros.
{
  const { $, $$, esc, passoAPasso, CADEADO } = R;

  // ---------- passo a passo ----------
  const L = [
    'fn main() {',
    '    let vidas = 3;              // imutável; tipo i32 deduzido',
    '    let mut x: u8 = 250;        // mut: pode mudar',
    '    x += 5;                     // 255',
    '    x = x.wrapping_add(1);      // dá a volta: 0',
    '    // vidas = 2;               // não compila',
    '    let vidas = vidas - 1;      // sombra: outra variável',
    '    const RAM: usize = 2048;    // constante',
    '    let (a, b) = (0x8000_u16, true);',
    '}'
  ];
  const V = (nome, tipo, valor, o = {}) => ({ nome, tipo, valor, ...o });
  const vidas = V('vidas', 'i32', '3'), x = v => V('x', 'u8', v, { mut: true });
  const PASSOS = [
    { l: 0, st: { vars: [] }, txt: '<code>main</code> começa: um quadro vazio na pilha, onde as variáveis locais vão morar.' },
    { l: 1, st: { vars: [vidas] }, txt: '<code>let</code> cria <b>vidas</b>. Sem <code>mut</code> ela é imutável (o cadeado). Sem tipo escrito, o compilador escolhe <code>i32</code>, o padrão para inteiros.' },
    { l: 2, st: { vars: [vidas, x('250')] }, txt: '<code>let mut</code> permite mudar o valor depois. Aqui o tipo foi escrito: <code>u8</code>, um byte sem sinal.' },
    { l: 3, st: { vars: [vidas, { ...x('255'), mudou: true }] }, txt: '<code>x += 5</code> muda o valor no mesmo lugar: 255, o maior que cabe num <code>u8</code>.' },
    { l: 4, st: { vars: [vidas, { ...x('0'), mudou: true }] }, txt: '<code>wrapping_add</code> soma e dá a volta como o hardware: 255 + 1 = 0. Com <code>x += 1</code> o programa em debug pararia com “attempt to add with overflow”.' },
    { l: 5, erro: 5, st: { vars: [{ ...vidas, erro: true }, x('0')], erro: true }, txt: 'E se tentar mudar <b>vidas</b>? Não compila: ela não é <code>mut</code>. A mensagem diz exatamente isso e sugere a correção.' },
    { l: 6, st: { vars: [{ ...vidas, sombra: true }, x('0'), V('vidas', 'i32', '2', { novo: true })] }, txt: 'Shadowing: um novo <code>let</code> com o mesmo nome cria <b>outra</b> variável (pode até ter outro tipo). A antiga continua existindo, só fica escondida.' },
    { l: 7, st: { vars: [{ ...vidas, sombra: true }, x('0'), V('vidas', 'i32', '2'), V('RAM', 'usize', '2048', { konst: true })] }, txt: '<code>const</code> é calculado na compilação e colado onde for usado. Tipo obrigatório, nome em maiúsculas.' },
    { l: 8, st: { vars: [{ ...vidas, sombra: true }, x('0'), V('vidas', 'i32', '2'), V('RAM', 'usize', '2048', { konst: true }), V('a', 'u16', '0x8000'), V('b', 'bool', 'true')] }, txt: 'Um <code>let</code> pode desmontar uma tupla em várias variáveis. O sufixo <code>_u16</code> fixa o tipo do literal.' },
    { l: 9, st: { vars: [], fim: true }, txt: 'Fim do bloco: o quadro sai da pilha e todas as variáveis deixam de existir, sem coletor de lixo e sem <code>free</code>.' }
  ];
  const ERRO = `<span class="e">error[E0384]: cannot assign twice to immutable variable \`vidas\`</span>
 <span class="a">--></span> src/main.rs:6:5
  <span class="a">|</span>
<span class="a">2 |</span>     let vidas = 3;
  <span class="a">|</span>         ----- first assignment to \`vidas\`
<span class="a">6 |</span>     vidas = 2;
  <span class="a">|</span>     <span class="e">^^^^^^^^^ cannot assign twice to immutable variable</span>
  <span class="a">|</span>
<span class="a">help: consider making this binding mutable</span>
  <span class="a">|</span>
<span class="a">2 |</span>     let <span class="v">mut</span> vidas = 3;`;

  passoAPasso({
    raiz: $('#pp-var'), linhas: L, passos: PASSOS,
    desenha(st, fig) {
      const cx = v => `<div class="var${v.mudou ? ' mudou' : ''}${v.sombra ? ' sombra' : ''}${v.erro ? ' erro' : ''}" data-k="${v.nome}-${v.valor}-${v.sombra ? 's' : ''}" ${v.sombra ? 'data-nota="escondida"' : ''}>
        <span class="nome">${v.mut || v.konst ? '' : CADEADO}${esc(v.nome)} ${v.mut ? '<span class="tag">mut</span>' : ''}${v.konst ? '<span class="tag const">const</span>' : ''}</span>
        <span class="val">${esc(v.valor)}</span><span class="tipo">${esc(v.tipo)}</span></div>`;
      fig.innerHTML = `<div class="quadro ${st.fim ? 'sai' : 'ativo'}"><h4><span>quadro de main()</span><span>${st.fim ? 'liberado' : 'na pilha'}</span></h4>
        <div class="vars">${st.vars.map(cx).join('') || '<span class="tipo" style="color:var(--muted);font-size:14px">(vazio)</span>'}</div></div>
        ${st.erro ? `<div class="erro-box">${ERRO}</div>` : ''}`;
    }
  });

  // ---------- inteiros ----------
  const TIPOS = { u8: [8, false], i8: [8, true], u16: [16, false], i16: [16, true] };
  let tipo = 'u8', bits = 250 & 0xFF;
  const grade = $('#bits-grade'), slider = $('#bits-slider'), saida = $('#bits-saida');
  const lim = () => { const [n, s] = TIPOS[tipo]; return s ? [-(2 ** (n - 1)), 2 ** (n - 1) - 1] : [0, 2 ** n - 1]; };
  const valor = () => { const [n, s] = TIPOS[tipo]; return s && bits >= 2 ** (n - 1) ? bits - 2 ** n : bits; };
  const deValor = v => { const [n] = TIPOS[tipo]; return ((v % 2 ** n) + 2 ** n) % 2 ** n; };
  const hex = () => '0x' + bits.toString(16).toUpperCase().padStart(TIPOS[tipo][0] / 4, '0');

  function pinta() {
    const [n, s] = TIPOS[tipo], [lo, hi] = lim();
    grade.className = 'bits-grade' + (n === 16 ? ' b16' : '');
    grade.innerHTML = Array.from({ length: n }, (_, k) => {
      const b = n - 1 - k, v = (bits >> b) & 1, peso = s && b === n - 1 ? `−${2 ** b}` : `${2 ** b}`;
      return `<button class="${v ? 'um' : ''}${s && b === n - 1 ? ' sinal' : ''}" data-b="${b}" aria-label="bit ${b}">${v}<small>${peso}</small></button>`;
    }).join('');
    $$('button', grade).forEach(btn => btn.addEventListener('click', () => { bits ^= 1 << +btn.dataset.b; pinta(); }));
    $('#bits-dec').textContent = valor();
    $('#bits-hex').textContent = hex();
    $('#bits-faixa').textContent = `${tipo}: ${lo} a ${hi}`;
    slider.min = lo; slider.max = hi; slider.value = valor();
  }
  slider.addEventListener('input', () => { bits = deValor(+slider.value); pinta(); });
  $$('#bits-tipo button').forEach(b => b.addEventListener('click', () => {
    $$('#bits-tipo button').forEach(o => o.setAttribute('aria-pressed', o === b));
    const v = valor(); tipo = b.dataset.t;
    const [lo, hi] = lim(); bits = deValor(Math.max(lo, Math.min(hi, v)));
    saida.textContent = `let x: ${tipo} = ${valor()};`;
    pinta();
  }));
  $$('[data-op]').forEach(b => b.addEventListener('click', () => {
    const op = b.dataset.op, v = valor(), [lo, hi] = lim();
    const d = op.includes('sub') ? -1 : 1, r = v + d, estoura = r < lo || r > hi;
    const exp = `x.${op === 'add' || op === 'sub' ? '' : op[0] === 'w' ? 'wrapping_' : 'checked_'}${d > 0 ? 'add' : 'sub'}(1)`;
    let txt;
    if (op === 'add' || op === 'sub') {
      txt = estoura
        ? `x ${d > 0 ? '+' : '-'} 1  com x = ${v}\n<span class="e">thread 'main' panicked at src/main.rs:4:13:\nattempt to ${d > 0 ? 'add' : 'subtract'} with overflow</span>\n<span class="d">(em release não há checagem e o valor dá a volta)</span>`
        : `x ${d > 0 ? '+' : '-'} 1 = <span class="v">${r}</span>`;
      if (!estoura) bits = deValor(r);
    } else if (op[0] === 'w') {
      bits = deValor(r);
      txt = `${exp} = <span class="v">${valor()}</span>${estoura ? '   <span class="a">deu a volta, como no hardware</span>' : ''}`;
    } else {
      txt = estoura ? `${exp} = <span class="e">None</span>   <span class="a">estourou: você decide o que fazer</span>` : `${exp} = <span class="v">Some(${r})</span>`;
      if (!estoura) bits = deValor(r);
    }
    saida.innerHTML = txt;
    pinta();
  }));
  saida.textContent = 'let x: u8 = 250;   // clique nos bits ou nas operações';
  pinta();
}
