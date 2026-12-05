'use strict';
// Controle: botões, strobe em $4016 e o registrador de deslocamento saindo bit a bit.
{
  const { $, $$ } = NES;
  const NOMES = ['A', 'B', 'Select', 'Start', 'Cima', 'Baixo', 'Esq.', 'Dir.'];
  const CURTO = ['A', 'B', 'Sel', 'Sta', '↑', '↓', '←', '→'];
  const TECLAS = { x: 0, X: 0, z: 1, Z: 1, Shift: 2, Enter: 3, ArrowUp: 4, ArrowDown: 5, ArrowLeft: 6, ArrowRight: 7 };
  let botoes = 0b00000001 | 0b10000000, reg = 0, lidas = 0, travado = false;
  const svg = $('#pad-svg'), wrap = $('#pad-wrap');

  const dpad = (cx, cy) => {
    const s = 26, l = 30;
    const parte = (bit, x, y, w, h, seta) => `<g class="pbtn" data-b="${bit}"><rect class="f" x="${x}" y="${y}" width="${w}" height="${h}" rx="4" fill="#26282a"/><path d="${seta}" fill="#8b8e91"/></g>`;
    return parte(4, cx - s / 2, cy - s / 2 - l, s, l, `M${cx - 6} ${cy - l + 2} L${cx + 6} ${cy - l + 2} L${cx} ${cy - l - 7} Z`) +
      parte(5, cx - s / 2, cy + s / 2, s, l, `M${cx - 6} ${cy + l - 2} L${cx + 6} ${cy + l - 2} L${cx} ${cy + l + 7} Z`) +
      parte(6, cx - s / 2 - l, cy - s / 2, l, s, `M${cx - l + 2} ${cy - 6} L${cx - l + 2} ${cy + 6} L${cx - l - 7} ${cy} Z`) +
      parte(7, cx + s / 2, cy - s / 2, l, s, `M${cx + l - 2} ${cy - 6} L${cx + l - 2} ${cy + 6} L${cx + l + 7} ${cy} Z`) +
      `<rect x="${cx - s / 2}" y="${cy - s / 2}" width="${s}" height="${s}" fill="#26282a"/><circle cx="${cx}" cy="${cy}" r="7" fill="#1c1d1f"/>`;
  };
  const pilula = (bit, x, y, txt) => `<g class="pbtn" data-b="${bit}"><rect class="f" x="${x}" y="${y}" width="58" height="18" rx="9" fill="#55585b"/><text x="${x + 29}" y="${y + 38}" text-anchor="middle" font-size="12" font-family="IBM Plex Sans, system-ui" font-weight="600" fill="#55585b">${txt}</text></g>`;
  const redondo = (bit, cx, cy, txt) => `<g class="pbtn" data-b="${bit}"><circle cx="${cx}" cy="${cy + 3}" r="27" fill="#7d1020"/><circle class="f" cx="${cx}" cy="${cy}" r="27" fill="#d0243a"/><text x="${cx}" y="${cy + 50}" text-anchor="middle" font-size="15" font-family="IBM Plex Sans, system-ui" font-weight="700" fill="#55585b">${txt}</text></g>`;
  svg.innerHTML = `
    <rect x="12" y="14" width="496" height="186" rx="80" fill="#e8e6e0" stroke="#b9b6ad" stroke-width="2"/>
    <rect x="22" y="24" width="476" height="166" rx="72" fill="none" stroke="#d3d0c8" stroke-width="2"/>
    ${dpad(120, 106)}
    ${pilula(2, 200, 116, 'SELECT')}${pilula(3, 268, 116, 'START')}
    ${redondo(1, 360, 102, 'B')}${redondo(0, 434, 102, 'A')}
    <text class="dica" x="260" y="64" text-anchor="middle">clique aqui e use o teclado</text>`;
  const pbtns = $$('.pbtn', svg);

  const PRESSIONADO = { 0: '#ff5c70', 1: '#ff5c70', 2: '#e1e4e6', 3: '#e1e4e6', 4: '#5f6366', 5: '#5f6366', 6: '#5f6366', 7: '#5f6366' };
  const NORMAL = { 0: '#d0243a', 1: '#d0243a', 2: '#55585b', 3: '#55585b', 4: '#26282a', 5: '#26282a', 6: '#26282a', 7: '#26282a' };

  function celula(lbl, v, cls = '') { return `<div class="${v ? 'um' : ''} ${cls}"><span>${lbl}</span><b>${v}</b></div>`; }
  function pinta(saiu = -1) {
    pbtns.forEach(g => { const b = +g.dataset.b; g.querySelector('.f').setAttribute('fill', (botoes >> b) & 1 ? PRESSIONADO[b] : NORMAL[b]); });
    $('#pad-botoes').innerHTML = CURTO.map((n, i) => celula(n, (botoes >> i) & 1)).join('');
    $('#pad-reg').innerHTML = Array.from({ length: 8 }, (_, i) => {
      const k = lidas + i, lbl = !travado ? '?' : k < 8 ? CURTO[k] : '—';
      return celula(lbl, travado ? (reg >> i) & 1 : 0, i === 0 && travado ? 'sai' : '');
    }).join('');
    if (saiu >= 0) { const r = $('#pad-reg'); r.classList.add('anda'); requestAnimationFrame(() => requestAnimationFrame(() => r.classList.remove('anda'))); }
  }
  const log = $('#pad-log');
  function registra(txt, um) { const li = document.createElement('li'); li.textContent = txt; if (um) li.className = 'um'; log.appendChild(li); while (log.children.length > 12) log.firstChild.remove(); }

  function strobe() { reg = botoes; lidas = 0; travado = true; log.innerHTML = ''; registra('$4016 ← 1, ← 0: foto tirada'); pinta(); }
  function ler() {
    if (!travado) strobe();
    const bit = reg & 1;
    const qual = lidas < 8 ? NOMES[lidas] : 'depois do 8º';
    reg = (reg >> 1) | 0x80; lidas++;
    registra(`leitura ${lidas}: ${qual} = ${bit}`, bit);
    pinta(0);
  }

  const aperta = (b, on) => { botoes = on ? botoes | (1 << b) : botoes & ~(1 << b); pinta(); };
  pbtns.forEach(g => {
    const b = +g.dataset.b;
    g.addEventListener('pointerdown', e => { e.preventDefault(); wrap.focus(); aperta(b, !((botoes >> b) & 1)); });
  });
  wrap.addEventListener('keydown', e => { if (e.key in TECLAS) { e.preventDefault(); aperta(TECLAS[e.key], true); } });
  wrap.addEventListener('keyup', e => { if (e.key in TECLAS) { e.preventDefault(); aperta(TECLAS[e.key], false); } });
  $('#pad-strobe').addEventListener('click', strobe);
  $('#pad-ler').addEventListener('click', ler);
  $('#pad-8').addEventListener('click', () => { strobe(); for (let i = 0; i < 8; i++) ler(); });
  strobe();
}
