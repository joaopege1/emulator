'use strict';
// APU: desenho das ondas dos 5 canais e som gerado com as mesmas regras.
{
  const { $, $$, cor, grupo } = NES;
  const CPU = 1789773;
  const DUTY = [[0, 1, 0, 0, 0, 0, 0, 0], [0, 1, 1, 0, 0, 0, 0, 0], [0, 1, 1, 1, 1, 0, 0, 0], [1, 0, 0, 1, 1, 1, 1, 1]];
  let duty = 2, curto = false;

  // ---------- geradores (amostras entre -1 e 1) ----------
  function lfsr(n, curtoModo) {
    const out = new Uint8Array(n); let r = 1;
    for (let i = 0; i < n; i++) {
      const fb = (r & 1) ^ ((r >> (curtoModo ? 6 : 1)) & 1);
      r = (r >> 1) | (fb << 14);
      out[i] = r & 1 ? 0 : 1;
    }
    return out;
  }
  function dmcBits(n) { // codifica um "bumbo" (seno que desce de tom e some) em deltas de 1 bit
    const bits = new Uint8Array(n), niveis = new Float32Array(n); let nivel = 64;
    for (let i = 0; i < n; i++) {
      const t = i / n, alvo = 64 + 56 * Math.exp(-t * 4) * Math.sin(2 * Math.PI * (160 * t - 80 * t * t));
      const b = alvo > nivel ? 1 : 0; bits[i] = b;
      if (b && nivel <= 125) nivel += 2; else if (!b && nivel >= 2) nivel -= 2;
      niveis[i] = nivel;
    }
    return { bits, niveis };
  }

  function amostras(canal, sr, dur) {
    const n = Math.floor(sr * dur), a = new Float32Array(n);
    if (canal === 'pulso') {
      const f = CPU / (16 * (253 + 1)); // período 253 ≈ 440 Hz
      for (let i = 0; i < n; i++) a[i] = DUTY[duty][Math.floor((i * f / sr) * 8) % 8] ? 0.5 : -0.5;
    } else if (canal === 'tri') {
      const f = CPU / (32 * (253 + 1)); // ≈ 220 Hz
      for (let i = 0; i < n; i++) { const p = Math.floor((i * f / sr) * 32) % 32, v = p < 16 ? 15 - p : p - 16; a[i] = (v / 7.5 - 1) * 0.6; }
    } else if (canal === 'ruido') {
      const per = curto ? 254 : 202, f = CPU / per, bits = lfsr(Math.ceil(n * f / sr) + 2, curto);
      for (let i = 0; i < n; i++) a[i] = bits[Math.floor(i * f / sr)] ? 0.35 : -0.35;
    } else {
      const taxa = 33144, nb = Math.ceil(dur * taxa), { niveis } = dmcBits(nb);
      for (let i = 0; i < n; i++) a[i] = (niveis[Math.min(nb - 1, Math.floor(i * taxa / sr))] - 64) / 64 * 0.9;
    }
    // envelope curto para não estalar
    const at = Math.floor(sr * 0.01);
    for (let i = 0; i < at; i++) { a[i] *= i / at; a[n - 1 - i] *= i / at; }
    if (canal === 'ruido') for (let i = 0; i < n; i++) a[i] *= Math.exp(-i / n * 3);
    return a;
  }

  // ---------- desenho ----------
  const canvases = $$('canvas[data-onda]');
  function desenha(cv) {
    const box = cv.parentElement, W = box.clientWidth, H = box.clientHeight, r = window.devicePixelRatio || 1;
    if (!W) return;
    cv.width = W * r; cv.height = H * r;
    const ctx = cv.getContext('2d'); ctx.setTransform(r, 0, 0, r, 0, 0);
    const ink = cor('--ink'), linha = cor('--line'), red = cor('--red');
    ctx.strokeStyle = linha; ctx.lineWidth = 1; ctx.beginPath(); ctx.moveTo(0, H / 2); ctx.lineTo(W, H / 2); ctx.stroke();
    const k = cv.dataset.onda, pad = 12, h = H - pad * 2;
    let pts = [];
    if (k === 'pulso') { for (let c = 0; c < 3; c++) DUTY[duty].forEach(b => pts.push(b)); pts = pts.map(b => (b ? 1 : 0)); }
    else if (k === 'tri') { for (let c = 0; c < 2; c++) for (let p = 0; p < 32; p++) pts.push((p < 16 ? 15 - p : p - 16) / 15); }
    else if (k === 'ruido') { const b = lfsr(64, curto); pts = [...b]; }
    else { // escada de ±2 perseguindo um seno lento
      let nv = 64; pts = [];
      for (let i = 0; i < 120; i++) { const alvo = 64 + 22 * Math.sin(2 * Math.PI * i / 60); nv += alvo > nv ? 2 : -2; pts.push((nv - 38) / 52); }
      ctx.strokeStyle = linha; ctx.lineWidth = 1.5; ctx.beginPath();
      for (let i = 0; i <= 120; i++) { const x = i * W / 120, y = pad + (1 - (64 + 22 * Math.sin(2 * Math.PI * i / 60) - 38) / 52) * h; if (i) ctx.lineTo(x, y); else ctx.moveTo(x, y); }
      ctx.stroke();
    }
    const step = W / pts.length;
    ctx.strokeStyle = k === 'pulso' ? red : ink; ctx.lineWidth = 2; ctx.beginPath();
    pts.forEach((v, i) => {
      const x = i * step, y = pad + (1 - v) * h;
      if (i === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
      ctx.lineTo(x + step, y);
    });
    ctx.stroke();
  }
  const desenhaTudo = () => canvases.forEach(desenha);
  const ro = new ResizeObserver(desenhaTudo); canvases.forEach(c => ro.observe(c.parentElement));
  matchMedia('(prefers-color-scheme: dark)').addEventListener('change', desenhaTudo);

  function seq() { $('#apu-seq').innerHTML = DUTY[duty].map(b => `<i class="${b ? 'um' : ''}">${b}</i>`).join(''); }
  grupo($('#apu-duty'), 'd', v => { duty = +v; seq(); desenha($('canvas[data-onda=pulso]')); });
  $('#apu-curto').addEventListener('change', e => { curto = e.target.checked; desenha($('canvas[data-onda=ruido]')); });
  seq();

  // ---------- som ----------
  let ac = null;
  $$('.tocar').forEach(b => b.addEventListener('click', async () => {
    try {
      ac = ac || new (window.AudioContext || window.webkitAudioContext)();
      if (ac.state === 'suspended') await ac.resume();
      const dur = b.dataset.canal === 'dmc' ? 0.7 : 0.8;
      const dados = amostras(b.dataset.canal, ac.sampleRate, dur);
      const buf = ac.createBuffer(1, dados.length, ac.sampleRate); buf.copyToChannel(dados, 0);
      const src = ac.createBufferSource(), g = ac.createGain(); g.gain.value = 0.35;
      src.buffer = buf; src.connect(g).connect(ac.destination); src.start();
      b.classList.add('on'); src.onended = () => b.classList.remove('on');
    } catch (e) { b.textContent = 'Sem áudio'; }
  }));
}
