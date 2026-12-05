'use strict';
// Sprites: caranguejo andando, fila de moedas, OAM ao vivo e o limite de 8 por linha.
{
  const { $, $$, h2, laco, grupo, MUNDO, compor, caranguejoOAM, reduz } = NES;
  const N = MUNDO.nts[0];
  const cv = $('#spr-canvas'), ctx = cv.getContext('2d');
  const tbody = $('#spr-oam'), luz = $('#spr-hit'), perd = $('#spr-perdidos');
  let modo = 'limite', moedas = true, x = 30, dir = 1, passo = 0, quadro = 0, acc = 0;

  const descr = i => (i < 4 ? ['caranguejo, cima esq.', 'caranguejo, cima dir.', 'caranguejo, baixo esq.', 'caranguejo, baixo dir.'][i] : `moeda ${i - 3}`);
  const linhas = [];
  function montar() {
    const n = moedas ? 14 : 4;
    tbody.innerHTML = Array.from({ length: n }, (_, i) => `<tr><td>${i}</td><td></td><td></td><td></td><td></td><td></td></tr>`).join('') + `<tr><td>${n}–63</td><td>$FF</td><td colspan="3">vazios: Y = $FF fica abaixo da tela</td><td></td></tr>`;
    linhas.length = 0;
    $$('tr', tbody).slice(0, n).forEach(tr => linhas.push({ tr, td: $$('td', tr), ant: [] }));
  }

  function oam() {
    const o = caranguejoOAM(Math.round(x), 192, dir < 0, passo);
    const nomes = [0, 1, 2, 3];
    if (moedas) {
      const y = 100 + Math.round(Math.sin(quadro / 14) * 3);
      for (let j = 0; j < 10; j++) {
        const k = modo === 'rodizio' ? (j + quadro) % 10 : j;
        o.push({ y: y - 1, t: 6, a: 1, x: 18 + k * 23 });
        nomes.push(4 + k);
      }
    }
    return { o, nomes };
  }

  function quadroNovo() {
    quadro++;
    x += dir * 0.7;
    if (x > 232) dir = -1;
    if (x < 6) dir = 1;
    if (quadro % 9 === 0) passo ^= 1;
  }

  function desenhar() {
    const { o, nomes } = oam();
    const { out, hit, fora } = compor(N, o, modo !== 'livre');
    ctx.putImageData(new ImageData(out, 256, 240), 0, 0);
    luz.classList.toggle('on', hit);
    luz.textContent = hit ? 'sprite 0 hit: sim' : 'sprite 0 hit: não';
    const perdidas = [...fora].map(i => nomes[i] - 3).sort((a, b) => a - b);
    perd.textContent = perdidas.length ? `Fora desta imagem: moedas ${perdidas.join(' e ')} (passaram de 8 na linha)` : (moedas ? 'Todas as 10 moedas desenhadas' : 'Só o caranguejo na tela');
    linhas.forEach((l, i) => {
      const s = o[i]; if (!s) return;
      const v = [h2(s.y), h2(s.t), h2(s.a), h2(s.x), descr(nomes[i])];
      v.forEach((val, j) => {
        const td = l.td[j + 1];
        const txt = j < 4 ? '$' + val : val;
        if (td.textContent !== txt) {
          td.textContent = txt;
          if (l.ant.length && j < 4) { td.classList.add('mudou'); clearTimeout(td._t); td._t = setTimeout(() => td.classList.remove('mudou'), 260); }
        }
      });
      l.ant = v;
      l.tr.classList.toggle('fora', fora.has(i));
    });
  }

  montar(); desenhar();
  laco(cv, dt => {
    if (reduz) return;
    acc += dt;
    let mudou = false;
    while (acc >= 1000 / 60) { acc -= 1000 / 60; quadroNovo(); mudou = true; }
    if (mudou) desenhar();
  });
  $('#spr-moedas').addEventListener('change', e => { moedas = e.target.checked; montar(); desenhar(); });
  grupo($('.spr-ctrl .seg'), 'spr', v => { modo = v; desenhar(); });
  if (reduz) {
    // sem animação: passos manuais clicando na tela
    cv.parentElement.addEventListener('click', () => { for (let i = 0; i < 6; i++) quadroNovo(); desenhar(); });
  }
}
