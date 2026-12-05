'use strict';
// Mapa de memória: quem responde a cada endereço, nos dois barramentos.
{
  const { $, $$, h4, h2, realce } = NES;
  const COR = { ram: 'var(--c-ram)', ppu: 'var(--c-ppu)', apu: 'var(--c-apu)', cart: 'var(--c-cart)', off: 'var(--c-off)', vram: 'var(--c-cpu)', pad: 'var(--c-ram)' };

  const PPUREG = ['PPUCTRL: liga o NMI, escolhe tabelas e incremento', 'PPUMASK: liga fundo e sprites', 'PPUSTATUS: vblank, sprite 0 hit, overflow', 'OAMADDR: endereço na OAM', 'OAMDATA: lê/escreve na OAM', 'PPUSCROLL: rolagem, duas escritas (X e Y)', 'PPUADDR: endereço na VRAM, duas escritas', 'PPUDATA: lê/escreve na VRAM'];
  const IO = { 0x4014: 'OAMDMA: copia 256 bytes da RAM para a OAM (513 ciclos)', 0x4015: 'status e liga/desliga canais da APU', 0x4016: 'controle 1 (e strobe dos dois)', 0x4017: 'controle 2 na leitura; frame counter da APU na escrita' };

  const CPU = [
    { de: 0x0000, ate: 0x07FF, nome: 'RAM interna', quem: 'RAM', k: 'ram', arm: 'ram',
      nota: a => a < 0x100 ? 'Página zero: instruções com endereço de 1 byte, mais curtas e rápidas.' : a < 0x200 ? 'Pilha: o 6502 guarda aqui endereços de retorno (JSR, interrupções). SP aponta para $01xx.' : 'RAM comum do jogo.' },
    { de: 0x0800, ate: 0x1FFF, nome: 'Espelhos da RAM', quem: 'RAM', k: 'ram', arm: 'ram', esp: a => a & 0x07FF,
      nota: () => 'Só 11 fios de endereço chegam à RAM, então os bits 11 e 12 são ignorados e os mesmos 2 KB aparecem 4 vezes.' },
    { de: 0x2000, ate: 0x2007, nome: 'Registradores da PPU', quem: 'PPU', k: 'ppu', arm: 'ppu', nota: a => PPUREG[a & 7] + '.' },
    { de: 0x2008, ate: 0x3FFF, nome: 'Espelhos dos registradores', quem: 'PPU', k: 'ppu', arm: 'ppu', esp: a => 0x2000 + (a & 7),
      nota: a => 'Só 3 bits de endereço chegam à PPU: os 8 registradores se repetem 1024 vezes. ' + PPUREG[a & 7] + '.' },
    { de: 0x4000, ate: 0x4017, nome: 'APU e entrada/saída', quem: 'APU, DMA, controles', k: 'apu', arm: a => (a === 0x4016 ? 'pad1' : a === 0x4017 ? 'pad2' : 'apu'),
      nota: a => IO[a] ? IO[a] + '.' : a < 0x4004 ? 'Pulso 1.' : a < 0x4008 ? 'Pulso 2.' : a < 0x400C ? 'Triângulo.' : a < 0x4010 ? 'Ruído.' : 'DMC.' },
    { de: 0x4018, ate: 0x401F, nome: 'Modo de teste', quem: 'ninguém', k: 'off', arm: 'off', nota: () => 'Funções de teste do chip, desligadas no console vendido.' },
    { de: 0x4020, ate: 0x5FFF, nome: 'Expansão do cartucho', quem: 'cartucho', k: 'cart', arm: 'cart', nota: () => 'Quase nenhum cartucho usa. Alguns mappers põem registradores aqui.' },
    { de: 0x6000, ate: 0x7FFF, nome: 'PRG-RAM', quem: 'cartucho', k: 'cart', arm: 'cart', nota: () => 'RAM extra do cartucho, às vezes com bateria: é onde fica o “save” de jogos como Zelda.' },
    { de: 0x8000, ate: 0xFFFF, nome: 'PRG-ROM', quem: 'cartucho (mapper)', k: 'cart', arm: 'cart',
      nota: a => a >= 0xFFFA ? (a < 0xFFFC ? 'Vetor de NMI: para onde a CPU pula no vblank.' : a < 0xFFFE ? 'Vetor de RESET: o endereço onde o jogo começa.' : 'Vetor de IRQ/BRK.') : 'Código e dados do jogo. O mapper decide qual banco aparece aqui.' }
  ];
  const PPU = [
    { de: 0x0000, ate: 0x0FFF, nome: 'Pattern table 0', quem: 'cartucho (CHR)', k: 'cart', arm: 'chr', nota: a => `256 tiles de 16 bytes. Este é o byte ${a & 15} do tile ${(a >> 4) & 255}.` },
    { de: 0x1000, ate: 0x1FFF, nome: 'Pattern table 1', quem: 'cartucho (CHR)', k: 'cart', arm: 'chr', nota: a => `Mais 256 tiles. Byte ${a & 15} do tile ${(a >> 4) & 255}. Normalmente uma tabela é do fundo e a outra dos sprites.` },
    ...[0, 1, 2, 3].map(n => ({ de: 0x2000 + n * 0x400, ate: 0x23FF + n * 0x400, nome: `Nametable ${n}`, quem: 'VRAM', k: 'vram', arm: 'nt', nt: true })),
    { de: 0x3000, ate: 0x3EFF, nome: 'Espelho das nametables', quem: 'VRAM', k: 'vram', arm: 'nt', esp: a => a - 0x1000, nt: true },
    { de: 0x3F00, ate: 0x3F1F, nome: 'Paletas', quem: 'PPU (32 bytes)', k: 'ppu', arm: 'pal', pal: true },
    { de: 0x3F20, ate: 0x3FFF, nome: 'Espelhos das paletas', quem: 'PPU (32 bytes)', k: 'ppu', arm: 'pal', esp: a => 0x3F00 + (a & 0x1F), pal: true }
  ];
  const CODE = {
    cpu: [
      ['', 'pub fn read(&mut self, addr: u16) -> u8 {'],
      ['', '    match addr {'],
      ['ram', '        0x0000..=0x1FFF => self.ram[(addr & 0x07FF) as usize],'],
      ['ppu', '        0x2000..=0x3FFF => self.ppu.read_reg(addr & 0x0007),'],
      ['pad1', '        0x4016          => self.controle1.read(),'],
      ['pad2', '        0x4017          => self.controle2.read(),'],
      ['apu', '        0x4000..=0x4015 => self.apu.read(addr),'],
      ['off', '        0x4018..=0x401F => 0, // desligado no console'],
      ['cart', '        0x4020..=0xFFFF => self.cartucho.cpu_read(addr),'],
      ['', '    }'],
      ['', '}']
    ],
    ppu: [
      ['', 'fn ppu_read(&self, addr: u16) -> u8 {'],
      ['', '    match addr & 0x3FFF {'],
      ['chr', '        0x0000..=0x1FFF => self.cartucho.chr_read(addr),'],
      ['nt', '        0x2000..=0x3EFF => self.vram[self.espelhar(addr)],'],
      ['pal', '        0x3F00..=0x3FFF => self.paleta[indice_paleta(addr)],'],
      ['', '        _ => unreachable!(),'],
      ['', '    }'],
      ['', '}']
    ]
  };
  const ATALHOS = {
    cpu: [0x0000, 0x0150, 0x0800, 0x1A2B, 0x2002, 0x3456, 0x4014, 0x4016, 0x6000, 0x8000, 0xFFFC],
    ppu: [0x0000, 0x1010, 0x2000, 0x23C0, 0x2400, 0x2800, 0x3123, 0x3F00, 0x3F11, 0x3F10, 0x3F45]
  };

  let bus = 'cpu', addr = 0x1A2B;
  const lista = $('#mem-lista'), det = $('#mem-det'), code = $('#mem-code'), slider = $('#mem-addr'), hex = $('#mem-hex');
  const regs = () => (bus === 'cpu' ? CPU : PPU);
  const total = () => (bus === 'cpu' ? 0x10000 : 0x4000);
  const tam = r => { const n = r.ate - r.de + 1; return n >= 1024 ? `${n / 1024} KB` : `${n} B`; };

  function montar() {
    const T = total();
    lista.innerHTML = regs().map((r, i) => `<li data-i="${i}"><span class="faixa-end">$${h4(r.de)}–$${h4(r.ate)}</span><span>${r.nome}</span><span class="tam">${tam(r)}</span><span class="barra"><i style="left:${(r.de / T * 100).toFixed(3)}%;width:max(2px,${((r.ate - r.de + 1) / T * 100).toFixed(3)}%);background:${COR[r.k]}"></i><u></u></span></li>`).join('');
    $$('li', lista).forEach(li => li.addEventListener('click', () => { addr = regs()[+li.dataset.i].de; atualizar(); }));
    code.innerHTML = CODE[bus].map(([k, l]) => `<span class="ln" data-k="${k}">${realce(l)}</span>`).join('');
    $('#mem-atalhos').innerHTML = ATALHOS[bus].map(a => `<button data-a="${a}">$${h4(a)}</button>`).join('');
    $$('#mem-atalhos button').forEach(b => b.addEventListener('click', () => { addr = +b.dataset.a; atualizar(); }));
    slider.max = total() - 1;
  }

  function detalhePPU(r, a) {
    if (r.nt) {
      const base = r.esp ? r.esp(a) : a, i = (base - 0x2000) & 0xFFF, t = i >> 10, off = i & 0x3FF;
      const fis = t & 1; // espelhamento vertical
      const oque = off >= 0x3C0 ? `byte ${off - 0x3C0} da tabela de atributos (paleta de um bloco de 32×32)` : `tile da linha ${off >> 5}, coluna ${off & 31}`;
      return `${r.esp ? `Espelho de $${h4(base)}. ` : ''}Dentro da nametable: ${oque}. Com espelhamento vertical, cai em VRAM[$${h4(fis * 0x400 + off)}], a tela ${fis ? 'B' : 'A'}.`;
    }
    if (r.pal) {
      let p = (a & 0x1F);
      const espSpr = (p & 0x13) === 0x10;
      if (espSpr) p &= 0x0F;
      const qual = p === 0 ? 'a cor de fundo universal' : (p & 3) === 0 ? 'uma cor 0 (não usada, transparente)' : `cor ${p & 3} da paleta ${(p >> 2) & 3} de ${(a & 0x10) && !espSpr ? 'sprites' : 'fundo'}`;
      return `${r.esp ? `Espelho de $${h4(0x3F00 + (a & 0x1F))}. ` : ''}${espSpr ? `$3F${h2(a & 0x1F)} é espelho de $3F${h2(p)}: a cor 0 das paletas de sprite é a mesma do fundo. ` : ''}Guarda ${qual}.`;
    }
    return r.nota(a);
  }

  function atualizar() {
    addr = Math.max(0, Math.min(total() - 1, addr | 0));
    const rs = regs(), i = rs.findIndex(r => addr >= r.de && addr <= r.ate), r = rs[i];
    slider.value = addr;
    if (document.activeElement !== hex) hex.value = h4(addr);
    const T = total();
    $$('li', lista).forEach((li, j) => {
      li.classList.toggle('on', j === i);
      const u = li.querySelector('u');
      u.style.display = j === i ? '' : 'none';
      u.style.left = `calc(${(addr / T * 100).toFixed(3)}% - 1px)`;
    });
    const arm = typeof r.arm === 'function' ? r.arm(addr) : r.arm;
    $$('.ln', code).forEach(l => l.classList.toggle('on', l.dataset.k === arm));
    let txt;
    if (bus === 'cpu') {
      const e = r.esp ? r.esp(addr) : null;
      txt = `${e !== null ? `<p>Espelho de <b>$${h4(e)}</b>: o barramento lê o mesmo lugar.</p>` : ''}<p>${r.nota(e !== null ? e : addr)}</p>`;
    } else txt = `<p>${detalhePPU(r, addr)}</p>`;
    det.innerHTML = `<div class="grande">$${h4(addr)}</div><p><span class="quem" style="background:${COR[r.k]}">${r.quem}</span> ${r.nome}, ${tam(r)}</p>${txt}`;
  }

  function trocar(b) {
    bus = b;
    $('#mem-cpu').setAttribute('aria-pressed', b === 'cpu');
    $('#mem-ppu').setAttribute('aria-pressed', b === 'ppu');
    addr = b === 'cpu' ? 0x1A2B : 0x23C0;
    montar(); atualizar();
  }
  $('#mem-cpu').addEventListener('click', () => trocar('cpu'));
  $('#mem-ppu').addEventListener('click', () => trocar('ppu'));
  slider.addEventListener('input', () => { addr = +slider.value; atualizar(); });
  hex.addEventListener('input', () => { const v = parseInt(hex.value, 16); if (!isNaN(v)) { addr = v; atualizar(); } });
  hex.addEventListener('blur', () => { hex.value = h4(addr); });
  montar(); atualizar();
}
