// Pantheon observatory. Read-only by construction: it only ever GETs.
const MINDS = `${location.protocol}//${location.hostname}:8811`;
const S = {
  mv: null, sel: null, uni: null, tree: null, form: null, minds: null, mindsUp: false,
  follow: load('follow', true), showFrozen: load('frozen', false), tab: load('tab', 'life'),
};

function load(k, d) { try { const v = localStorage.getItem('pantheon.' + k); return v === null ? d : JSON.parse(v); } catch { return d; } }
function save(k, v) { try { localStorage.setItem('pantheon.' + k, JSON.stringify(v)); } catch {} }
const $ = (id) => document.getElementById(id);
const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const fmt = (n) => n == null ? '–' : n >= 1e6 ? (n / 1e6).toFixed(1) + 'M' : n >= 1e4 ? (n / 1e3).toFixed(1) + 'k' : String(Math.round(n));
const f2 = (n) => n == null ? '–' : n.toFixed(2);

async function j(url) {
  const r = await fetch(url, { cache: 'no-store' });
  if (!r.ok) throw new Error(url + ' → ' + r.status);
  return r.json();
}

// ---------------------------------------------------------------- multiverse
function mindedSet() { return new Set((S.mindsStatus && S.mindsStatus.minded) || []); }

function renderStats() {
  const m = S.mv; if (!m) return;
  const us = m.universes, active = us.filter((u) => u.active);
  const count = (st) => active.filter((u) => u.status === st).length;
  const ms = S.mindsStatus;
  $('stats').innerHTML = [
    ['round', fmt(m.round)], ['epochs/s', fmt(m.epochs_per_sec)], ['threads', m.threads],
    ['universes', `${active.length} active · ${us.length} total`],
    ['alive', count('alive') + count('complex')], ['complex', count('complex')],
    ['minds', ms ? `${ms.living} living · ${ms.minded.length} universe${ms.minded.length === 1 ? '' : 's'}` : 'service offline'],
  ].map(([k, v]) => `<span>${k} <b>${esc(v)}</b></span>`).join('');
}

function renderTree() {
  const m = S.mv; if (!m) return;
  const byId = new Map(m.universes.map((u) => [u.id, u]));
  const minded = mindedSet();
  const rows = [];
  const maxScore = Math.max(1, ...m.universes.map((u) => u.score || 0));
  const walk = (u, depth, last) => {
    const visible = S.showFrozen || u.active || u.children.some((c) => subtreeActive(byId, c));
    if (visible) {
      const st = minded.has(u.id) ? 'minded' : u.status;
      rows.push(`<div class="urow ${u.id === S.sel ? 'sel' : ''} ${u.active ? '' : 'frozen'}" data-u="${u.id}" title="${esc(u.fate || u.origin)}">
        <span class="branch">${depth ? '&nbsp;'.repeat((depth - 1) * 2) + (last ? '└' : '├') : ''}</span>
        <span class="dot ${st}"></span><span class="uid">U${u.id}</span>
        <span class="bar"><i style="width:${Math.round(100 * (u.score || 0) / maxScore)}%"></i></span>
        <span class="ep">${fmt(u.epoch)}</span></div>`);
    }
    u.children.forEach((c, i) => byId.has(c) && walk(byId.get(c), depth + 1, i === u.children.length - 1));
  };
  m.universes.filter((u) => u.parent == null).forEach((u) => walk(u, 0, true));
  $('tree').innerHTML = rows.join('') || '<div class="faint">no universes</div>';
  $('tree').querySelectorAll('.urow').forEach((el) => el.onclick = () => { S.follow = false; save('follow', false); select(+el.dataset.u); });
  $('follow').classList.toggle('on', S.follow);
  $('showFrozen').classList.toggle('on', S.showFrozen);
}

function subtreeActive(byId, id) {
  const u = byId.get(id); if (!u) return false;
  return u.active || u.children.some((c) => subtreeActive(byId, c));
}

function renderChron() {
  const m = S.mv; if (!m) return;
  $('chron').innerHTML = m.chronicle.slice(0, 60).map((c) =>
    `<div><b>U${c.universe}</b> ${esc(c.text.replace(/^universe \d+:? ?/, ''))}</div>`).join('');
}

function pickFollow() {
  const active = S.mv.universes.filter((u) => u.active);
  const minded = mindedSet();
  active.sort((a, b) => (minded.has(b.id) - minded.has(a.id)) || ((b.score || 0) - (a.score || 0)));
  return active.length ? active[0].id : null;
}

function select(id) {
  if (S.sel !== id) { S.sel = id; S.uni = null; S.tree = null; S.form = null; S.minds = null; }
  renderTree(); refreshUniverse();
}

// ---------------------------------------------------------------- universe
async function refreshUniverse() {
  if (S.sel == null) return;
  const id = S.sel;
  try {
    const [u, tree] = await Promise.all([j(`/api/universe/${id}`), j(`/api/universe/${id}/tree`)]);
    if (id !== S.sel) return;
    S.uni = u; S.tree = tree;
    try { S.minds = await j(`${MINDS}/api/universe/${id}`); } catch { S.minds = null; }
    renderUniverse();
    refreshFrame();
  } catch (e) { last = {}; $('view').innerHTML = `<div class="empty">${esc(e.message)}</div>`; }
}

async function refreshFrame() {
  if (S.sel == null) return;
  const c = document.querySelector('canvas.substrate'); if (!c) return;
  try {
    const f = await j(`/api/universe/${S.sel}/frame`);
    const bin = atob(f.rgb);
    c.width = f.w; c.height = f.h;
    const ctx = c.getContext('2d'), img = ctx.createImageData(f.w, f.h);
    for (let i = 0, p = 0; i < f.w * f.h; i++) {
      img.data[p++] = bin.charCodeAt(i * 3); img.data[p++] = bin.charCodeAt(i * 3 + 1);
      img.data[p++] = bin.charCodeAt(i * 3 + 2); img.data[p++] = 255;
    }
    ctx.putImageData(img, 0, 0);
    const lbl = $('frameEpoch'); if (lbl) lbl.textContent = `epoch ${fmt(f.epoch)}`;
  } catch {}
}

let last = {};
function put(id, html) {
  if (last[id] === html) return false;
  last[id] = html;
  const el = $(id); if (el) el.innerHTML = html;
  return true;
}

function renderUniverse() {
  const u = S.uni; if (!u) return;
  if (!$('u-' + u.id)) {
    last = {};
    $('view').innerHTML = `<div id="u-${u.id}">
      <div class="uhead" id="uhead"></div>
      <div class="grid">
        <div class="card">
          <canvas class="substrate" width="${u.w}" height="${u.h}"></canvas>
          <div class="legend"><span id="frameEpoch"></span><span>colour = a recurring form</span><span>grey = unformed matter (brighter = more instruction)</span><span>brightness = light</span></div>
        </div>
        <div class="stack">
          <div class="card"><h2>Complexity</h2><div id="chart"></div>
            <div class="legend"><span style="color:var(--accent)">━ high-order entropy (bits/byte)</span><span style="color:var(--complex)">━ score</span><span style="color:var(--alive)">━ recurring forms (right)</span></div></div>
          <div class="card"><h2>Laws <span class="faint" style="text-transform:none;letter-spacing:0">— visible to observers only; residents must discover them</span></h2><div id="laws"></div></div>
        </div>
      </div>
      <div class="tabs" id="tabs"></div>
      <div class="pane" id="pane"></div></div>`;
  }
  const mi = S.minds;
  const st = mi && mi.uplifted ? 'minded' : u.status;
  const lineage = [];
  let p = u.parent;
  const byId = new Map(S.mv.universes.map((x) => [x.id, x]));
  while (p != null && lineage.length < 8) { lineage.push(p); p = byId.get(p)?.parent; }
  const firsts = u.firsts.map((f) => `${f.kind} @ ${fmt(f.epoch)}`).join(' · ');
  put('uhead', `<h2 class="title">Universe ${u.id}</h2>
      <span class="chip ${st}">${st}</span>
      <span class="muted">epoch ${fmt(u.epoch)}</span>
      ${u.active ? '' : `<span class="chip">frozen · ${esc(u.fate)}</span>`}
      <span class="faint">${u.parent == null ? 'big bang' : `descends from ${lineage.map((x) => 'U' + x).join(' ← ')} · ${esc(u.origin)}`}</span>
      <span class="faint">${esc(firsts)}</span>`);
  put('chart', chart(u.samples));
  put('laws', laws(u.laws));
  if (put('tabs', ['life', 'evolution', 'history', 'minds', 'science', 'culture'].map((t) =>
      `<button data-tab="${t}" class="${S.tab === t ? 'on' : ''}">${t}${badge(t)}</button>`).join(''))) {
    document.querySelectorAll('[data-tab]').forEach((b) => b.onclick = () => { S.tab = b.dataset.tab; save('tab', S.tab); renderUniverse(); });
  }
  if (put('pane', pane())) {
    document.querySelectorAll('#pane [data-form]').forEach((el) => el.onclick = () => openForm(el.dataset.form));
  }
}

function badge(t) {
  const u = S.uni, m = S.minds;
  const n = { life: u.forms_alive.length, history: u.events.length, minds: m?.minds?.filter((x) => x.alive).length,
    science: m?.claims?.length, culture: m?.works?.length }[t];
  return n ? ` <span class="faint">${n}</span>` : '';
}

function chart(samples) {
  const W = 560, H = 150, P = 26;
  if (!samples || samples.length < 2) return '<div class="faint">waiting for samples</div>';
  const x0 = samples[0].epoch, x1 = samples[samples.length - 1].epoch || 1;
  const ymax = Math.max(1, ...samples.map((s) => Math.max(s.hoe, s.score)));
  const fmax = Math.max(4, ...samples.map((s) => s.forms));
  const X = (e) => P + (W - 2 * P) * (e - x0) / Math.max(1, x1 - x0);
  const line = (fn, max) => samples.map((s, i) => `${i ? 'L' : 'M'}${X(s.epoch).toFixed(1)},${(H - P - (H - 2 * P) * fn(s) / max).toFixed(1)}`).join('');
  return `<svg class="chart" viewBox="0 0 ${W} ${H}" width="100%">
    <line x1="${P}" x2="${W - P}" y1="${H - P}" y2="${H - P}" stroke="var(--line)"/>
    <text x="${P}" y="${H - 8}">${fmt(x0)}</text><text x="${W - P}" y="${H - 8}" text-anchor="end">${fmt(x1)}</text>
    <text x="4" y="${P}">${ymax.toFixed(1)}</text><text x="${W - 4}" y="${P}" text-anchor="end">${fmax}</text>
    <path d="${line((s) => s.forms, fmax)}" stroke="var(--alive)" opacity=".55"/>
    <path d="${line((s) => s.score, ymax)}" stroke="var(--complex)"/>
    <path d="${line((s) => s.hoe, ymax)}" stroke="var(--accent)"/>
  </svg>`;
}

function laws(l) {
  return `<dl class="kv">
    <dt>step limit</dt><dd>${l.step_limit} · radius ${l.radius} · contact ${l.contact_permille}‰</dd>
    <dt>mutation</dt><dd>${l.mutation_ppm} ppm/tape/epoch in full light</dd>
    <dt>null byte</dt><dd>${l.null} · heads ${l.heads_from_tape ? 'from tape' : 'at 0'}</dd>
    <dt>sky</dt><dd>ambient ${l.ambient} · ${l.suns.length} sun${l.suns.length > 1 ? 's' : ''}${l.season ? ' · season ' + l.season : ''}${l.drift ? ' · drift ' + l.drift : ''}</dd>
  </dl>
  <div class="symbols">${l.symbols.map((s) => `<div class="sym" title="${esc(s.meaning)}"><b>${esc(s.op)}</b> ${s.bytes.join(', ')}</div>`).join('')}</div>`;
}

function pane() {
  switch (S.tab) {
    case 'life': return lifePane();
    case 'evolution': return evolutionPane();
    case 'history': return historyPane();
    case 'minds': return mindsPane();
    case 'science': return sciencePane();
    case 'culture': return culturePane();
  }
  return '';
}

function lifePane() {
  const u = S.uni;
  const max = Math.max(1, ...u.forms_alive.map((f) => f.count));
  const rows = u.forms_alive.map((f) => `<div class="frow" data-form="${f.id}">
      <span class="sw" style="background:${f.color}"></span><span class="mono">${f.name}</span>
      <span class="b"><i style="width:${100 * f.count / max}%;background:${f.color}"></i></span>
      <span class="n">${fmt(f.count)}</span><span class="faint">since ${fmt(f.first)}</span></div>`).join('');
  return `<div class="grid"><div class="card"><h2>Living forms <span class="faint">${u.forms_known} ever known</span></h2>
    <div class="forms">${rows || '<div class="empty">nothing recurs yet — random matter</div>'}</div></div>
    <div class="card" id="formCard">${S.form ? formView(S.form) : '<div class="faint">select a form to see its body, code and ancestry</div>'}</div></div>`;
}

async function openForm(id) {
  try { S.form = await j(`/api/universe/${S.sel}/form/${id}`); } catch { S.form = null; }
  if (S.tab !== 'life') { S.tab = 'life'; save('tab', 'life'); }
  renderUniverse();
}

function formView(f) {
  const cells = f.tape.map((b, i) => `<span class="${f.code[i] !== '.' ? 'op' : ''}" title="byte ${i}: ${b}">${f.code[i] !== '.' ? esc(f.code[i]) : b}</span>`).join('');
  const anc = f.ancestry.map((a) => `<span class="chip" data-form="${a.id}" style="cursor:pointer;border-color:${a.color}">${a.name}</span>`).join(' ← ');
  return `<h3><span class="sw" style="display:inline-block;background:${f.color}"></span> form ${f.name}</h3>
    <div class="muted">${fmt(f.count)} copies now · peak ${fmt(f.peak)} · arose epoch ${fmt(f.first)}${f.extinct ? ' · extinct' : ''}</div>
    <div class="tape">${cells}</div>
    <div class="faint" style="font-size:11px">blue = instruction under this universe's laws (mnemonic shown), grey = inert byte value</div>
    <h2 style="margin-top:10px">Ancestry</h2><div>${anc || '<span class="faint">no known ancestor — an independent origin</span>'}</div>`;
}

function evolutionPane() {
  const t = S.tree, u = S.uni;
  if (!t || !t.nodes.length) return '<div class="empty">no lineages yet</div>';
  const nodes = t.nodes.slice(0, 220);
  const byId = new Map(nodes.map((n) => [n.id, { ...n, kids: [] }]));
  const roots = [];
  for (const n of byId.values()) (n.parent && byId.has(n.parent) ? byId.get(n.parent).kids : roots).push(n);
  const order = [];
  const walk = (n) => { order.push(n); n.kids.sort((a, b) => a.first - b.first).forEach(walk); };
  roots.sort((a, b) => a.first - b.first).forEach(walk);
  order.forEach((n, i) => n.lane = i);
  const lane = 7, W = 1000, P = 40, H = order.length * lane + 30;
  const e0 = Math.min(...order.map((n) => n.first)), e1 = Math.max(u.epoch, e0 + 1);
  const X = (e) => P + (W - P - 10) * (e - e0) / (e1 - e0);
  const svg = order.map((n) => {
    const y = 10 + n.lane * lane, end = n.extinct ? n.last : u.epoch;
    const wdt = Math.max(1, Math.min(5, Math.log2(n.peak) / 2.2));
    const par = n.parent && byId.get(n.parent);
    const link = par ? `<path d="M${X(n.first)},${10 + par.lane * lane}V${y}" stroke="${n.color}" stroke-width=".8" opacity=".5"/>` : '';
    return `${link}<line x1="${X(n.first)}" x2="${Math.max(X(end), X(n.first) + 1.5)}" y1="${y}" y2="${y}" stroke="${n.color}" stroke-width="${wdt}" stroke-linecap="round" opacity="${n.extinct ? .45 : 1}" data-form="${n.id}" style="cursor:pointer"><title>${n.name} · peak ${n.peak} · ${n.first}–${n.extinct ? n.last : 'now'}</title></line>`;
  }).join('');
  return `<div class="card"><h2>Tree of forms <span class="faint">x = epoch, line = lifespan, thickness = peak population, vertical = descent</span></h2>
    <div style="overflow:auto;max-height:560px"><svg viewBox="0 0 ${W} ${H}" width="100%" style="min-width:700px">
      <text x="${P}" y="${H - 4}">${fmt(e0)}</text><text x="${W - 10}" y="${H - 4}" text-anchor="end">${fmt(e1)}</text>${svg}</svg></div></div>`;
}

function historyPane() {
  const ev = S.uni.events;
  if (!ev.length) return '<div class="empty">nothing has happened yet</div>';
  return `<div class="card"><div class="events">${ev.map((e) => `<div class="ev"><span class="faint mono">${fmt(e.epoch)}</span>
    <span class="k ${e.kind}">${e.kind}</span><span>${esc(e.text)}</span></div>`).join('')}</div></div>`;
}

// ---------------------------------------------------------------- minds
function offline() { return '<div class="empty">minds service offline — start it with <span class="mono">python3 -m minds run</span></div>'; }

function mindsPane() {
  const m = S.minds; if (!m) return offline();
  if (!m.uplifted) return `<div class="empty">no minds here. Minds arise on their own once a universe stays complex (${esc(m.threshold || '')}); nobody grants them.</div>`;
  const cards = m.minds.map((x) => `<div class="card mind">
    <div class="who"><span class="dot ${x.alive ? 'minded' : ''}"></span><b>${esc(x.name || 'unnamed')}</b>
      <span class="chip" data-form="${x.form}" style="cursor:pointer">form ${esc(x.form_name)}</span>
      <span class="faint">gen ${x.generation} · ${x.turns} turns${x.alive ? '' : ' · died: ' + esc(x.cause)}</span></div>
    ${x.identity ? `<div class="identity">“${esc(x.identity)}”</div>` : ''}
    ${x.beliefs?.length ? `<div><h2>believes</h2><ul>${x.beliefs.map((b) => `<li>${esc(b)}</li>`).join('')}</ul></div>` : ''}
    ${x.questions?.length ? `<div><h2>wonders</h2><ul>${x.questions.map((b) => `<li>${esc(b)}</li>`).join('')}</ul></div>` : ''}
    ${x.selves?.length > 1 ? `<details><summary class="faint">how its sense of self changed (${x.selves.length})</summary><ul>${x.selves.map((s) => `<li><span class="faint">turn ${s.turn}</span> ${esc(s.identity)}</li>`).join('')}</ul></details>` : ''}
    <div class="stack">${(x.journal || []).map((e) => `<div class="journal"><span class="faint">turn ${e.turn} · ${esc(e.action)} · ${esc(e.model)}${e.route === 'deep' ? ' (deep)' : ''}</span><br>${esc(e.text)}</div>`).join('')}</div>
    ${x.contamination ? `<div class="faint" style="font-size:11px">outside-world words used: ${x.contamination}</div>` : ''}
  </div>`).join('');
  const canon = m.canons?.length ? `<div class="card"><h2>Canon v${m.canons[0].version} — what each new generation is born knowing</h2><div class="work">${esc(m.canons[0].text)}</div></div>` : '';
  return `<div class="stack">${canon}<div class="minds">${cards}</div></div>`;
}

function sciencePane() {
  const m = S.minds; if (!m) return offline();
  if (!m.claims?.length) return `<div class="empty">no claims yet. ${m.experiments ? m.experiments + ' experiments run so far.' : ''}</div>`;
  return `<div class="stack">${m.claims.map((c) => `<div class="card claim ${c.verdict}">
    <div><span class="verdict ${c.verdict}">${c.verdict === 'held' ? 'HELD' : 'FAILED'}</span>
      <span class="faint">· ${esc(c.author)} · turn ${c.turn}${c.tests_claim ? ' · tests claim #' + c.tests_claim : ''} · support ${c.support} · challenged ${c.challenges}</span></div>
    <div style="margin:4px 0">${esc(c.statement)}</div>
    <details><summary class="faint">experiment and prediction</summary><pre class="mono" style="white-space:pre-wrap;font-size:11px">${esc(JSON.stringify({ test: c.test, predicted: c.predict, observed: c.actual }, null, 1))}</pre></details>
  </div>`).join('')}</div>`;
}

function culturePane() {
  const m = S.minds; if (!m) return offline();
  if (!m.works?.length) return '<div class="empty">nothing made yet</div>';
  const palette = ['#0b0d12', '#2b3a67', '#496a81', '#66999b', '#b3af8f', '#ffc482', '#f08a5d', '#c84b31'];
  const body = (w) => w.kind === 'pattern'
    ? `<div class="pattern">${w.body.split('\n').slice(0, 16).flatMap((row) => row.padEnd(16, '0').slice(0, 16).split('').map((d) => `<i style="background:${palette[+d % 8] || palette[0]}"></i>`)).join('')}</div>`
    : esc(w.body);
  return `<div class="minds">${m.works.map((w) => `<div class="card work">
    <div class="meta">#${w.id} · ${esc(w.kind)} · ${esc(w.author)} · turn ${w.turn}${w.cited_by ? ` · cited ${w.cited_by}×` : ''}${w.cites?.length ? ' · cites ' + w.cites.map((c) => '#' + c).join(' ') : ''}</div>
    <h3>${esc(w.title)}</h3>${body(w)}</div>`).join('')}</div>`;
}

// ---------------------------------------------------------------- loop
async function tick() {
  try {
    S.mv = await j('/api/multiverse');
    try { S.mindsStatus = await j(`${MINDS}/api/status`); } catch { S.mindsStatus = null; }
    renderStats(); renderTree(); renderChron();
    if (S.follow) { const f = pickFollow(); if (f != null && f !== S.sel) select(f); }
    if (S.sel == null && S.mv.universes.length) select(pickFollow() ?? S.mv.universes[0].id);
  } catch (e) {
    $('stats').innerHTML = `<span style="color:var(--failed)">pantheond unreachable</span>`;
  }
}

$('follow').onclick = () => { S.follow = !S.follow; save('follow', S.follow); tick(); };
$('showFrozen').onclick = () => { S.showFrozen = !S.showFrozen; save('frozen', S.showFrozen); renderTree(); };
tick();
setInterval(tick, 2000);
setInterval(refreshFrame, 1000);
setInterval(() => { if (!document.hidden) refreshUniverse(); }, 4000);
