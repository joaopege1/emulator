'use strict';
// Rolagem: janela de 256×240 sobre as 4 nametables lógicas, com espelhamento.
{
  const { $, h2, laco, grupo, canvasNT, reduz } = NES;
  const mundo = $('#rol-mundo'), mctx = mundo.getContext('2d');
  const jan = $('#rol-janela'), jctx = jan.getContext('2d');
  const tv = $('#rol-tv'), tctx = tv.getContext('2d');
  const rx = $('#rol-x'), ry = $('#rol-y'), auto = $('#rol-auto');
  let esp = 'v', sx = 0, sy = 0, acc = 0;
  const MAPA = { v: ['A', 'B', 'A', 'B'], h: ['A', 'A', 'B', 'B'] };
  const END = ['$2000', '$2400', '$2800', '$2C00'];

  function mundoPinta() {
    const m = MAPA[esp];
    m.forEach((t, i) => mctx.drawImage(canvasNT(t === 'A' ? 0 : 1), (i & 1) * 256, (i >> 1) * 240));
    $('#rol-rotulos').innerHTML = m.map((t, i) => {
      const orig = m.indexOf(t);
      return orig === i ? `<div><b>${END[i]}</b><span>tela ${t} (VRAM ${t === 'A' ? '$000' : '$400'})</span></div>`
        : `<div class="copia"><b>${END[i]}</b><span>espelho de ${END[orig]}</span></div>`;
    }).join('');
  }
  const pedacos = () => {
    const out = [];
    for (const [ox, w] of [[sx, Math.min(256, 512 - sx)], [0, 256 - Math.min(256, 512 - sx)]]) {
      if (w <= 0) continue;
      for (const [oy, h] of [[sy, Math.min(240, 480 - sy)], [0, 240 - Math.min(240, 480 - sy)]]) {
        if (h <= 0) continue;
        out.push([ox, oy, w, h, ox === sx ? 0 : 256 - w, oy === sy ? 0 : 240 - h]);
      }
    }
    return out;
  };
  function desenhar() {
    // janela sobre o mundo
    jctx.clearRect(0, 0, 512, 480);
    jctx.fillStyle = 'rgba(0,0,0,.5)'; jctx.fillRect(0, 0, 512, 480);
    const ps = pedacos();
    ps.forEach(([x, y, w, h]) => jctx.clearRect(x, y, w, h));
    jctx.strokeStyle = '#ff3b4e'; jctx.lineWidth = 4;
    ps.forEach(([x, y, w, h]) => jctx.strokeRect(x + 2, y + 2, w - 4, h - 4));
    // a TV
    ps.forEach(([x, y, w, h, dx, dy]) => tctx.drawImage(mundo, x, y, w, h, dx, dy, w, h));
    // registradores
    const nn = (sx >= 256 ? 1 : 0) | (sy >= 240 ? 2 : 0), yy = sy % 240;
    const cX = (sx >> 3) & 31, fX = sx & 7, cY = yy >> 3, fY = yy & 7;
    const campos = [['y', fY, 3, 'var(--c-apu)', 'y fino'], ['N', nn, 2, 'var(--red)', 'nametable'], ['Y', cY, 5, 'var(--c-cart)', 'Y grosso (linha de tile)'], ['X', cX, 5, 'var(--c-cpu)', 'X grosso (coluna de tile)']];
    let bits = '<i style="background:var(--c-off)">0</i>';
    campos.forEach(([, v, n, c]) => { for (let b = n - 1; b >= 0; b--) bits += `<i style="background:${c}">${(v >> b) & 1}</i>`; });
    const v = (fY << 12) | (nn << 10) | (cY << 5) | cX;
    $('#rol-bits').innerHTML = `registrador v = $${((v >> 8) & 0x7F).toString(16).toUpperCase().padStart(2, '0')}${h2(v)}
      <div class="bits">${bits}<span style="width:10px"></span>x fino: ${[2, 1, 0].map(b => `<i style="background:var(--c-ppu)">${(fX >> b) & 1}</i>`).join('')}</div>
      <div class="leg">${campos.map(([, , , c, n]) => `<span style="--cor:${c}">${n}</span>`).join('')}<span style="--cor:var(--c-ppu)">x fino (3 bits à parte)</span></div>`;
    rx.value = sx; ry.value = sy;
    $('#rol-xv').textContent = sx; $('#rol-yv').textContent = sy;
  }

  rx.addEventListener('input', () => { sx = +rx.value; auto.checked = false; desenhar(); });
  ry.addEventListener('input', () => { sy = +ry.value; desenhar(); });
  grupo($('#rolagem .rol-dir .seg'), 'esp', v => { esp = v; mundoPinta(); desenhar(); });
  if (reduz) auto.checked = false;
  laco(mundo, dt => {
    if (!auto.checked) return;
    acc += dt * 0.06;
    const n = Math.floor(acc); if (!n) return;
    acc -= n; sx = (sx + n) % 512; desenhar();
  });
  mundoPinta(); desenhar();
}
