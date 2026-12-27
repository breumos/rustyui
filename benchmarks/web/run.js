// Runs the built site and writes results/web.jsonl and results/web-process.jsonl.
// Usage: node run.js <site> [n...]
const fs = require('fs');
const path = require('path');
const zlib = require('zlib');
const { execFileSync } = require('child_process');
const { serve, launch, newPage } = require('./serve.js');

const results = path.join(__dirname, '..', 'results');

function sizes(site) {
  const lines = [];
  const files = ['pkg/counter_bg.wasm', 'pkg/counter.js'].map((f) => path.join(site, f));
  const record = (metric, contents, note) =>
    lines.push({
      impl: 'rustyui_web',
      metric,
      raw_bytes: contents.reduce((sum, c) => sum + c.length, 0),
      gzip_bytes: contents.reduce((sum, c) => sum + zlib.gzipSync(c, { level: 9 }).length, 0),
      note,
    });
  const [wasm, js] = files.map((f) => fs.readFileSync(f));
  const fonts = 'counter app; the wasm holds Liberation Sans regular and bold';
  record('wasm_size', [wasm], `wasm-bindgen output; ${fonts}`);
  record('js_size', [js], 'wasm-bindgen glue, unminified');
  record('wasm_js_bundle_size', [wasm, js], `${fonts}; gzip level 9 per file`);
  const wasmOpt = process.env.WASM_OPT || 'wasm-opt';
  const small = path.join(site, 'counter_oz.wasm');
  try {
    execFileSync(wasmOpt, ['-Oz', '--all-features', files[0], '-o', small]);
    record('wasm_oz_js_bundle_size', [fs.readFileSync(small), js], `after wasm-opt -Oz; ${fonts}`);
  } catch (error) {
    console.error(`no wasm-opt -Oz: ${String(error.message).split('\n')[0]}`);
  }
  return lines;
}

async function firstFrame(browser, url) {
  const values = [];
  for (let run = 0; run < 5; run++) {
    const page = await newPage(browser);
    await page.goto(`${url}?app=counter`);
    await page.waitForFunction(() => window.firstFrame, null, { timeout: 60000 });
    values.push(Number((await page.evaluate(() => window.firstFrame)).toFixed(3)));
    await page.close();
  }
  return {
    impl: 'rustyui_web',
    metric: 'first_frame_counter_page',
    median_ms: [...values].sort((a, b) => a - b)[2],
    values_ms: values,
    runs: values.length,
    note: 'navigation start to the browser frame after RustyUI drew, localhost, 5 fresh contexts in one browser; WebGL2 on SwiftShader',
  };
}

async function scenarios(browser, url, n) {
  const page = await newPage(browser);
  const lines = [];
  let done;
  const finished = new Promise((resolve, reject) => {
    done = resolve;
    page.on('pageerror', (error) => reject(new Error(`n=${n}: ${error}`)));
  });
  page.on('console', (message) => {
    const text = message.text();
    if (text.startsWith('RESULT ')) {
      const line = JSON.parse(text.slice(7));
      if (process.env.NOTE) line.note += `; ${process.env.NOTE}`;
      lines.push(line);
      console.log(JSON.stringify(line));
    } else if (text === 'DONE') done();
    else if (message.type() === 'error' || text.startsWith('real text')) console.error(text);
  });
  await page.goto(`${url}?app=bench&n=${n}`);
  await page.waitForFunction(() => window.ready, null, { timeout: 60000 });
  await finished;
  await page.close();
  return lines;
}

(async () => {
  const [site, ...ns] = process.argv.slice(2);
  const server = await serve(site);
  const url = `http://127.0.0.1:${server.address().port}/index.html`;
  const browser = await launch();
  try {
    const timed = [];
    for (const n of ns.length ? ns : [100, 1000, 5000]) timed.push(...(await scenarios(browser, url, Number(n))));
    const process_ = [...sizes(site), await firstFrame(browser, url)];
    process_.push({ impl: 'rustyui_web', metric: 'browser', note: `Chromium ${browser.version()}` });
    const write = (name, lines) =>
      fs.writeFileSync(path.join(results, name), lines.map((l) => JSON.stringify(l) + '\n').join(''));
    write('web.jsonl', timed);
    write('web-process.jsonl', process_);
    process_.forEach((l) => console.log(JSON.stringify(l)));
  } finally {
    await browser.close();
    server.close();
  }
})().catch((error) => {
  console.error(error);
  process.exit(1);
});
