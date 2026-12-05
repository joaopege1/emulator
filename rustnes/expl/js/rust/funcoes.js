'use strict';
// Funções: a pilha de chamadas crescendo e encolhendo.
{
  const { $, esc, passoAPasso } = R;
  const L = [
    'fn dobro(x: i32) -> i32 {',
    '    x * 2          // sem ; : é o valor devolvido',
    '}',
    '',
    'fn soma_dobros(a: i32, b: i32) -> i32 {',
    '    let da = dobro(a);',
    '    let db = dobro(b);',
    '    da + db',
    '}',
    '',
    'fn main() {',
    '    let r = soma_dobros(3, 4);',
    '    println!("{r}");',
    '}'
  ];
  const Q = (nome, vars, o = {}) => ({ nome, vars, ...o });
  const main = (r = '?') => Q('main()', [['r', r]]);
  const sd = (vars, o) => Q('soma_dobros(3, 4)', [['a', '3'], ['b', '4'], ...vars], o);
  const PASSOS = [
    { l: 10, st: { q: [Q('main()', [])] }, txt: 'O programa começa em <code>main</code>. A pilha tem um quadro.' },
    { l: 11, st: { q: [main(), sd([], { ativo: true })] }, txt: 'Chamar <code>soma_dobros(3, 4)</code> empilha um quadro novo. Os argumentos viram as variáveis <b>a</b> e <b>b</b>. <code>main</code> fica esperando a resposta para pôr em <b>r</b>.' },
    { l: [5, 0], st: { q: [main(), sd([['da', '?']]), Q('dobro(3)', [['x', '3']], { ativo: true })] }, txt: 'Mais uma chamada, mais um quadro: <code>dobro</code> recebe <b>x = 3</b>. Cada quadro tem as suas variáveis; o <b>x</b> daqui não enxerga o <b>a</b> de lá.' },
    { l: 1, st: { q: [main(), sd([['da', '?']]), Q('dobro(3)', [['x', '3']], { ativo: true, ret: '6' })] }, txt: '<code>x * 2</code> é a última expressão do bloco e não tem ponto e vírgula: é o valor devolvido, <b>6</b>. Não precisa escrever <code>return</code>.' },
    { l: 5, st: { q: [main(), sd([['da', '6']], { ativo: true })] }, txt: 'O quadro de <code>dobro</code> sai da pilha e o <b>x</b> some junto. O 6 cai em <b>da</b>.' },
    { l: [6, 0], st: { q: [main(), sd([['da', '6'], ['db', '?']]), Q('dobro(4)', [['x', '4']], { ativo: true, ret: '8' })] }, txt: 'Nova chamada de <code>dobro</code>, novo quadro, agora com <b>x = 4</b>. Devolve 8.' },
    { l: 6, st: { q: [main(), sd([['da', '6'], ['db', '8']], { ativo: true })] }, txt: 'O 8 cai em <b>db</b>.' },
    { l: 7, st: { q: [main(), sd([['da', '6'], ['db', '8']], { ativo: true, ret: '14' })] }, txt: '<code>da + db</code>, sem ponto e vírgula, devolve <b>14</b>. Se tivesse <code>;</code>, a função devolveria <code>()</code> e o compilador reclamaria: “expected i32, found ()”.' },
    { l: 11, st: { q: [Q('main()', [['r', '14']], { ativo: true })] }, txt: 'O quadro de <code>soma_dobros</code> sai. <b>a</b>, <b>b</b>, <b>da</b> e <b>db</b> deixam de existir. <b>r</b> = 14.' },
    { l: 12, st: { q: [Q('main()', [['r', '14']], { ativo: true })], out: '14' }, txt: '<code>println!</code> é uma macro (o <code>!</code> indica): monta o texto em tempo de compilação. <code>{r}</code> insere a variável.' },
    { l: 13, st: { q: [Q('main()', [['r', '14']], { sai: true })], out: '14' }, txt: 'Fim de <code>main</code>: o último quadro sai e o programa termina.' }
  ];
  passoAPasso({
    raiz: $('#pp-fn'), linhas: L, passos: PASSOS,
    desenha(st, fig) {
      const quadros = [...st.q].reverse().map(q => `<div class="quadro${q.ativo ? ' ativo' : ''}${q.sai ? ' sai' : ''}" data-k="q-${esc(q.nome)}">
        <h4><span>${esc(q.nome)}</span>${q.ret ? `<span class="tag" style="background:var(--ox);color:#fff;padding:1px 6px;border-radius:4px">devolve ${q.ret}</span>` : ''}</h4>
        <div class="vars">${q.vars.map(([n, v]) => `<div class="var" data-k="${esc(q.nome)}-${n}-${v}"><span class="nome">${n}</span><span class="val">${v}</span><span class="tipo">i32</span></div>`).join('') || '<span class="tipo" style="color:var(--muted);font-size:14px">(sem variáveis ainda)</span>'}</div></div>`).join('');
      fig.innerHTML = `<div class="rot">Pilha de chamadas (o topo é a função rodando agora)</div>${quadros}${st.out ? `<div class="erro-box">$ cargo run\n${st.out}</div>` : ''}`;
    }
  });
}
