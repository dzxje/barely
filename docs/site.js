// The small Smooth on the page, the language, and the numbers from GitHub. No libraries, no tracking.
(() => {
  const $ = (s, el = document) => el.querySelector(s), $$ = (s, el = document) => [...el.querySelectorAll(s)];
  const keep = { get: k => { try { return localStorage.getItem(k); } catch { return null; } }, set: (k, v) => { try { localStorage.setItem(k, v); } catch { /* private window */ } } };

  // Language: English is in the page itself.
  const en = {};
  $$('[data-t]').forEach(e => en[e.dataset.t] = e.textContent);
  $$('[data-ta]').forEach(e => en[e.dataset.ta] ??= e.getAttribute(e.tagName === 'IMG' ? 'alt' : 'aria-label'));
  Object.assign(en, { d_play: 'Play', title: document.title, downloads: 'downloads', copied: 'Copied', d_am: 'Good morning', d_pm: 'Good afternoon', d_search: $('#find-in').placeholder,
    a_files: 'File Explorer', a_notes: 'Notepad', a_calc: 'Calculator', a_paint: 'Paint', a_term: 'Terminal', a_set: 'Settings', a_photos: 'Photos', d_none: 'Nothing found',
    y_event: 'Design review', y_event2: 'in 10 min', y_claude: 'my-website', y_claude2: 'Waiting for your permission', y_focus2: 'Focus' });
  let lang = 'en', total = 0;
  const t = k => (lang === 'vi' && window.VI?.[k]) || en[k] || k;
  const speak = to => {
    lang = to = to === 'vi' && window.VI ? 'vi' : 'en';
    document.documentElement.lang = to;
    document.title = t('title');
    $$('[data-t]').forEach(e => e.textContent = t(e.dataset.t));
    $$('[data-ta]').forEach(e => e.setAttribute(e.tagName === 'IMG' ? 'alt' : 'aria-label', t(e.dataset.ta)));
    $$('[data-lang]').forEach(b => b.setAttribute('aria-pressed', b.dataset.lang === to));
    $('#song').setAttribute('aria-label', t(desk.classList.contains('playing') ? 'd_pause' : 'd_play'));
    $('#find-in').placeholder = t('d_search');
    $('#find-in').setAttribute('aria-label', t('d_search'));
    tick();
    count();
    find();
    say(said);
  };

  // The desk.
  const desk = $('#desk'), now = $('#now'), panels = $$('.panel');
  const show = id => {
    panels.forEach(p => p.classList.toggle('open', p.id === id && !p.classList.contains('open')));
    $$('.bar [aria-controls]').forEach(b => b.setAttribute('aria-expanded', $('#' + b.getAttribute('aria-controls')).classList.contains('open')));
  };
  $$('.bar [aria-controls]').forEach(b => b.addEventListener('click', e => {
    const p = $('#' + b.getAttribute('aria-controls'));
    show(p.id);
    // From the keyboard, go on inside what has opened.
    if (!p.classList.contains('open')) return;
    if (p.id === 'p-start' && matchMedia('(hover: hover)').matches) $('#find-in').focus({ preventScroll: true });
    else if (!e.detail) p.focus({ preventScroll: true });
  }));
  desk.addEventListener('click', e => { if (e.target === desk) show(); });
  document.addEventListener('keydown', e => {
    const open = $('.panel.open');
    if (e.key !== 'Escape' || !open) return;
    show();
    if (open.contains(document.activeElement)) $(`[aria-controls=${open.id}]`).focus();
  });
  // Start: a few apps, and sums as in the program.
  const apps = ['a_files', 'a_notes', 'a_calc', 'a_paint', 'a_term', 'a_set', 'a_photos'];
  function sum(q) {
    const m = q.replace(/\s/g, '').replace(/,/g, '.').match(/^(-?\d+(?:\.\d+)?)([-+*/×÷])(-?\d+(?:\.\d+)?)$/);
    if (!m) return null;
    const [a, b] = [+m[1], +m[3]], r = m[2] === '+' ? a + b : m[2] === '-' ? a - b : '*×'.includes(m[2]) ? a * b : a / b;
    return Number.isFinite(r) ? String(+r.toPrecision(12)) : null;
  }
  const plain = x => x.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '').replace(/đ/g, 'd');
  function find() {
    const q = $('#find-in').value.trim(), s = sum(q);
    const hits = s !== null ? [`${q} = ${s}`] : apps.map(t).filter(a => plain(a).includes(plain(q)));
    $('#hits').replaceChildren(...(hits.length ? hits : [t('d_none')]).slice(0, 5).map((h, i) => {
      const li = document.createElement('li'), sign = document.createElement('i');
      sign.className = 'n' + (s !== null ? 2 : apps.map(t).indexOf(h));
      li.append(sign, h);
      if (!i && q && hits.length) li.className = 'first';
      return li;
    }));
  }
  $('#find-in').addEventListener('input', find);

  // What the pill in the middle can say.
  const signs = { event: 'day', claude: 'term', song: 'play', code: 'key', focus: 'target', volume: 'sound' };
  const words = {
    event: () => [t('y_event'), t('y_event2')], claude: () => [t('y_claude'), t('y_claude2')], song: () => ['Northern Lights', 'The Quiet Hours'],
    code: () => ['482 913', ''], focus: () => ['24:59', t('y_focus2')], volume: () => ['62%', '']
  };
  let said = 'event';
  function say(what) {
    said = what;
    const box = $('#say-it'), from = box.offsetWidth, [main, more] = words[what]();
    $('#say-main').textContent = main;
    $('#say-more').textContent = more;
    $('#say-sign use').setAttribute('href', '#' + signs[what]);
    box.dataset.now = what;
    $$('[data-say]').forEach(b => b.setAttribute('aria-pressed', b.dataset.say === what));
    // It grows and shrinks to what it has to say, as the real one does.
    if (from && !matchMedia('(prefers-reduced-motion: reduce)').matches) {
      box.animate([{ width: from + 'px' }, { width: box.offsetWidth + 'px' }], { duration: 480, easing: 'cubic-bezier(.2, 1.3, .35, 1)' });
    }
  }
  $$('[data-say]').forEach(b => b.addEventListener('click', () => say(b.dataset.say)));

  let ends = 0, running = null;
  const two = n => String(n).padStart(2, '0');
  function tick() {
    const d = new Date();
    $$('[data-clock]').forEach(c => c.textContent = `${two(d.getHours())}:${two(d.getMinutes())}`);
    $('#d-date').textContent = d.toLocaleDateString(lang === 'vi' ? 'vi-VN' : 'en-GB', { weekday: 'long', day: 'numeric', month: 'long' });
    const h = d.getHours();
    $('[data-t=d_hi]').textContent = t(h < 12 ? 'd_am' : h < 18 ? 'd_pm' : 'd_hi');
    const left = Math.round((ends - d) / 1000);
    if (left <= 0) [ends, running] = [0, null];
    $$('[data-min]').forEach(b => { b.classList.toggle('lit', b === running); b.setAttribute('aria-pressed', b === running); });
    now.textContent = ends ? `${Math.floor(left / 60)}:${two(left % 60)}` : 'Northern Lights';
  }
  setInterval(tick, 1000);
  $$('[data-min]').forEach(b => b.addEventListener('click', () => {
    // A second click stops it.
    [ends, running] = running === b ? [0, null] : [Date.now() + b.dataset.min * 60000, b];
    tick();
  }));
  $('#song').addEventListener('click', e => {
    const on = desk.classList.toggle('playing');
    $('use', e.currentTarget).setAttribute('href', on ? '#pause' : '#play');
    e.currentTarget.setAttribute('aria-label', t(on ? 'd_pause' : 'd_play'));
  });
  $$('.wide, .tiles button').forEach(b => b.addEventListener('click', () => {
    const on = b.getAttribute('aria-pressed') !== 'true';
    b.setAttribute('aria-pressed', on);
    if (b.id === 't-dark') desk.classList.toggle('light', !on);
    if (b.id === 't-night') desk.classList.toggle('night', on);
    if (b.id === 't-mic') { $('#s-mic').toggleAttribute('hidden', !on); $('use', b).setAttribute('href', on ? '#micoff' : '#mic'); }
    if (b.id === 't-awake') $('#s-cup').toggleAttribute('hidden', !on);
  }));
  // The coloured part ends under the middle of the knob.
  $$('.slide input').forEach(r => {
    const go = () => {
      const part = (r.value - r.min) / (r.max - r.min);
      r.style.setProperty('--v', `calc(20px + (100% - 40px) * ${part})`);
      if (r.id === 'bright') desk.style.filter = r.value < 100 ? `brightness(${r.value / 100})` : '';
    };
    r.addEventListener('input', go);
    go();
  });
  const ink = b => {
    document.documentElement.style.setProperty('--ink', b.dataset.ink);
    $$('[data-ink]').forEach(x => x.setAttribute('aria-pressed', x === b));
  };
  $$('[data-ink]').forEach(b => { b.style.setProperty('--i', b.dataset.ink); b.addEventListener('click', () => ink(b)); });

  $$('[data-copy]').forEach(b => b.addEventListener('click', async () => {
    try { await navigator.clipboard.writeText(b.dataset.copy); } catch { return; }
    b.classList.add('done');
    b.setAttribute('aria-label', t('copied'));
    setTimeout(() => { b.classList.remove('done'); b.setAttribute('aria-label', t('copy')); }, 1600);
  }));

  // What GitHub knows; without an answer the page stays as it is.
  function count() {
    const c = $('#count');
    c.hidden = total < 1;
    c.textContent = `${total.toLocaleString(lang === 'vi' ? 'vi-VN' : 'en-GB')} ${t('downloads')}`;
  }
  fetch('https://api.github.com/repos/dzxje/smooth/releases').then(r => r.ok ? r.json() : []).then(all => {
    if (!all.length) return;
    $('#ver').textContent = all[0].tag_name.replace(/^v/, '');
    total = all.flatMap(r => r.assets).reduce((n, a) => n + a.download_count, 0);
    count();
  }).catch(() => {});

  $$('[data-lang]').forEach(b => b.addEventListener('click', () => { speak(b.dataset.lang); keep.set('lang', b.dataset.lang); }));
  desk.classList.add('playing');
  speak(keep.get('lang') || (navigator.language.startsWith('vi') ? 'vi' : 'en'));
})();
