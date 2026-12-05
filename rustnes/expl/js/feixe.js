'use strict';
// Feixe: a PPU desenhando linha por linha; NMI no vblank; o "rasgo" entre quadros.
{
  const { $, laco, grupo, MUNDO, compor, caranguejoOAM, reduz } = NES;
  const cv = $('#feixe-canvas'), ctx = cv.getContext('2d');
  const [A, B] = MUNDO.nts;
  const tela = new Uint8ClampedArray(256 * 240 * 4);
  let quadroAtual = null;
  let L = 0, dot = 0, vel = reduz ? 0 : 40, sx = 0, passo = 0, quadros = 0, tNmi = 0;

  // fundo rolado na horizontal sobre as duas telas (espelhamento vertical)
  function fundoRolado() {
    const rgba = new Uint8ClampedArray(256 * 240 * 4), px = new Uint8Array(256 * 240);
    for (let y = 0; y < 240; y++) for (let x = 0; x < 256; x++) {
      const wx = (x + sx) % 512, n = wx < 256 ? A : B, i = y * 256 + (wx & 255), o = (y * 256 + x) * 4;
      px[y * 256 + x] = n.px[i];
      rgba[o] = n.rgba[i * 4]; rgba[o + 1] = n.rgba[i * 4 + 1]; rgba[o + 2] = n.rgba[i * 4 + 2]; rgba[o + 3] = 255;
    }
    return { rgba, px };
  }
  function montaQuadro() {
    quadroAtual = compor(fundoRolado(), caranguejoOAM(112, 192, false, passo), true).out;
  }
  function logicaDoJogo() { // roda no NMI
    sx = (sx + (vel >= 15000 ? 1 : vel >= 400 ? 4 : 16)) % 512;
    passo ^= 1;
  }
  const copiaLinha = (l, ate = 256) => { const o = l * 256 * 4; tela.set(quadroAtual.subarray(o, o + ate * 4), o); };

  montaQuadro(); tela.set(quadroAtual);

  function avancar(n) { // n em linhas (pode ser fracionário)
    let pos = L + dot / 341, resta = n;
    while (resta > 0) {
      const l = Math.floor(pos), falta = l + 1 - pos;
      if (resta < falta) { pos += resta; break; }
      if (l < 240) copiaLinha(l);           // linha terminada
      resta -= falta;
      let prox = l + 1;
      if (prox === 241) { logicaDoJogo(); tNmi = performance.now(); } // começo do vblank
      if (prox === 262) { prox = 0; quadros++; montaQuadro(); }        // quadro novo
      pos = prox;
    }
    L = Math.floor(pos); dot = Math.min(340, Math.floor((pos - L) * 341));
    if (L < 240) copiaLinha(L, Math.min(256, dot));
  }

  function desenhar() {
    ctx.putImageData(new ImageData(tela, 256, 240), 0, 0);
    if (L < 240) {
      ctx.fillStyle = 'rgba(255,40,60,.9)'; ctx.fillRect(0, L, 256, 1);
      ctx.fillStyle = '#fff'; ctx.fillRect(Math.min(255, dot), L - 1, 3, 3);
    }
    $('#feixe-linha').textContent = L;
    $('#feixe-ponto').textContent = dot;
    $('#feixe-ciclos').textContent = Math.floor((L * 341 + dot) / 3);
    $('#feixe-fase').textContent = L < 240 ? 'desenhando uma linha visível' : L === 240 ? 'linha de folga' : L < 261 ? 'vblank: a CPU atualiza a VRAM' : 'linha de preparação';
    $('#feixe-marca').style.left = `calc(${((L + dot / 341) / 262 * 100).toFixed(2)}% - 1px)`;
    $('#feixe-nmi').classList.toggle('on', performance.now() - tNmi < (vel >= 15000 ? 60 : 700));
  }

  laco(cv, dt => {
    if (!vel) return;
    avancar(vel * dt / 1000);
    desenhar();
  });
  grupo($('#feixe-vel'), 'v', v => { vel = +v; desenhar(); });
  cv.parentElement.addEventListener('click', () => { if (!vel) { avancar(1); desenhar(); } });
  desenhar();
}
