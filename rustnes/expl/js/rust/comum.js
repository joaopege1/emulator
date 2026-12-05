'use strict';
// Utilidades da página de Rust: realce de código, passo a passo e setas entre caixas.
window.R = (() => {
  const $ = (s, r = document) => r.querySelector(s);
  const $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const esc = s => String(s).replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  const reduz = matchMedia('(prefers-reduced-motion: reduce)').matches;

  const RE = /(\/\/[^\n]*)|(b?"(?:[^"\\\n]|\\.)*")|\b(fn|let|mut|pub|impl|match|if|else|for|in|loop|return|struct|enum|trait|self|Self|use|mod|true|false|while|as|const|where|dyn|ref|move|break|continue|crate)\b|\b(u8|u16|u32|u64|u128|usize|i8|i16|i32|i64|isize|f32|f64|bool|char|str|String|Vec|Option|Some|None|Result|Ok|Err|Box)\b|\b([a-z_]+!)|\b(0x[0-9A-Fa-f_]+|0b[01_]+|\d[\d_]*(?:\.\d+)?)\b/g;
  function realce(txt) {
    let out = '', i = 0, m;
    RE.lastIndex = 0;
    while ((m = RE.exec(txt))) {
      out += esc(txt.slice(i, m.index));
      const cls = m[1] ? 'c' : m[2] ? 's' : m[3] ? 'k' : m[4] ? 't' : m[5] ? 'm' : 'n';
      out += `<span class="${cls}">${esc(m[0])}</span>`;
      i = m.index + m[0].length;
    }
    return out + esc(txt.slice(i));
  }
  const linhasHTML = ls => ls.map((l, i) => `<span class="ln" data-i="${i}">${realce(l) || ' '}</span>`).join('');

  // Setas SVG entre elementos dentro de um contêiner posicionado.
  const CORES = { dono: 'var(--ink)', ref: 'var(--ref)', mut: 'var(--mut)', ox: 'var(--ox)' };
  function setas(caixa, lista) {
    let svg = caixa.querySelector(':scope > svg.setas');
    if (!svg) { svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg'); svg.setAttribute('class', 'setas'); caixa.appendChild(svg); }
    const b = caixa.getBoundingClientRect();
    let defs = '<defs>' + Object.entries(CORES).map(([k, c]) => `<marker id="pt-${k}" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse"><path d="M0 0 L10 5 L0 10 z" style="fill:${c}"/></marker>`).join('') + '</defs>';
    let paths = '';
    for (const s of lista) {
      if (!s.de || !s.para) continue;
      const a = s.de.getBoundingClientRect(), z = s.para.getBoundingClientRect();
      let d;
      if (s.lado === 'baixo') {
        const x1 = a.left + Math.min(a.width / 2, 40) - b.left, y1 = a.bottom - b.top, x2 = z.left + 30 - b.left, y2 = z.top - b.top;
        d = `M${x1} ${y1} C ${x1} ${y1 + 24}, ${x2} ${y2 - 24}, ${x2} ${y2 - 2}`;
      } else if (s.lado === 'esq') {
        const x1 = a.left - b.left, y1 = a.top + a.height / 2 - b.top, x2 = z.left - b.left, y2 = z.top + z.height / 2 - b.top;
        const dx = Math.min(x1, x2) - 22;
        d = `M${x1} ${y1} C ${dx} ${y1}, ${dx} ${y2}, ${x2 - 2} ${y2}`;
      } else {
        const x1 = a.right - b.left, y1 = a.top + a.height / 2 - b.top, x2 = z.left - b.left, y2 = z.top + Math.min(z.height / 2, 22) - b.top;
        const m = Math.max(24, (x2 - x1) / 2);
        d = `M${x1} ${y1} C ${x1 + m} ${y1}, ${x2 - m} ${y2}, ${x2 - 2} ${y2}`;
      }
      const k = s.tipo || 'dono';
      paths += `<path d="${d}" fill="none" style="stroke:${CORES[k]}" stroke-width="2.2" ${s.tracejado ? 'stroke-dasharray="5 4"' : ''} marker-end="url(#pt-${k})"/>`;
    }
    svg.innerHTML = defs + paths;
  }

  // Passo a passo: código com linha atual + figura desenhada a cada passo.
  function passoAPasso({ raiz, linhas, passos, desenha }) {
    const code = $('.pp-code', raiz), fig = $('.pp-fig', raiz), txt = $('.pp-txt', raiz), n = $('.pp-n', raiz);
    const bAuto = $('[data-a=auto]', raiz);
    code.innerHTML = linhasHTML(linhas);
    let i = 0, timer = 0, chaves = new Set();
    function ir(k) {
      i = Math.max(0, Math.min(passos.length - 1, k));
      const p = passos[i], ls = [].concat(p.l ?? []), er = [].concat(p.erro ?? []);
      $$('.ln', code).forEach(el => { const j = +el.dataset.i; el.classList.toggle('on', ls.includes(j)); el.classList.toggle('erro', er.includes(j)); });
      txt.innerHTML = p.txt;
      n.textContent = `${i + 1} de ${passos.length}`;
      desenha(p.st, fig, p);
      // anima o que apareceu agora
      const novas = new Set();
      $$('[data-k]', fig).forEach(el => { novas.add(el.dataset.k); if (!chaves.has(el.dataset.k)) el.classList.add('novo'); });
      chaves = novas;
      $('[data-a=ant]', raiz).disabled = i === 0;
      $('[data-a=prox]', raiz).disabled = i === passos.length - 1;
    }
    const parar = () => { clearInterval(timer); timer = 0; bAuto.textContent = 'Tocar'; };
    $('[data-a=prox]', raiz).addEventListener('click', () => { parar(); ir(i + 1); });
    $('[data-a=ant]', raiz).addEventListener('click', () => { parar(); ir(i - 1); });
    $('[data-a=ini]', raiz).addEventListener('click', () => { parar(); chaves = new Set(); ir(0); });
    bAuto.addEventListener('click', () => {
      if (timer) { parar(); return; }
      if (i === passos.length - 1) { chaves = new Set(); ir(0); }
      bAuto.textContent = 'Pausar';
      timer = setInterval(() => { if (i >= passos.length - 1) { parar(); return; } ir(i + 1); }, 1800);
    });
    const ro = new ResizeObserver(() => desenha(passos[i].st, fig, passos[i]));
    ro.observe(fig);
    ir(0);
    return { ir };
  }

  const CADEADO = '<svg class="cad" viewBox="0 0 12 14" aria-label="imutável"><rect x="1" y="6" width="10" height="7.5" rx="1.5" fill="currentColor"/><path d="M3.3 6V4.2a2.7 2.7 0 0 1 5.4 0V6" fill="none" stroke="currentColor" stroke-width="1.6"/></svg>';

  // Destaca no índice a seção visível.
  {
    const links = $$('.indice a');
    const io = new IntersectionObserver(es => {
      for (const e of es) if (e.isIntersecting) links.forEach(a => a.classList.toggle('aqui', a.getAttribute('href') === '#' + e.target.id));
    }, { rootMargin: '-45% 0px -50% 0px' });
    $$('main .sec').forEach(s => io.observe(s));
  }
  document.addEventListener('DOMContentLoaded', () => $$('code.rs').forEach(c => { if (!c.id) c.innerHTML = realce(c.textContent); }));

  return { $, $$, esc, reduz, realce, linhasHTML, setas, passoAPasso, CADEADO };
})();
