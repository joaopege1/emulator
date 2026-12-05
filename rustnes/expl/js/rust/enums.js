'use strict';
// Result e ?: o caminho de carregar() para arquivos diferentes.
{
  const { $, $$, esc, reduz, linhasHTML } = R;
  const L = [
    'fn carregar(bytes: &[u8]) -> Result<Cartucho, String> {',
    '    let cab = bytes.get(0..16).ok_or("arquivo curto demais")?;',
    '    if &cab[0..4] != b"NES\\x1A" {',
    '        return Err("não é um arquivo iNES".into());',
    '    }',
    '    let mapper = (cab[7] & 0xF0) | (cab[6] >> 4);',
    '    let m = criar_mapper(mapper, &bytes[16..])?;',
    '    Ok(Cartucho { mapper: m, vertical: cab[6] & 1 == 1 })',
    '}'
  ];
  const ARQ = [
    { n: 'jogo.nes', d: 'NROM, 40 KB', passos: [
      [1, 'bytes.get(0..16) = Some(&[4E 45 53 1A 02 01 01 00 …]): o ? desembrulha e cab recebe o slice'],
      [2, 'a assinatura confere: NES␚. O if não entra'],
      [5, 'mapper = (0x00 & 0xF0) | (0x01 >> 4) = 0'],
      [6, 'criar_mapper(0, …) = Ok(Box<Nrom>): o ? desembrulha'],
      [7, 'devolve Ok']], fim: ['ok', 'Ok(Cartucho { mapper: Nrom, vertical: true })'] },
    { n: 'curto.nes', d: '10 bytes', passos: [
      [1, 'bytes.get(0..16) = None, porque só há 10 bytes. ok_or troca por Err("arquivo curto demais") e o ? devolve na hora', true]], fim: ['err', 'Err("arquivo curto demais")'] },
    { n: 'foto.png', d: 'não é ROM', passos: [
      [1, 'bytes.get(0..16) = Some(&[89 50 4E 47 0D 0A 1A 0A …])'],
      [2, 'os 4 primeiros bytes são 89 50 4E 47, a assinatura de PNG'],
      [3, 'return antecipado com o erro', true]], fim: ['err', 'Err("não é um arquivo iNES")'] },
    { n: 'raro.nes', d: 'mapper 99', passos: [
      [1, 'bytes.get(0..16) = Some(&[4E 45 53 1A 08 00 30 60 …])'],
      [2, 'assinatura confere'],
      [5, 'mapper = (0x60 & 0xF0) | (0x30 >> 4) = 0x63 = 99'],
      [6, 'criar_mapper(99, …) = Err("mapper 99 não suportado"): o ? devolve esse erro para quem chamou', true]], fim: ['err', 'Err("mapper 99 não suportado")'] }
  ];
  const code = $('#res-code'), saida = $('#res-saida');
  code.innerHTML = linhasHTML(L);
  let timer = 0;
  function roda(i) {
    clearTimeout(timer);
    const a = ARQ[i];
    $$('#res-arquivos button').forEach((b, j) => b.classList.toggle('on', i === j));
    const lns = $$('.ln', code);
    lns.forEach(l => l.classList.remove('on', 'feito', 'erro', 'volta-cedo', 'pula'));
    saida.className = 'res-saida'; saida.innerHTML = '';
    let k = 0;
    const passo = () => {
      lns.forEach(l => { if (l.classList.contains('on')) { l.classList.remove('on'); l.classList.add('feito'); } });
      if (k >= a.passos.length) {
        const [t, v] = a.fim;
        saida.classList.add(t);
        saida.insertAdjacentHTML('beforeend', `<div style="margin-top:6px">carregar devolveu <b>${esc(v)}</b>. ${t === 'ok' ? 'Quem chamou recebe o cartucho pronto.' : 'Quem chamou decide: mostrar a mensagem, tentar outro arquivo, encerrar.'}</div>`);
        return;
      }
      const [ln, msg, sai] = a.passos[k++];
      lns[ln].classList.add(sai ? 'erro' : 'on');
      if (sai) lns[ln].classList.add('volta-cedo');
      saida.insertAdjacentHTML('beforeend', `<div>linha ${ln + 1}: ${esc(msg)}</div>`);
      timer = setTimeout(passo, reduz ? 0 : 900);
    };
    passo();
  }
  $('#res-arquivos').innerHTML = ARQ.map((a, i) => `<button data-i="${i}">${esc(a.n)} <span style="opacity:.7">(${esc(a.d)})</span></button>`).join('');
  $$('#res-arquivos button').forEach(b => b.addEventListener('click', () => roda(+b.dataset.i)));
  roda(0);

  // enums na memória
  const EX = [
    ['Vertical', [['tg', 'Vertical']], 'variante sem dados'],
    ['Some(0xA9)', [['tg', 'Some'], ['dd', '0xA9']], 'Option<u8> com valor'],
    ['None', [['tg', 'None']], 'Option<u8> vazio: não é null, é uma variante'],
    ['Ok(cart)', [['tg', 'Ok'], ['dd', 'Cartucho { … }']], 'Result deu certo'],
    ['Err(msg)', [['tg', 'Err'], ['dd', '"mapper 99 não suportado"']], 'Result com o erro']
  ];
  $('#enum-vis').innerHTML = EX.map(([n, partes, d]) => `<div class="enum-linha"><span>${esc(n)}</span><span class="cx" title="${esc(d)}">${partes.map(([c, t]) => `<span class="${c}">${esc(t)}</span>`).join('')}</span></div>`).join('');
}
