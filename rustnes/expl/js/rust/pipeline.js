'use strict';
// Topo: a esteira de compilação. Seção Cargo: terminal simulado e a pasta do projeto.
{
  const { $, $$, esc, reduz, realce } = R;
  const sp = n => ' '.repeat(n);

  // Pinta uma linha de terminal: prompt, verbos do Cargo e erros.
  function pintaLinha(l) {
    if (l.startsWith('$ ')) return `<span class="p">$</span> ${esc(l.slice(2))}`;
    const m = l.match(/^(\s*)(Compiling|Finished|Running|Creating|Adding|Updating|Checking|Locking|Downloaded|Removing)\b(.*)$/);
    if (m) return `${m[1]}<span class="v">${m[2]}</span>${esc(m[3])}`;
    if (/^error/.test(l)) return `<span class="e">${esc(l)}</span>`;
    if (/^help|^note|^warning/.test(l)) return `<span class="a">${esc(l)}</span>`;
    if (/^\s*(\d+\s)?\|/.test(l) || /^\s*-->/.test(l)) return `<span class="a">${esc(l.replace(/^(\s*\d*\s*\|).*$/, '$1').replace(/^(\s*-->).*/, '$1'))}</span>${esc(l.replace(/^(\s*\d*\s*\|)|^(\s*-->)/, ''))}`;
    if (/^test result: ok|\.\.\. ok$/.test(l)) return esc(l).replace(/ok/g, '<span class="v">ok</span>');
    return esc(l);
  }
  // Escreve linhas no terminal, com o comando digitado.
  function escreve(el, linhas, fim, acumula) {
    let cancel = false, i = 0;
    if (acumula) el.querySelectorAll('.cur, .d.dica').forEach(x => x.remove()); else el.innerHTML = '';
    const tic = () => {
      if (cancel) return;
      if (i >= linhas.length) { el.insertAdjacentHTML('beforeend', '<span class="cur"></span>'); fim && fim(); return; }
      const l = linhas[i++];
      if (l.startsWith('$ ') && !reduz) {
        const div = document.createElement('div'); el.appendChild(div);
        let k = 2;
        const digita = () => {
          if (cancel) return;
          div.innerHTML = pintaLinha(l.slice(0, k));
          if (k++ < l.length) setTimeout(digita, 22); else setTimeout(tic, 250);
        };
        digita();
      } else {
        el.insertAdjacentHTML('beforeend', `<div>${pintaLinha(l) || ' '}</div>`);
        el.scrollTop = el.scrollHeight;
        setTimeout(tic, reduz ? 0 : (/Compiling|Checking/.test(l) ? 380 : 70));
      }
    };
    tic();
    return () => { cancel = true; };
  }

  // ---------- esteira do topo ----------
  const SRC = {
    ok: ['fn main() {', '    let vidas: u8 = 3;', '    let nome = String::from("NES");', '    println!("Olá, {nome}! Vidas: {vidas}");', '}'],
    tipo: ['fn main() {', '    let vidas: u8 = "três";', '    let nome = String::from("NES");', '    println!("Olá, {nome}! Vidas: {vidas}");', '}'],
    dono: ['fn main() {', '    let nome = String::from("NES");', '    let outro = nome;', '    println!("Olá, {nome}!");', '}']
  };
  const P = '   Compiling rustnes v0.1.0 (/home/voce/rustnes)';
  const SAIDA = {
    ok: ['$ cargo run', P, '    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.61s', '     Running `target/debug/rustnes`', 'Olá, NES! Vidas: 3'],
    tipo: ['$ cargo run', P,
      'error[E0308]: mismatched types',
      ' --> src/main.rs:2:21',
      '  |',
      '2 |     let vidas: u8 = "três";',
      '  | ' + sp(15) + '--' + sp(3) + '^^^^^^ expected `u8`, found `&str`',
      '  | ' + sp(15) + '|',
      '  | ' + sp(15) + 'expected due to this',
      '',
      'error: could not compile `rustnes` (bin "rustnes") due to 1 previous error'],
    dono: ['$ cargo run', P,
      'error[E0382]: borrow of moved value: `nome`',
      ' --> src/main.rs:4:20',
      '  |',
      '2 |     let nome = String::from("NES");',
      '  | ' + sp(8) + '---- move occurs because `nome` has type `String`,',
      '  | ' + sp(13) + 'which does not implement the `Copy` trait',
      '3 |     let outro = nome;',
      '  | ' + sp(16) + '---- value moved here',
      '4 |     println!("Olá, {nome}!");',
      '  | ' + sp(19) + '^^^^^^ value borrowed here after move',
      '  |',
      'help: consider cloning the value if the performance cost is acceptable',
      '  |',
      '3 |     let outro = nome.clone();',
      '  | ' + sp(20) + '++++++++',
      '',
      'error: could not compile `rustnes` (bin "rustnes") due to 1 previous error']
  };
  const PARA = { ok: 6, tipo: 3, dono: 4 };
  const trilho = $('#pipe'), tok = $('#pipe-tok'), ests = $$('.est', trilho), saida = $('#pipe-saida');
  let modo = 'ok', estacao = 0, timer = 0, cancelaTerm = null;

  function poe(k) {
    const r = ests[k].getBoundingClientRect(), t = trilho.getBoundingClientRect();
    tok.style.left = `${r.left - t.left + r.width / 2}px`;
    tok.style.top = `${r.top - t.top + 2}px`;
  }
  function rodar() {
    clearTimeout(timer); cancelaTerm && cancelaTerm();
    $('#pipe-src').innerHTML = SRC[modo].map(realce).join('\n');
    saida.innerHTML = '<span class="d">compilando…</span>';
    estacao = 0; tok.className = 'pipe-tok';
    const alvo = PARA[modo];
    const passo = () => {
      ests.forEach((e, i) => { e.className = 'est' + (i < estacao ? ' feito' : '') + (i === estacao ? ' agora' : '') + (i > alvo ? ' longe' : ''); });
      poe(estacao);
      if (estacao === alvo) {
        const ok = modo === 'ok';
        ests[estacao].classList.add(ok ? 'ok' : 'falhou');
        tok.classList.add(ok ? 'ok' : 'erro');
        cancelaTerm = escreve(saida, SAIDA[modo]);
        return;
      }
      estacao++;
      timer = setTimeout(passo, reduz ? 0 : 650);
    };
    passo();
  }
  $$('#pipe-modo button').forEach(b => b.addEventListener('click', () => {
    $$('#pipe-modo button').forEach(o => o.setAttribute('aria-pressed', o === b));
    modo = b.dataset.m; rodar();
  }));
  new ResizeObserver(() => poe(estacao)).observe(trilho);
  rodar();

  // ---------- Cargo ----------
  const C = 'Compiling rustnes v0.1.0 (/home/voce/rustnes)';
  let criado = false, comMinifb = false, construido = false;
  const arvore = new Map(); // caminho -> {nivel, pasta}
  const CMDS = [
    { c: 'cargo new rustnes', exp: '<b>cargo new</b> cria a pasta com um <code>Cargo.toml</code> (nome, versão, edição, dependências), um <code>src/main.rs</code> com “Hello, world!” e já inicia um repositório git.',
      faz: () => { if (criado) return ['$ cargo new rustnes', 'error: destination `/home/voce/rustnes` already exists']; criado = true; add(['rustnes/', 'Cargo.toml', '.gitignore', 'src/', 'src/main.rs']); return ['$ cargo new rustnes', '    Creating binary (application) `rustnes` package', 'note: see more `Cargo.toml` keys and their definitions at', '      https://doc.rust-lang.org/cargo/reference/manifest.html', '$ cd rustnes']; } },
    { c: 'cargo add minifb', exp: '<b>cargo add</b> escreve a dependência no <code>Cargo.toml</code>. Na próxima compilação o Cargo baixa a crate do crates.io e compila junto.',
      faz: () => { comMinifb = true; construido = false; muda('Cargo.toml'); return ['$ cargo add minifb', '    Updating crates.io index', '      Adding minifb v0.27.0 to dependencies']; } },
    { c: 'cargo check', exp: '<b>cargo check</b> faz toda a verificação (tipos, borrow checker) mas não gera o binário. É o mais rápido: use o tempo todo enquanto escreve.',
      faz: () => { add(['Cargo.lock', 'target/', 'target/debug/']); return ['$ cargo check', ...(comMinifb ? ['    Checking minifb v0.27.0'] : []), '    Checking rustnes v0.1.0 (/home/voce/rustnes)', '    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.38s']; } },
    { c: 'cargo build', exp: '<b>cargo build</b> compila no perfil debug e põe o executável em <code>target/debug/</code>. Só recompila o que mudou.',
      faz: () => { const l = compila('dev'); add(['Cargo.lock', 'target/', 'target/debug/', 'target/debug/rustnes']); construido = true; return ['$ cargo build', ...l]; } },
    { c: 'cargo run', exp: '<b>cargo run</b> compila se precisar e roda o programa. É o comando do dia a dia para ver o emulador.',
      faz: () => { const l = construido ? ['    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.03s'] : compila('dev'); add(['Cargo.lock', 'target/', 'target/debug/', 'target/debug/rustnes']); construido = true; return ['$ cargo run', ...l, '     Running `target/debug/rustnes`', 'Hello, world!']; } },
    { c: 'cargo test', exp: '<b>cargo test</b> compila e roda as funções marcadas com <code>#[test]</code>. O projeto novo ainda não tem nenhuma; no rustnes cada opcode vai ganhar o seu teste.',
      faz: () => { add(['Cargo.lock', 'target/', 'target/debug/']); return ['$ cargo test', '   ' + C, '    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.52s', '     Running unittests src/main.rs (target/debug/deps/rustnes-5f1c2a9e0b7d3c41)', '', 'running 0 tests', '', 'test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s']; } },
    { c: 'cargo build --release', exp: '<b>--release</b> liga todas as otimizações. Demora mais para compilar e o binário em <code>target/release/</code> roda muitas vezes mais rápido. É o que você distribui.',
      faz: () => { add(['Cargo.lock', 'target/', 'target/release/', 'target/release/rustnes']); return ['$ cargo build --release', ...(comMinifb ? ['   Compiling minifb v0.27.0'] : []), '   ' + C, '    Finished `release` profile [optimized] target(s) in 9.73s']; } }
  ];
  function compila(perfil) { return [...(comMinifb ? ['   Compiling minifb v0.27.0'] : []), '   ' + C, `    Finished \`${perfil}\` profile [unoptimized + debuginfo] target(s) in ${comMinifb ? '6.41' : '0.84'}s`]; }
  let novos = new Set();
  function add(ps) { ps.forEach(p => { if (!arvore.has(p)) { arvore.set(p, 1); novos.add(p); } }); }
  function muda(p) { novos.add(p); }
  const ORDEM = ['rustnes/', 'Cargo.toml', 'Cargo.lock', '.gitignore', 'src/', 'src/main.rs', 'target/', 'target/debug/', 'target/debug/rustnes', 'target/release/', 'target/release/rustnes'];
  const NOTA = { 'Cargo.toml': 'o projeto', 'Cargo.lock': 'versões exatas', 'src/main.rs': 'fn main()', 'target/debug/rustnes': 'executável', 'target/release/rustnes': 'otimizado', '.gitignore': 'ignora target/' };
  function pintaArv() {
    const el = $('#cargo-arv');
    if (!criado) { el.innerHTML = '<li class="d">/home/voce/ (vazia)</li>'; return; }
    el.innerHTML = ORDEM.filter(p => arvore.has(p)).map(p => {
      const partes = p.replace(/\/$/, '').split('/'), nivel = p === 'rustnes/' ? 0 : partes.length;
      const nome = partes[partes.length - 1] + (p.endsWith('/') ? '/' : '');
      const extra = p === 'Cargo.toml' && comMinifb ? 'minifb = "0.27"' : NOTA[p] || '';
      return `<li class="${novos.has(p) ? 'novo' : ''} ${p.endsWith('/') ? 'pasta' : ''}" style="padding-left:${nivel * 16 + 4}px">${esc(nome)} ${extra ? `<span class="d">${esc(extra)}</span>` : ''}</li>`;
    }).join('');
  }
  const term = $('#cargo-term');
  let cancelaCargo = null;
  $('#cargo-cmds').innerHTML = CMDS.map((c, i) => `<button data-i="${i}">${c.c}</button>`).join('');
  $$('#cargo-cmds button').forEach(b => b.addEventListener('click', () => {
    const c = CMDS[+b.dataset.i];
    $$('#cargo-cmds button').forEach(o => o.classList.toggle('on', o === b));
    cancelaCargo && cancelaCargo();
    novos = new Set();
    const linhas = !criado && c.c !== 'cargo new rustnes' ? [`$ ${c.c}`, 'error: could not find `Cargo.toml` in `/home/voce` or any parent directory'] : c.faz();
    $('#cargo-explica').innerHTML = !criado ? 'Primeiro é preciso um projeto: comece por <b>cargo new</b>.' : c.exp;
    cancelaCargo = escreve(term, linhas, pintaArv, true);
  }));
  pintaArv();
  term.innerHTML = '<span class="d dica">Clique em um comando. Comece por cargo new.</span>';
  $('#cargo-explica').innerHTML = 'Os comandos rodam numa pasta vazia, <code>/home/voce</code>. A ordem natural é: criar, adicionar uma dependência, checar, compilar, rodar.';
}
