'use strict';
// struct + impl com métodos chamáveis, e trait + Box<dyn> com a vtable.
{
  const { $, $$, esc, reduz, linhasHTML } = R;

  // ---------- struct + impl ----------
  const L = [
    'pub struct Cpu { pub a: u8, pub x: u8, pub pc: u16 }',
    '',
    'impl Cpu {',
    '    pub fn new() -> Self {',
    '        Cpu { a: 0, x: 0, pc: 0x8000 }',
    '    }',
    '    pub fn pc(&self) -> u16 { self.pc }      // só lê',
    '    pub fn inx(&mut self) {                  // modifica',
    '        self.x = self.x.wrapping_add(1);',
    '        self.pc += 1;',
    '    }',
    '    pub fn desligar(self) { }                // consome',
    '}'
  ];
  const code = $('#oop-code');
  code.innerHTML = linhasHTML(L);
  const BTNS = [
    { c: 'let mut cpu = Cpu::new();', ls: [3, 4, 5] },
    { c: 'cpu.inx();', ls: [7, 8, 9, 10] },
    { c: 'cpu.pc()', ls: [6] },
    { c: 'cpu.desligar();', ls: [11] }
  ];
  let cpu = null, morta = false, mudou = [];
  const obj = $('#oop-obj'), txt = $('#oop-txt');
  const h = (v, n) => '0x' + v.toString(16).toUpperCase().padStart(n, '0');
  function pinta(emp) {
    if (!cpu) { obj.innerHTML = '<span class="tipo" style="color:var(--muted)">Nenhuma Cpu ainda. Comece por Cpu::new().</span>'; return; }
    obj.innerHTML = `<div class="obj${morta ? ' morto' : ''}"><header>cpu: Cpu</header><div class="f">
      <span>a</span><b class="${mudou.includes('a') ? 'mudou' : ''}">${h(cpu.a, 2)}</b>
      <span>x</span><b class="${mudou.includes('x') ? 'mudou' : ''}">${h(cpu.x, 2)}</b>
      <span>pc</span><b class="${mudou.includes('pc') ? 'mudou' : ''}">${h(cpu.pc, 4)}</b></div></div>${emp || ''}`;
  }
  function chama(i) {
    const b = BTNS[i];
    $$('.ln', code).forEach((el, j) => { el.classList.toggle('on', b.ls.includes(j)); el.classList.remove('erro'); });
    mudou = [];
    if (i === 0) { cpu = { a: 0, x: 0, pc: 0x8000 }; morta = false; mudou = ['a', 'x', 'pc']; pinta('<span class="emp dono">dona: a variável cpu</span>'); txt.innerHTML = '<code>Cpu::new()</code> é uma <b>função associada</b>: não recebe self, é chamada pelo nome do tipo e devolve uma instância nova. É o “construtor” por convenção.'; return; }
    if (!cpu || morta) {
      $$('.ln', code).forEach(el => el.classList.remove('on'));
      txt.innerHTML = !cpu ? 'Ainda não existe <b>cpu</b>: crie com <code>Cpu::new()</code>.' : '<span style="color:var(--err);font-weight:600">error[E0382]: borrow of moved value: `cpu`</span>. <code>desligar(self)</code> tomou posse da Cpu e ela deixou de existir. Para usar de novo, crie outra.';
      return;
    }
    if (i === 1) { cpu.x = (cpu.x + 1) & 0xFF; cpu.pc = (cpu.pc + 1) & 0xFFFF; mudou = ['x', 'pc']; pinta('<span class="emp mut">&amp;mut self: empréstimo exclusivo durante a chamada</span>'); txt.innerHTML = '<code>inx(&amp;mut self)</code> recebe a Cpu emprestada para modificar. O chamador escreve só <code>cpu.inx()</code>; o Rust passa <code>&amp;mut cpu</code> sozinho. Por isso a variável precisa ser <code>let mut</code>.'; }
    if (i === 2) { pinta('<span class="emp ref">&amp;self: empréstimo só de leitura</span>'); txt.innerHTML = `<code>pc(&amp;self)</code> só lê, então pede <code>&amp;self</code> e devolve <b>${h(cpu.pc, 4)}</b>. Como <code>u16</code> é <code>Copy</code>, o valor sai copiado.`; }
    if (i === 3) { morta = true; pinta('<span class="emp dono">self: a função tomou posse</span>'); txt.innerHTML = '<code>desligar(self)</code> recebe a Cpu <b>por valor</b>: ela é movida para dentro da função e liberada quando a função termina. Tente chamar outro método agora.'; }
  }
  $('#oop-btns').innerHTML = BTNS.map((b, i) => `<button data-i="${i}">${esc(b.c)}</button>`).join('');
  $$('#oop-btns button').forEach(b => b.addEventListener('click', () => chama(+b.dataset.i)));
  chama(0);

  // ---------- trait + dyn ----------
  const IMPL = {
    Nrom: { campos: [['prg', 'Vec<u8> (32 KB)']], corpo: 'self.prg[(addr - 0x8000) as usize]', res: '$4C', nota: 'NROM não troca nada: lê direto do PRG.' },
    UxRom: { campos: [['prg', 'Vec<u8> (128 KB)'], ['banco', '3']], corpo: 'self.prg[self.banco * 0x4000 + ...]', res: '$A9', nota: 'UxROM soma o banco escolhido: lê do banco 3.' },
    Mmc1: { campos: [['prg', 'Vec<u8> (256 KB)'], ['shift', '0b10000'], ['regs', '[u8; 4]']], corpo: 'self.prg[self.banco_prg() + ...]', res: '$78', nota: 'MMC1 calcula o banco a partir dos seus registradores.' }
  };
  let tipo = 'UxRom', anim = 0;
  const fig = $('#dyn-fig');
  function desenha(tok) {
    const im = IMPL[tipo];
    const W = 560, H = 250;
    const campos = im.campos.map(([n, v], i) => `<text x="300" y="${58 + i * 20}" font-size="13" font-family="Fira Code, monospace" fill="currentColor">${esc(n)}: ${esc(v)}</text>`).join('');
    fig.innerHTML = `<svg viewBox="0 0 ${W} ${H}" role="img" aria-label="Box dyn Mapper: ponteiro para os dados e ponteiro para a vtable de ${tipo}">
      <defs><marker id="dy-p" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path d="M0 0L10 5L0 10z" style="fill:var(--ink)"/></marker>
      <marker id="dy-o" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path d="M0 0L10 5L0 10z" style="fill:var(--ox)"/></marker></defs>
      <text x="0" y="16" font-size="12.5" fill="currentColor" opacity=".7" font-family="Fira Sans, sans-serif">pilha</text>
      <text x="290" y="16" font-size="12.5" fill="currentColor" opacity=".7" font-family="Fira Sans, sans-serif">heap e código</text>
      <text x="0" y="44" font-size="13" font-family="Fira Code, monospace" fill="currentColor" font-weight="600">cart: Box&lt;dyn Mapper&gt;</text>
      <rect x="0" y="54" width="110" height="34" rx="5" style="fill:var(--ink)"/><text x="55" y="76" text-anchor="middle" font-size="13" font-family="Fira Code, monospace" style="fill:var(--bg)">dados</text>
      <rect x="114" y="54" width="110" height="34" rx="5" style="fill:var(--ox)"/><text x="169" y="76" text-anchor="middle" font-size="13" font-family="Fira Code, monospace" fill="#fff">vtable</text>
      <rect x="290" y="26" width="262" height="${30 + im.campos.length * 20}" rx="7" fill="none" stroke="currentColor" stroke-width="1.5"/>
      <text x="300" y="42" font-size="13" font-family="Fira Code, monospace" fill="currentColor" font-weight="600">${tipo} { }</text>${campos}
      <rect x="290" y="136" width="262" height="94" rx="7" fill="none" style="stroke:var(--ox)" stroke-width="1.5"/>
      <text x="300" y="155" font-size="12.5" font-family="Fira Code, monospace" style="fill:var(--ox)" font-weight="600">vtable de ${tipo} como Mapper</text>
      <text x="300" y="177" font-size="12.5" font-family="Fira Code, monospace" fill="currentColor">cpu_read  → ${tipo}::cpu_read</text>
      <text x="300" y="197" font-size="12.5" font-family="Fira Code, monospace" fill="currentColor">cpu_write → ${tipo}::cpu_write</text>
      <text x="300" y="217" font-size="12.5" font-family="Fira Code, monospace" fill="currentColor" opacity=".7">drop, tamanho, alinhamento</text>
      <path d="M110 71 C 200 71, 210 40, 288 40" fill="none" style="stroke:var(--ink)" stroke-width="2" marker-end="url(#dy-p)"/>
      <path d="M224 71 C 260 71, 250 150, 288 150" fill="none" style="stroke:var(--ox)" stroke-width="2" marker-end="url(#dy-o)"/>
      ${tok ? `<circle cx="${tok[0]}" cy="${tok[1]}" r="8" style="fill:var(--ox)" stroke="#fff" stroke-width="2"/>` : ''}
      <text x="0" y="130" font-size="12.5" fill="currentColor" font-family="Fira Sans, sans-serif">Um “ponteiro gordo”: 2 endereços.</text>
      <text x="0" y="150" font-size="12.5" fill="currentColor" font-family="Fira Sans, sans-serif">O tipo concreto some do tipo da</text>
      <text x="0" y="170" font-size="12.5" fill="currentColor" font-family="Fira Sans, sans-serif">variável; a vtable lembra qual é.</text>
    </svg>`;
  }
  function chamar() {
    cancelAnimationFrame(anim);
    const im = IMPL[tipo];
    // caminho: botão vtable → linha cpu_read → resultado
    const pts = [[169, 71], [260, 110], [300, 172], [420, 172]];
    const t0 = performance.now(), dur = reduz ? 1 : 1400;
    $('#dyn-txt').innerHTML = 'Chamando…';
    const f = t => {
      const k = Math.min(1, (t - t0) / dur), seg = k * (pts.length - 1), i = Math.min(pts.length - 2, Math.floor(seg)), e = seg - i;
      desenha([pts[i][0] + (pts[i + 1][0] - pts[i][0]) * e, pts[i][1] + (pts[i + 1][1] - pts[i][1]) * e]);
      if (k < 1) anim = requestAnimationFrame(f);
      else { desenha(); $('#dyn-txt').innerHTML = `A chamada segue a vtable até <code>${tipo}::cpu_read</code>, que faz <code>${esc(im.corpo)}</code> e devolve <b>${im.res}</b>. ${im.nota} O código que chamou é o mesmo para os três.`; }
    };
    anim = requestAnimationFrame(f);
  }
  $$('#dyn-tipo button').forEach(b => b.addEventListener('click', () => {
    $$('#dyn-tipo button').forEach(o => o.setAttribute('aria-pressed', o === b));
    tipo = b.dataset.t; desenha();
    $('#dyn-txt').innerHTML = `Agora o cartucho guarda um <b>${tipo}</b>. A variável continua sendo <code>Box&lt;dyn Mapper&gt;</code>; só os ponteiros mudaram.`;
  }));
  $('#dyn-chamar').addEventListener('click', chamar);
  desenha();
  $('#dyn-txt').innerHTML = '<code>let cart: Box&lt;dyn Mapper&gt; = Box::new(UxRom::new(prg));</code> O cartucho não sabe, em tempo de compilação, qual mapper vai receber. Clique para chamar.';
}
