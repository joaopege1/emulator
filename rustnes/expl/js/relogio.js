'use strict';
// Relógio: instruções da CPU, ciclos e os 3 pontos da PPU por ciclo, pintando uma linha da tela.
{
  const { $, laco, cor, reduz, MUNDO } = NES;
  const box = $('#relogio-fig'), cv = $('#relogio'), ctx = cv.getContext('2d');
  const INS = [['LDA #$01', 2], ['STA $2007', 4], ['INX', 2], ['CPX #$20', 2], ['BNE laço', 3], ['LDA $0300', 4], ['ADC #$02', 2], ['STA $0300', 4], ['JMP $8010', 3]];
  const inicio = []; let tot = 0;
  INS.forEach(([, c]) => { inicio.push(tot); tot += c; });
  const LINHA = 196, rgba = MUNDO.nts[0].rgba;
  const corDoPonto = p => {
    if (p >= 256) return '#3b3d3f';
    const o = (LINHA * 256 + p) * 4;
    return `rgb(${rgba[o]},${rgba[o + 1]},${rgba[o + 2]})`;
  };

  let C = {}; const cores = () => { C = { ink: cor('--ink'), muted: cor('--muted'), line: cor('--line'), red: cor('--red'), panel2: cor('--panel2'), cpu: cor('--c-cpu'), ppu: cor('--c-ppu') }; };
  cores();
  matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => { cores(); desenha(); });

  let c = 9.4, pausado = reduz, W = 0, H = 0;
  const VEL = 2.2; // ciclos por segundo na animação

  function tam() {
    const r = window.devicePixelRatio || 1;
    W = box.clientWidth; H = box.clientHeight;
    cv.width = W * r; cv.height = H * r;
    ctx.setTransform(r, 0, 0, r, 0, 0);
    desenha();
  }

  function desenha() {
    if (!W) return;
    ctx.clearRect(0, 0, W, H);
    const estreito = W < 560;
    const G = estreito ? 74 : 132;
    const cw = estreito ? 34 : 46;
    const cx = G + (W - G) * 0.6;
    const yI = 22, yC = 96, yP = 146, yL = H - 74;
    ctx.font = `600 ${estreito ? 12 : 13}px "IBM Plex Sans", system-ui`;
    ctx.fillStyle = C.muted; ctx.textBaseline = 'middle';
    ctx.fillText(estreito ? 'CPU' : 'Instruções (CPU)', 0, yI + 24);
    ctx.fillText(estreito ? 'ciclos' : 'Ciclos de CPU', 0, yC + 12);
    ctx.fillText(estreito ? 'PPU' : 'Pontos da PPU', 0, yP + 12);

    ctx.save();
    ctx.beginPath(); ctx.rect(G, 0, W - G, yL - 20); ctx.clip();
    const k0 = Math.floor(c - (cx - G) / cw) - 1, k1 = Math.ceil(c + (W - cx) / cw) + 1;
    // instruções: blocos que ocupam seus ciclos
    for (let k = k0; k <= k1; k++) {
      if (k < 0) continue;
      const kk = k % tot, idx = inicio.indexOf(kk);
      if (idx < 0) continue;
      const [nome, n] = INS[idx];
      const x = cx + (k - c) * cw, w = n * cw - 4;
      const passado = k + n <= c, atual = k <= c && c < k + n;
      ctx.fillStyle = atual ? C.red : passado ? C.panel2 : 'transparent';
      ctx.strokeStyle = atual ? C.red : C.line; ctx.lineWidth = 1.5;
      ctx.beginPath(); ctx.roundRect(x + 2, yI, w, 48, 7); ctx.fill(); ctx.stroke();
      ctx.fillStyle = atual ? '#fff' : C.ink;
      ctx.font = `600 ${estreito ? 12 : 13.5}px "IBM Plex Mono", monospace`;
      ctx.fillText(nome, x + 10, yI + 17, w - 12);
      ctx.font = `${estreito ? 11 : 12.5}px "IBM Plex Sans", system-ui`;
      ctx.fillStyle = atual ? '#fff' : C.muted;
      ctx.fillText(`${n} ciclos`, x + 10, yI + 35, w - 12);
    }
    // ciclos e pontos
    for (let k = Math.max(0, k0); k <= k1; k++) {
      const x = cx + (k - c) * cw;
      const feito = k + 1 <= c;
      ctx.strokeStyle = C.line; ctx.beginPath(); ctx.moveTo(x, yC - 4); ctx.lineTo(x, yP + 30); ctx.stroke();
      ctx.fillStyle = feito ? C.cpu : C.panel2;
      ctx.beginPath(); ctx.roundRect(x + 3, yC, cw - 6, 24, 5); ctx.fill();
      ctx.fillStyle = feito ? '#fff' : C.muted;
      ctx.font = `600 12px "IBM Plex Mono", monospace`;
      ctx.textAlign = 'center'; ctx.fillText(String(k), x + cw / 2, yC + 12); ctx.textAlign = 'left';
      for (let j = 0; j < 3; j++) {
        const d = k * 3 + j, px = x + cw * (j + 0.5) / 3;
        const ok = d < c * 3;
        ctx.beginPath(); ctx.arc(px, yP + 12, cw / 8, 0, 7);
        if (ok) { ctx.fillStyle = corDoPonto(d % 341); ctx.fill(); ctx.strokeStyle = C.ink; ctx.lineWidth = 1; ctx.stroke(); }
        else { ctx.strokeStyle = C.line; ctx.lineWidth = 1.5; ctx.stroke(); }
      }
    }
    ctx.restore();
    // cursor do "agora"
    ctx.strokeStyle = C.red; ctx.lineWidth = 2;
    ctx.beginPath(); ctx.moveTo(cx, 10); ctx.lineTo(cx, yP + 34); ctx.stroke();

    // a linha da tela sendo pintada, ponto por ponto (341 pontos: 256 visíveis + 85 de hblank)
    const dot = Math.floor(c * 3) % 341;
    const x0 = estreito ? 0 : G, w = W - x0, ph = w / 341;
    ctx.fillStyle = C.muted; ctx.font = `600 12.5px "IBM Plex Sans", system-ui`;
    ctx.fillText(`Linha ${LINHA} da tela, ponto ${dot} de 341`, x0, yL - 8);
    for (let p = 0; p < 341; p++) {
      ctx.fillStyle = p < dot ? corDoPonto(p) : (p < 256 ? C.panel2 : 'transparent');
      ctx.fillRect(x0 + p * ph, yL + 4, Math.ceil(ph), 30);
    }
    ctx.strokeStyle = C.line; ctx.lineWidth = 1;
    ctx.strokeRect(x0 + 0.5, yL + 4.5, 256 * ph, 30);
    ctx.setLineDash([4, 3]); ctx.strokeRect(x0 + 256 * ph + 0.5, yL + 4.5, 85 * ph - 1, 30); ctx.setLineDash([]);
    ctx.fillStyle = C.muted; ctx.font = `12px "IBM Plex Sans", system-ui`;
    ctx.fillText('256 visíveis', x0, yL + 50);
    ctx.textAlign = 'right'; ctx.fillText('hblank', W, yL + 50); ctx.textAlign = 'left';
    ctx.fillStyle = C.red; ctx.fillRect(x0 + dot * ph - 1, yL, 2.5, 38);
  }

  const ro = new ResizeObserver(tam); ro.observe(box);
  laco(box, dt => {
    if (pausado) return;
    c += VEL * dt / 1000;
    desenha();
  });
  const b = $('#relogio-pausa');
  const rot = () => { b.textContent = pausado ? 'Continuar' : 'Pausar'; };
  rot();
  b.addEventListener('click', () => { pausado = !pausado; rot(); });
}
