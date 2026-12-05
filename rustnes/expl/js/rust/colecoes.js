'use strict';
// Vec crescendo (ponteiro, tamanho, capacidade) e slices como janela sobre um array.
{
  const { $, setas, realce } = R;
  const h2 = v => v.toString(16).toUpperCase().padStart(2, '0');

  // ---------- Vec ----------
  const VALS = [0x4E, 0x45, 0x53, 0x1A, 0x02, 0x01, 0x01, 0x00, 0x78, 0xD8, 0xA9, 0x10, 0x8D, 0x00, 0x20, 0xA2, 0xFF, 0x9A, 0xAD, 0x02, 0x20, 0x10, 0xFB];
  let v = [], cap = 0, end = 0x7a00, velho = null, tVelho = 0;
  const fig = $('#vec-fig'), txt = $('#vec-txt');
  const bloco = (k, addr, dados, c, cls = '') => `<div class="vec-bloco ${cls}" data-k="${k}"><small>heap ${'0x' + addr.toString(16)}, ${c} bytes</small><div class="cel">${Array.from({ length: c }, (_, i) => `<i class="${i < dados.length ? 'usado' : ''}">${i < dados.length ? h2(dados[i]) : ''}</i>`).join('')}</div></div>`;
  function pinta() {
    fig.innerHTML = `<div class="vec-pilha" data-k="vp"><b>v: Vec&lt;u8&gt;</b><span class="ptr-v">ptr ${cap ? '0x' + end.toString(16) : '(nenhum)'}</span><span>len ${v.length}</span><span>cap ${cap}</span></div>
      <div class="vec-heap">${cap ? bloco('b' + end, end, v, cap) : '<span class="tipo" style="color:var(--muted);font-size:14px">Vec vazio não aloca nada no heap.</span>'}${velho ? bloco('velho', velho.end, velho.dados, velho.cap, 'velho') : ''}</div>`;
    requestAnimationFrame(() => setas(fig, cap ? [{ de: fig.querySelector('.vec-pilha'), para: fig.querySelector(`[data-k="b${end}"]`), tipo: 'dono', lado: 'baixo' }] : []));
  }
  $('#vec-push').addEventListener('click', () => {
    if (v.length >= 32) { txt.innerHTML = 'Chega por aqui: o desenho só mostra até 32 bytes. Na prática o Vec continuaria dobrando.'; return; }
    const x = VALS[v.length % VALS.length];
    clearTimeout(tVelho); velho = null;
    if (v.length === cap) {
      const novaCap = cap ? cap * 2 : 8;
      if (cap) velho = { end, dados: [...v], cap };
      end += 0x40 + cap * 2;
      cap = novaCap;
      v.push(x); pinta();
      txt.innerHTML = velho
        ? `Cheio (${velho.cap} de ${velho.cap}). O Vec pediu um bloco de <b>${cap}</b> bytes, copiou os ${velho.cap} antigos, liberou o bloco velho e só então colocou <b>${h2(x)}</b>. Por isso referências para dentro de um Vec não podem existir enquanto ele cresce.`
        : `Primeiro <code>push</code>: o Vec aloca 8 bytes de uma vez (o mínimo para <code>u8</code>) e guarda <b>${h2(x)}</b>.`;
      if (velho) tVelho = setTimeout(() => { velho = null; pinta(); }, 1600);
      return;
    }
    v.push(x); pinta();
    txt.innerHTML = `<code>push(0x${h2(x)})</code>: ainda há espaço (${v.length} de ${cap}), então só escreve e aumenta len. Nada é copiado.`;
  });
  $('#vec-pop').addEventListener('click', () => {
    clearTimeout(tVelho); velho = null;
    if (!v.length) { pinta(); txt.innerHTML = '<code>pop()</code> num Vec vazio devolve <b>None</b>: nada de erro, nada de lixo.'; return; }
    const x = v.pop(); pinta();
    txt.innerHTML = `<code>pop()</code> devolve <b>Some(0x${h2(x)})</b> e diminui len. A capacidade continua ${cap}: o Vec não devolve memória sozinho (há <code>shrink_to_fit</code> para isso).`;
  });
  $('#vec-limpa').addEventListener('click', () => { clearTimeout(tVelho); v = []; cap = 0; velho = null; pinta(); txt.innerHTML = '<code>Vec::new()</code> começa com len 0 e cap 0, sem alocar nada.'; });
  [0, 1, 2].forEach(() => $('#vec-push').click());
  txt.innerHTML = 'Três <code>push</code> já feitos: len 3, capacidade 8. Continue empurrando até encher.';

  // ---------- slice ----------
  const ROM = [0x4E, 0x45, 0x53, 0x1A, 0x02, 0x01, 0x01, 0x00, 0x78, 0xD8, 0xA9, 0x10, 0x8D, 0x00, 0x20, 0xA2];
  const arr = $('#sl-arr'), ia = $('#sl-a'), ib = $('#sl-b');
  function slice() {
    const a = +ia.value, b = +ib.value;
    $('#sl-av').textContent = a; $('#sl-bv').textContent = b;
    arr.innerHTML = ROM.map((x, i) => `<i class="${i >= a && i < b ? 'dentro' : ''}">${h2(x)}<small>${i}</small></i>`).join('');
    $('#sl-code').innerHTML = realce(`let rom: [u8; 16] = [...];\nlet s: &[u8] = &rom[${a}..${b}];`);
    if (a > b) {
      $('#sl-txt').innerHTML = `<span style="color:var(--err);font-weight:600">panic: slice index starts at ${a} but ends at ${b}</span>. Compila, mas o programa para ao rodar: Rust confere os limites e nunca lê fora do array. Para não parar, use <code>rom.get(${a}..${b})</code>, que devolve <b>None</b>.`;
      return;
    }
    if (a === b) { $('#sl-txt').innerHTML = `<b>s</b> é um slice vazio: aponta para <code>rom[${a}]</code> com tamanho 0. É válido.`; return; }
    $('#sl-txt').innerHTML = `<b>s</b> é um ponteiro para <code>rom[${a}]</code> com tamanho <b>${b - a}</b>. Nada foi copiado. ${a === 0 && b === 4 ? 'Estes 4 bytes são a assinatura do iNES: N, E, S e $1A.' : a === 4 && b === 6 ? 'Estes são os tamanhos de PRG e CHR do cabeçalho.' : `<code>s[0]</code> é ${h2(ROM[a] ?? 0)}.`}`;
  }
  ia.addEventListener('input', slice); ib.addEventListener('input', slice);
  slice();
}
