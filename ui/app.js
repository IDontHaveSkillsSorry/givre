'use strict';
const T = window.__TAURI__, $ = id => document.getElementById(id), NS = 'http://www.w3.org/2000/svg';
const call = (c, a) => T ? T.core.invoke(c, a) : Promise.resolve(demo(c, a));
// Valeurs d'exemple, uniquement hors de l'application.
function demo(c, a) {
  const live = { link: 'ok', message: '', model: 'Kraken 2023', status: { liquid: 31.4, pumpRpm: 2010, pumpDuty: 70, fanRpm: 1180, fanDuty: 63 }, cpu: 47, gpu: 38, cpuNote: '', screenNote: '', alarm: null };
  if (c === 'snapshot') return { config: { accepted: !location.hash, pump: [70, 70, 70, 70, 80, 85, 90, 95, 100], fan: [63, 63, 63, 63, 63, 79, 88, 96, 100], screen: { view: 'duo', first: 'cpu', second: 'gpu', colors: [[107, 0, 222], [214, 0, 191]], background: [0, 0, 0], text: [255, 255, 255], brightness: 80, rotation: 1 } }, live, autostart: false, admin: true, imported: [], presets: [[[60, 60, 60, 65, 70, 80, 90, 95, 100], [30, 30, 35, 40, 50, 65, 80, 95, 100]], [[70, 70, 70, 70, 80, 85, 90, 95, 100], [50, 50, 55, 60, 70, 80, 90, 100, 100]]], floors: [60, 30], version: '0.1.0' };
  return c === 'live' ? live : c === 'update' ? a.config : c === 'import' ? [] : null;
}
const ALARM = {
  hot: 'Le liquide est trop chaud. Pompe et ventilateurs tournent à fond. Fermez vos jeux et vérifiez le radiateur.',
  pump: 'La pompe semble arrêtée. Enregistrez votre travail, éteignez le PC et vérifiez ses branchements.',
  sensor: 'La température du liquide est illisible. Par prudence, tout tourne à fond.',
  fan: 'Les ventilateurs du radiateur semblent arrêtés. Vérifiez qu\'un câble ne les bloque pas.',
  disobeys: 'Le Kraken n\'applique pas la vitesse demandée. Fermez les autres logiciels de refroidissement, puis relancez Givre.',
};
const SRC = { cpu: 'CPU', gpu: 'GPU', liquid: 'Liquide' };
let cfg, snap, live, ch = 'pump', drag = -1, shown, anim = 0, W = 0, H = 0;
const STEPS = [20, 25, 30, 35, 40, 45, 50, 55, 60], M = { l: 40, r: 14, t: 26, b: 28 };
const X = t => M.l + (t - 20) / 40 * (W - M.l - M.r), Y = v => M.t + (1 - v / 100) * (H - M.t - M.b);
const hex = c => '#' + c.map(v => v.toString(16).padStart(2, '0')).join(''), rgb = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16));
const floor = () => snap.floors[ch === 'pump' ? 0 : 1];
function toast(t) { const e = $('toast'); e.hidden = true; e.offsetWidth; e.textContent = t; e.hidden = false; clearTimeout(e.t); e.t = setTimeout(() => e.hidden = true, 4500); }
function el(n, a, p) { const e = document.createElementNS(NS, n); for (const k in a) e.setAttribute(k, a[k]); p?.append(e); return e; }

// ---------- courbe
const path = c => c.map((v, i) => (i ? 'L' : 'M') + X(STEPS[i]).toFixed(1) + ' ' + Y(v).toFixed(1)).join('');
const at = (c, t) => { const x = Math.max(0, Math.min(8, (t - 20) / 5)), i = Math.min(7, Math.floor(x)); return c[i] + (c[i + 1] - c[i]) * (x - i); };
function build() {
  const s = $('plot'), r = s.getBoundingClientRect(); W = r.width; H = r.height;
  s.replaceChildren(); s.setAttribute('viewBox', `0 0 ${W} ${H}`);
  const d = el('defs', {}, s), g = el('linearGradient', { id: 'g', x1: 0, x2: 1, y1: 0, y2: 0 }, d);
  for (const [o, c] of [[0, '#8fe0f0'], [.6, '#ffc46b'], [1, '#ff6b57']]) el('stop', { offset: o, 'stop-color': c, 'stop-opacity': .2 }, g);
  for (const v of [0, 25, 50, 75, 100]) { el('line', { class: 'grid', x1: M.l, x2: W - M.r, y1: Y(v), y2: Y(v) }, s); el('text', { x: 0, y: Y(v) + 4 }, s).textContent = v + ' %'; }
  for (const t of STEPS) el('text', { x: X(t), y: H - 6, 'text-anchor': 'middle' }, s).textContent = t + '°';
  el('rect', { class: 'floor', x: M.l, width: W - M.l - M.r, y: Y(floor()), height: Y(0) - Y(floor()) }, s);
  el('text', { x: M.l + 12, y: Y(floor()) + 20 }, s).textContent = 'Minimum de sécurité : ' + floor() + ' %';
  el('path', { id: 'other', class: 'other' }, s); el('path', { id: 'fill', class: 'fill' }, s); el('path', { id: 'curve', class: 'curve' }, s);
  const n = el('g', { id: 'now' }, s); el('line', { x1: 0, x2: 0, y1: M.t, y2: Y(0) }, n); el('circle', { r: 5 }, n);
  STEPS.forEach((t, i) => {
    el('text', { class: 'val', id: 'v' + i, x: X(t) }, s);
    const h = el('circle', { class: 'hit', r: 20, id: 'h' + i, cx: X(t) }, s), k = el('circle', { class: 'dot', r: 7, id: 'd' + i, cx: X(t), tabindex: 0, role: 'slider', 'aria-label': `Vitesse à ${t} degrés`, 'aria-valuemin': floor(), 'aria-valuemax': 100 }, s);
    for (const e of [h, k]) e.onpointerdown = ev => { drag = i; s.setPointerCapture(ev.pointerId); k.classList.add('on'); };
    k.onkeydown = e => { const v = { ArrowUp: 1, ArrowDown: -1, PageUp: 10, PageDown: -10 }[e.key]; if (v) { e.preventDefault(); set(i, cfg[ch][i] + v); push(true); } };
  });
  draw(shown = [...cfg[ch]]); now();
}
function draw(c) {
  $('curve').setAttribute('d', path(c)); $('fill').setAttribute('d', path(c) + `L${X(60)} ${Y(0)}L${X(20)} ${Y(0)}Z`); $('other').setAttribute('d', path(cfg[ch === 'pump' ? 'fan' : 'pump']));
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
$('plot').onpointermove = e => { if (drag >= 0) { const r = $('plot').getBoundingClientRect(); set(drag, (1 - (e.clientY - r.top - M.t) / (H - M.t - M.b)) * 100); } };
$('plot').onpointerup = $('plot').onpointercancel = () => { if (drag >= 0) { $('d' + drag).classList.remove('on'); drag = -1; push(true); } };
function now() {
  const t = live?.status?.liquid, n = $('now'); if (!n) return; n.style.display = t ? '' : 'none'; if (!t) return;
  n.style.transform = `translateX(${X(Math.max(20, Math.min(60, t)))}px)`; n.lastChild.setAttribute('cy', Y(at(cfg[ch], t)));
}
function marks() {
  const k = ch === 'pump' ? 0 : 1, same = a => a.every((v, i) => v === cfg[ch][i]), p = snap.presets.findIndex(x => same(x[k]));
  for (const b of $('preset').children) b.setAttribute('aria-pressed', +b.dataset.v === (p < 0 ? 2 : p));
  for (const b of $('chan').children) b.setAttribute('aria-pressed', b.dataset.v === ch);
}

// ---------- reglages
let timer;
async function push(save) { clearTimeout(timer); timer = setTimeout(async () => { try { const c = await call('update', { config: cfg, save }); if (drag < 0) { cfg = c; } } catch (e) { toast('Réglage non enregistré : ' + e); } }, 60); }
function screenUi() {
  const s = cfg.screen; for (const b of $('view').children) b.setAttribute('aria-pressed', b.dataset.v === s.view);
  $('first').value = s.first; $('second').value = s.second; $('second').hidden = $('c1').hidden = s.view !== 'duo'; $('sources').hidden = $('colors').hidden = s.view === 'native';
  $('c0').value = hex(s.colors[0]); $('c1').value = hex(s.colors[1]); $('bri').value = s.brightness; $('bri-o').textContent = s.brightness + ' %';
}
for (const id of ['first', 'second']) { for (const k in SRC) $(id).add(new Option(SRC[k], k)); $(id).onchange = e => { cfg.screen[id] = e.target.value; push(true); }; }
$('view').onclick = e => { const v = e.target.dataset.v; if (v) { cfg.screen.view = v; screenUi(); push(true); } };
[0, 1].forEach(i => { $('c' + i).oninput = e => { cfg.screen.colors[i] = rgb(e.target.value); push(true); }; });
$('turn').onclick = () => { cfg.screen.rotation = (cfg.screen.rotation + 1) % 4; push(true); toast('Écran du Kraken pivoté d\'un quart de tour. L\'aperçu reste droit.'); };
$('bri').oninput = e => { cfg.screen.brightness = +e.target.value; screenUi(); push(true); };
$('chan').onclick = e => { const v = e.target.dataset.v; if (v && v !== ch) { ch = v; const from = shown; build(); shown = from; morph(); marks(); } };
$('preset').onclick = e => { const v = +e.target.dataset.v; if (v < 2) { cfg[ch] = [...snap.presets[v][ch === 'pump' ? 0 : 1]]; morph(); marks(); now(); push(true); } else if (v === 2) toast('Déplacez les points de la courbe pour créer votre réglage.'); };
$('settings-btn').onclick = () => { const p = $('settings'); p.hidden = !p.hidden; $('settings-btn').setAttribute('aria-expanded', !p.hidden); };
document.addEventListener('pointerdown', e => { if (!e.target.closest('.menu-wrap')) { $('settings').hidden = true; $('settings-btn').setAttribute('aria-expanded', false); } });
document.addEventListener('keydown', e => { if (e.key === 'Escape') { $('settings').hidden = true; $('settings-btn').setAttribute('aria-expanded', false); } });
$('autostart').onclick = async e => { const b = e.currentTarget, on = b.getAttribute('aria-checked') !== 'true'; b.disabled = true; try { await call('set_autostart', { on }); b.setAttribute('aria-checked', on); } catch (x) { toast('Démarrage automatique impossible : ' + x); } b.disabled = false; };
$('import').onclick = async () => { try { const n = await call('import'); await load(); morph(); toast(n.length ? n.join(' ') : 'Réglages NZXT CAM repris.'); } catch (x) { toast('' + x); } };
$('elevate').onclick = () => call('elevate').catch(x => toast('Relance impossible : ' + x));
$('startup').onclick = () => call('startup_settings');
$('min').onclick = () => T?.window.getCurrentWindow().minimize(); $('close').onclick = () => T?.window.getCurrentWindow().close();
document.addEventListener('contextmenu', e => e.preventDefault());

// ---------- mesures
function paint() {
  const s = live.status, deg = v => v == null ? '--' : Math.round(v) + '°', rpm = v => v == null ? '--' : v.toLocaleString('fr-FR');
  $('liquid').textContent = s?.liquid == null ? '--' : s.liquid.toFixed(1).replace('.', ',') + '°';
  $('liquid').parentElement.style.setProperty('--heat', s?.liquid >= 50 ? '#ff6b57' : s?.liquid >= 42 ? '#ffc46b' : '#8fe0f0');
  $('pump').textContent = rpm(s?.pumpRpm); $('fan').textContent = rpm(s?.fanRpm); $('cpu').textContent = deg(live.cpu); $('gpu').textContent = deg(live.gpu);
  $('link').textContent = live.link === 'ok' ? live.model + ' connecté' : live.link === 'cam' ? 'NZXT CAM est ouvert. Quittez-le près de l\'horloge pour que Givre prenne le relais.' : live.message;
  $('alarm').hidden = !live.alarm; if (live.alarm) $('alarm').textContent = ALARM[live.alarm];
  $('screen-note').textContent = live.screenNote; $('cpu-note').textContent = live.cpuNote; $('elevate').hidden = !/administrateur/.test(live.cpuNote);
  $('hint').textContent = s ? `En ce moment : pompe à ${s.pumpDuty} %, ventilateurs à ${s.fanDuty} %.` : '';
  now();
}
async function lcd() {
  const b = await call('frame'); if (!b) return; const d = new Uint8Array(b); if (d.length !== 115200) return;
  const g = $('lcd').getContext('2d'), m = g.createImageData(240, 240);
  for (let i = 0; i < 57600; i++) { const v = d[i * 2] << 8 | d[i * 2 + 1]; m.data.set([(v >> 11) * 255 / 31, (v >> 5 & 63) * 255 / 63, (v & 31) * 255 / 31, 255], i * 4); }
  g.putImageData(m, 0, 0);
}
async function load() { snap = await call('snapshot'); cfg = snap.config; live = snap.live; screenUi(); marks(); }
async function start() {
  await load(); build(); paint(); await lcd().catch(() => {});
  $('version').textContent = snap.version; $('autostart').setAttribute('aria-checked', snap.autostart);
  if (!cfg.accepted) {
    if (snap.imported) $('imported').textContent = snap.imported.length ? 'Réglages NZXT CAM repris. ' + snap.imported.join(' ') : 'Vos réglages NZXT CAM ont été repris : courbes, écran et luminosité.';
    $('notice').addEventListener('cancel', e => e.preventDefault()); $('notice').showModal();
    $('agree').onchange = e => $('accept').disabled = !e.target.checked;
    $('accept').onclick = () => { cfg.accepted = true; push(true); $('notice').close(); };
  }
  new ResizeObserver(() => { if (drag < 0) build(); }).observe($('plot'));
  await call('ready');
  setInterval(async () => { if (document.hidden) return; try { live = await call('live'); paint(); await lcd(); } catch { } }, 1000);
}
start();
