'use strict';
// for percorrendo intervalos e match testando braços de cima para baixo.
{
  const { $, $$, esc, reduz, linhasHTML } = R;

  // ---------- for ----------
  const FAIXAS = [
    { e: '0..5', v: [0, 1, 2, 3, 4], nota: '<code>..</code> não inclui o fim.' },
    { e: '0..=5', v: [0, 1, 2, 3, 4, 5], nota: '<code>..=</code> inclui o fim.' },
    { e: '(0..10).step_by(2)', v: [0, 2, 4, 6, 8], nota: 'Métodos de iterador transformam a sequência.' },
    { e: '(0..5).rev()', v: [4, 3, 2, 1, 0], nota: '<code>rev()</code> percorre ao contrário.' },
    { e: '[3, 1, 4, 1, 5]', v: [3, 1, 4, 1, 5], nota: 'Arrays e Vecs também são iteráveis.' }
  ];
  let f = FAIXAS[0], passo = 0, soma = 0, visivel = false, timer = 0;
  const code = $('#for-code').parentElement, cel = $('#for-celulas');
  function montaFor() {
    code.innerHTML = linhasHTML(['let mut soma = 0;', `for i in ${f.e} {`, '    soma += i;', '}', `// soma = ${f.v.reduce((a, b) => a + b, 0)}`]);
    cel.innerHTML = f.v.map(v => `<i>${v}</i>`).join('');
    passo = 0; soma = 0; pintaFor();
  }
  // passos: 0 = início; depois, para cada item, 2 passos (for, corpo); por fim, saída
  function pintaFor() {
    const n = f.v.length, k = passo - 1, item = k >= 0 ? Math.floor(k / 2) : -1, corpo = k >= 0 && k % 2 === 1;
    const fim = passo > n * 2;
    const linha = passo === 0 ? 0 : fim ? 3 : corpo ? 2 : 1;
    $$('.ln', code).forEach((el, i) => el.classList.toggle('on', i === linha));
    $$('i', cel).forEach((el, i) => { el.classList.toggle('agora', !fim && i === item); el.classList.toggle('feito', i < item || fim); });
    $('#for-i').textContent = item >= 0 && !fim ? f.v[item] : '–';
    $('#for-soma').textContent = soma;
  }
  function tique() {
    if (!visivel) return;
    const n = f.v.length;
    if (passo > n * 2) { montaFor(); return; }
    passo++;
    const k = passo - 1;
    if (k % 2 === 1 && Math.floor(k / 2) < n) soma += f.v[Math.floor(k / 2)];
    pintaFor();
  }
  $('#for-faixas').innerHTML = FAIXAS.map((x, i) => `<button data-i="${i}" class="${i ? '' : 'on'}">${esc(x.e)}</button>`).join('');
  $$('#for-faixas button').forEach(b => b.addEventListener('click', () => {
    f = FAIXAS[+b.dataset.i];
    $$('#for-faixas button').forEach(o => o.classList.toggle('on', o === b));
    montaFor();
  }));
  montaFor();
  new IntersectionObserver(es => { visivel = es[0].isIntersecting; }).observe(cel);
  if (!reduz) timer = setInterval(tique, 650);
  else cel.addEventListener('click', () => { visivel = true; tique(); });
  void timer;

  // ---------- match ----------
  const ML = [
    'let nome = match opcode {',
    '    0xEA => "NOP",',
    '    0xA9 | 0xA5 | 0xAD => "LDA",',
    '    0x10..=0x1F => "linha $1x",',
    '    op if op & 0x80 != 0 => "bit 7 ligado",',
    '    _ => "outro",',
    '};'
  ];
  const BRACOS = [
    { t: v => v === 0xEA, nome: 'NOP', como: 'valor exato' },
    { t: v => [0xA9, 0xA5, 0xAD].includes(v), nome: 'LDA', como: 'um entre vários, separados por |' },
    { t: v => v >= 0x10 && v <= 0x1F, nome: 'linha $1x', como: 'um intervalo inclusivo' },
    { t: v => (v & 0x80) !== 0, nome: 'bit 7 ligado', como: 'uma guarda: o padrão op casa com tudo, e o if decide' },
    { t: () => true, nome: 'outro', como: 'o curinga _, que pega o que sobrou' }
  ];
  const mc = $('#match-code'), mtxt = $('#match-txt'), slider = $('#match-op');
  mc.innerHTML = linhasHTML(ML);
  let animMatch = 0;
  const h2 = v => '$' + v.toString(16).toUpperCase().padStart(2, '0');
  function testa() {
    clearTimeout(animMatch);
    const v = +slider.value;
    $('#match-hex').textContent = h2(v);
    const lns = $$('.ln', mc);
    lns.forEach(l => l.classList.remove('testando', 'nao', 'sim'));
    const alvo = BRACOS.findIndex(b => b.t(v));
    let i = 0;
    const passo = () => {
      if (i > 0) lns[i].classList.remove('testando');
      if (i > 0) lns[i].classList.add(i - 1 === alvo ? 'sim' : 'nao');
      if (i - 1 === alvo) {
        const b = BRACOS[alvo];
        mtxt.innerHTML = `${h2(v)} casou no braço ${alvo + 1} (${b.como}): <b>nome = "${esc(b.nome)}"</b>.${alvo === 1 ? ' O braço de cima foi testado antes e não casou.' : alvo > 1 ? ` Os ${alvo} braços de cima foram testados antes e não casaram.` : ''} Os de baixo nem são olhados.`;
        return;
      }
      i++;
      lns[i].classList.add('testando');
      animMatch = setTimeout(passo, reduz ? 0 : 160);
    };
    passo();
  }
  slider.addEventListener('input', testa);
  $('#match-atalhos').innerHTML = [0xEA, 0xA9, 0x15, 0xC8, 0x42].map(v => `<button data-v="${v}">${h2(v)}</button>`).join('');
  $$('#match-atalhos button').forEach(b => b.addEventListener('click', () => { slider.value = b.dataset.v; testa(); }));
  testa();
}
