'use strict';
// CPU: um 6502 de brinquedo que roda o programa da soma, fase por fase.
{
  const { $, $$, h2, h4 } = NES;
  const PROG = [
    { a: 0x8000, b: [0xA2, 0x05], asm: 'LDX #$05', c: 'X = 5 (contador)' },
    { a: 0x8002, b: [0xA9, 0x00], asm: 'LDA #$00', c: 'A = 0 (soma)' },
    { a: 0x8004, b: [0x18], asm: 'CLC', c: 'zera o carry' },
    { a: 0x8005, b: [0x86, 0x00], asm: 'STX $00', c: 'guarda X na página zero', rot: 'laço:' },
    { a: 0x8007, b: [0x65, 0x00], asm: 'ADC $00', c: 'A = A + mem[$00] + carry' },
    { a: 0x8009, b: [0xCA], asm: 'DEX', c: 'X = X − 1' },
    { a: 0x800A, b: [0xD0, 0xF9], asm: 'BNE laço', c: 'volta enquanto X ≠ 0' },
    { a: 0x800C, b: [0x8D, 0x00, 0x02], asm: 'STA $0200', c: 'grava o resultado' },
    { a: 0x800F, b: [0x4C, 0x0F, 0x80], asm: 'JMP $800F', c: 'fica parado aqui' }
  ];
  const FL = ['N', 'V', '–', 'B', 'D', 'I', 'Z', 'C'];
  const FLN = { N: 'negativo (bit 7)', V: 'overflow com sinal', '–': 'sempre 1', B: 'veio de BRK', D: 'decimal (ignorado no NES)', I: 'interrupções desligadas', Z: 'resultado zero', C: 'carry (vai-um)' };

  let s, fase, ops, operando, alvoMem, mudou, flagsAntes, fim;
  const mem = new Uint8Array(0x10000);

  const zn = v => { s.p = (s.p & ~0x82) | (v === 0 ? 0x02 : 0) | (v & 0x80); };
  const fz = () => (s.p >> 1) & 1;
  const sinal = v => (v & 0x80 ? v - 256 : v);

  // Tabela de opcodes do programa: nome, modo, bytes, ciclos e o que fazer.
  const OPS = {
    0xA2: { m: 'LDX', modo: 'imediato', n: 2, c: 2, run: o => { s.x = o; zn(s.x); mudou.push('X'); return `X ← <b>$${h2(o)}</b>. Z = ${fz()} e N = ${s.x >> 7}: o valor não é zero nem tem o bit 7 ligado.`; } },
    0xA9: { m: 'LDA', modo: 'imediato', n: 2, c: 2, run: o => { s.a = o; zn(s.a); mudou.push('A'); return `A ← <b>$${h2(o)}</b>. Como é zero, a flag Z liga.`; } },
    0x18: { m: 'CLC', modo: 'implícito', n: 1, c: 2, run: () => { s.p &= ~1; return 'C ← 0. O ADC soma o carry junto, então ele precisa começar zerado.'; } },
    0x86: { m: 'STX', modo: 'página zero', n: 2, c: 3, run: o => { mem[o] = s.x; alvoMem = o; return `mem[<b>$00${h2(o)}</b>] ← X = $${h2(s.x)}. Página zero ($0000–$00FF) usa endereço de 1 byte: instrução menor e mais rápida.`; } },
    0x65: { m: 'ADC', modo: 'página zero', n: 2, c: 3, run: o => {
      const m = mem[o], cin = s.p & 1, a0 = s.a, r = a0 + m + cin;
      const v = (~(a0 ^ m) & (a0 ^ r) & 0x80) ? 0x40 : 0;
      s.a = r & 0xFF; s.p = (s.p & ~0x41) | (r > 0xFF ? 1 : 0) | v; zn(s.a); mudou.push('A');
      return `A ← $${h2(a0)} + $${h2(m)} + ${cin} = <b>$${h2(s.a)}</b> (${s.a}). Sem vai-um: C = ${s.p & 1}.`; } },
    0xCA: { m: 'DEX', modo: 'implícito', n: 1, c: 2, run: () => { s.x = (s.x - 1) & 0xFF; zn(s.x); mudou.push('X'); return `X ← <b>$${h2(s.x)}</b>. ${s.x === 0 ? 'Chegou a zero: Z liga, e é isso que o BNE vai olhar.' : 'Ainda não é zero: Z = 0.'}`; } },
    0xD0: { m: 'BNE', modo: 'relativo', n: 2, c: 2, run: o => {
      const prox = s.pc, d = sinal(o);
      if (!fz()) { s.pc = (prox + d) & 0xFFFF; ops.extra = 1; return `Z = 0, então desvia: PC = $${h4(prox)} + (${d}) = <b>$${h4(s.pc)}</b>. Desviar custa 1 ciclo a mais.`; }
      return `Z = 1 (X chegou a zero): não desvia e segue para <b>$${h4(prox)}</b>.`; } },
    0x8D: { m: 'STA', modo: 'absoluto', n: 3, c: 4, run: o => { mem[o] = s.a; alvoMem = o; return `mem[<b>$${h4(o)}</b>] ← A = $${h2(s.a)}. O endereço vem em 2 bytes, o menos significativo primeiro (little-endian).`; } },
    0x4C: { m: 'JMP', modo: 'absoluto', n: 3, c: 3, run: o => { const de = s.pc - 3; s.pc = o; if (o === de) fim = true;
      return fim ? `PC ← <b>$${h4(o)}</b>, o próprio endereço. Pronto: A = $${h2(s.a)} = 15 = 5+4+3+2+1, gravado em $0200. Jogos de verdade ficam num laço assim, esperando o NMI.` : `PC ← $${h4(o)}.`; } }
  };

  // ---------- montagem da interface ----------
  const corpo = $('#cpu-lista');
  corpo.innerHTML = PROG.map(l => `<tr data-a="${l.a}"><td>${h4(l.a)}</td><td>${l.b.map((x, i) => `<span class="byte" data-a="${l.a + i}">${h2(x)}</span>`).join(' ')}</td><td>${l.rot ? `<span class="rotulo">${l.rot}</span>` : ''}${l.asm}</td><td>${l.c}</td></tr>`).join('');
  const regsEl = $('#cpu-regs'), flagsEl = $('#cpu-flags'), det = $('#cpu-detalhe');
  regsEl.innerHTML = ['A', 'X', 'Y', 'PC', 'SP', 'P'].map(r => `<div class="reg" data-r="${r}"><span>${r}</span><b>00</b></div>`).join('');
  flagsEl.innerHTML = FL.map((f, i) => `<div class="flag" data-i="${7 - i}" title="${FLN[f]}"><span>${f}</span><b>0</b></div>`).join('');

  function reset() {
    mem.fill(0);
    PROG.forEach(l => l.b.forEach((x, i) => { mem[l.a + i] = x; }));
    s = { a: 0, x: 0, y: 0, sp: 0xFD, pc: 0x8000, p: 0x24, ciclos: 0 };
    fase = 0; ops = null; operando = 0; alvoMem = -1; mudou = []; flagsAntes = s.p; fim = false;
    det.innerHTML = 'O PC aponta para <b>$8000</b>, onde começa o programa. Clique em <em>Próxima fase</em>.';
    pinta(-1);
  }

  function pinta(faseFeita) {
    $$('.fase').forEach(f => f.classList.toggle('on', +f.dataset.f === faseFeita));
    const vals = { A: h2(s.a), X: h2(s.x), Y: h2(s.y), PC: h4(s.pc), SP: h2(s.sp), P: h2(s.p) };
    $$('.reg', regsEl).forEach(r => { r.querySelector('b').textContent = '$' + vals[r.dataset.r]; r.classList.toggle('mudou', mudou.includes(r.dataset.r)); });
    $$('.flag', flagsEl).forEach(f => {
      const bit = +f.dataset.i, v = (s.p >> bit) & 1;
      f.querySelector('b').textContent = v;
      f.classList.toggle('um', !!v);
      f.classList.toggle('mudou', faseFeita === 2 && ((flagsAntes >> bit) & 1) !== v);
    });
    // linha atual e bytes destacados
    const pcLinha = faseFeita === 2 ? s.pc : (ops ? ops.pc0 : s.pc);
    $$('tr', corpo).forEach(tr => tr.classList.toggle('atual', +tr.dataset.a === pcLinha));
    $$('.byte', corpo).forEach(b => {
      const a = +b.dataset.a;
      b.classList.toggle('op', !!ops && faseFeita >= 0 && faseFeita < 2 && a === ops.pc0);
      b.classList.toggle('arg', !!ops && faseFeita === 1 && a > ops.pc0 && a < ops.pc0 + ops.def.n);
    });
    $('#cpu-ciclos').textContent = s.ciclos;
    $('#cpu-pontos').textContent = s.ciclos * 3;
    $('#cpu-m00').textContent = '$' + h2(mem[0]);
    $('#cpu-m200').textContent = '$' + h2(mem[0x200]);
  }

  function passo() {
    if (fim) { reset(); return; }
    mudou = [];
    if (fase === 0) {
      const op = mem[s.pc];
      ops = { pc0: s.pc, op, def: OPS[op], extra: 0 };
      det.innerHTML = `Lê o byte no endereço do PC (<b>$${h4(s.pc)}</b>): <b>$${h2(op)}</b>. Por enquanto é só um número; a CPU ainda não sabe o que ele significa.`;
      pinta(0); fase = 1; return;
    }
    if (fase === 1) {
      const d = ops.def;
      operando = d.n === 2 ? mem[ops.pc0 + 1] : d.n === 3 ? mem[ops.pc0 + 1] | (mem[ops.pc0 + 2] << 8) : 0;
      const arg = d.n === 1 ? 'Não tem operando.' : `Operando: <b>${d.n === 3 ? '$' + h4(operando) : '$' + h2(operando)}</b>${d.n === 3 ? ` (bytes $${h2(operando & 255)} $${h2(operando >> 8)}, invertidos)` : ''}.`;
      det.innerHTML = `Na tabela de opcodes, <b>$${h2(ops.op)}</b> = <b>${d.m}</b>, modo ${d.modo}: ${d.n} byte${d.n > 1 ? 's' : ''}, ${d.c} ciclos. ${arg}`;
      pinta(1); fase = 2; return;
    }
    flagsAntes = s.p;
    s.pc = (ops.pc0 + ops.def.n) & 0xFFFF;
    mudou.push('PC');
    const txt = ops.def.run(operando);
    s.ciclos += ops.def.c + ops.extra;
    det.innerHTML = txt;
    if (flagsAntes !== s.p) mudou.push('P');
    pinta(2); fase = 0;
    if (fim) parar();
  }

  let timer = 0;
  const bRodar = $('#cpu-rodar');
  function parar() { clearInterval(timer); timer = 0; bRodar.textContent = 'Rodar'; }
  bRodar.addEventListener('click', () => {
    if (timer) { parar(); return; }
    if (fim) reset();
    bRodar.textContent = 'Pausar';
    timer = setInterval(passo, 520);
  });
  $('#cpu-passo').addEventListener('click', () => { parar(); passo(); });
  $('#cpu-instr').addEventListener('click', () => { parar(); if (fim) reset(); do { passo(); } while (fase !== 0 && !fim); });
  $('#cpu-reset').addEventListener('click', () => { parar(); reset(); });
  reset();
}
