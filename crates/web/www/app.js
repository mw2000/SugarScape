// The page around the engine. It founds, steps, and changes a `World`, and draws what the
// world reports. It computes nothing about the economy itself.
import init, { World } from './pkg/sugarscape_web.js';

const $ = (id) => document.getElementById(id);

// Settings of each economy apart from those the controls set. Values come from the studies in
// experiments/: `trade.toml`, `inheritance.toml`, and `ubi.toml` with a 10% income tax.
const PRESETS = {
  foraging: {},
  barter: { spice: [1, 4], trade: 4 },
  families: { spice: [1, 4], trade: 4, lifespan: [60, 100], fertility: [12, 50], inheritance: true },
  markets: {
    spice: [1, 4], lifespan: [60, 100], fertility: [12, 50], inheritance: true, cash: 100000,
    market: { rounds: 8 }, government: { transfer: 200000, income_tax: [[0, 1000]] },
  },
};
const SPEEDS = [1, 2, 5, 10, 20, 30, 60, Infinity];
const COLORS = { sugar: '#eeba40', spice: '#d65476', cash: '#40d6f0', people: '#ece8e1' };

let world = null;
let rows = [];          // What the world reported after each tick, kept to what the page draws.
let focus = null;       // Identity of the followed agent.
let playing = false;
let source = null;      // Where the world came from: a preset, a study, or a snapshot.
let settings = null;    // Settings in force, as the engine reports them.
let hover = null;       // Last pointer position over the map, in its own pixels.
let chartsDrawn = 0;
let budget = 0;
let last = 0;

function keep(row) {
  return {
    tick: row.tick, population: row.population, gini: row.gini, cashGini: row.cash_gini,
    prices: [row.sugar_price, row.spice_price], traded: row.flows.traded, mean: row.mean_wealth,
    births: row.flows.births, deaths: row.flows.deaths, deals: row.flows.deals,
  };
}

function log(text) {
  const item = document.createElement('li');
  item.innerHTML = `<b>tick ${world.tick()}</b> ${text}`;
  $('log').prepend(item);
}

function fail(error) {
  setPlaying(false);
  $('error').style.display = 'block';
  $('error').textContent = String(error?.message ?? error);
}

function begin(next, from) {
  world?.free();
  world = next;
  source = from;
  rows = [keep(JSON.parse(world.observe()))];
  focus = null;
  $('error').style.display = 'none';
  $('log').replaceChildren();
  settings = JSON.parse(world.settings());
  sync();
  if (from.kind === 'preset') {
    log(`founded <b>${$('preset').selectedOptions[0].text}</b> with ${settings.agents} people, seed ${settings.seed}`);
  } else if (from.kind === 'study') {
    log(`opened study <b>${from.name}</b>, arm <b>${from.arm}</b>, seed ${from.seed}`);
  } else {
    log(`continued <b>${from.name}</b>`);
  }
  banner();
  render(true);
}

function banner() {
  const box = $('banner');
  if (source.kind === 'study') {
    box.innerHTML = `Following study <b>${source.name}</b>, arm <b>${source.arm}</b>, seed <b>${source.seed}</b>. ` +
      `Each tick is the study's own: at every checkpoint the fingerprint at the foot of this page matches its <code>manifest.json</code>` +
      (source.changed ? '. <b>You changed a rule, so the run has left the study.</b>' : '.');
  } else if (source.kind === 'snapshot') {
    box.innerHTML = `Continuing <b>${source.name}</b> from the tick it was saved at.`;
  }
  box.style.display = source.kind === 'preset' ? 'none' : 'block';
}

// Make the rule controls show the settings in force, and only those this world has.
function sync() {
  const s = settings;
  const show = (id, visible) => { $(id).style.display = visible ? '' : 'none'; };
  $('regrowth').max = s.capacity;
  $('regrowth').value = s.regrowth;
  $('trade').value = s.trade;
  $('inheritance').checked = s.inheritance;
  const government = s.government;
  const flat = government && !government.vote && government.income_tax.length <= 1;
  if (flat) {
    $('tax').value = (government.income_tax[0]?.[1] ?? 0) / 100;
    $('transfer').value = government.transfer;
  }
  show('tradeRow', s.spice !== null);
  show('inheritRow', s.fertility !== null);
  show('taxRow', flat);
  show('transferRow', flat);
  show('legendSpice', s.spice !== null);
  show('keyCash', s.cash > 0);
  $('ofTicks').textContent = world.ticks() === undefined ? '' : ` of ${world.ticks()}`;
  outputs();
}

function outputs() {
  const speed = SPEEDS[$('speed').value];
  $('speedOut').textContent = speed === Infinity ? 'fastest' : `${speed}/s`;
  $('agentsOut').textContent = $('agents').value;
  $('visionOut').textContent = `1 to ${$('vision').value} cells`;
  $('metabolismOut').textContent = `1 to ${$('metabolism').value}`;
  $('regrowthOut').textContent = $('regrowth').value;
  $('tradeOut').textContent = $('trade').value === '0' ? 'none' : $('trade').value;
  $('taxOut').textContent = `${$('tax').value}%`;
  $('transferOut').textContent = Number($('transfer').value).toLocaleString();
}

// Settings of the world that the World panel describes.
function chosen() {
  const preset = PRESETS[$('preset').value];
  const metabolism = Number($('metabolism').value);
  return {
    ...preset,
    agents: Number($('agents').value),
    vision: [1, Number($('vision').value)],
    metabolism: [1, metabolism],
    ...(preset.spice ? { spice: [1, metabolism] } : {}),
    landscape: $('landscape').value,
    seed: Number($('seed').value),
  };
}

function found() {
  try {
    begin(World.found(JSON.stringify(chosen())), { kind: 'preset' });
    const fields = ['preset', 'seed', 'agents', 'vision', 'metabolism', 'landscape'];
    const hash = new URLSearchParams(fields.map((field) => [field, $(field).value]));
    history.replaceState(null, '', `#${hash}`);
  } catch (error) {
    fail(error);
  }
}

function change(intervention, text) {
  try {
    world.intervene(JSON.stringify(intervention));
    settings = JSON.parse(world.settings());
    if (source.kind === 'study') {
      source.changed = true;
      banner();
    }
    log(text);
  } catch (error) {
    fail(error);
    sync();
  }
}

function policy() {
  const tax = Number($('tax').value);
  const transfer = Number($('transfer').value);
  const government = { ...settings.government, income_tax: tax > 0 ? [[0, tax * 100]] : [], transfer };
  change({ policy: government }, `set the income tax to ${tax}% and pays ${transfer.toLocaleString()} to everyone each period`);
}

function step() {
  try {
    rows.push(keep(JSON.parse(world.step())));
  } catch (error) {
    fail(error);
    return false;
  }
  const now = rows.at(-1);
  if (now.population === 0) {
    log('everyone has died');
    setPlaying(false);
    return false;
  }
  if (world.ticks() !== undefined && now.tick === world.ticks()) {
    log('the study ends here; playing goes on past it');
    setPlaying(false);
    return false;
  }
  return true;
}

function setPlaying(on) {
  playing = on && world !== null;
  $('play').textContent = playing ? 'Pause' : 'Play';
  budget = 0;
  last = performance.now();
}

function loop(now) {
  if (playing) {
    const speed = SPEEDS[$('speed').value];
    let stepped = 0;
    if (speed === Infinity) {
      const end = now + 12;
      while (performance.now() < end && step()) stepped += 1;
    } else {
      budget = Math.min(budget + ((now - last) * speed) / 1000, 4);
      while (budget >= 1 && playing) {
        budget -= 1;
        if (!step()) break;
        stepped += 1;
      }
    }
    if (stepped > 0) render(false);
  }
  last = now;
  requestAnimationFrame(loop);
}

// ---- Drawing ----

function render(everything) {
  drawMap();
  const now = rows.at(-1);
  $('tick').textContent = now.tick;
  $('sPop').textContent = now.population.toLocaleString();
  $('sGini').textContent = now.gini.toFixed(2);
  const recent = rows.slice(-10);
  const sum = (key) => recent.reduce((total, row) => total + row[key], 0);
  $('sVital').textContent = `${sum('births')} / ${sum('deaths')}`;
  const price = pricing();
  $('sPriceLabel').textContent = price.label;
  $('sPrice').textContent = price.now;
  const time = performance.now();
  if (everything || !playing || time - chartsDrawn > 120) {
    chartsDrawn = time;
    charts(price);
    $('fingerprint').textContent = `Fingerprint at tick ${world.tick()}: ${world.fingerprint()}`;
  }
  follow();
  tip();
}

function drawMap() {
  const canvas = $('map');
  const columns = world.columns();
  const rowsOfCells = world.rows();
  const wanted = Math.round((canvas.clientWidth * devicePixelRatio) / columns);
  const scale = Math.max(1, Math.min(32, wanted));
  const width = columns * scale;
  const height = rowsOfCells * scale;
  if (canvas.width !== width || canvas.height !== height) {
    canvas.width = width;
    canvas.height = height;
  }
  $('stage').style.aspectRatio = `${columns} / ${rowsOfCells}`;
  const pixels = world.frame(scale, focus ?? undefined);
  const image = new ImageData(new Uint8ClampedArray(pixels.buffer, pixels.byteOffset, pixels.length), width, height);
  canvas.getContext('2d').putImageData(image, 0, 0);
}

// What the price chart shows in this world: auction prices with money, barter rates without.
function pricing() {
  const now = rows.at(-1);
  if (settings.market) {
    const last = [...rows].reverse().find((row) => row.prices[0] > 0);
    return {
      label: 'Sugar price', title: 'Prices at auction, money per unit',
      now: last ? Math.round(last.prices[0]).toLocaleString() : '–',
      series: [
        { color: COLORS.sugar, label: 'sugar', value: (row) => row.prices[0] || null },
        { color: COLORS.spice, label: 'spice', value: (row) => row.prices[1] || null },
      ],
    };
  }
  if ((settings.spice && settings.trade > 0) || rows.some((row) => row.deals > 0)) {
    const rate = (row) => (row.traded[0] > 0 ? row.traded[1] / row.traded[0] : null);
    const last = [...rows].reverse().find((row) => rate(row) !== null);
    return {
      label: 'Spice per sugar', title: 'Barter: spice given per unit of sugar',
      now: last ? rate(last).toFixed(2) : '–',
      series: [{ color: COLORS.spice, label: 'spice per sugar', value: rate }],
    };
  }
  return { label: 'Mean goods', title: 'No trade in this world: mean goods held', now: Math.round(now.mean).toLocaleString(),
    series: [{ color: COLORS.sugar, label: 'mean', value: (row) => row.mean }] };
}

function charts(price) {
  line($('cPop'), [{ color: COLORS.people, value: (row) => row.population }]);
  const gini = [{ color: COLORS.sugar, value: (row) => row.gini }];
  if (settings.cash > 0) gini.push({ color: COLORS.cash, value: (row) => row.cashGini });
  line($('cGini'), gini, { max: 1 });
  $('priceTitle').textContent = price.title;
  line($('cPrice'), price.series);
  histogram($('cHist'), Array.from(world.holdings(), Number));
}

function surface(canvas) {
  const width = Math.round(canvas.clientWidth * devicePixelRatio);
  const height = Math.round(canvas.clientHeight * devicePixelRatio);
  if (canvas.width !== width || canvas.height !== height) {
    canvas.width = width;
    canvas.height = height;
  }
  const context = canvas.getContext('2d');
  context.setTransform(devicePixelRatio, 0, 0, devicePixelRatio, 0, 0);
  context.clearRect(0, 0, canvas.clientWidth, canvas.clientHeight);
  context.font = '10px ui-sans-serif, system-ui, sans-serif';
  return { context, width: canvas.clientWidth, height: canvas.clientHeight };
}

function label(value) {
  if (value >= 10000) return `${Math.round(value / 1000)}k`;
  if (value >= 1000) return `${(value / 1000).toFixed(1)}k`;
  if (value >= 10 || value === 0) return Math.round(value).toString();
  return value.toFixed(value >= 1 ? 1 : 2);
}

function line(canvas, series, options = {}) {
  const { context, width, height } = surface(canvas);
  const pad = { left: 30, right: 6, top: 6, bottom: 14 };
  const plotWidth = width - pad.left - pad.right;
  const plotHeight = height - pad.top - pad.bottom;
  // At most one point per pixel: the last row in each column.
  const columns = Math.max(1, Math.floor(plotWidth));
  const every = Math.max(1, Math.ceil(rows.length / columns));
  const picked = rows.filter((_, index) => index % every === 0 || index === rows.length - 1);
  let max = options.max ?? 0;
  if (options.max === undefined) {
    for (const { value } of series) for (const row of picked) max = Math.max(max, value(row) ?? 0);
    max = max > 0 ? max * 1.1 : 1;
  }
  const first = rows[0].tick;
  const span = Math.max(1, rows.at(-1).tick - first);
  const x = (tick) => pad.left + ((tick - first) / span) * plotWidth;
  const y = (value) => pad.top + plotHeight - (value / max) * plotHeight;
  context.strokeStyle = '#2c2a27';
  context.fillStyle = '#7d776e';
  context.lineWidth = 1;
  for (const fraction of [0, 0.5, 1]) {
    const at = y(max * fraction);
    context.beginPath(); context.moveTo(pad.left, at); context.lineTo(width - pad.right, at); context.stroke();
    context.fillText(label(max * fraction), 2, at + 3);
  }
  context.fillText(String(first), pad.left, height - 3);
  const end = String(rows.at(-1).tick);
  context.fillText(end, width - pad.right - context.measureText(end).width, height - 3);
  context.lineWidth = 1.5;
  for (const { color, value } of series) {
    context.strokeStyle = color;
    context.beginPath();
    let open = false;
    for (const row of picked) {
      const v = value(row);
      if (v === null || v === undefined) { open = false; continue; }
      if (open) context.lineTo(x(row.tick), y(v)); else context.moveTo(x(row.tick), y(v));
      open = true;
    }
    context.stroke();
  }
}

function histogram(canvas, holdings) {
  const { context, width, height } = surface(canvas);
  const bins = 24;
  const pad = { left: 30, right: 6, top: 6, bottom: 14 };
  const most = holdings.reduce((a, b) => Math.max(a, b), 0);
  const size = Math.max(1, Math.ceil((most + 1) / bins));
  const counts = new Array(bins).fill(0);
  for (const held of holdings) counts[Math.min(bins - 1, Math.floor(held / size))] += 1;
  const top = Math.max(1, ...counts) * 1.1;
  const plotWidth = width - pad.left - pad.right;
  const plotHeight = height - pad.top - pad.bottom;
  context.fillStyle = '#7d776e';
  context.fillText(label(top), 2, pad.top + 3);
  context.fillText('0', pad.left, height - 3);
  const end = `${label(size * bins)} goods`;
  context.fillText(end, width - pad.right - context.measureText(end).width, height - 3);
  counts.forEach((count, bin) => {
    const barHeight = (count / top) * plotHeight;
    const t = bin / (bins - 1);
    context.fillStyle = t < 0.5 ? mixColor([56, 96, 255], [64, 214, 240], t * 2) : mixColor([64, 214, 240], [255, 255, 255], t * 2 - 1);
    const barWidth = plotWidth / bins;
    context.fillRect(pad.left + bin * barWidth + 1, pad.top + plotHeight - barHeight, barWidth - 2, barHeight);
  });
}

function mixColor(from, to, t) {
  return `rgb(${from.map((channel, index) => Math.round(channel + (to[index] - channel) * t)).join(',')})`;
}

function describe(agent) {
  const goods = settings.spice ? `${agent.wealth[0]} sugar, ${agent.wealth[1]} spice` : `${agent.wealth[0]} sugar`;
  const money = settings.cash > 0 ? `, ${(agent.cash + agent.deposit).toLocaleString()} money` : '';
  const eats = settings.spice ? `${agent.metabolism[0]} sugar and ${agent.metabolism[1]} spice` : `${agent.metabolism[0]} sugar`;
  return { goods: goods + money, eats };
}

function cellAt(clientX, clientY) {
  const box = $('map').getBoundingClientRect();
  const column = Math.floor(((clientX - box.left) / box.width) * world.columns());
  const row = Math.floor(((clientY - box.top) / box.height) * world.rows());
  if (column < 0 || row < 0 || column >= world.columns() || row >= world.rows()) return null;
  return row * world.columns() + column;
}

function tip() {
  const box = $('tip');
  const cell = hover && world ? cellAt(hover.x, hover.y) : null;
  const found = cell === null ? undefined : world.agent(cell);
  if (found === undefined) { box.style.display = 'none'; return; }
  const agent = JSON.parse(found);
  const { goods, eats } = describe(agent);
  box.innerHTML = `<b>Person ${agent.id}</b>, age ${agent.age}<br>holds ${goods}<br>eats ${eats} a tick, sees ${agent.vision}`;
  const stage = $('stage').getBoundingClientRect();
  box.style.display = 'block';
  const left = Math.min(hover.x - stage.left + 14, stage.width - box.offsetWidth - 4);
  const top = hover.y - stage.top + 14 + box.offsetHeight > stage.height ? hover.y - stage.top - box.offsetHeight - 10 : hover.y - stage.top + 14;
  box.style.left = `${Math.max(4, left)}px`;
  box.style.top = `${Math.max(4, top)}px`;
}

function follow() {
  const box = $('follow');
  if (focus === null) { box.style.display = 'none'; return; }
  box.style.display = 'block';
  const position = world.position(focus);
  if (position === undefined) {
    box.innerHTML = `<b>Person ${focus}</b> has died. <button id="unfollow">Stop following</button>`;
  } else {
    const agent = JSON.parse(world.agent(position));
    const { goods, eats } = describe(agent);
    const parents = agent.parents ? `child of ${agent.parents.join(' and ')}` : 'a founder';
    box.innerHTML = `<b style="color:var(--red)">Following person ${agent.id}</b>, ${parents}. <button id="unfollow">Stop following</button>
      <div class="grid"><span>age</span>${agent.age} of ${agent.lifespan}<span>sight</span>${agent.vision} cells
      <span>holds</span>${goods}<span>eats</span>${eats}</div>`;
  }
  $('unfollow').onclick = () => { focus = null; render(false); };
}

// ---- Files ----

async function open(file) {
  try {
    if (file.name.endsWith('.toml')) {
      const text = await file.text();
      const design = JSON.parse(World.design(text));
      $('studyName').textContent = `Open study “${design.name}”`;
      $('studyInfo').textContent = `${design.arms.length} arms, ${design.replications} seeds, ${design.ticks} ticks each. The page lives through one arm and seed exactly as sugarscape run does.`;
      $('studyArm').replaceChildren(...design.arms.map((name, index) => new Option(name, index)));
      const seeds = Array.from({ length: Math.min(design.replications, 1000) }, (_, offset) => design.seed + offset);
      $('studySeed').replaceChildren(...seeds.map((seed) => new Option(seed, seed)));
      const dialog = $('studyDialog');
      dialog.onclose = () => {
        if (dialog.returnValue !== 'open') return;
        const arm = Number($('studyArm').value);
        const seed = $('studySeed').value;
        try {
          begin(World.open(text, arm, BigInt(seed)), { kind: 'study', name: design.name, arm: design.arms[arm], seed });
          history.replaceState(null, '', location.pathname);
        } catch (error) {
          fail(error);
        }
      };
      dialog.showModal();
    } else {
      const bytes = new Uint8Array(await file.arrayBuffer());
      begin(World.restore(bytes), { kind: 'snapshot', name: file.name });
      history.replaceState(null, '', location.pathname);
    }
  } catch (error) {
    fail(error);
  }
}

function save() {
  const blob = new Blob([world.snapshot()], { type: 'application/octet-stream' });
  const link = document.createElement('a');
  link.href = URL.createObjectURL(blob);
  link.download = `sugarscape-tick-${world.tick()}.snapshot`;
  link.click();
  URL.revokeObjectURL(link.href);
}

// ---- Wiring ----

function wire() {
  $('play').onclick = () => setPlaying(!playing);
  $('step').onclick = () => { setPlaying(false); step(); render(true); };
  for (const id of ['speed', 'agents', 'vision', 'metabolism', 'regrowth', 'trade', 'tax', 'transfer']) {
    $(id).addEventListener('input', outputs);
  }
  $('found').onclick = found;
  $('preset').onchange = found;
  $('landscape').onchange = found;
  for (const id of ['agents', 'vision', 'metabolism', 'seed']) $(id).addEventListener('change', found);
  $('dice').onclick = () => { $('seed').value = Math.floor(Math.random() * 1e6); found(); };
  $('regrowth').onchange = () => change({ regrowth: Number($('regrowth').value) }, `set regrowth to ${$('regrowth').value} per tick`);
  $('trade').onchange = () => change({ trade: Number($('trade').value) }, Number($('trade').value) === 0 ? 'forbade barter' : `allowed ${$('trade').value} barter deals per pair`);
  $('inheritance').onchange = () => change({ inheritance: $('inheritance').checked }, $('inheritance').checked ? 'let children inherit' : 'made estates vanish at death');
  $('tax').onchange = policy;
  $('transfer').onchange = policy;
  $('openFile').onclick = () => $('file').click();
  $('file').onchange = () => { if ($('file').files[0]) open($('file').files[0]); $('file').value = ''; };
  $('save').onclick = save;
  $('share').onclick = async () => {
    await navigator.clipboard?.writeText(location.href);
    $('share').textContent = 'Copied';
    setTimeout(() => { $('share').textContent = 'Copy link'; }, 1500);
  };
  document.addEventListener('dragover', (event) => event.preventDefault());
  document.addEventListener('drop', (event) => {
    event.preventDefault();
    if (event.dataTransfer.files[0]) open(event.dataTransfer.files[0]);
  });
  const map = $('map');
  map.addEventListener('pointermove', (event) => { hover = { x: event.clientX, y: event.clientY }; tip(); });
  map.addEventListener('pointerleave', () => { hover = null; tip(); });
  map.addEventListener('click', (event) => {
    const cell = cellAt(event.clientX, event.clientY);
    const found = cell === null ? undefined : world.agent(cell);
    focus = found === undefined ? null : JSON.parse(found).id;
    render(false);
  });
  document.addEventListener('keydown', (event) => {
    if (event.target.matches('input, select, textarea')) return;
    if (event.code === 'Space') { event.preventDefault(); setPlaying(!playing); }
    if (event.code === 'ArrowRight') { setPlaying(false); step(); render(true); }
  });
  addEventListener('resize', () => world && render(true));
}

async function start() {
  await init();
  const hash = new URLSearchParams(location.hash.slice(1));
  for (const [field, value] of hash) if ($(field) && field in { preset: 1, seed: 1, agents: 1, vision: 1, metabolism: 1, landscape: 1 }) $(field).value = value;
  wire();
  outputs();
  found();
  $('loading').remove();
  for (const id of ['play', 'step']) $(id).disabled = false;
  setPlaying(!new URLSearchParams(location.search).has('paused'));
  requestAnimationFrame(loop);
}

start().catch(fail);
