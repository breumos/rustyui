// Runs the built apps and writes results/*.jsonl. Usage: node run.js times|process|shots <directory>
// times: every app and action, in ROUNDS rounds that take turns, so that a slow minute hits all sides.
// process: size, time to the first frame and memory. Needs a display (see run.sh).
const { execFileSync, spawn } = require('child_process');
const fs = require('fs');
const http = require('http');
const os = require('os');
const path = require('path');
const zlib = require('zlib');
const { chromium } = require('playwright');

const ROUNDS = Number(process.env.ROUNDS || 5);
const CASES = ['todo', 'board', 'trading', 'chat', 'dashboard'];
const HOVER = 'hover a button';
const ACTIONS = {
  todo: ['open', 'toggle one', 'add or delete one', 'switch filter'],
  board: ['open', 'edit one card', 'move one card', 'filter cards', HOVER, 'drag divider'],
  trading: ['open', 'live price tick', 'sort 10,000 rows', 'scroll table'],
  chat: ['open', 'type a letter', 'stream words', 'scroll long page'],
  dashboard: ['open', 'change one deep value', 'progress bar frame', 'switch theme'],
};
// The bin, the extra argument, and where it runs.
const APPS = [
  ['bench_rustyui', '', 'desktop'],
  ['bench_gpui', '', 'desktop'],
  ['bench_gpui', ' cached', 'desktop'],
  ['bench_rustyui', '', 'web'],
  ['bench_gpui', '', 'web'],
  ['bench_gpui', ' cached', 'web'],
];
const programs = path.join(__dirname, '..', 'target', 'release');
const SOFTWARE_GL = ['--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'];
const MIME = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm' };

const median = (xs) => {
  const s = [...xs].sort((a, b) => a - b);
  return (s[(s.length - 1) >> 1] + s[s.length >> 1]) / 2;
};
const p95 = (xs) => [...xs].sort((a, b) => a - b)[Math.ceil(xs.length * 0.95) - 1];
const round = (x) => Math.round(x * 100) / 100;

function serve(root) {
  const server = http.createServer((request, response) => {
    const name = new URL(request.url, 'http://x').pathname;
    fs.readFile(path.join(root, name === '/' ? 'index.html' : name), (error, data) => {
      if (error) return response.writeHead(404).end();
      response.writeHead(200, {
        'content-type': MIME[path.extname(name)] || 'text/html',
        // Cross-origin isolation makes performance.now() finer: steps of 5 us.
        'cross-origin-opener-policy': 'same-origin',
        'cross-origin-embedder-policy': 'require-corp',
      });
      return response.end(data);
    });
  });
  return new Promise((resolve) => server.listen(0, '127.0.0.1', () => resolve(server)));
}

async function newPage(context) {
  const page = await context.newPage();
  await page.setViewportSize({ width: 1440, height: 900 });
  // SwiftShader's WebGPU gives no picture in this Chromium, so hide it: GPUI then draws with WebGL2.
  await page.addInitScript(() => Object.defineProperty(Navigator.prototype, 'gpu', { get: () => undefined }));
  return page;
}

const wasmUrl = (base, bin, args) => `${base}/?bin=${bin}&args=${encodeURIComponent(args)}`;

/** Opens a GPUI page and gives the lines it logs, until one that starts with `end`. */
async function wasmLines(page, url, end) {
  const lines = [];
  const finished = new Promise((resolve, reject) => {
    page.on('pageerror', (error) => reject(new Error(`${url}: ${error}`)));
    page.on('console', (message) => {
      lines.push(message.text());
      if (/panicked/.test(message.text())) reject(new Error(message.text()));
      if (message.text().startsWith(end)) resolve();
    });
  });
  await page.goto(url);
  await finished;
  return lines;
}

const results = (lines) => lines.filter((l) => l.startsWith('RESULT ')).map((l) => JSON.parse(l.slice(7)));

const PAINT = ['PrePaint', 'Paint', 'Layerize', 'Commit'];
// What the browser does by itself when the pointer moves, before it paints.
const POINTER = ['HitTest', 'EventDispatch', 'UpdateLayoutTree', 'Layout'];

/** The time of the work with these names on the main thread between the marks of each sample. */
function workTimes(events, count, names, mustPaint) {
  const marks = new Map(events.filter((e) => /^[se]:\d+$/.test(e.name)).map((e) => [e.name, e]));
  const main = marks.get('s:0');
  const work = events.filter((e) => e.ph === 'X' && e.pid === main.pid && e.tid === main.tid
    && names.includes(e.name)).sort((a, b) => a.ts - b.ts);
  return Array.from({ length: count }, (_, k) => {
    const [from, to] = [marks.get(`s:${k}`).ts, marks.get(`e:${k}`).ts];
    const inside = work.filter((e) => e.ts >= from && e.ts <= to);
    if (mustPaint && !inside.some((e) => e.name === 'Paint')) throw new Error(`sample ${k} painted nothing`);
    // One may hold another, so count each moment once.
    let [sum, end] = [0, 0];
    for (const e of inside) {
      sum += Math.max(0, e.ts + e.dur - Math.max(end, e.ts));
      end = Math.max(end, e.ts + e.dur);
    }
    return sum / 1000;
  });
}

/** Moves the real pointer on and off a button. The trace has all of the work, so there is no time to add. */
async function reactHover(page, total) {
  const box = await page.locator('[data-item="0"] [data-name="move"]').boundingBox();
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
  const mark = (name) => page.evaluate((name) => new Promise((resolve) => {
    requestAnimationFrame(() => requestAnimationFrame(() => { performance.mark(name); resolve(document.querySelectorAll('.button:hover').length); }));
  }), name);
  const samples = [];
  for (let k = 0; k < total; k++) {
    const old = await mark(`s:${k}`);
    await page.mouse.move(x, k % 2 === 0 ? y : y - 85);
    if ((await mark(`e:${k}`)) === old) throw new Error('hover: nothing changed');
    samples.push({ ms: 0, items: 0 });
  }
  return samples;
}

async function reactCase(browser, base, name) {
  const out = [];
  for (const action of ACTIONS[name]) {
    const context = await browser.newContext();
    const page = await newPage(context);
    const open = action === 'open';
    await page.goto(`${base}/?case=${name}&mode=${open ? 'run' : 'idle'}`);
    await page.waitForFunction((open) => window.step && (open || document.querySelector('[data-item]')), open);
    const cdp = await context.newCDPSession(page);
    const events = [];
    cdp.on('Tracing.dataCollected', (d) => { for (const e of d.value) events.push(e); });
    const complete = new Promise((resolve) => cdp.once('Tracing.tracingComplete', resolve));
    await cdp.send('Tracing.start', { categories: 'devtools.timeline,blink.user_timing', transferMode: 'ReportEvents' });
    const [warm, count] = open ? [10, 15] : [40, 50];
    const samples = action === HOVER ? await reactHover(page, warm + count) : await page.evaluate(async ([action, total]) => {
      const samples = [];
      for (let k = 0; k < total; k++) samples.push(await window.step(action, k));
      return samples;
    }, [action, warm + count]);
    await cdp.send('Tracing.end');
    await complete;
    // The compositor moves a page that is already painted, so scrolling may paint nothing.
    const paint = workTimes(events, samples.length, action === HOVER ? [...POINTER, ...PAINT] : PAINT, action !== 'scroll long page');
    const times = samples.map((s, k) => s.ms + paint[k]).slice(warm);
    out.push({
      impl: 'react', platform: 'web', case: name, action, median_ms: median(times), p95_ms: p95(times),
      samples: count, items_rendered: samples.at(-1).items,
    });
    await context.close();
  }
  return out;
}

async function times(web, react, directory) {
  const all = [];
  for (let r = 0; r < ROUNDS; r++) {
    for (const name of CASES) {
      for (const [bin, extra, where] of APPS) {
        const args = `${name} run${extra}`;
        if (where === 'desktop') {
          const env = { ...process.env, GPUI_HEADLESS: '1' };
          const out = execFileSync(path.join(programs, bin), args.split(' '), { env, encoding: 'utf8' });
          all.push(...results(out.split('\n')));
        } else {
          const browser = await chromium.launch({ channel: 'chromium', args: SOFTWARE_GL });
          const page = await newPage(await browser.newContext());
          all.push(...results(await wasmLines(page, wasmUrl(web, bin, args), 'DONE')));
          await browser.close();
        }
      }
      const browser = await chromium.launch({ channel: 'chromium' });
      all.push(...(await reactCase(browser, react, name)));
      await browser.close();
    }
    console.error(`round ${r + 1} of ${ROUNDS} done`);
  }
  const groups = Map.groupBy(all, (l) => [l.case, l.action, l.platform, l.impl].join('|'));
  const lines = [...groups.values()].map((runs) => {
    const medians = runs.map((run) => run.median_ms);
    return {
      ...runs[0],
      median_ms: round(median(medians)),
      p95_ms: round(median(runs.map((run) => run.p95_ms))),
      lowest_round_ms: round(Math.min(...medians)),
      highest_round_ms: round(Math.max(...medians)),
      rounds: runs.length,
    };
  });
  write(directory, 'times', lines);
}

function write(directory, name, lines) {
  fs.mkdirSync(directory, { recursive: true });
  fs.writeFileSync(path.join(directory, `${name}.jsonl`), lines.map((l) => `${JSON.stringify(l)}\n`).join(''));
}

/** Pss in MB of a process and everything it started. */
function memory(pid) {
  const children = new Map();
  for (const it of fs.readdirSync('/proc').filter((it) => /^\d+$/.test(it))) {
    try {
      const stat = fs.readFileSync(`/proc/${it}/stat`, 'utf8');
      const parent = Number(stat.slice(stat.lastIndexOf(')') + 2).split(' ')[1]);
      children.set(parent, [...(children.get(parent) || []), Number(it)]);
    } catch { /* it has ended */ }
  }
  const family = [pid];
  for (const it of family) family.push(...(children.get(it) || []));
  const kb = family.map((it) => {
    try {
      return Number(/^Pss:\s+(\d+)/m.exec(fs.readFileSync(`/proc/${it}/smaps_rollup`, 'utf8'))[1]);
    } catch { return 0; }
  });
  return Math.round(kb.reduce((a, b) => a + b, 0) / 1024);
}

const sleep = (ms) => new Promise((resolve) => { setTimeout(resolve, ms); });

async function browserProcess(url) {
  const profile = fs.mkdtempSync(path.join(os.tmpdir(), 'bench-'));
  const args = ['--headless', '--no-sandbox', `--user-data-dir=${profile}`, '--remote-debugging-port=0', ...SOFTWARE_GL, 'about:blank'];
  const child = spawn(chromium.executablePath(), args, { stdio: ['ignore', 'ignore', 'pipe'] });
  const endpoint = await new Promise((resolve) => {
    let text = '';
    child.stderr.on('data', (data) => {
      text += data;
      const found = /listening on (ws:\S+)/.exec(text);
      if (found) resolve(found[1]);
    });
  });
  const browser = await chromium.connectOverCDP(endpoint);
  const page = await newPage(browser.contexts()[0]);
  await page.goto(url);
  await sleep(4000);
  const mb = memory(child.pid);
  await browser.close();
  child.kill();
  await new Promise((resolve) => { if (child.exitCode !== null || child.signalCode) resolve(); else child.once('exit', resolve); });
  // The helper processes of the browser may still write for a moment.
  await fs.promises.rm(profile, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  return mb;
}

async function processes(web, react, directory) {
  const lines = [];
  const add = (line) => { lines.push(line); console.error(JSON.stringify(line)); };
  const sizes = (impl, platform, files) => {
    const data = files.map((file) => fs.readFileSync(file));
    const sum = (f) => Math.round(data.reduce((all, it) => all + f(it), 0) / 1000);
    add({ metric: 'size', impl, platform, kb: sum((it) => it.length), gzip_kb: sum((it) => zlib.gzipSync(it, { level: 9 }).length) });
  };
  const scratch = fs.mkdtempSync(path.join(os.tmpdir(), 'bench-'));
  for (const impl of ['rustyui', 'gpui']) {
    const stripped = path.join(scratch, impl);
    execFileSync('strip', ['-o', stripped, path.join(programs, `bench_${impl}`)]);
    sizes(impl, 'desktop', [stripped]);
    sizes(impl, 'web', [`bench_${impl}_bg.wasm`, `bench_${impl}.js`].map((f) => path.join(__dirname, 'web/dist', f)));
  }
  fs.rmSync(scratch, { recursive: true });
  const assets = path.join(__dirname, 'react/dist/assets');
  sizes('react', 'web', fs.readdirSync(assets).filter((f) => f.endsWith('.js')).map((f) => path.join(assets, f)));

  const env = { ...process.env };
  delete env.WAYLAND_DISPLAY;
  for (const name of CASES) {
    const first = (impl, platform, runs) => add({ metric: 'first_frame', impl, platform, case: name, median_ms: Math.round(median(runs)), runs: runs.length });
    for (const impl of ['rustyui', 'gpui']) {
      let runs = [];
      for (let i = 0; i < 5; i++) {
        const T0 = String(BigInt(Date.now()) * 1000000n);
        const out = execFileSync(path.join(programs, `bench_${impl}`), [name, 'first-frame'], { env: { ...env, T0 }, encoding: 'utf8' });
        runs.push(Number(/FIRST (\S+)/.exec(out)[1]));
      }
      first(impl, 'desktop', runs);
      const child = spawn(path.join(programs, `bench_${impl}`), [name, 'idle'], { env, stdio: 'ignore' });
      await sleep(3000);
      if (child.exitCode !== null) throw new Error(`${impl} ${name} stopped`);
      add({ metric: 'memory', impl, platform: 'desktop', case: name, pss_mb: memory(child.pid) });
      child.kill();

      runs = [];
      const browser = await chromium.launch({ channel: 'chromium', args: SOFTWARE_GL });
      for (let i = 0; i < 5; i++) {
        const context = await browser.newContext();
        const out = await wasmLines(await newPage(context), wasmUrl(web, `bench_${impl}`, `${name} first-frame`), 'FIRST');
        runs.push(Number(out.find((l) => l.startsWith('FIRST')).slice(6)));
        await context.close();
      }
      await browser.close();
      first(impl, 'web', runs);
      add({ metric: 'memory', impl, platform: 'web', case: name, pss_mb: await browserProcess(wasmUrl(web, `bench_${impl}`, `${name} idle`)) });
    }
    const runs = [];
    const browser = await chromium.launch({ channel: 'chromium', args: SOFTWARE_GL });
    for (let i = 0; i < 5; i++) {
      const context = await browser.newContext();
      const page = await newPage(context);
      await page.goto(`${react}/?case=${name}&mode=idle`);
      const paint = () => performance.getEntriesByName('first-contentful-paint')[0]?.startTime;
      runs.push(await (await page.waitForFunction(paint)).jsonValue());
      await context.close();
    }
    await browser.close();
    first('react', 'web', runs);
    add({ metric: 'memory', impl: 'react', platform: 'web', case: name, pss_mb: await browserProcess(`${react}/?case=${name}&mode=idle`) });
  }
  add({ metric: 'memory', impl: 'empty page', platform: 'web', pss_mb: await browserProcess('about:blank') });
  write(directory, 'process', lines);
}

/** Pictures of all apps, to see that the sides show the same. */
async function shots(web, react, directory) {
  fs.mkdirSync(directory, { recursive: true });
  const browser = await chromium.launch({ channel: 'chromium', args: SOFTWARE_GL });
  for (const name of CASES) {
    const urls = { rustyui: wasmUrl(web, 'bench_rustyui', `${name} idle`), gpui: wasmUrl(web, 'bench_gpui', `${name} idle`), react: `${react}/?case=${name}&mode=idle` };
    for (const [impl, url] of Object.entries(urls)) {
      const page = await newPage(browser);
      page.on('pageerror', (error) => console.error(impl, name, String(error)));
      await page.goto(url);
      await sleep(3000);
      await page.screenshot({ path: path.join(directory, `${name}-${impl}.png`) });
      await page.close();
    }
  }
  await browser.close();
}

(async () => {
  const [what, directory] = process.argv.slice(2);
  const servers = [await serve(path.join(__dirname, 'web/dist')), await serve(path.join(__dirname, 'react/dist'))];
  const urls = servers.map((it) => `http://127.0.0.1:${it.address().port}`);
  await { times, process: processes, shots }[what](...urls, directory);
  servers.forEach((it) => { it.closeAllConnections(); it.close(); });
})().catch((error) => {
  console.error(error);
  process.exit(1);
});
