'use strict';
// Driver for the React side of benchmarks/PLAN.md. Serves dist/ with COOP/COEP (so performance.now() is fine-grained),
// drives full Chromium with Playwright, and writes results/react.jsonl and results/react-process.jsonl.
const fs = require('fs');
const http = require('http');
const os = require('os');
const path = require('path');
const zlib = require('zlib');
const { spawnSync } = require('child_process');
const { chromium } = require('playwright');

const APP = __dirname;
const DIST = path.join(APP, 'dist');
const RESULTS = path.join(APP, '..', 'results');
const IMPLS = ['react', 'react_memo'];
const SCENARIOS = ['mount', 'update_one', 'update_header', 'update_all', 'remove_insert'];
const SIZES = [100, 1000, 5000];
const LIST_N = 10000;
const TRACE_CATS = 'devtools.timeline,disabled-by-default-devtools.timeline,blink.user_timing';
const RENDER_EVENTS = new Set(['PrePaint', 'Paint', 'Layerize', 'Commit']);
const MIME = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.json': 'application/json' };

// Warm-up and measured sample counts from PLAN.md: mount 3/20, any N=5000 case 3/30, otherwise 10/100.
function sampleCounts(scenario, n) {
  if (n === 5000) return [3, 30];
  if (scenario === 'mount') return [3, 20];
  return [10, 100];
}

const round = (x) => Math.round(x * 1000) / 1000;
function median(xs) {
  const s = [...xs].sort((a, b) => a - b);
  const m = s.length >> 1;
  return s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2;
}
function p95(xs) {
  const s = [...xs].sort((a, b) => a - b);
  return s[Math.min(s.length - 1, Math.ceil(0.95 * s.length) - 1)];
}

function startServer() {
  return new Promise((resolve) => {
    const srv = http.createServer((req, res) => {
      const pathname = new URL(req.url, 'http://local').pathname;
      let file = path.join(DIST, decodeURIComponent(pathname));
      if (!file.startsWith(DIST) || !fs.existsSync(file) || fs.statSync(file).isDirectory()) {
        file = path.join(DIST, 'index.html');
      }
      res.writeHead(200, {
        'Content-Type': MIME[path.extname(file)] || 'application/octet-stream',
        'Cross-Origin-Opener-Policy': 'same-origin',
        'Cross-Origin-Embedder-Policy': 'require-corp',
        'Cross-Origin-Resource-Policy': 'same-origin',
        'Cache-Control': 'no-store',
      });
      fs.createReadStream(file).pipe(res);
    });
    srv.listen(0, '127.0.0.1', () => resolve(srv));
  });
}

// Per-sample pipeline time (PrePaint, Paint, Layerize, Commit on the page's main thread) inside each sample's
// bs:s:<k> .. bs:e:<k> window of the trace.
function pipelineMs(events, total) {
  const marks = new Map();
  let main = null;
  for (const e of events) {
    if (typeof e.name === 'string' && e.name.startsWith('bs:') && e.cat && e.cat.includes('blink.user_timing')) {
      if (!main) main = { pid: e.pid, tid: e.tid };
      marks.set(e.name, e.ts);
    }
  }
  if (!main) throw new Error('no user-timing marks in trace: sample windows cannot be attributed');
  const wins = [];
  for (let k = 0; k < total; k++) {
    const s = marks.get(`bs:s:${k}`);
    const e = marks.get(`bs:e:${k}`);
    if (s === undefined || e === undefined) throw new Error(`missing trace mark for sample ${k}`);
    wins.push([s, e]);
  }
  const out = new Array(total).fill(0);
  for (const ev of events) {
    if (ev.ph !== 'X' || !RENDER_EVENTS.has(ev.name) || ev.pid !== main.pid || ev.tid !== main.tid) continue;
    for (let k = 0; k < total; k++) {
      if (ev.ts >= wins[k][0] && ev.ts <= wins[k][1]) {
        out[k] += (ev.dur || 0) / 1000;
        break;
      }
    }
  }
  return out;
}

async function runScenario(browser, base, impl, scenario, n) {
  const [warm, meas] = sampleCounts(scenario, n);
  const total = warm + meas;
  const ctx = await browser.newContext({ viewport: { width: 1200, height: 800 }, deviceScaleFactor: 1 });
  try {
    const page = await ctx.newPage();
    const initN = scenario === 'mount' || scenario === 'list_scroll' ? 0 : n;
    await page.goto(`${base}/?impl=${impl}&scenario=${scenario}&n=${initN}&count=${n}`);
    await page.waitForFunction(() => window.__appReady === true);
    if (scenario === 'list_scroll' || initN > 0) {
      await page.waitForFunction(() => document.querySelectorAll('[data-row]').length > 0);
    }
    await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));

    const cdp = await ctx.newCDPSession(page);
    const events = [];
    cdp.on('Tracing.dataCollected', (d) => {
      for (const e of d.value) events.push(e);
    });
    const complete = new Promise((r) => cdp.once('Tracing.tracingComplete', r));
    await cdp.send('Tracing.start', { categories: TRACE_CATS, transferMode: 'ReportEvents' });

    const scriptMs = [];
    for (let k = 0; k < total; k++) {
      const r = await page.evaluate(([sc, nn, kk]) => window.__bench.step(sc, nn, kk), [scenario, n, k]);
      if (!r.ok) {
        await cdp.send('Tracing.end');
        await complete;
        throw new Error(`${impl} ${scenario} n=${n} sample ${k}: DOM check failed: ${r.detail}`);
      }
      if (k >= warm) scriptMs.push(r.ms);
    }
    await cdp.send('Tracing.end');
    await complete;

    const pipe = pipelineMs(events, total).slice(warm);
    const totals = scriptMs.map((s, i) => s + pipe[i]);
    return {
      impl,
      scenario,
      n,
      median_ms: round(median(totals)),
      p95_ms: round(p95(totals)),
      samples: meas,
      script_layout_median_ms: round(median(scriptMs)),
      script_layout_p95_ms: round(p95(scriptMs)),
      pipeline_median_ms: round(median(pipe)),
      pipeline_p95_ms: round(p95(pipe)),
      note:
        `warm-up ${warm}, measured ${meas}; median/p95 = performance.now() around flushSync+forced layout ` +
        `plus trace PrePaint+Paint+Layerize+Commit of the same frame; trace on during samples` +
        (scenario === 'remove_insert' ? '; samples alternate remove and re-insert of item N/2' : '') +
        (scenario === 'list_scroll' ? '; scroll event dispatched in-sample; the browser scroll event for that same position is dropped before the list sees it' : ''),
    };
  } finally {
    await ctx.close();
  }
}

function chromiumProcesses(dir) {
  const ppid = new Map();
  const roots = [];
  for (const d of fs.readdirSync('/proc')) {
    if (!/^\d+$/.test(d)) continue;
    const pid = Number(d);
    try {
      const stat = fs.readFileSync(`/proc/${pid}/stat`, 'utf8');
      const fields = stat.slice(stat.lastIndexOf(')') + 2).split(' ');
      ppid.set(pid, Number(fields[1]));
      const cmd = fs.readFileSync(`/proc/${pid}/cmdline`, 'utf8');
      if (cmd.includes(`--user-data-dir=${dir}`) && !cmd.includes('--type=')) roots.push(pid);
    } catch {
      // process exited while scanning
    }
  }
  const set = new Set(roots);
  let changed = true;
  while (changed) {
    changed = false;
    for (const [pid, pp] of ppid) {
      if (!set.has(pid) && set.has(pp)) {
        set.add(pid);
        changed = true;
      }
    }
  }
  return { pids: [...set], roots };
}

function smapsTotals(pid) {
  const txt = fs.readFileSync(`/proc/${pid}/smaps_rollup`, 'utf8');
  const kb = (key) => {
    const m = txt.match(new RegExp(`^${key}:\\s+(\\d+) kB`, 'm'));
    return m ? Number(m[1]) * 1024 : 0;
  };
  return { pss: kb('Pss'), rss: kb('Rss') };
}

// Fresh full-Chromium browser per page, so the process set belongs to this measurement only.
async function memoryRun(base, query) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'rustyui-react-mem-'));
  const ctx = await chromium.launchPersistentContext(dir, {
    channel: 'chromium',
    headless: true,
    viewport: { width: 1200, height: 800 },
  });
  try {
    const page = await ctx.newPage();
    await page.goto(`${base}/?${query}`);
    await page.waitForFunction(() => window.__appReady === true);
    await page.waitForTimeout(2000);
    const cdp = await ctx.newCDPSession(page);
    await cdp.send('Performance.enable');
    const { metrics } = await cdp.send('Performance.getMetrics');
    const heap = metrics.find((m) => m.name === 'JSHeapUsedSize').value;
    const { pids, roots } = chromiumProcesses(dir);
    let pss = 0;
    let rss = 0;
    for (const pid of pids) {
      try {
        const t = smapsTotals(pid);
        pss += t.pss;
        rss += t.rss;
      } catch {
        // exited
      }
    }
    const exe = fs.readlinkSync(`/proc/${roots[0]}/exe`);
    return { heap, pss, rss, processes: pids.length, exe };
  } finally {
    await ctx.close();
    fs.rmSync(dir, { recursive: true, force: true });
  }
}

async function processMetrics(base, browser) {
  const lines = [];
  const assets = path.join(DIST, 'assets');
  let raw = 0;
  let gz = 0;
  for (const f of fs.readdirSync(assets).filter((f) => f.endsWith('.js'))) {
    const b = fs.readFileSync(path.join(assets, f));
    raw += b.length;
    gz += zlib.gzipSync(b, { level: 9 }).length;
  }
  lines.push({
    impl: 'react',
    metric: 'js_bundle_size',
    raw_bytes: raw,
    gzip_bytes: gz,
    note: 'vite production build; one bundle holds both impls; gzip level 9 per file',
  });

  const fcp = [];
  for (let i = 0; i < 5; i++) {
    const ctx = await browser.newContext();
    const page = await ctx.newPage();
    await page.goto(`${base}/?mode=counter&impl=react`);
    await page.waitForFunction(() => performance.getEntriesByName('first-contentful-paint').length > 0);
    fcp.push(await page.evaluate(() => performance.getEntriesByName('first-contentful-paint')[0].startTime));
    await ctx.close();
  }
  lines.push({
    impl: 'react',
    metric: 'fcp_counter_page',
    median_ms: round(median(fcp)),
    values_ms: fcp.map(round),
    runs: fcp.length,
    note: 'navigation start to first-contentful-paint, tiny counter page, 5 fresh contexts in one warm browser',
  });

  const pages = [
    ['counter', 'mode=counter&impl=react'],
    ['items_1000', 'mode=rows&impl=react&n=1000'],
  ];
  let exe = '';
  for (const [name, query] of pages) {
    const r = await memoryRun(base, query);
    exe = r.exe;
    lines.push({ impl: 'react', metric: 'js_heap_after_load', page: name, bytes: r.heap, note: 'CDP JSHeapUsedSize, 2 s after app ready' });
    lines.push({
      impl: 'react',
      metric: 'chromium_memory_2s_after_load',
      page: name,
      pss_bytes: r.pss,
      rss_bytes: r.rss,
      processes: r.processes,
      note: 'sum over every Chromium process of the run (browser + descendants), smaps_rollup Pss and Rss',
    });
  }

  const folder = path.dirname(exe);
  const du = spawnSync('du', ['-sb', folder]).stdout.toString().split('\t')[0];
  lines.push({
    impl: 'react',
    metric: 'chromium_folder_size',
    bytes: Number(du),
    path: folder,
    browser: `${browser.version()} from ${exe}`,
    note: 'full chromium build (not headless_shell); size of the folder holding the binary',
  });
  return lines;
}

async function main() {
  const t0 = Date.now();
  fs.mkdirSync(RESULTS, { recursive: true });
  const server = await startServer();
  const base = `http://127.0.0.1:${server.address().port}`;
  const browser = await chromium.launch({ channel: 'chromium', headless: true });
  console.log(`browser: Chromium ${browser.version()} (channel chromium, full build)`);
  try {
    const rows = [];
    for (const impl of IMPLS) {
      for (const sc of SCENARIOS) {
        for (const n of SIZES) {
          rows.push(await runScenario(browser, base, impl, sc, n));
          console.log(`${impl} ${sc} n=${n}: median ${rows[rows.length - 1].median_ms} ms`);
        }
      }
    }
    for (const impl of IMPLS) {
      rows.push(await runScenario(browser, base, impl, 'list_scroll', LIST_N));
      console.log(`${impl} list_scroll: median ${rows[rows.length - 1].median_ms} ms`);
    }
    fs.writeFileSync(path.join(RESULTS, 'react.jsonl'), rows.map((r) => JSON.stringify(r)).join('\n') + '\n');

    const proc = await processMetrics(base, browser);
    fs.writeFileSync(path.join(RESULTS, 'react-process.jsonl'), proc.map((r) => JSON.stringify(r)).join('\n') + '\n');
  } finally {
    await browser.close();
    server.close();
  }
  console.log(`done in ${((Date.now() - t0) / 1000).toFixed(1)} s`);
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
