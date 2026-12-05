'use strict';
// Cartucho: cabeçalho iNES decodificado e a troca de bancos do UxROM.
{
  const { $, $$, h2, b8 } = NES;
  const SIG = [0x4E, 0x45, 0x53, 0x1A];
  const Z8 = [0, 0, 0, 0, 0, 0, 0, 0];
  const PRESETS = [
    { id: 'nrom', nome: 'NROM-256 · mapper 0', b: [...SIG, 0x02, 0x01, 0x01, 0x00, ...Z8] },
    { id: 'uxrom', nome: 'UxROM · mapper 2', b: [...SIG, 0x08, 0x00, 0x21, 0x00, ...Z8] },
    { id: 'mmc1', nome: 'MMC1 com bateria · mapper 1', b: [...SIG, 0x08, 0x00, 0x12, 0x00, ...Z8] },
    { id: 'mmc3', nome: 'MMC3 · mapper 4', b: [...SIG, 0x10, 0x10, 0x40, 0x00, ...Z8] }
  ];
  const NOMES = { 0: 'NROM', 1: 'MMC1', 2: 'UxROM', 3: 'CNROM', 4: 'MMC3' };
  let atual = PRESETS[0], sel = 6;

  const grupoDe = i => (i < 4 ? 'sig' : i === 4 ? 'prg' : i === 5 ? 'chr' : i === 6 ? 'f6' : i === 7 ? 'f7' : 'z');
  const rotulo = i => (i < 4 ? ['N', 'E', 'S', '␚'][i] : i === 4 ? 'PRG' : i === 5 ? 'CHR' : i === 6 ? 'flags 6' : i === 7 ? 'flags 7' : '—');

  function explica(i) {
    const b = atual.b, v = b[i];
    if (i < 4) return `<div class="grande">Bytes 0–3: a assinatura</div><p>“NES” seguido de $1A. Se não começar assim, não é um arquivo iNES e o rustnes recusa: <code>if &amp;bytes[0..4] != b"NES\\x1A"</code>.</p>`;
    if (i === 4) return `<div class="grande">Byte 4: tamanho do PRG-ROM</div><p>Em blocos de 16 KB: $${h2(v)} × 16 KB = <b>${v * 16} KB</b> de código.</p>`;
    if (i === 5) return `<div class="grande">Byte 5: tamanho do CHR-ROM</div><p>${v ? `Em blocos de 8 KB: $${h2(v)} × 8 KB = <b>${v * 8} KB</b> de desenhos.` : '<b>0: sem CHR-ROM.</b> O cartucho tem 8 KB de CHR-RAM, e o jogo escreve os próprios tiles nela.'}</p>`;
    if (i === 6 || i === 7) {
      const nomes6 = ['mapper bit 3', 'mapper bit 2', 'mapper bit 1', 'mapper bit 0', '4 telas', 'trainer', 'bateria', 'espelh.'];
      const nomes7 = ['mapper bit 7', 'mapper bit 6', 'mapper bit 5', 'mapper bit 4', 'NES 2.0', 'NES 2.0', 'PlayChoice', 'VS'];
      const ns = i === 6 ? nomes6 : nomes7;
      const bits = b8(v).split('').map((c, k) => `<span class="${c === '1' ? 'um' : ''}">${c}<small>${ns[k]}</small></span>`).join('');
      const txt = i === 6
        ? `Nibble alto: os 4 bits baixos do número do mapper. Bit 0: espelhamento (${v & 1 ? '1 = vertical' : '0 = horizontal'}). Bit 1: RAM com bateria. Bit 2: trainer de 512 bytes antes do PRG.`
        : 'Nibble alto: os 4 bits altos do número do mapper. Se os bits 2–3 valerem 10, o arquivo está no formato estendido NES 2.0.';
      return `<div class="grande">Byte ${i}: flags ${i}</div><div class="bits8">${bits}</div><p>${txt}</p>`;
    }
    return `<div class="grande">Bytes 8–15</div><p>Tamanho de PRG-RAM, sistema de TV e preenchimento. No iNES original quase sempre são zeros; o NES 2.0 usa alguns deles.</p>`;
  }

  function resumo() {
    const b = atual.b, mapper = (b[7] & 0xF0) | (b[6] >> 4);
    const prg = b[4] * 16, chr = b[5] * 8;
    $('#cab-resumo').innerHTML = `
      <dt>mapper</dt><dd>${mapper} (${NOMES[mapper] || '?'})</dd>
      <dt>PRG-ROM</dt><dd>${prg} KB</dd>
      <dt>CHR</dt><dd>${chr ? chr + ' KB de ROM' : '8 KB de RAM'}</dd>
      <dt>espelhamento</dt><dd>${mapper === 1 || mapper === 4 ? 'controlado pelo mapper' : b[6] & 1 ? 'vertical' : 'horizontal'}</dd>
      <dt>bateria</dt><dd>${b[6] & 2 ? 'sim, salva o jogo' : 'não'}</dd>
      <dt>tamanho do arquivo</dt><dd>${(16 + prg * 1024 + chr * 1024).toLocaleString('pt-BR')} bytes</dd>`;
    const tot = 16 + prg * 1024 + chr * 1024;
    const seg = (n, txt, c, min) => `<span style="flex-grow:${Math.max(min, n / tot * 100)};flex-basis:0;background:${c}">${txt}</span>`;
    $('#cab-arquivo').innerHTML = seg(16, '16 B', 'var(--c-cpu)', 7) + seg(prg * 1024, `PRG-ROM ${prg} KB`, 'var(--c-cart)', 20) + (chr ? seg(chr * 1024, `CHR-ROM ${chr} KB`, 'var(--c-ppu)', 16) : '');
  }

  function bytes() {
    $('#cab-bytes').innerHTML = atual.b.map((v, i) => `<div class="cab-b g-${grupoDe(i)}${i === sel ? ' on' : ''}" data-i="${i}" tabindex="0">${h2(v)}<small>${rotulo(i)}</small></div>`).join('');
    $$('.cab-b').forEach(el => {
      const f = () => { sel = +el.dataset.i; $$('.cab-b').forEach(o => o.classList.toggle('on', o === el)); $('#cab-det').innerHTML = explica(sel); };
      el.addEventListener('mouseenter', f); el.addEventListener('click', f); el.addEventListener('focus', f);
    });
    $('#cab-det').innerHTML = explica(sel);
    resumo();
  }

  $('#cab-presets').innerHTML = PRESETS.map((p, i) => `<button data-i="${i}" aria-pressed="${i === 0}">${p.nome}</button>`).join('');
  $$('#cab-presets button').forEach(b => b.addEventListener('click', () => {
    atual = PRESETS[+b.dataset.i];
    $$('#cab-presets button').forEach(o => o.setAttribute('aria-pressed', o === b));
    bytes();
  }));
  bytes();

  // ---------- troca de bancos do UxROM ----------
  const svg = $('#banco-svg');
  const BY = i => 18 + i * 37, BH = 31;
  let banco = 0, anim = null;
  const cores = ['#2f7d3a', '#3a8f47', '#2f7d3a', '#3a8f47', '#2f7d3a', '#3a8f47', '#2f7d3a', '#5b6066'];
  svg.innerHTML = `
    <text x="40" y="12" font-size="13" fill="currentColor" font-family="IBM Plex Sans, system-ui" font-weight="600">PRG-ROM: 8 bancos de 16 KB</text>
    ${Array.from({ length: 8 }, (_, i) => `<g data-b="${i}"><rect x="40" y="${BY(i)}" width="160" height="${BH}" rx="5" fill="${cores[i]}"/><text x="120" y="${BY(i) + 20}" text-anchor="middle" font-size="13" fill="#fff" font-family="IBM Plex Mono, monospace" font-weight="600">banco ${i}${i === 7 ? ' (fixo)' : ''}</text></g>`).join('')}
    <rect x="262" y="120" width="116" height="62" rx="6" fill="#1b1d1e"/>
    <text x="320" y="146" text-anchor="middle" font-size="13" fill="#eef1e4" font-family="Silkscreen, monospace">MAPPER</text>
    <text id="banco-reg" x="320" y="167" text-anchor="middle" font-size="13" fill="#d9a843" font-family="IBM Plex Mono, monospace">banco = 0</text>
    <text x="460" y="12" font-size="13" fill="currentColor" font-family="IBM Plex Sans, system-ui" font-weight="600">O que a CPU vê</text>
    <rect x="440" y="30" width="180" height="120" rx="6" fill="none" stroke="currentColor" stroke-width="1.5"/>
    <text x="530" y="72" text-anchor="middle" font-size="13" fill="currentColor" font-family="IBM Plex Mono, monospace">$8000–$BFFF</text>
    <text id="banco-jan" x="530" y="96" text-anchor="middle" font-size="15" fill="currentColor" font-family="IBM Plex Mono, monospace" font-weight="700">banco 0</text>
    <text x="530" y="118" text-anchor="middle" font-size="12" fill="currentColor" opacity=".7" font-family="IBM Plex Sans, system-ui">troca quando o jogo escreve</text>
    <rect x="440" y="170" width="180" height="120" rx="6" fill="none" stroke="currentColor" stroke-width="1.5"/>
    <text x="530" y="212" text-anchor="middle" font-size="13" fill="currentColor" font-family="IBM Plex Mono, monospace">$C000–$FFFF</text>
    <text x="530" y="236" text-anchor="middle" font-size="15" fill="currentColor" font-family="IBM Plex Mono, monospace" font-weight="700">banco 7</text>
    <text x="530" y="258" text-anchor="middle" font-size="12" fill="currentColor" opacity=".7" font-family="IBM Plex Sans, system-ui">sempre o último: tem o RESET</text>
    <path id="banco-fixo" d="M200 ${BY(7) + BH / 2} C 320 ${BY(7) + BH / 2}, 320 230, 440 230" fill="none" stroke="#5b6066" stroke-width="3"/>
    <path id="banco-lig" fill="none" stroke="var(--red)" stroke-width="4"/>
    <g id="banco-tok" opacity="0"><rect x="-38" y="-13" width="76" height="26" rx="6" fill="var(--red)"/><text id="banco-tok-t" y="5" text-anchor="middle" font-size="13" fill="#fff" font-family="IBM Plex Mono, monospace" font-weight="700"></text></g>`;
  const lig = $('#banco-lig');
  const liga = y => lig.setAttribute('d', `M200 ${y} C 320 ${y}, 320 90, 440 90`);
  let yAtual = BY(0) + BH / 2;
  liga(yAtual);
  const marca = () => $$('g[data-b] rect', svg).forEach(r => { r.setAttribute('stroke', +r.parentNode.dataset.b === banco ? 'var(--red)' : 'none'); r.setAttribute('stroke-width', 3); });
  marca();

  function trocar(n) {
    cancelAnimationFrame(anim);
    const tok = $('#banco-tok'), t0 = performance.now(), y0 = yAtual, y1 = BY(n) + BH / 2;
    $('#banco-tok-t').textContent = `$8000←${n}`;
    const f = t => {
      const k = Math.min(1, (t - t0) / 900);
      if (k < 0.5) { // o valor viaja da CPU até o mapper
        const e = k / 0.5; tok.setAttribute('opacity', 1); tok.setAttribute('transform', `translate(${530 - e * 210},${40 + e * 110})`);
      } else {
        tok.setAttribute('opacity', 0);
        banco = n; $('#banco-reg').textContent = `banco = ${n}`; $('#banco-jan').textContent = `banco ${n}`; marca();
        const e = (k - 0.5) / 0.5, ee = e < .5 ? 2 * e * e : 1 - (-2 * e + 2) ** 2 / 2;
        yAtual = y0 + (y1 - y0) * ee; liga(yAtual);
      }
      if (k < 1) anim = requestAnimationFrame(f);
    };
    anim = requestAnimationFrame(f);
  }
  $('#banco-btns').innerHTML = Array.from({ length: 7 }, (_, i) => `<button data-n="${i}">STA $8000 ← ${i}</button>`).join('');
  $$('#banco-btns button').forEach(b => b.addEventListener('click', () => trocar(+b.dataset.n)));
}
