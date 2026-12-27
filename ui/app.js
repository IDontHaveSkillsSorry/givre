'use strict';
const T = window.__TAURI__, $ = id => document.getElementById(id), NS = 'http://www.w3.org/2000/svg';
const call = (c, a) => T.core.invoke(c, a);
const ALARM = {
  hot: 'Le liquide est trop chaud. Pompe et ventilateurs tournent à fond. Fermez vos jeux et vérifiez le radiateur.',
  pump: 'La pompe semble arrêtée. Enregistrez votre travail, éteignez le PC et vérifiez ses branchements.',
  sensor: 'La température du liquide est illisible. Par prudence, tout tourne à fond.',
  fan: 'Les ventilateurs du radiateur semblent arrêtés. Vérifiez qu\'un câble ne les bloque pas.',
  disobeys: 'Le Kraken n\'applique pas la vitesse demandée. Fermez les autres logiciels de refroidissement, puis relancez Givre.',
};
const SRC = { cpu: 'Processeur', gpu: 'Carte graphique', liquid: 'Liquide', pump: 'Pompe', fan: 'Ventilateurs', clock: 'Heure', text: 'Texte', line: 'Trait' };
let cfg, snap, live, ch = 'pump', drag = -1, shown, anim = 0, W = 0, H = 0;
const STEPS = [20, 25, 30, 35, 40, 45, 50, 55, 60], M = { l: 44, r: 16, t: 42, b: 28 };
const X = t => M.l + (t - 20) / 40 * (W - M.l - M.r), low = () => ch === 'pump' && (live?.noFan || cfg.fan[0] >= 50) ? 50 : 20, Y = v => M.t + (100 - v) / (100 - low()) * (H - M.t - M.b);
const hex = c => '#' + c.map(v => v.toString(16).padStart(2, '0')).join(''), rgb = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16));
const floor = () => snap.floors[ch === 'pump' ? 0 : 1];
const deg1 = t => t.toFixed(1).replace('.', ',') + '°';
const icon = n => { const s = el('svg', { class: 'i', 'aria-hidden': true }); el('use', { href: '#s-' + n }, s); return s; };
const level = id => { const e = $(id); e.style.setProperty('--p', (e.value - e.min) / (e.max - e.min) * 100 + '%'); };
function toast(t) { const e = $('toast'); e.hidden = true; e.offsetWidth; e.textContent = t; e.hidden = false; clearTimeout(e.t); e.t = setTimeout(() => e.hidden = true, 4500); }
function el(n, a, p) { const e = document.createElementNS(NS, n); for (const k in a) e.setAttribute(k, a[k]); p?.append(e); return e; }

// ---------- courbe
const path = c => c.map((v, i) => (i ? 'L' : 'M') + X(STEPS[i]).toFixed(1) + ' ' + Y(v).toFixed(1)).join('');
const at = (c, t) => { const x = Math.max(0, Math.min(8, (t - 20) / 5)), i = Math.min(7, Math.floor(x)); return c[i] + (c[i + 1] - c[i]) * (x - i); };
function build() {
  const s = $('plot'), r = s.getBoundingClientRect(); W = r.width; H = r.height;
  s.replaceChildren(); s.setAttribute('viewBox', `0 0 ${W} ${H}`);
  s.setAttribute('class', ch);
  // La couleur suit la voie reglee ; le trait vire au cuivre quand le liquide chauffe.
  const defs = el('defs', {}, s), g = el('linearGradient', { id: 'g', gradientUnits: 'userSpaceOnUse', x1: X(20), x2: X(60), y1: 0, y2: 0 }, defs), f = el('linearGradient', { id: 'f', x1: 0, x2: 0, y1: 0, y2: 1 }, defs), z = el('pattern', { id: 'z', width: 7, height: 7, patternUnits: 'userSpaceOnUse', patternTransform: 'rotate(45)' }, defs);
  el('stop', { offset: .55, class: 'c' }, g); el('stop', { offset: 1, class: 'h' }, g); el('stop', { offset: 0, class: 'c', 'stop-opacity': .3 }, f); el('stop', { offset: 1, class: 'c', 'stop-opacity': 0 }, f); el('line', { x1: 0, x2: 0, y1: 0, y2: 7, class: 'hatch' }, z);
  const L = low(), step = L === 50 ? 10 : 20, R = W - M.r;
  for (const t of STEPS) { el('line', { class: 'grid', x1: X(t), x2: X(t), y1: M.t, y2: Y(L) }, s); el('text', { x: X(t), y: H - 6, 'text-anchor': 'middle' }, s).textContent = t + '°'; }
  for (let v = L; v <= 100; v += step) { el('line', { class: 'grid', x1: M.l, x2: R, y1: Y(v), y2: Y(v) }, s); el('text', { x: 0, y: Y(v) + 4 }, s).textContent = v + ' %'; }
  el('rect', { class: 'floor', x: M.l, width: R - M.l, y: Y(floor()), height: Y(L) - Y(floor()) }, s);
  el('text', { x: X(59) - 8, y: Y(L) - 10, 'text-anchor': 'end' }, s).textContent = 'Minimum de sécurité : ' + floor() + ' %';
  el('path', { id: 'other', class: 'other' }, s); el('text', { id: 'other-name', class: 'name', x: M.l + 14 }, s); el('path', { id: 'fill', class: 'fill' }, s);
  el('rect', { class: 'full', x: X(59), width: R - X(59), y: M.t, height: Y(L) - M.t }, s); el('path', { id: 'curve', class: 'curve' }, s);
  el('line', { id: 'duty', class: 'duty', x1: M.l, x2: M.l }, s);
  const n = el('g', { id: 'now' }, s); el('line', { x1: 0, x2: 0, y1: 24, y2: Y(L) }, n); el('circle', { class: 'halo', r: 12 }, n); el('circle', { r: 5 }, n); el('rect', { class: 'chip', y: 1, height: 24, width: 112, rx: 12 }, n); el('text', { y: 17, 'text-anchor': 'middle' }, n);
  STEPS.forEach((t, i) => {
    el('text', { class: 'val', id: 'v' + i, x: X(t) }, s);
    const h = el('circle', { class: 'hit', r: 20, id: 'h' + i, cx: X(t) }, s), k = el('circle', { class: 'dot', r: 6, id: 'd' + i, cx: X(t), tabindex: 0, role: 'slider', 'aria-label': `Vitesse à ${t} degrés`, 'aria-valuemin': floor(), 'aria-valuemax': 100 }, s);
    for (const e of [h, k]) e.onpointerdown = ev => { drag = i; s.setPointerCapture(ev.pointerId); k.classList.add('on'); };
    k.onkeydown = e => { const v = { ArrowUp: 1, ArrowDown: -1, PageUp: 10, PageDown: -10 }[e.key]; if (v) { e.preventDefault(); set(i, cfg[ch][i] + v); push(true); } };
  });
  draw(shown = [...cfg[ch]]); now();
}
function draw(c) {
  $('curve').setAttribute('d', path(c)); $('fill').setAttribute('d', path(c) + `L${X(60)} ${Y(low())}L${X(20)} ${Y(low())}Z`); const k = ch === 'pump' ? 'fan' : 'pump', o = cfg[k], n = $('other-name');
  $('other').setAttribute('d', live?.noFan ? '' : path(o)); n.textContent = live?.noFan ? '' : SRC[k]; n.setAttribute('y', Y(o[0]) + (o[0] > c[0] ? -9 : 17));
  c.forEach((v, i) => { for (const p of 'hd') $(p + i).setAttribute('cy', Y(v)); $('v' + i).setAttribute('y', Y(v) - 14); $('v' + i).textContent = Math.round(v); $('d' + i).setAttribute('aria-valuenow', Math.round(v)); });
}
// La courbe glisse vers ses nouvelles valeurs au lieu de sauter.
function morph() {
  cancelAnimationFrame(anim);
  const from = [...shown], to = [...cfg[ch]], t0 = performance.now(), D = matchMedia('(prefers-reduced-motion:reduce)').matches ? 1 : 320;
  const f = t => { const k = Math.min(1, (t - t0) / D), e = 1 - (1 - k) ** 4; draw(shown = from.map((v, i) => v + (to[i] - v) * e)); if (k < 1) anim = requestAnimationFrame(f); };
  anim = requestAnimationFrame(f);
}
// Une courbe ne redescend jamais quand le liquide chauffe : les voisins suivent.
function set(i, v) {
  const c = cfg[ch]; v = Math.round(Math.max(floor(), Math.min(100, v)));
  if (i === 8) v = 100; if (i === 7) v = Math.max(80, v);
  c[i] = v; for (let k = i + 1; k < 9; k++) c[k] = Math.max(c[k], v); for (let k = 0; k < i; k++) c[k] = Math.min(c[k], v);
  cancelAnimationFrame(anim); draw(shown = [...c]); now(); marks();
}
$('plot').onpointermove = e => { if (drag >= 0) { const r = $('plot').getBoundingClientRect(); set(drag, 100 - (e.clientY - r.top - M.t) / (H - M.t - M.b) * (100 - low())); } };
$('plot').onpointerup = $('plot').onpointercancel = () => { if (drag >= 0) { $('d' + drag).classList.remove('on'); drag = -1; push(true); } };
function now() {
  const t = live?.status?.liquid, n = $('now'); if (!n) return; n.style.display = $('duty').style.display = t ? '' : 'none'; if (!t) return;
  const x = X(Math.max(20, Math.min(60, t))), v = at(cfg[ch], t), off = Math.max(M.l + 56, Math.min(W - 58, x)) - x, l = $('duty');
  n.style.transform = `translateX(${x}px)`; for (const c of n.querySelectorAll('circle')) c.setAttribute('cy', Y(v));
  n.querySelector('.chip').setAttribute('x', off - 56); n.lastChild.setAttribute('x', off); n.lastChild.textContent = deg1(t) + ' → ' + Math.round(v) + ' %';
  l.setAttribute('x2', x); l.setAttribute('y1', Y(v)); l.setAttribute('y2', Y(v));
}
function marks() {
  const k = ch === 'pump' ? 0 : 1, same = a => a.every((v, i) => v === cfg[ch][i]), p = snap.presets.findIndex(x => same(x[k]));
  for (const b of $('preset').children) b.setAttribute('aria-pressed', +b.dataset.v === (p < 0 ? 2 : p));
  for (const b of $('chan').children) b.setAttribute('aria-pressed', b.dataset.v === ch);
}

// ---------- reglages
let timer, rev = 0;
// Une reponse en retard ne doit pas effacer un reglage plus recent.
function push(save) { const r = ++rev; clearTimeout(timer); timer = setTimeout(async () => { try { const c = await call('update', { config: cfg, save }); if (r === rev && drag < 0 && !grab) cfg = c; } catch (e) { toast('Réglage non enregistré : ' + e); } }, 60); }
function screenUi() {
  const s = cfg.screen; for (const b of $('view').children) b.setAttribute('aria-pressed', b.dataset.v === s.view);
  $('bri').value = s.brightness; $('bri-o').textContent = s.brightness + ' %'; level('bri'); $('back').value = hex(s.background);
}
$('view').onclick = e => { const v = e.target.dataset.v; if (v) { cfg.screen.view = v; screenUi(); push(true); } };
$('turn').onclick = () => { cfg.screen.rotation = (cfg.screen.rotation + 1) % 4; push(true); toast('Écran du Kraken pivoté d\'un quart de tour. L\'aperçu reste droit.'); };

// ---------- editeur d'ecran
let sel = -1, grab = null, busy = false, again = false, rects = [];
const items = () => cfg.screen.items, past = [];
const keep = () => { past.push(JSON.stringify(cfg.screen)); if (past.length > 50) past.shift(); $('undo').disabled = false; };
const label = i => i.gauge ? 'Jauge ' + SRC[i.source].toLowerCase() : i.source === 'text' ? '« ' + i.text + ' »' : SRC[i.source];
async function render() {
  if (busy) { again = true; return; } busy = true;
  try { const [f, r] = await Promise.all([call('preview', { screen: cfg.screen }), call('boxes', { screen: cfg.screen })]); blit('big', f); rects = r; hits(); } catch (e) { toast('' + e); }
  busy = false; if (again) { again = false; render(); }
}
function hits() {
  const s = $('hits'), focus = s.contains(document.activeElement); s.replaceChildren();
  if (rects.length !== items().length) return;
  if (grab?.gx) el('line', { class: 'guide', x1: 120, x2: 120, y1: 0, y2: 240 }, s); if (grab?.gy) el('line', { class: 'guide', y1: 120, y2: 120, x1: 0, x2: 240 }, s);
  items().forEach((i, n) => {
    const [x, y, X, Y] = rects[n], e = i.gauge && i.shape !== 'bar' ? el('circle', { class: 'it ring', cx: i.x, cy: i.y, r: Math.max(1, i.size / 2 - i.thick / 2) }, s) : el('rect', { class: 'it', x: x - 2, y: y - 2, width: X - x + 4, height: Y - y + 4 }, s);
    e.setAttribute('tabindex', 0); e.setAttribute('role', 'button'); e.setAttribute('aria-label', label(i)); e.dataset.n = n;
  });
  if (sel < 0) return;
  const [x, y, X, Y] = rects[sel]; el('rect', { class: 'sel', x: x - 2, y: y - 2, width: X - x + 4, height: Y - y + 4 }, s);
  // Les poignees restent accessibles meme quand l'element deborde de l'ecran.
  const c = v => Math.max(-4, Math.min(244, v));
  for (const [a, b] of [[x, y], [X, y], [x, Y], [X, Y]]) el('circle', { class: 'grip', cx: c(a), cy: c(b), r: 4.5 }, s);
  if (focus) s.querySelector(`[data-n="${sel}"]`)?.focus();
}
function panel() {
  const i = items()[sel]; $('none').hidden = items().length > 0; $('props').hidden = !i;
  $('tip').hidden = !!i; $('p-name').textContent = i ? label(i) : 'Propriétés';
  // Le premier plan en haut de la liste, comme a l'ecran.
  $('list').replaceChildren(...items().map((i, n) => {
    const b = document.createElement('button'), t = document.createElement('span'), d = document.createElement('i');
    t.textContent = label(i); d.style.background = hex(i.color); b.append(icon(i.gauge ? 'gauge' : i.source), t, d); b.setAttribute('aria-pressed', n === sel); b.onclick = () => pick(n); return b;
  }).reverse());
  $('list').querySelector('[aria-pressed=true]')?.scrollIntoView({ block: 'nearest' });
  if (!i) return;
  $('r-text').hidden = i.gauge || i.source !== 'text'; $('r-src').hidden = $('r-shape').hidden = !i.gauge; $('r-thick').hidden = !i.gauge && i.source !== 'line'; $('r-unit').hidden = i.gauge || !['cpu', 'gpu', 'liquid'].includes(i.source);
  $('i-shape').value = i.shape; $('i-thick').value = i.thick; $('i-thick-o').textContent = Math.round(i.thick); $('i-unit').checked = i.unit;
  if ($('i-text').value !== i.text) $('i-text').value = i.text; $('i-src').value = i.source; $('i-size').value = i.size; $('i-size-o').textContent = Math.round(i.size); $('i-color').value = hex(i.color); level('i-size'); level('i-thick');
}
function pick(n) { sel = n; panel(); hits(); }
function changed(save = true) { panel(); render(); if (save) push(true); }
const size = v => { items()[sel].size = Math.max(8, Math.min(400, v)); };
const pos = e => { const r = $('hits').getBoundingClientRect(); return [(e.clientX - r.left) / r.width * 240, (e.clientY - r.top) / r.height * 240]; };
$('hits').onpointerdown = e => {
  const t = e.target, grip = t.classList.contains('grip');
  if (!grip && t.dataset.n == null) return pick(-1);
  if (!grip) { pick(+t.dataset.n); $('hits').querySelector(`[data-n="${sel}"]`).focus(); }
  const [x, y] = pos(e), i = items()[sel]; e.preventDefault();
  grab = { grip, dx: i.x - x, dy: i.y - y, d: Math.max(4, Math.hypot(x - i.x, y - i.y)), size: i.size, moved: false }; $('hits').setPointerCapture(e.pointerId);
};
$('hits').onpointermove = e => {
  if (!grab) return; const [x, y] = pos(e), i = items()[sel];
  if (!grab.moved) { if (!e.movementX && !e.movementY) return; keep(); grab.moved = true; }
  if (grab.grip) size(grab.size * Math.hypot(x - i.x, y - i.y) / grab.d);
  else { // Aimante au centre ; la touche Alt le desactive.
    const snap = v => !e.altKey && Math.abs(v - 120) < 3 ? 120 : Math.max(0, Math.min(240, v)); i.x = snap(x + grab.dx); i.y = snap(y + grab.dy); grab.gx = i.x === 120; grab.gy = i.y === 120; }
  changed(false);
};
$('hits').onpointerup = $('hits').onpointercancel = () => { if (!grab) return; const m = grab.moved; grab = null; hits(); if (m) push(true); };
let wheel = 0;
$('hits').addEventListener('wheel', e => { if (sel < 0) return; e.preventDefault(); if (Date.now() - wheel > 600) keep(); wheel = Date.now(); size(items()[sel].size * (e.deltaY < 0 ? 1.04 : 1 / 1.04)); changed(); }, { passive: false });
$('hits').addEventListener('focusin', e => { const n = e.target.dataset.n; if (n != null && +n !== sel) pick(+n); });
$('hits').onkeydown = e => {
  const i = items()[sel], n = e.shiftKey ? 10 : 1, m = { ArrowLeft: [-n, 0], ArrowRight: [n, 0], ArrowUp: [0, -n], ArrowDown: [0, n] }[e.key]; if (!i) return;
  if (m) { keep(); i.x = Math.max(0, Math.min(240, i.x + m[0])); i.y = Math.max(0, Math.min(240, i.y + m[1])); } else if (e.key === '+' || e.key === '-') { keep(); size(i.size + (e.key === '+' ? n : -n)); } else if (e.key === 'Delete') return $('del').click(); else return;
  e.preventDefault(); changed();
};
const ADD = [['cpu'], ['gpu'], ['liquid'], ['pump'], ['fan'], ['clock'], ['text'], ['line'], ['cpu', true]];
for (const [source, gauge = false] of ADD) {
  const b = document.createElement('button'); b.append(icon(gauge ? 'gauge' : source), gauge ? 'Jauge' : SRC[source]);
  b.onclick = () => { shut(); if (items().length >= 24) return toast('24 éléments au maximum.'); keep(); items().push({ source, gauge, shape: 'full', thick: gauge ? 12 : 2, unit: true, x: 120, y: 120, size: gauge ? 200 : source === 'text' ? 40 : 80, color: gauge ? [143, 224, 240] : [255, 255, 255], text: source === 'text' ? 'Texte' : '' }); sel = items().length - 1; changed(); if (source === 'text') { $('i-text').focus(); $('i-text').select(); } };
  $('add').append(b);
}
for (const k of ['cpu', 'gpu', 'liquid', 'pump', 'fan']) $('i-src').add(new Option(SRC[k], k));
$('i-src').onchange = e => { keep(); items()[sel].source = e.target.value; changed(); };
$('i-shape').onchange = e => { keep(); items()[sel].shape = e.target.value; changed(); };
$('i-unit').onchange = e => { keep(); items()[sel].unit = e.target.checked; changed(); };
$('i-thick').oninput = e => { items()[sel].thick = +e.target.value; changed(); };
$('i-thick').onpointerdown = $('i-text').onfocus = $('i-size').onpointerdown = $('i-color').onclick = $('back').onclick = keep;
$('i-text').oninput = e => { items()[sel].text = e.target.value; changed(); };
$('i-size').oninput = e => { size(+e.target.value); changed(); };
$('i-color').oninput = e => { items()[sel].color = rgb(e.target.value); changed(); };
$('back').oninput = e => { cfg.screen.background = rgb(e.target.value); changed(); thumbs(); };
$('max').onclick = async () => { keep(); const i = items()[sel]; size(Math.floor(await call('fit', { item: i }))); changed(); };
$('center').onclick = () => { keep(); const i = items()[sel]; i.x = i.y = 120; changed(); };
$('front').onclick = () => { keep(); items().push(...items().splice(sel, 1)); sel = items().length - 1; changed(); };
$('del').onclick = () => { if (sel < 0) return; keep(); items().splice(sel, 1); sel = -1; changed(); };
[0, 1, 2, 3].forEach(k => $('m' + k).onclick = () => { keep(); cfg.screen.items = structuredClone(snap.screens[k]); sel = -1; changed(); });
function undo() { const p = past.pop(); if (!p) return; cfg.screen = JSON.parse(p); sel = -1; $('undo').disabled = !past.length; screenUi(); changed(); }
$('undo').onclick = undo;
document.addEventListener('keydown', e => { if (e.ctrlKey && e.key === 'z' && !$('p-edit').hidden && e.target.id !== 'i-text') { e.preventDefault(); undo(); } });
// Apercus des modeles, dessines par Givre lui-meme avec les mesures du moment.
async function thumbs() { for (let k = 0; k < 4; k++) try { blit('t' + k, await call('preview', { screen: { ...cfg.screen, items: snap.screens[k] } })); } catch { } }
function page(v) {
  $('title').textContent = v === 'cool' ? 'Refroidissement' : 'Éditeur d\'écran'; $('p-cool').hidden = v !== 'cool'; $('p-edit').hidden = v !== 'edit'; for (const b of $('page').children) b.setAttribute('aria-pressed', b.dataset.v === v);
  if (v === 'edit') { if (cfg.screen.view !== 'custom') { cfg.screen.view = 'custom'; screenUi(); push(true); } panel(); render(); thumbs(); }
}
$('page').onclick = e => { const b = e.target.closest('button'); if (b) page(b.dataset.v); }; $('edit').onclick = () => page('edit');
$('bri').oninput = e => { cfg.screen.brightness = +e.target.value; screenUi(); push(true); };
$('chan').onclick = e => { const v = e.target.dataset.v; if (v && v !== ch) { ch = v; const from = shown; build(); shown = from; morph(); marks(); } };
$('preset').onclick = e => { const v = +e.target.dataset.v; if (v < 2) { cfg[ch] = [...snap.presets[v][ch === 'pump' ? 0 : 1]]; morph(); marks(); now(); push(true); } else if (v === 2) toast('Déplacez les points de la courbe pour créer votre réglage.'); };
const POPS = [['settings-btn', 'settings'], ['add-btn', 'add']];
function shut(but) { for (const [b, p] of POPS) if (p !== but) { $(p).hidden = true; $(b).setAttribute('aria-expanded', false); } }
for (const [b, p] of POPS) $(b).onclick = () => { shut(p); $(p).hidden = !$(p).hidden; $(b).setAttribute('aria-expanded', !$(p).hidden); };
document.addEventListener('pointerdown', e => { if (!e.target.closest('.menu-wrap')) shut(); });
document.addEventListener('keydown', e => { if (e.key === 'Escape') shut(); });
$('autostart').onclick = async e => { const b = e.currentTarget, on = b.getAttribute('aria-checked') !== 'true'; b.disabled = true; try { await call('set_autostart', { on }); b.setAttribute('aria-checked', on); } catch (x) { toast('Démarrage automatique impossible : ' + x); } b.disabled = false; };
$('import').onclick = async () => { try { const n = await call('import'); await load(); if ($('p-cool').hidden) { sel = -1; panel(); render(); } else build(); toast(n.length ? n.join(' ') : 'Réglages NZXT CAM repris.'); } catch (x) { toast('' + x); } };
$('cpu-on').onclick = $('elevate').onclick = () => call('elevate').catch(x => toast('Relance impossible : ' + x));
$('startup').onclick = () => call('startup_settings');
$('min').onclick = () => T?.window.getCurrentWindow().minimize(); $('close').onclick = () => T?.window.getCurrentWindow().close();
document.addEventListener('contextmenu', e => e.preventDefault());

// ---------- mesures
// Deux minutes de mesures, gardees seulement tant que la fenetre est ouverte.
const past2 = { liquid: [], pump: [], fan: [], cpu: [], gpu: [] };
function trace() {
  const s = live.status, v = { liquid: s?.liquid, pump: s?.pumpRpm, fan: s?.fanRpm, cpu: live.cpu, gpu: live.gpu };
  for (const k in v) {
    const a = past2[k]; if (v[k] == null) a.length = 0; else a.push(v[k]); if (a.length > 120) a.shift();
    const g = $('h-' + k); if (!g.firstChild) { el('path', { class: 'area' }, g); el('path', { class: 'trace' }, g); }
    // Une echelle minimale evite de grossir un simple tremblement.
    const lo = Math.min(...a), hi = Math.max(...a), span = Math.max(hi - lo, k === 'pump' || k === 'fan' ? 300 : 8), mid = (hi + lo) / 2;
    const d = a.length < 2 ? '' : a.map((y, i) => (i ? 'L' : 'M') + (i / (a.length - 1) * 119).toFixed(1) + ' ' + (15 - (y - mid) / span * 24).toFixed(1)).join('');
    g.lastChild.setAttribute('d', d); g.firstChild.setAttribute('d', d && d + `L119 30L0 30Z`);
  }
  // L'icone tourne avec l'appareil et s'arrete avec lui.
  for (const [k, n] of [['pump', s?.pumpRpm], ['fan', s?.fanRpm]]) $('spin-' + k).style.animationDuration = n > 0 ? Math.round(24000 / n) / 4 + 's' : '0s';
}
function paint() {
  const s = live.status, deg = v => v == null ? '--' : Math.round(v) + '°', rpm = v => v == null ? '--' : v.toLocaleString('fr-FR');
  $('liquid').textContent = s?.liquid == null ? '--' : deg1(s.liquid);
  $('pump-d').textContent = s?.pumpDuty == null ? '' : s.pumpDuty + ' %'; $('fan-d').textContent = s?.fanDuty == null ? '' : s.fanDuty + ' %';
  $('pump').textContent = rpm(s?.pumpRpm); $('fan').textContent = rpm(s?.fanRpm); $('cpu').textContent = deg(live.cpu); $('gpu').textContent = deg(live.gpu);
  const ok = live.link === 'ok', why = live.link === 'cam' ? 'NZXT CAM est ouvert. Quittez-le près de l\'horloge pour que Givre prenne le relais.' : live.message;
  $('link').textContent = ok ? live.model : ''; $('offline').hidden = ok || !why; if ($('offline').textContent !== why) $('offline').textContent = why;
  $('alarm').hidden = !live.alarm; if (live.alarm) $('alarm').textContent = ALARM[live.alarm];
  $('screen-note').textContent = live.screenNote; $('cpu-note').textContent = live.cpuNote; $('elevate').hidden = $('cpu-on').hidden = !/administrateur/.test(live.cpuNote);
  $('hint').textContent = !s ? '' : s.pumpDuty == null ? 'Ce modèle n\'indique pas le pourcentage appliqué, seulement les tours par minute.' : s.fanDuty == null ? 'Les ventilateurs se règlent dans le BIOS de la carte mère.' : '';
  models();
  now(); trace();
}
function blit(id, b) {
  const d = new Uint8Array(b); if (d.length !== 115200) return;
  const g = $(id).getContext('2d'), m = g.createImageData(240, 240), o = m.data;
  for (let i = 0; i < 57600; i++) { const v = d[i * 2] << 8 | d[i * 2 + 1], k = i * 4; o[k] = (v >> 11) * 8.226; o[k + 1] = (v >> 5 & 63) * 4.048; o[k + 2] = (v & 31) * 8.226; o[k + 3] = 255; }
  g.putImageData(m, 0, 0);
}
const lcd = async () => $('p-edit').hidden ? blit('lcd', await call('frame')) : grab || render();
// L'interface ne montre que ce que le modele branche sait faire.
let shape = '';
function models() {
  const k = [live.noFan, live.noScreen, live.noDraw].join(); if (k === shape) return; shape = k;
  $('r-fan').hidden = $('chan').hidden = live.noFan; if (live.noFan && ch === 'fan') { ch = 'pump'; marks(); }
  $('p-cool').classList.toggle('bare', live.noScreen); $('nav-edit').hidden = $('edit').hidden = $('r-view').hidden = live.noDraw;
  if (live.noDraw && !$('p-edit').hidden) page('cool'); if (!$('p-cool').hidden) build();
}
async function load() { snap = await call('snapshot'); cfg = snap.config; live = snap.live; screenUi(); marks(); }
async function start() {
  await load(); page('cool'); build(); paint(); await lcd().catch(() => {});
  $('version').textContent = snap.version; $('autostart').setAttribute('aria-checked', snap.autostart);
  if (!cfg.accepted) {
    if (snap.imported) $('imported').textContent = snap.imported.length ? 'Réglages NZXT CAM repris. ' + snap.imported.join(' ') : 'Vos réglages NZXT CAM ont été repris : courbes, écran et luminosité.';
    $('notice').addEventListener('cancel', e => e.preventDefault()); $('notice').showModal();
    $('agree').onchange = e => $('accept').disabled = !e.target.checked;
    $('accept').onclick = () => { cfg.accepted = true; push(true); $('notice').close(); };
  }
  new ResizeObserver(() => { if (drag < 0 && !$('p-cool').hidden) build(); }).observe($('plot'));
  await call('ready');
  setInterval(async () => { if (document.hidden) return; try { live = await call('live'); paint(); await lcd(); } catch { } }, 1000);
}
start();
