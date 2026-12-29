// The made-up data of the three apps. The same formulas as ../../app/src/data.rs.
export const TODOS = 40;
export const PROJECTS = 40;
export const CARDS = 480;
export const STOCKS = 10000;
export const WATCHED = 60;
export const TILES = 12;
export const TRADES = 100;
export const FIRST_TICK = 1000;
export const CHANNELS = 40;
export const MESSAGES = 200;
export const SECTIONS = 4;
export const PANELS = 4;
export const GROUPS = 5;
export const METRICS = 6;
export const COLUMN_NAMES = ['Backlog', 'Ready', 'In progress', 'Review', 'Testing', 'Done'];

const VERBS = ['Fix', 'Design', 'Write', 'Review', 'Ship'];
const NOUNS = ['login page', 'invoice export', 'search index', 'mobile menu', 'audit log', 'billing flow', 'sync engine'];
const TAGS = ['bug', 'new', 'api', 'ux', 'docs', 'ops'];
const WORDS = 'the release is ready after one more review of our new layout code and some tests'.split(' ');
const PEOPLE = ['Ada', 'Max', 'Lin', 'Ian', 'Eve'];

export const range = (n) => Array.from({ length: n }, (_, i) => i);
export const title = (id) => `${VERBS[id % 5]} the ${NOUNS[id % 7]} ${id}`;
export const description = (id) => `Reported by ${(id % 90) + 3} customers. See the notes of sprint ${id % 30} first.`;
export const due = (id) => `Due in ${(id % 14) + 1} days`;
export const tag = (id, n) => TAGS[(id + n * 2) % 6];
export const person = (id) => PEOPLE[id % 5];
export const points = (id) => `${(id % 8) + 1} pts`;
export const matches = (id) => id % 4 === 0;
const cents = (id, tick) => ((id * 7919 + tick * ((id % 13) + 1) * 37) % 100000) + 100;
export const price = (id, tick) => cents(id, tick) / 100;
export const change = (id, tick) => ((id * 31 + tick * 17) % 1000) / 100 - 5;
export const volume = (id) => (id * 6151) % 99991;
export const symbol = (id) => `S${String(id).padStart(5, '0')}`;

export function cells(id, tick) {
  const p = price(id, tick);
  return [
    p.toFixed(2),
    (p - 0.02).toFixed(2),
    (p + 0.02).toFixed(2),
    String(volume(id)),
    (p * 1.03).toFixed(2),
    (p * 0.97).toFixed(2),
    (p * 0.99).toFixed(2),
    `${(p * 1.7).toFixed(1)} B`,
  ];
}

export function trade(n) {
  const id = (n * 37) % STOCKS;
  return `#${n} ${n % 2 === 0 ? 'BUY' : 'SELL'} ${symbol(id)} ${(n % 90) * 10 + 10} @ ${price(id, n).toFixed(2)}`;
}

export function sorted(ids, byPrice, tick) {
  const value = byPrice ? (id) => cents(id, tick) : volume;
  return [...ids].sort((a, b) => value(b) - value(a) || b - a);
}

export const words = (id) => 12 + ((id * 13) % 60);
export const body = (id, count) => range(count).map((n) => WORDS[(id * 3 + n * 7 + Math.floor(n / 16)) % 16]).join(' ');
export const metric = (id, changes) => `${((id * 37 + changes * 11) % 900) + 10} ms`;
export const sidebar = (steps) => 200 + (steps % 60) * 2;
