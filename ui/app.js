const { invoke } = window.__TAURI__.core;
const win = window.__TAURI__.window.getCurrentWindow();
const $ = id => document.getElementById(id);
const cfg = Object.assign({ engine: 'google', theme: 'light dark', home: '' }, JSON.parse(localStorage.cfg || '{}'));
const engines = { google: 'https://www.google.com/search?q=', ddg: 'https://duckduckgo.com/?q=', bing: 'https://www.bing.com/search?q=' };
const downloads = [];
let dragged;
const isPrivate = t => t.id.endsWith('p');
let saved = [];
try { saved = JSON.parse(localStorage.tabs) || []; } catch {}
let n = 0, active, panel = null;
const make = (url, p) => ({ id: 'tab' + ++n + (p ? 'p' : ''), url, loaded: false });
let tabs = (saved.length ? saved : ['']).map(u => make(u));
const host = u => u ? new URL(u).hostname : 'Новая вкладка';
const toURL = q => /^https?:\/\//i.test(q) ? q
  : /^(localhost|[^\s\/]+\.[^\s\/.]{2,})(:\d+)?(\/\S*)?$/i.test(q) ? 'https://' + q
  : engines[cfg.engine] + encodeURIComponent(q);

function list(el, urls) {
  el.replaceChildren(...urls.map(u => {
    const li = document.createElement('li'); li.textContent = u; li.onclick = () => go(u); return li;
  }));
}
async function render() {
  localStorage.tabs = JSON.stringify(tabs.filter(t => !isPrivate(t)).map(t => t.url));
  $('tabs').replaceChildren(...tabs.map(t => {
    const d = document.createElement('div'); d.className = 'tab' + (t === active ? ' on' : '');
    if (t.url) { const i = new Image(); i.src = new URL('/favicon.ico', t.url); i.onerror = () => i.remove(); d.append(i); }
    const s = document.createElement('span'); s.textContent = (isPrivate(t) ? '🕶 ' : '') + host(t.url);
    const x = document.createElement('button'); x.textContent = '×'; x.title = 'Закрыть вкладку';
    x.onclick = e => { e.stopPropagation(); closeTab(t); };
    d.append(s, x); d.onclick = () => select(t);
    d.draggable = true; d.ondragstart = () => { dragged = t; }; d.ondragover = e => e.preventDefault();
    d.ondrop = () => { const to = tabs.indexOf(t); tabs.splice(tabs.indexOf(dragged), 1); tabs.splice(to, 0, dragged); render(); };
    return d;
  }));
  const u = active.url;
  if (document.activeElement !== $('address')) $('address').value = u;
  $('lock').textContent = u.startsWith('https:') ? '🔒' : u ? '⚠' : '';
  $('start').hidden = !!panel || !!u; $('panel').hidden = !panel || panel === 'set'; $('set').hidden = panel !== 'set';
  const marks = await invoke('list', { bookmarks: true, q: '' });
  $('star').textContent = marks.includes(u) ? '★' : '☆';
  list($('quick'), marks.slice(0, 6));
  list($('recent'), (await invoke('list', { bookmarks: false, q: '' })).slice(0, 5));
  if (panel && panel !== 'set') {
    $('title').textContent = { marks: 'Закладки', hist: 'История', down: 'Загрузки' }[panel];
    $('clear').hidden = panel !== 'hist'; $('folder').hidden = panel !== 'down'; $('filter').hidden = panel === 'down';
    if (panel === 'down') $('items').replaceChildren(...downloads.map(d => {
      const li = document.createElement('li'); li.textContent = d.state + ': ' + d.name; return li;
    }));
    else list($('items'), await invoke('list', { bookmarks: panel === 'marks', q: $('filter').value }));
  }
}
// url передаётся только для первой загрузки или нового перехода
async function layout(url) {
  const t = active, visible = !panel && t.url;
  if (visible && !t.loaded) { url = t.url; t.loaded = true; }
  await invoke('show', { id: visible ? t.id : '', url: url || null, w: innerWidth, h: innerHeight });
}
async function select(t) { active = t; panel = null; $('address').blur(); await layout(); render(); }
async function go(url) {
  panel = null; const fresh = !active.loaded; active.url = url; $('address').blur();
  await layout(fresh ? null : url); render();
}
function newTab() { const t = make(''); tabs.push(t); select(t); $('address').focus(); }
async function closeTab(t) {
  const i = tabs.indexOf(t); tabs.splice(i, 1);
  await invoke('page', { id: t.id, action: 'close' });
  if (!tabs.length) tabs.push(make(''));
  select(t === active ? tabs[Math.min(i, tabs.length - 1)] : active);
}
window.__TAURI__.event.listen('loaded', ({ payload: [id, url] }) => {
  const t = tabs.find(t => t.id === id); if (t) { t.url = url; render(); }
});
$('close').onclick = () => win.close(); $('min').onclick = () => win.minimize(); $('max').onclick = () => win.toggleMaximize();
$('add').onclick = newTab;
for (const a of ['back', 'forward', 'reload']) $(a).onclick = () => invoke('page', { id: active.id, action: a });
$('home').onclick = async () => {
  if (cfg.home) return go(cfg.home);
  await invoke('page', { id: active.id, action: 'close' });
  active.url = ''; active.loaded = false; select(active);
};
const submit = (form, input) => form.onsubmit = e => {
  e.preventDefault(); const q = input.value.trim(); if (q) go(toURL(q)); input.blur();
};
submit($('bar'), $('address')); submit($('search'), $('search').firstElementChild);
$('star').onclick = async () => { if (active.url) { await invoke('toggle', { url: active.url }); render(); } };
for (const [b, p] of [['marks', 'marks'], ['hist', 'hist'], ['down', 'down'], ['gear', 'set']]) $(b).onclick = async () => { panel = panel === p ? null : p; $('filter').value = ''; await layout(); render(); };
$('filter').oninput = render;
$('clear').onclick = async () => { await invoke('clear'); render(); };
window.__TAURI__.event.listen('download', ({ payload: [url, path, state] }) => {
  let d = downloads.find(d => d.url === url && d.state === 'Загружается');
  if (!d) downloads.unshift(d = { url, name: url });
  d.state = state; if (path) d.name = path.split('\\').pop(); render();
});
$('folder').onclick = () => invoke('folder');
$('priv').onclick = () => { const t = make('', true); tabs.push(t); select(t); };
const theme = () => { document.documentElement.style.colorScheme = cfg.theme; };
for (const k of ['engine', 'theme', 'home']) {
  const el = $('s-' + k); el.value = cfg[k];
  el.onchange = () => {
    cfg[k] = k === 'home' && el.value ? toURL(el.value.trim()) : el.value;
    localStorage.cfg = JSON.stringify(cfg); theme();
  };
}
theme();
onresize = () => layout();
onkeydown = e => {
  if (!e.ctrlKey) return;
  const f = { KeyT: newTab, KeyW: () => closeTab(active), KeyL: () => $('address').select() }[e.code];
  if (f) { e.preventDefault(); f(); }
};
function tick() {
  const d = new Date();
  $('clock').textContent = d.toLocaleTimeString('ru', { hour: '2-digit', minute: '2-digit' });
  $('date').textContent = d.toLocaleDateString('ru', { weekday: 'long', day: 'numeric', month: 'long' });
}
tick(); setInterval(tick, 1000); select(tabs[0]);
onpointermove = e => {
  const s = document.documentElement.style;
  s.setProperty('--x', e.clientX + 'px'); s.setProperty('--y', e.clientY + 'px');
};
const cat = $('cat');
cat.onpointermove = e => {
  const r = cat.getBoundingClientRect(), x = (e.clientX - r.left) / r.width - .5, y = (e.clientY - r.top) / r.height - .5;
  cat.style.transform = `translate(${x * 12}px,${y * 12}px) rotate(${x * 16}deg) scale(1.1)`;
};
cat.onpointerleave = () => { cat.style.transform = ''; };
cat.onclick = () => cat.animate([{ translate: '0' }, { translate: '0 -18px' }, { translate: '0' }], 350);
window.__TAURI__.event.listen('newtab', ({ payload: [url, p] }) => { const t = make(url, p); tabs.push(t); select(t); });
