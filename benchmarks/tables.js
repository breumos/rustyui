// Prints the results as Markdown tables. Usage: node tables.js results
const fs = require('fs');
const path = require('path');

const read = (name) => fs.readFileSync(path.join(process.argv[2], name), 'utf8').trim().split('\n').map(JSON.parse);
const times = read('times.jsonl');
const process_ = read('process.jsonl');
const ms = (x) => (x >= 10 ? x.toFixed(1) : x.toFixed(2));
const table = (head, rows) => console.log([head, head.map(() => '---'), ...rows].map((r) => `| ${r.join(' | ')} |`).join('\n'), '\n');
const actions = [...new Set(times.map((l) => `${l.case}|${l.action}`))];
const cells = (key, columns, show) => columns.map(([impl, platform]) => {
  const line = times.find((l) => `${l.case}|${l.action}` === key && l.impl === impl && l.platform === platform);
  return show(line);
});

const WEB = [['gpui', 'web'], ['gpui_cached', 'web'], ['rustyui', 'web'], ['react', 'web']];
const DESKTOP = [['gpui', 'desktop'], ['gpui_cached', 'desktop'], ['rustyui', 'desktop']];
const named = (key) => key.split('|');
console.log('Milliseconds, the median of the rounds. In brackets the lowest and highest round.\n');
const spread = (l) => `${ms(l.median_ms)} (${ms(l.lowest_round_ms)}-${ms(l.highest_round_ms)})`;
table(['App', 'Action', 'GPUI web', 'GPUI cached web', 'RustyUI web', 'React'], actions.map((k) => [...named(k), ...cells(k, WEB, spread)]));
table(['App', 'Action', 'GPUI desktop', 'GPUI cached desktop', 'RustyUI desktop'], actions.map((k) => [...named(k), ...cells(k, DESKTOP, spread)]));
console.log('95th percentile, milliseconds.\n');
table(['App', 'Action', 'GPUI web', 'GPUI cached web', 'RustyUI web', 'React', 'GPUI desktop', 'GPUI cached desktop', 'RustyUI desktop'],
  actions.map((k) => [...named(k), ...cells(k, [...WEB, ...DESKTOP], (l) => ms(l.p95_ms))]));

console.log('How many times slower than another. Below 1 is faster.\n');
const ratio = (key, a, b) => {
  const [x, y] = cells(key, [a, b], (l) => l.median_ms);
  return (x / y).toFixed(2);
};
const PAIRS = {
  'RustyUI / GPUI, desktop': [DESKTOP[2], DESKTOP[0]],
  'RustyUI / GPUI, web': [WEB[2], WEB[0]],
  'GPUI web / React': [WEB[0], WEB[3]],
  'GPUI cached web / React': [WEB[1], WEB[3]],
  'RustyUI web / React': [WEB[2], WEB[3]],
  'RustyUI desktop / React': [DESKTOP[2], WEB[3]],
  'GPUI web / desktop': [WEB[0], DESKTOP[0]],
  'RustyUI web / desktop': [WEB[2], DESKTOP[2]],
};
const geomean = (xs) => Math.exp(xs.reduce((a, x) => a + Math.log(x), 0) / xs.length).toFixed(2);
table(['App', 'Action', ...Object.keys(PAIRS)], [
  ...actions.map((k) => [...named(k), ...Object.values(PAIRS).map(([a, b]) => ratio(k, a, b))]),
  ['**All**', 'geometric mean', ...Object.values(PAIRS).map(([a, b]) => geomean(actions.map((k) => ratio(k, a, b))))],
]);

const PROCESS = [['gpui', 'desktop'], ['rustyui', 'desktop'], ['gpui', 'web'], ['rustyui', 'web'], ['react', 'web']];
const find = (metric, name) => PROCESS.map(([impl, platform]) =>
  process_.find((l) => l.metric === metric && l.impl === impl && l.platform === platform && l.case === name));
table(['', 'GPUI desktop', 'RustyUI desktop', 'GPUI web', 'RustyUI web', 'React'], [
  ['Size, MB', ...find('size').map((l) => (l.kb / 1000).toFixed(2))],
  ['Size with gzip, MB', ...find('size').map((l) => (l.gzip_kb / 1000).toFixed(2))],
  ...['todo', 'board', 'trading', 'chat', 'dashboard'].flatMap((name) => [
    [`First frame of ${name}, ms`, ...find('first_frame', name).map((l) => l.median_ms)],
    [`Memory of ${name}, MB`, ...find('memory', name).map((l) => l.pss_mb)],
  ]),
]);
console.log(`An empty page in the same browser: ${process_.find((l) => l.impl === 'empty page').pss_mb} MB.`);
