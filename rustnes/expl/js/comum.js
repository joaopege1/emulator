'use strict';
// Peças compartilhadas: paleta do NES, utilidades, a cena de exemplo (gerada aqui, não copiada de jogo nenhum)
// e os sprites. Todas as outras seções usam window.NES.
window.NES = (() => {
  // Paleta NTSC aproximada do 2C02: 64 cores.
  const PAL = [
    [84,84,84],[0,30,116],[8,16,144],[48,0,136],[68,0,100],[92,0,48],[84,4,0],[60,24,0],
    [32,42,0],[8,58,0],[0,64,0],[0,60,0],[0,50,60],[0,0,0],[0,0,0],[0,0,0],
    [152,150,152],[8,76,196],[48,50,236],[92,30,228],[136,20,176],[160,20,100],[152,34,32],[120,60,0],
    [84,90,0],[40,114,0],[8,124,0],[0,118,40],[0,102,120],[0,0,0],[0,0,0],[0,0,0],
    [236,238,236],[76,154,236],[120,124,236],[176,98,236],[228,84,236],[236,88,180],[236,106,100],[212,136,32],
    [160,170,0],[116,196,0],[76,208,32],[56,204,108],[56,180,204],[60,60,60],[0,0,0],[0,0,0],
    [236,238,236],[168,204,236],[188,188,236],[212,178,236],[236,174,236],[236,174,212],[236,180,176],[228,196,144],
    [204,210,120],[180,222,120],[168,226,144],[152,226,180],[160,214,228],[160,162,160],[0,0,0],[0,0,0]
  ];
  const h2 = n => (n & 255).toString(16).toUpperCase().padStart(2, '0');
  const h4 = n => (n & 0xFFFF).toString(16).toUpperCase().padStart(4, '0');
  const b8 = n => (n & 255).toString(2).padStart(8, '0');
  const css = i => `rgb(${PAL[i & 63].join(',')})`;
  const reduz = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const $ = (s, r = document) => r.querySelector(s);
  const $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const esc = s => String(s).replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));

  // Resolve uma variável CSS (que pode usar light-dark) para uma cor que o canvas entende.
  function cor(v) {
    const p = document.createElement('span');
    p.style.color = `var(${v})`;
    p.style.display = 'none';
    document.body.appendChild(p);
    const c = getComputedStyle(p).color;
    p.remove();
    return c;
  }

  // Laço de animação que só roda enquanto o elemento está visível.
  function laco(el, passo) {
    let on = false, raf = 0, t0 = 0;
    const f = t => {
      if (!on) return;
      const dt = t0 ? Math.min(100, t - t0) : 16;
      t0 = t;
      passo(dt, t);
      raf = requestAnimationFrame(f);
    };
    const io = new IntersectionObserver(es => {
      for (const e of es) {
        on = e.isIntersecting;
        t0 = 0;
        cancelAnimationFrame(raf);
        if (on) raf = requestAnimationFrame(f);
      }
    }, { rootMargin: '120px' });
    io.observe(el);
    return io;
  }

  // Botões de um grupo .seg: marca o pressionado e chama cb(valor).
  function grupo(raiz, attr, cb) {
    const bs = $$('button', raiz);
    bs.forEach(b => b.addEventListener('click', () => {
      bs.forEach(o => o.setAttribute('aria-pressed', o === b ? 'true' : 'false'));
      cb(b.dataset[attr], b);
    }));
  }

  // Realce simples de Rust para os blocos <code class="rs">.
  function realce(txt) {
    const re = /(\/\/[^\n]*)|("(?:[^"\\\n]|\\.)*")|\b(fn|let|mut|pub|impl|match|if|else|for|in|loop|return|struct|enum|trait|self|Self|use|mod|true|false|while|as|const|where|dyn|ref|move|break|continue)\b|\b(u8|u16|u32|u64|usize|i8|i16|i32|i64|isize|f32|f64|bool|char|str|String|Vec|Option|Some|None|Result|Ok|Err|Box)\b|\b(0x[0-9A-Fa-f_]+|0b[01_]+|\d[\d_]*(?:\.\d+)?)\b/g;
    let out = '', i = 0, m;
    while ((m = re.exec(txt))) {
      out += esc(txt.slice(i, m.index));
      const cls = m[1] ? 'c' : m[2] ? 's' : m[3] ? 'k' : m[4] ? 't' : 'n';
      out += `<span class="${cls}">${esc(m[0])}</span>`;
      i = m.index + m[0].length;
    }
    return out + esc(txt.slice(i));
  }
  function realcarTudo(raiz = document) {
    $$('code.rs', raiz).forEach(c => { c.innerHTML = realce(c.textContent); });
  }

  // ---------- Paletas da cena ----------
  const BGPAL = [
    [0x21, 0x07, 0x17, 0x2A], // 0 chão: marrom escuro, marrom, verde
    [0x21, 0x30, 0x31, 0x11], // 1 nuvens e texto: branco, azul claro, azul
    [0x21, 0x07, 0x27, 0x37], // 2 caixas: escuro, laranja, bege
    [0x21, 0x09, 0x1A, 0x2A]  // 3 morros: verde escuro, verde, verde claro
  ];
  const SPRPAL = [
    [0x21, 0x06, 0x26, 0x30], // 4 caranguejo
    [0x21, 0x07, 0x27, 0x38], // 5 moeda
    [0x21, 0x0F, 0x30, 0x16],
    [0x21, 0x0F, 0x30, 0x16]
  ];
  const PALNOME = ['chão', 'nuvem e texto', 'caixas', 'morros'];

  // ---------- Letras 5×7 para o texto da cena ----------
  const LETRAS = {
    R: ['####.', '#...#', '#...#', '####.', '#.#..', '#..#.', '#...#'],
    U: ['#...#', '#...#', '#...#', '#...#', '#...#', '#...#', '.###.'],
    S: ['.####', '#....', '#....', '.###.', '....#', '....#', '####.'],
    T: ['#####', '..#..', '..#..', '..#..', '..#..', '..#..', '..#..'],
    N: ['#...#', '##..#', '#.#.#', '#..##', '#...#', '#...#', '#...#'],
    E: ['#####', '#....', '#....', '####.', '#....', '#....', '#####']
  };

  // ---------- Gera uma cena 256×240 com valores de 0 a 3 e a paleta de cada bloco 16×16 ----------
  function cena(def) {
    const W = 256, H = 240;
    const px = new Uint8Array(W * H);
    const blk = new Uint8Array(16 * 15).fill(1);
    const set = (x, y, v) => { if (x >= 0 && x < W && y >= 0 && y < H) px[y * W + x] = v; };
    const marca = (x0, y0, x1, y1, p) => {
      for (let by = Math.max(0, y0 >> 4); by <= Math.min(14, y1 >> 4); by++)
        for (let bx = Math.max(0, x0 >> 4); bx <= Math.min(15, x1 >> 4); bx++) blk[by * 16 + bx] = p;
    };
    // chão: grama em cima, terra com riscos embaixo; o desenho repete a cada 16 px
    marca(0, 208, 255, 239, 0);
    for (let y = 208; y < 240; y++) for (let x = 0; x < W; x++) {
      const lx = x & 15, ly = y - 208, l2 = ly & 15;
      let v;
      if (ly < 3) v = 3;
      else if (ly === 3) v = ((lx * 5) % 7 < 3) ? 3 : 1;
      else v = ((lx * 7 + l2 * 11) % 16 < 2) ? 1 : 2;
      set(x, y, v);
    }
    // morros (paleta 3)
    for (const [cx, r] of def.morros) {
      const k = 0.8;
      const topo = x => Math.round(208 - Math.sqrt(Math.max(0, r * r - (x - cx) ** 2)) * k);
      marca(cx - r, topo(cx), cx + r, 207, 3);
      for (let x = cx - r; x <= cx + r; x++) {
        const t = topo(x), tl = topo(x - 1), tr = topo(x + 1);
        if (t >= 208) continue;
        for (let y = t; y < 208; y++) {
          let v = 2;
          if (y === t || y < tl || y < tr) v = 1;
          else if ((x * 3 + y * 5) % 23 === 0) v = 3;
          else if (y < t + 3 && x < cx) v = 3;
          set(x, y, v);
        }
      }
    }
    // nuvens (paleta 1): círculos unidos, sombra azul embaixo
    for (const [x0, y0] of def.nuvens) {
      marca(x0, y0, x0 + 63, y0 + 31, 1);
      const cs = [[16, 20, 10], [30, 14, 13], [45, 17, 11], [54, 23, 8], [8, 24, 6]];
      for (let y = 0; y < 32; y++) for (let x = 0; x < 64; x++) {
        let dentro = cs.some(([cx, cy, r]) => (x - cx) ** 2 + (y - cy) ** 2 <= r * r);
        if (y >= 22 && y <= 29 && x >= 6 && x <= 58) dentro = true;
        if (!dentro) continue;
        set(x0 + x, y0 + y, y >= 25 ? 2 : 1);
      }
    }
    // caixas 16×16 (paleta 2)
    for (const [bx, by] of def.caixas) {
      const x0 = bx * 16, y0 = by * 16;
      marca(x0, y0, x0 + 15, y0 + 15, 2);
      for (let y = 0; y < 16; y++) for (let x = 0; x < 16; x++) {
        let v = 2;
        if (x === 0 || y === 0 || x === 15 || y === 15) v = 1;
        else if (x === 1 || y === 1) v = 3;
        else if (x === y || x === 15 - y) v = 1;
        set(x0 + x, y0 + y, v);
      }
    }
    // texto (paleta 1): letra branca com sombra azul
    if (def.texto) {
      const [txt, col, row] = def.texto;
      marca(col * 8, row * 8, (col + txt.length) * 8 - 1, row * 8 + 7, 1);
      [...txt].forEach((ch, i) => {
        const g = LETRAS[ch]; if (!g) return;
        const x0 = (col + i) * 8 + 1, y0 = row * 8;
        g.forEach((linha, y) => [...linha].forEach((c, x) => {
          if (c !== '#') return;
          set(x0 + x, y0 + y, 1);
          if (px[(y0 + y + 1) * W + x0 + x + 1] === 0) set(x0 + x + 1, y0 + y + 1, 3);
        }));
      });
    }
    return { px, blk };
  }

  const CENA_A = cena({
    morros: [[56, 40], [208, 32]],
    nuvens: [[32, 32], [176, 64]],
    caixas: [[8, 12], [9, 12], [8, 11], [5, 8], [6, 8], [7, 8]],
    texto: ['RUSTNES', 12, 3]
  });
  const CENA_B = cena({
    morros: [[128, 56]],
    nuvens: [[16, 48], [128, 16], [192, 80]],
    caixas: [[2, 12], [3, 12], [13, 12], [13, 11], [14, 12], [9, 7], [10, 7]]
  });

  // ---------- Fatia as cenas em tiles, sem repetir, e monta nametable + atributos ----------
  function fatiar(cenas) {
    const mapa = new Map(), tiles = [];
    const vazio = new Uint8Array(64);
    mapa.set(vazio.join(''), 0); tiles.push(vazio);
    const nts = cenas.map(c => {
      const nt = new Uint16Array(960);
      for (let r = 0; r < 30; r++) for (let col = 0; col < 32; col++) {
        const t = new Uint8Array(64);
        for (let y = 0; y < 8; y++) for (let x = 0; x < 8; x++) t[y * 8 + x] = c.px[(r * 8 + y) * 256 + col * 8 + x];
        const k = t.join('');
        let id = mapa.get(k);
        if (id === undefined) { id = tiles.length; mapa.set(k, id); tiles.push(t); }
        nt[r * 32 + col] = id;
      }
      const at = new Uint8Array(64);
      for (let ay = 0; ay < 8; ay++) for (let ax = 0; ax < 8; ax++) {
        let b = 0;
        for (let q = 0; q < 4; q++) {
          const bx = ax * 2 + (q & 1), by = ay * 2 + (q >> 1);
          const p = by < 15 ? c.blk[by * 16 + bx] : 0;
          b |= p << (q * 2);
        }
        at[ay * 8 + ax] = b;
      }
      // imagem RGBA pronta, para desenhar e compor sprites
      const rgba = new Uint8ClampedArray(256 * 240 * 4);
      for (let i = 0; i < 256 * 240; i++) {
        const x = i & 255, y = i >> 8;
        const v = c.px[i], p = c.blk[(y >> 4) * 16 + (x >> 4)];
        const k = PAL[v ? BGPAL[p][v] : BGPAL[0][0]];
        rgba[i * 4] = k[0]; rgba[i * 4 + 1] = k[1]; rgba[i * 4 + 2] = k[2]; rgba[i * 4 + 3] = 255;
      }
      return { nt, at, blk: c.blk, px: c.px, rgba };
    });
    return { tiles, nts };
  }
  const MUNDO = fatiar([CENA_A, CENA_B]);

  // Desenha uma nametable num canvas offscreen 256×240 (cacheado).
  const cacheNT = [];
  function canvasNT(i) {
    if (cacheNT[i]) return cacheNT[i];
    const c = document.createElement('canvas'); c.width = 256; c.height = 240;
    c.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(MUNDO.nts[i].rgba), 256, 240), 0, 0);
    return (cacheNT[i] = c);
  }

  // ---------- Sprites: caranguejo 16×16 (2 quadros de andar) e moeda 8×8 ----------
  const CARANG = [
    '.11..........11.',
    '1221........1221',
    '1222.1....1.2221',
    '.1221.3..3.1221.',
    '..11.131131.11..',
    '...1222222221...',
    '..122222222221..',
    '.12222222222221.',
    '.12222222222221.',
    '1122222222222211',
    '.1.1222222221.1.',
    '..1.11111111.1..'
  ];
  const PERNAS_A = ['.1..1.1..1.1..1.', '....1.1..1.1....', '...1..1..1..1...', '................'];
  const PERNAS_B = ['..1..1.11.1..1..', '.1...1....1...1.', '................', '................'];
  const MOEDA = ['..1111..', '.122221.', '12322221', '12322221', '12222221', '12222221', '.122221.', '..1111..'];
  function grade(linhas, w) {
    const g = [];
    linhas.forEach(l => { const s = (l + '.'.repeat(w)).slice(0, w); g.push([...s].map(c => (c === '.' ? 0 : +c))); });
    return g;
  }
  function recorte(g, x0, y0) {
    const t = new Uint8Array(64);
    for (let y = 0; y < 8; y++) for (let x = 0; x < 8; x++) t[y * 8 + x] = g[y0 + y][x0 + x];
    return t;
  }
  const gA = grade(CARANG.concat(PERNAS_A), 16), gB = grade(CARANG.concat(PERNAS_B), 16);
  // tabela de sprites ($1000): 0-3 caranguejo, 4-5 pernas do quadro B, 6 moeda
  const SPRT = [recorte(gA, 0, 0), recorte(gA, 8, 0), recorte(gA, 0, 8), recorte(gA, 8, 8), recorte(gB, 0, 8), recorte(gB, 8, 8), recorte(grade(MOEDA, 8), 0, 0)];

  // Sprites do caranguejo na OAM a partir de posição, direção e passo.
  function caranguejoOAM(x, y, esquerda, passo) {
    const f = esquerda ? 0x40 : 0; // bit 6: espelhar na horizontal
    const bl = passo ? 4 : 2, br = passo ? 5 : 3;
    const L = esquerda ? [1, 0, br, bl] : [0, 1, bl, br];
    return [
      { y: y - 1, t: L[0], a: f, x: x },
      { y: y - 1, t: L[1], a: f, x: x + 8 },
      { y: y + 7, t: L[2], a: f, x: x },
      { y: y + 7, t: L[3], a: f, x: x + 8 }
    ];
  }

  // Compõe fundo + sprites linha por linha, como a PPU: avalia até 8 sprites por linha.
  function compor(nt, oam, limite) {
    const out = new Uint8ClampedArray(nt.rgba);
    let hit = false;
    const fora = new Set();
    for (let y = 0; y < 240; y++) {
      const lista = [];
      for (let i = 0; i < oam.length; i++) {
        const s = oam[i]; if (!s) continue;
        const r = y - (s.y + 1);
        if (r < 0 || r > 7) continue;
        if (limite && lista.length === 8) { fora.add(i); continue; }
        lista.push([i, s, r]);
      }
      for (let li = lista.length - 1; li >= 0; li--) {
        const [i, s, r] = lista[li];
        const t = SPRT[s.t], ry = s.a & 0x80 ? 7 - r : r;
        for (let c = 0; c < 8; c++) {
          const x = s.x + c; if (x > 255 || x < 0) continue;
          const v = t[ry * 8 + (s.a & 0x40 ? 7 - c : c)];
          if (!v) continue;
          const bg = nt.px[y * 256 + x];
          if (i === 0 && bg && x < 255) hit = true;
          if ((s.a & 0x20) && bg) continue;
          const k = PAL[SPRPAL[s.a & 3][v]], o = (y * 256 + x) * 4;
          out[o] = k[0]; out[o + 1] = k[1]; out[o + 2] = k[2];
        }
      }
    }
    return { out, hit, fora };
  }

  document.addEventListener('DOMContentLoaded', () => realcarTudo());
  if (document.readyState !== 'loading') realcarTudo();

  // Destaca no índice a seção visível.
  {
    const links = $$('.indice a');
    const io = new IntersectionObserver(es => {
      for (const e of es) if (e.isIntersecting) links.forEach(a => a.classList.toggle('aqui', a.getAttribute('href') === '#' + e.target.id));
    }, { rootMargin: '-45% 0px -50% 0px' });
    $$('main .sec').forEach(s => io.observe(s));
  }

  return { PAL, BGPAL, SPRPAL, PALNOME, h2, h4, b8, css, reduz, $, $$, esc, cor, laco, grupo, realce, realcarTudo,
    MUNDO, canvasNT, SPRT, caranguejoOAM, compor };
})();
