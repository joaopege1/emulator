'use strict';
// Ownership: pilha, heap, moves, empréstimos e os erros que o compilador dá.
{
  const { $, $$, esc, passoAPasso, setas, realce } = R;
  const sp = n => ' '.repeat(n);
  const L = [
    'fn main() {',
    '    let s1 = String::from("NES");',
    '    let s2 = s1;              // move',
    '    let mut s3 = s2.clone();  // cópia no heap',
    '    let r1 = &s3;             // empréstimo de leitura',
    '    let r2 = &s3;             // pode ter vários',
    '    println!("{r1} {r2}");    // último uso de r1 e r2',
    '    let m = &mut s3;          // empréstimo exclusivo',
    '    m.push_str("!");',
    '    println!("{s3}");',
    '}                             // drop: s3, depois s2'
  ];
  const S = (nome, ptr, len, cap, o = {}) => ({ k: 'v-' + nome, nome, tipo: o.tipo || 'String', campos: [['ptr', true], [`len ${len}`], [`cap ${cap}`]], ptr, ...o });
  const RF = (nome, alvo, mut, o = {}) => ({ k: 'v-' + nome, nome, tipo: mut ? '&mut String' : '&String', campos: [[`→ ${alvo}`, true]], ptr: 'v-' + alvo, cls: mut ? 'refmut' : 'ref', lado: 'esq', seta: mut ? 'mut' : 'ref', ...o });
  const H = (k, end, txt, cap, o = {}) => ({ k, end, txt, cap, ...o });
  const h1 = H('h1', '0x5a10', 'NES', 3), h2 = H('h2', '0x5a30', 'NES', 3), h3 = H('h3', '0x5a50', 'NES!', 8);
  const s1m = S('s1', null, 3, 3, { cls: 'movido', nota: 'movida' });
  const PASSOS = [
    { l: 0, st: { p: [], h: [] }, txt: 'Duas regiões de memória: a <b>pilha</b>, com tamanhos fixos e liberada sozinha quando a função termina, e o <b>heap</b>, para dados que crescem, como texto.' },
    { l: 1, st: { p: [S('s1', 'h1', 3, 3)], h: [h1] }, txt: '<code>String::from</code> põe o texto no heap. Na pilha fica só um trio de tamanho fixo: ponteiro, tamanho e capacidade. <b>s1</b> é a dona do bloco.' },
    { l: 2, st: { p: [s1m, S('s2', 'h1', 3, 3)], h: [h1] }, txt: '<code>let s2 = s1</code> copia o trio; o texto fica onde está. Se as duas valessem, as duas tentariam liberar o mesmo bloco. Então o valor <b>move</b>: s2 é a dona e usar s1 daqui para frente é erro de compilação.' },
    { l: 3, st: { p: [s1m, S('s2', 'h1', 3, 3), S('s3', 'h2', 3, 3, { mut: true })], h: [h1, h2] }, txt: '<code>clone()</code> faz a cópia de verdade: outro bloco no heap, com outra dona. É sempre explícito, porque custa.' },
    { l: 4, st: { p: [s1m, S('s2', 'h1', 3, 3), S('s3', 'h2', 3, 3, { mut: true }), RF('r1', 's3')], h: [h1, h2] }, txt: '<code>&amp;s3</code> empresta s3 sem tirar a posse. <b>r1</b> é um ponteiro para s3, e só pode ler.' },
    { l: 5, st: { p: [s1m, S('s2', 'h1', 3, 3), S('s3', 'h2', 3, 3, { mut: true }), RF('r1', 's3'), RF('r2', 's3')], h: [h1, h2] }, txt: 'Empréstimos de leitura podem ser vários ao mesmo tempo: ninguém está mudando nada, então não há risco.' },
    { l: 6, st: { p: [s1m, S('s2', 'h1', 3, 3), S('s3', 'h2', 3, 3, { mut: true }), RF('r1', 's3', false, { cls: 'ref movido', nota: 'acabou' }), RF('r2', 's3', false, { cls: 'ref movido', nota: 'acabou' })], h: [h1, h2] }, txt: 'Este é o último uso de r1 e r2. O compilador percebe e encerra os empréstimos aqui mesmo, sem esperar o fim do bloco.' },
    { l: 7, st: { p: [s1m, S('s2', 'h1', 3, 3), S('s3', 'h2', 3, 3, { mut: true }), RF('m', 's3', true)], h: [h1, h2] }, txt: '<code>&amp;mut s3</code>: empréstimo <b>exclusivo</b>. Enquanto <b>m</b> estiver em uso, ninguém mais lê nem escreve s3, nem a própria dona. Duas partes do programa nunca mexem no mesmo dado ao mesmo tempo.' },
    { l: 8, st: { p: [s1m, S('s2', 'h1', 3, 3), S('s3', 'h3', 4, 8, { mut: true, mudou: true }), RF('m', 's3', true)], h: [h1, { ...h2, livre: true }, h3] }, txt: '<code>push_str</code> precisa de 4 bytes e o bloco tem 3. O String pede um bloco maior (capacidade 8), copia, libera o antigo e atualiza o ponteiro. Uma referência para o bloco antigo agora apontaria para lixo, e é exatamente isso que a regra do <code>&amp;mut</code> exclusivo impede.' },
    { l: 9, st: { p: [s1m, S('s2', 'h1', 3, 3), S('s3', 'h3', 4, 8, { mut: true })], h: [h1, h3], out: 'NES!' }, txt: '<b>m</b> não é mais usado, o empréstimo acabou e s3 pode ser lida de novo. Imprime “NES!”.' },
    { l: 10, st: { p: [{ ...s1m }, S('s2', null, 3, 3, { cls: 'movido', nota: 'drop' }), S('s3', null, 4, 8, { mut: true, cls: 'movido', nota: 'drop' })], h: [{ ...h1, livre: true }, { ...h3, livre: true }], out: 'NES!' }, txt: 'Fim do escopo: s3 e depois s2 saem (ordem inversa da criação), e cada uma libera o seu bloco. s1 não libera nada: foi movida. Sem <code>free</code> manual e sem vazamento.' }
  ];

  passoAPasso({
    raiz: $('#pp-dono'), linhas: L, passos: PASSOS,
    desenha(st, fig) {
      const caixa = v => `<div class="var ${v.cls || ''}${v.mudou ? ' mudou' : ''}" data-k="${v.k}" ${v.nota ? `data-nota="${v.nota}"` : ''}>
        <span class="nome">${esc(v.nome)} ${v.mut ? '<span class="tag">mut</span>' : ''}</span><span class="tipo">${esc(v.tipo)}</span>
        <div class="campos">${v.campos.map(([t, p]) => `<span class="${p ? 'ptr' : ''}">${esc(t)}</span>`).join('')}</div></div>`;
      const bloco = h => `<div class="bloco${h.livre ? ' livre' : ''}" data-k="${h.k}"><small>${h.end}, cap ${h.cap}</small><span class="chars">${[...h.txt].map(c => `<i>${esc(c)}</i>`).join('')}${'<i class="vazio">·</i>'.repeat(h.cap - h.txt.length)}</span></div>`;
      fig.innerHTML = `<div class="mem2"><div><h5>Pilha</h5><div class="vars">${st.p.map(caixa).join('') || '<span class="tipo" style="color:var(--muted);font-size:14px">(vazia)</span>'}</div></div>
        <div><h5>Heap</h5>${st.h.map(bloco).join('') || '<span class="tipo" style="color:var(--muted);font-size:14px">(nada alocado)</span>'}</div></div>
        ${st.out ? `<div class="erro-box">$ cargo run\n${esc(st.out)}</div>` : ''}`;
      requestAnimationFrame(() => setas(fig, st.p.filter(v => v.ptr).map(v => {
        const de = fig.querySelector(`[data-k="${v.k}"]`);
        return {
          de: v.lado === 'esq' ? de : de && de.querySelector('.ptr'),
          para: fig.querySelector(`[data-k="${v.ptr}"]`),
          tipo: v.seta || 'dono', lado: v.lado, tracejado: (v.cls || '').includes('movido')
        };
      })));
    }
  });

  // ---------- erros ----------
  const E = [
    { n: 'usar depois do move', src: ['let s1 = String::from("NES");', 'let s2 = s1;', 'println!("{s1}");'], err: [
      'error[E0382]: borrow of moved value: `s1`', ' --> src/main.rs:4:15', '  |',
      '2 |     let s1 = String::from("NES");',
      '  | ' + sp(8) + '-- move occurs because `s1` has type `String`, which does not implement the `Copy` trait',
      '3 |     let s2 = s1;', '  | ' + sp(13) + '-- value moved here',
      '4 |     println!("{s1}");', '  | ' + sp(14) + '^^^^ value borrowed here after move'], cod: 'E0382' },
    { n: 'ler durante um &mut', src: ['let mut s3 = String::from("NES");', 'let m = &mut s3;', 'println!("{s3}");', 'm.push_str("!");'], err: [
      'error[E0502]: cannot borrow `s3` as immutable because it is also borrowed as mutable', ' --> src/main.rs:4:15', '  |',
      '3 |     let m = &mut s3;', '  | ' + sp(12) + '------- mutable borrow occurs here',
      '4 |     println!("{s3}");', '  | ' + sp(14) + '^^^^ immutable borrow occurs here',
      '5 |     m.push_str("!");', '  | ' + sp(4) + '- mutable borrow later used here'], cod: 'E0502' },
    { n: 'dois &mut ao mesmo tempo', src: ['let mut s = String::new();', 'let a = &mut s;', 'let b = &mut s;', "a.push('N');"], err: [
      'error[E0499]: cannot borrow `s` as mutable more than once at a time', ' --> src/main.rs:4:13', '  |',
      '3 |     let a = &mut s;', '  | ' + sp(12) + '------ first mutable borrow occurs here',
      '4 |     let b = &mut s;', '  | ' + sp(12) + '^^^^^^ second mutable borrow occurs here',
      "5 |     a.push('N');", '  | ' + sp(4) + '- first borrow later used here'], cod: 'E0499' },
    { n: 'referência que vive mais que o dono', src: ['let r;', '{', '    let s = String::from("NES");', '    r = &s;', '}', 'println!("{r}");'], err: [
      'error[E0597]: `s` does not live long enough', ' --> src/main.rs:5:13', '  |',
      '4 |         let s = String::from("NES");', '  | ' + sp(12) + '- binding `s` declared here',
      '5 |         r = &s;', '  | ' + sp(12) + '^^ borrowed value does not live long enough',
      '6 |     }', '  | ' + sp(4) + '- `s` dropped here while still borrowed',
      '7 |     println!("{r}");', '  | ' + sp(14) + '--- borrow later used here'], cod: 'E0597' }
  ];
  const cor = l => {
    if (/^error/.test(l)) return `<span class="e">${esc(l)}</span>`;
    const m = l.match(/^(\s*\d*\s*\||\s*-->)(.*)$/);
    if (m) {
      const resto = esc(m[2]).replace(/(\^+[^]*)$/, '<span class="e">$1</span>');
      return `<span class="a">${esc(m[1])}</span>${resto}`;
    }
    return esc(l);
  };
  const out = $('#dono-erro');
  function mostra(i) {
    const e = E[i];
    $$('#dono-erros button').forEach((b, j) => b.classList.toggle('on', i === j));
    out.innerHTML = `<span class="d">// dentro de fn main()</span>\n${e.src.map(realce).join('\n')}\n\n<span class="p">$</span> cargo build\n${e.err.map(cor).join('\n')}\n\nFor more information about this error, try \`rustc --explain ${e.cod}\`.`;
  }
  $('#dono-erros').innerHTML = E.map((e, i) => `<button data-i="${i}">${esc(e.n)}</button>`).join('');
  $$('#dono-erros button').forEach(b => b.addEventListener('click', () => mostra(+b.dataset.i)));
  mostra(0);
}
