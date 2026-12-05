'use strict';
// Editor de tile: pinte pixels de 2 bits e veja os dois planos de bytes.
{
  const { $, $$, h2, css, BGPAL, SPRPAL, MUNDO } = NES;
  const PRESETS = {
    'caranguejo': ['1.1..1.1', '121..121', '.1.33.1.', '.122221.', '12222221', '12222221', '.1.11.1.', '1.1..1.1'],
    'letra R': ['........', '.1111...', '.1...1..', '.1...1..', '.1111...', '.1.1....', '.1..1...', '.1...1..'],
    'degraus': ['00112233', '00112233', '01122330', '01122330', '11223300', '11223300', '12233001', '12233001'],
    'caixa da cena': null,
    'vazio': ['........', '........', '........', '........', '........', '........', '........', '........']
  };
  const PALS = [...BGPAL.map((p, i) => ({ p, nome: `fundo ${i}` })), { p: SPRPAL[0], nome: 'sprite 0' }];

  const px = new Uint8Array(64);
  let pincel = 2, pal = 4, alvo = -1, pintando = false;
  const grade = $('#tile-grade'), bytesEl = $('#tile-bytes'), expl = $('#tile-explica');
  grade.innerHTML = Array.from({ length: 64 }, (_, i) => `<div data-i="${i}"><span></span></div>`).join('');
  const celulas = $$('div', grade);

  function carregar(nome) {
    let linhas = PRESETS[nome];
    if (!linhas) {
      const id = MUNDO.nts[0].nt[22 * 32 + 16], t = MUNDO.tiles[id];
      for (let i = 0; i < 64; i++) px[i] = t[i];
      pal = 2;
    } else {
      linhas.forEach((l, y) => [...l].forEach((c, x) => { px[y * 8 + x] = c === '.' ? 0 : +c; }));
      if (nome === 'caranguejo') pal = 4;
    }
    montarPaletas(); desenhar();
  }

  const corDe = v => css(PALS[pal].p[v]);

  function montarPincel() {
    $('#tile-pinceis').innerHTML = [0, 1, 2, 3].map(v => `<button class="pincel" aria-pressed="${v === pincel}" data-v="${v}" style="background:${corDe(v)}" aria-label="valor ${v}">${v}</button>`).join('');
    $$('#tile-pinceis button').forEach(b => b.addEventListener('click', () => { pincel = +b.dataset.v; montarPincel(); }));
  }
  function montarPaletas() {
    $('#tile-paletas').innerHTML = PALS.map((q, i) => `<button class="pal-btn" aria-pressed="${i === pal}" data-i="${i}" title="paleta de ${q.nome}" aria-label="paleta de ${q.nome}">${q.p.map(c => `<i style="background:${css(c)}"></i>`).join('')}</button>`).join('');
    $$('#tile-paletas button').forEach(b => b.addEventListener('click', () => { pal = +b.dataset.i; montarPaletas(); desenhar(); }));
    montarPincel();
  }

  function desenhar() {
    celulas.forEach((c, i) => {
      c.style.background = corDe(px[i]);
      c.firstChild.textContent = px[i];
      c.classList.toggle('alvo', i === alvo);
    });
    const ax = alvo % 8, ay = alvo >> 3;
    const plano = (k) => {
      let s = `<div><h4>Plano ${k}: bytes ${k * 8}–${k * 8 + 7} (bit ${k ? 'alto' : 'baixo'})</h4>`;
      for (let y = 0; y < 8; y++) {
        let byte = 0, bits = '';
        for (let x = 0; x < 8; x++) {
          const b = (px[y * 8 + x] >> k) & 1;
          byte |= b << (7 - x);
          bits += `<i class="${b ? 'um' : ''}${alvo >= 0 && y === ay && x === ax ? ' alvo' : ''}">${b}</i>`;
        }
        s += `<div class="lin${alvo >= 0 && y === ay ? ' on' : ''}"><span class="bits">${bits}</span><span class="hx">$${h2(byte)}</span></div>`;
      }
      return s + '</div>';
    };
    bytesEl.innerHTML = plano(0) + plano(1);
    if (alvo >= 0) {
      const v = px[alvo], lo = v & 1, hi = v >> 1;
      expl.innerHTML = `Pixel (${ax}, ${ay}) vale <b>${v}</b>: bit ${7 - ax} do byte ${ay + 8} (plano 1) = ${hi}, bit ${7 - ax} do byte ${ay} (plano 0) = ${lo}. ${hi}×2 + ${lo} = ${v}. ${v === 0 ? 'Valor 0: transparente, aparece a cor de fundo.' : `Com esta paleta, vira a cor $${h2(PALS[pal].p[v])} do NES.`}`;
    } else {
      expl.innerHTML = 'Passe o mouse num pixel para ver de onde vem o valor dele. Clique e arraste para pintar com o pincel escolhido.';
    }
  }

  const celula = e => {
    const r = grade.getBoundingClientRect();
    const x = Math.floor((e.clientX - r.left) / r.width * 8), y = Math.floor((e.clientY - r.top) / r.height * 8);
    return x >= 0 && x < 8 && y >= 0 && y < 8 ? y * 8 + x : -1;
  };
  grade.addEventListener('pointerdown', e => {
    pintando = true; grade.setPointerCapture(e.pointerId);
    const i = celula(e); if (i >= 0) { px[i] = pincel; alvo = i; desenhar(); }
  });
  grade.addEventListener('pointermove', e => {
    const i = celula(e); if (i < 0) return;
    if (pintando && px[i] !== pincel) px[i] = pincel;
    if (i !== alvo || pintando) { alvo = i; desenhar(); }
  });
  const solta = () => { pintando = false; };
  grade.addEventListener('pointerup', solta);
  grade.addEventListener('pointercancel', solta);
  grade.addEventListener('pointerleave', () => { if (!pintando) { alvo = -1; desenhar(); } });

  $('#tile-presets').innerHTML = Object.keys(PRESETS).map(n => `<button data-n="${n}">${n}</button>`).join('');
  $$('#tile-presets button').forEach(b => b.addEventListener('click', () => carregar(b.dataset.n)));
  carregar('caranguejo');
  alvo = 19; desenhar();
}
