'use strict';
// A placa: chips, trilhas e sinais andando pelos barramentos.
{
  const { $, $$, reduz, laco } = NES;
  const svg = $('#placa');

  const CHIPS = {
    cpu:    { x: 120, y: 170, w: 200, h: 120, nome: 'RP2A03', sub: 'CPU 6502 + APU' },
    ram:    { x: 150, y: 380, w: 140, h: 70,  nome: 'RAM', sub: '2 KB' },
    ppu:    { x: 470, y: 170, w: 200, h: 120, nome: 'RP2C02', sub: 'PPU (vídeo)' },
    vram:   { x: 500, y: 380, w: 140, h: 70,  nome: 'VRAM', sub: '2 KB' },
    prg:    { x: 880, y: 110, w: 160, h: 80,  nome: 'PRG-ROM', sub: 'código' },
    mapper: { x: 900, y: 230, w: 120, h: 60,  nome: 'MAPPER', sub: 'troca bancos' },
    chr:    { x: 880, y: 330, w: 160, h: 80,  nome: 'CHR-ROM', sub: 'desenhos' }
  };
  const CONECT = {
    pad:   { x: 24,  y: 195, w: 76, h: 70, nome: 'CONTROLE' },
    audio: { x: 330, y: 395, w: 90, h: 50, nome: 'ÁUDIO' },
    video: { x: 680, y: 395, w: 90, h: 50, nome: 'VÍDEO' }
  };
  const ROTAS = {
    prg:    'M320 200 H420 V130 H880',
    ppu:    'M320 240 H470',
    ram:    'M220 290 V380',
    pad:    'M120 230 H100',
    nmi:    'M520 170 V150 H260 V170',
    chr:    'M670 200 H780 V370 H880',
    vram:   'M570 290 V380',
    video:  'M670 260 H725 V395',
    audio:  'M300 290 V340 H375 V395',
    mapper: 'M320 200 H420 V130 H862 V260 H900'
  };
  const INFO = {
    cpu: ['CPU: Ricoh 2A03', 'Um 6502 a 1,79 MHz, sem modo decimal. No mesmo chip ficam a APU (som), a DMA de sprites e as portas dos controles. Executa o código do jogo.', 'src/cpu/ e src/apu/', '#cpu'],
    ram: ['RAM: 2 KB', 'Toda a memória de trabalho do jogo: variáveis, a pilha em $0100–$01FF e a cópia dos sprites. Aparece 4 vezes no mapa, de $0000 a $1FFF.', 'bus.rs: ram: [u8; 2048]', '#memoria'],
    ppu: ['PPU: Ricoh 2C02', 'Gera a imagem: 256×240 pixels, 60 vezes por segundo, 3 pontos por ciclo da CPU. A CPU só fala com ela por 8 registradores, de $2000 a $2007.', 'src/ppu/', '#tiles'],
    vram: ['VRAM: 2 KB', 'Guarda duas nametables: qual tile vai em cada uma das 32×30 posições e os atributos de cor. O cartucho decide como as quatro telas lógicas caem nessas duas.', 'ppu/mod.rs: vram: [u8; 2048]', '#tela'],
    prg: ['PRG-ROM', 'O programa do jogo, de 16 KB a 512 KB ou mais. A CPU só enxerga 32 KB de cada vez, em $8000–$FFFF; o resto fica atrás do mapper.', 'cartucho.rs', '#cartucho'],
    chr: ['CHR-ROM ou CHR-RAM', 'Os desenhos: tiles de 8×8 com 2 bits por pixel. A PPU lê daqui direto, pelo barramento dela, sem passar pela CPU.', 'cartucho.rs', '#tiles'],
    mapper: ['Mapper', 'O circuito do cartucho que troca bancos de ROM quando a CPU escreve em $8000–$FFFF. Cada família de cartucho tem o seu.', 'src/mapper/', '#cartucho'],
    pad: ['Portas dos controles', 'Cada controle entrega 8 botões em fila, um bit por leitura de $4016 (ou $4017 para o segundo).', 'controle.rs', '#controle'],
    audio: ['Saída de áudio', 'Os 5 canais da APU misturados num sinal só.', 'apu/mixer', '#som'],
    video: ['Saída de vídeo', 'Um ponto por ciclo da PPU, 341 por linha, 262 linhas por quadro.', 'ppu/mod.rs', '#feixe']
  };
  const PASSOS = [
    { r: 'prg', ida: '$8000', volta: '$A9', on: ['cpu', 'prg'], txt: 'A CPU pede o endereço $8000 e o cartucho devolve $A9, o opcode de LDA.' },
    { r: 'ram', ida: '$0300', volta: '$07', on: ['cpu', 'ram'], txt: 'Variáveis do jogo (vidas, posição, pontos) ficam nos 2 KB de RAM.' },
    { r: 'pad', ida: '$4016', volta: '1', on: ['cpu', 'pad'], txt: 'Cada leitura de $4016 devolve um botão do controle: 1 se estiver apertado.' },
    { r: 'ppu', ida: '$2007 ← $21', on: ['cpu', 'ppu'], txt: 'Para escrever na VRAM a CPU passa pelos registradores da PPU. Ela não enxerga a VRAM.' },
    { r: 'vram', ida: '$2084', volta: '$1F', on: ['ppu', 'vram'], txt: 'A PPU lê na nametable qual tile vai na próxima posição da tela.' },
    { r: 'chr', ida: '$01F0', volta: '8 px', on: ['ppu', 'chr'], txt: 'Com o número do tile, busca o desenho no CHR do cartucho, pelo barramento dela.' },
    { r: 'video', ida: 'pixel', on: ['ppu', 'video'], txt: 'Sai um pixel a cada ciclo da PPU: 256 por linha, 240 linhas.' },
    { r: 'nmi', ida: 'NMI', on: ['ppu', 'cpu'], txt: 'Fim da imagem: a PPU interrompe a CPU (NMI). Começa o vblank, a hora de atualizar a tela.' },
    { r: 'mapper', ida: '$8000 ← 3', on: ['cpu', 'mapper'], txt: 'Escrever na ROM não grava nada: o mapper entende como “mostre o banco 3”.' },
    { r: 'audio', ida: 'som', on: ['cpu', 'audio'], txt: 'A APU, dentro da CPU, mistura 5 canais e manda para a saída de áudio.' }
  ];

  // ---------- desenho ----------
  const pinos = (c) => {
    let s = '';
    for (let x = c.x + 12; x < c.x + c.w - 8; x += 14) {
      s += `<rect x="${x}" y="${c.y - 7}" width="6" height="8" rx="1" fill="var(--gold)"/>`;
      s += `<rect x="${x}" y="${c.y + c.h - 1}" width="6" height="8" rx="1" fill="var(--gold)"/>`;
    }
    return s;
  };
  const chip = (k, c) => {
    const grande = c.h >= 100;
    return `<g class="chip" data-k="${k}" tabindex="0" role="button" aria-label="${INFO[k][0]}">
      ${pinos(c)}
      <rect class="corpo" x="${c.x}" y="${c.y}" width="${c.w}" height="${c.h}" rx="5" fill="var(--chip)" stroke="#000" stroke-width="1"/>
      <circle cx="${c.x + 12}" cy="${c.y + c.h / 2}" r="5" fill="#2a2d2e"/>
      <text class="silk" x="${c.x + c.w / 2}" y="${c.y + c.h / 2 + (grande ? -2 : -4)}" text-anchor="middle" font-size="${grande ? 18 : 13}">${c.nome}</text>
      <text x="${c.x + c.w / 2}" y="${c.y + c.h / 2 + (grande ? 22 : 14)}" text-anchor="middle" font-size="${grande ? 14 : 12}" fill="#a9ada4" font-family="IBM Plex Sans, system-ui">${c.sub}</text>
    </g>`;
  };
  const conector = (k, c) => `<g class="chip" data-k="${k}" tabindex="0" role="button" aria-label="${INFO[k][0]}">
      <rect class="corpo" x="${c.x}" y="${c.y}" width="${c.w}" height="${c.h}" rx="4" fill="#cfcfc8" stroke="#000" stroke-width="1"/>
      <rect x="${c.x + 8}" y="${c.y + 10}" width="${c.w - 16}" height="${c.h - 32}" rx="3" fill="#3a3c3d"/>
      <text x="${c.x + c.w / 2}" y="${c.y + c.h - 8}" text-anchor="middle" font-size="10" font-family="Silkscreen, monospace" fill="#222">${c.nome}</text>
    </g>`;

  let vias = '';
  { let s = 7; const r = () => (s = s * 16807 % 2147483647) / 2147483647;
    for (let i = 0; i < 70; i++) { const x = 30 + r() * 1040, y = 30 + r() * 470; vias += `<circle cx="${x.toFixed(0)}" cy="${y.toFixed(0)}" r="3" fill="none" stroke="#1d6b4d" stroke-width="2"/>`; } }

  const dedos = (() => { let s = ''; for (let y = 104; y < 440; y += 12) s += `<rect x="836" y="${y}" width="12" height="7" fill="var(--gold)"/>`; return s; })();

  svg.innerHTML = `
    <rect x="0" y="0" width="1100" height="520" fill="var(--pcb)"/>
    ${vias}
    <g id="trilhas">${Object.entries(ROTAS).map(([k, d]) => `<path class="trilha" data-r="${k}" d="${d}" stroke-width="${k === 'nmi' ? 3 : 6}" ${k === 'nmi' ? 'stroke="#ff6b78" stroke-dasharray="8 5"' : ''}/>`).join('')}</g>
    <text class="silk" x="640" y="120" text-anchor="middle" font-size="11" fill="var(--gold)" style="fill:var(--gold)">BARRAMENTO DA CPU · 16 BITS</text>
    <text class="silk" x="395" y="262" text-anchor="middle" font-size="10" style="fill:var(--gold)">$2000-$2007</text>
    <text class="silk" x="726" y="190" text-anchor="middle" font-size="10" style="fill:var(--gold)">BARRAMENTO PPU</text>
    <text class="silk" x="340" y="144" text-anchor="middle" font-size="11" style="fill:#ff8a94">NMI</text>
    <g>
      <rect x="845" y="58" width="222" height="404" rx="12" fill="#5b5d5f" stroke="#2a2b2c" stroke-width="2"/>
      <rect x="858" y="70" width="196" height="380" rx="8" fill="#0c3a29"/>
      <text class="silk" x="956" y="94" text-anchor="middle" font-size="13">CARTUCHO</text>
      ${dedos}
    </g>
    ${Object.entries(CHIPS).map(([k, c]) => chip(k, c)).join('')}
    ${Object.entries(CONECT).map(([k, c]) => conector(k, c)).join('')}
    <g id="token" opacity="0">
      <circle r="9" fill="var(--red)" stroke="#fff" stroke-width="2.5"/>
      <text id="token-txt" y="-16" text-anchor="middle" font-size="15" font-weight="700" font-family="IBM Plex Mono, monospace" fill="#fff" style="paint-order:stroke;stroke:#062a1c;stroke-width:5px"></text>
    </g>`;

  const token = $('#token'), tokenTxt = $('#token-txt');
  const legenda = $('#placa-legenda'), nPasso = $('#placa-passo');
  const caminhos = {};
  $$('#trilhas path', svg).forEach(p => { caminhos[p.dataset.r] = p; });

  // ---------- painel de informação ----------
  const info = $('#placa-info');
  function mostra(k) {
    const [t, d, r, link] = INFO[k];
    info.innerHTML = `<h3>${t}</h3><p>${d}</p><p class="meta">${r}<br><a href="${link}">ver a seção</a></p>`;
    $$('.chip', svg).forEach(g => g.classList.toggle('sel', g.dataset.k === k));
  }
  $$('.chip', svg).forEach(g => {
    g.addEventListener('click', () => mostra(g.dataset.k));
    g.addEventListener('keydown', e => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); mostra(g.dataset.k); } });
  });
  mostra('cpu');

  // ---------- animação dos sinais ----------
  let i = 0, t = 0, pausado = reduz;
  const IDA = 1300, PARADA = 350, VOLTA = 1100, FIM = 600;
  const duracao = p => IDA + PARADA + (p.volta ? VOLTA : 0) + FIM;

  function prepara() {
    const p = PASSOS[i];
    legenda.textContent = p.txt;
    nPasso.textContent = `${i + 1}/${PASSOS.length}`;
    $$('.chip', svg).forEach(g => g.classList.toggle('ativo', p.on.includes(g.dataset.k)));
    $$('#trilhas path', svg).forEach(c => c.classList.toggle('on', c.dataset.r === p.r));
  }
  function posiciona() {
    const p = PASSOS[i], c = caminhos[p.r], L = c.getTotalLength();
    let f, txt, vis = 1;
    if (t < IDA) { f = t / IDA; txt = p.ida; }
    else if (t < IDA + PARADA) { f = 1; txt = p.ida; }
    else if (p.volta && t < IDA + PARADA + VOLTA) { f = 1 - (t - IDA - PARADA) / VOLTA; txt = p.volta; }
    else { f = p.volta ? 0 : 1; txt = p.volta || p.ida; vis = 0.0; }
    const e = f < .5 ? 2 * f * f : 1 - (-2 * f + 2) ** 2 / 2;
    const pt = c.getPointAtLength(e * L);
    token.setAttribute('transform', `translate(${pt.x},${pt.y})`);
    token.setAttribute('opacity', vis);
    tokenTxt.textContent = txt;
  }
  function avanca() { i = (i + 1) % PASSOS.length; t = 0; prepara(); }

  prepara();
  if (reduz) { t = IDA; posiciona(); }
  laco(svg, dt => {
    if (pausado) return;
    t += dt;
    if (t >= duracao(PASSOS[i])) avanca();
    posiciona();
  });

  const bPausa = $('#placa-pausa');
  const rotPausa = () => { bPausa.textContent = pausado ? 'Continuar' : 'Pausar'; };
  rotPausa();
  bPausa.addEventListener('click', () => { pausado = !pausado; rotPausa(); });
  $('#placa-prox').addEventListener('click', () => { avanca(); if (pausado) { t = IDA; posiciona(); } });
}
