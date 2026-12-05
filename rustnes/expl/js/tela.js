'use strict';
// Nametable, atributos e paleta: explorar a cena tile por tile.
{
  const { $, h2, h4, css, PAL, BGPAL, PALNOME, MUNDO, grupo } = NES;
  const N = MUNDO.nts[0];
  const cv = $('#tela-canvas'), ctx = cv.getContext('2d'), svg = $('#tela-svg');
  const zoom = $('#tela-zoom').getContext('2d'), chr = $('#tela-chr'), cctx = chr.getContext('2d');
  $('#tela-ntiles').textContent = new Set(N.nt).size;

  // pattern table de fundo: 16×16 tiles (só os desta cena, na ordem em que aparecem)
  const usados = [...new Set(N.nt)].sort((a, b) => a - b);
  const posChr = new Map(usados.map((id, i) => [id, i]));
  const CINZA = [[0, 0, 0], [85, 85, 85], [170, 170, 170], [255, 255, 255]];
  const altChr = Math.ceil(usados.length / 16) * 8;
  chr.height = altChr;
  {
    const img = cctx.createImageData(128, altChr);
    usados.forEach((id, i) => {
      const t = MUNDO.tiles[id], tx = (i % 16) * 8, ty = (i >> 4) * 8;
      for (let y = 0; y < 8; y++) for (let x = 0; x < 8; x++) {
        const k = CINZA[t[y * 8 + x]], o = ((ty + y) * 128 + tx + x) * 4; // linha de 128 px
        img.data[o] = k[0]; img.data[o + 1] = k[1]; img.data[o + 2] = k[2]; img.data[o + 3] = 255;
      }
    });
    cctx.putImageData(img, 0, 0);
  }
  const chrBase = cctx.getImageData(0, 0, 128, altChr);

  let modo = 'cor', col = 16, row = 22;
  const CORBLOCO = ['#b5651d', '#4aa3df', '#e8a33d', '#3c9a3c'];

  function pintarTela() {
    const img = ctx.createImageData(256, 240), d = img.data;
    for (let i = 0; i < 256 * 240; i++) {
      const x = i & 255, y = i >> 8, v = N.px[i], p = N.blk[(y >> 4) * 16 + (x >> 4)];
      let k;
      if (modo === 'cor') k = PAL[v ? BGPAL[p][v] : BGPAL[0][0]];
      else if (modo === 'indice') k = CINZA[v];
      else { const base = CORBLOCO[p]; const r = parseInt(base.slice(1, 3), 16), g = parseInt(base.slice(3, 5), 16), b = parseInt(base.slice(5, 7), 16); const f = [0.35, 0.6, 0.8, 1][v]; k = [r * f, g * f, b * f]; }
      d[i * 4] = k[0]; d[i * 4 + 1] = k[1]; d[i * 4 + 2] = k[2]; d[i * 4 + 3] = 255;
    }
    ctx.putImageData(img, 0, 0);
  }

  function overlay() {
    let s = '';
    if ($('#tela-grade').checked) {
      for (let x = 8; x < 256; x += 8) s += `<line x1="${x}" y1="0" x2="${x}" y2="240" stroke="rgba(255,255,255,.28)" stroke-width="1" vector-effect="non-scaling-stroke"/>`;
      for (let y = 8; y < 240; y += 8) s += `<line x1="0" y1="${y}" x2="256" y2="${y}" stroke="rgba(255,255,255,.28)" stroke-width="1" vector-effect="non-scaling-stroke"/>`;
    }
    if ($('#tela-blocos').checked) {
      const ax = col >> 2, ay = row >> 2;
      s += `<rect x="${ax * 32}" y="${ay * 32}" width="32" height="32" fill="none" stroke="#fff" stroke-width="2" stroke-dasharray="4 3" vector-effect="non-scaling-stroke"/>`;
      s += `<rect x="${(col >> 1) * 16}" y="${(row >> 1) * 16}" width="16" height="16" fill="rgba(255,255,255,.18)" stroke="#fff" stroke-width="1.5" vector-effect="non-scaling-stroke"/>`;
    }
    s += `<rect x="${col * 8}" y="${row * 8}" width="8" height="8" fill="none" stroke="#ff3b4e" stroke-width="2.5" vector-effect="non-scaling-stroke"/>`;
    svg.innerHTML = s;
  }

  function info() {
    const id = N.nt[row * 32 + col], ax = col >> 2, ay = row >> 2, ab = N.at[ay * 8 + ax];
    const q = ((row >> 1) & 1) * 2 + ((col >> 1) & 1), p = (ab >> (q * 2)) & 3;
    const ntAddr = 0x2000 + row * 32 + col, atAddr = 0x23C0 + ay * 8 + ax;
    $('#tela-info').innerHTML = `<div class="grande">Tile (${col}, ${row})</div>
      <dl>
        <dt>nametable</dt><dd>$${h4(ntAddr)} = $${h2(posChr.get(id))}</dd>
        <dt>atributo</dt><dd>$${h4(atAddr)} = $${h2(ab)}</dd>
        <dt>paleta</dt><dd>${p}, ${PALNOME[p]}</dd>
        <dt>no CHR</dt><dd>$${h4(posChr.get(id) * 16)}–$${h4(posChr.get(id) * 16 + 15)}</dd>
      </dl>`;
    const t = MUNDO.tiles[id], img = zoom.createImageData(8, 8);
    for (let i = 0; i < 64; i++) { const k = PAL[t[i] ? BGPAL[p][t[i]] : BGPAL[0][0]]; img.data[i * 4] = k[0]; img.data[i * 4 + 1] = k[1]; img.data[i * 4 + 2] = k[2]; img.data[i * 4 + 3] = 255; }
    zoom.putImageData(img, 0, 0);
    const nomes = ['bits 1–0: cima esq.', 'bits 3–2: cima dir.', 'bits 5–4: baixo esq.', 'bits 7–6: baixo dir.'];
    $('#tela-attr').innerHTML = `Um byte de atributo cobre 32×32 pixels, em 4 quadrantes de 16×16, com 2 bits cada. Este tile está no quadrante destacado.
      <div class="q">${[0, 1, 2, 3].map(i => `<span class="${i === q ? 'on' : ''}" title="${nomes[i]}">${(ab >> (i * 2)) & 3}</span>`).join('')}</div>
      <div class="cores">${BGPAL[p].map((c, i) => `<i style="background:${css(i ? c : BGPAL[0][0])}">$${h2(i ? c : BGPAL[0][0])}</i>`).join('')}</div>`;
    // destaca o tile na pattern table
    cctx.putImageData(chrBase, 0, 0);
    const i = posChr.get(id);
    cctx.strokeStyle = '#ff3b4e'; cctx.lineWidth = 1;
    cctx.strokeRect((i % 16) * 8 + 0.5, (i >> 4) * 8 + 0.5, 7, 7);
  }

  function escolher(e) {
    const r = cv.getBoundingClientRect();
    const x = Math.floor((e.clientX - r.left) / r.width * 256), y = Math.floor((e.clientY - r.top) / r.height * 240);
    if (x < 0 || x > 255 || y < 0 || y > 239) return;
    const c = x >> 3, w = y >> 3;
    if (c === col && w === row) return;
    col = c; row = w; overlay(); info();
  }
  const tv = cv.parentElement;
  tv.addEventListener('pointermove', escolher);
  tv.addEventListener('pointerdown', escolher);
  $('#tela-grade').addEventListener('change', overlay);
  $('#tela-blocos').addEventListener('change', overlay);
  grupo($('.tela-ctrl .seg'), 'modo', v => { modo = v; pintarTela(); });
  pintarTela(); overlay(); info();
}
