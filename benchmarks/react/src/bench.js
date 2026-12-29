// The actions, for ../../run.js. The same as Action in ../../app/src/shared.rs.
import { flushSync } from 'react-dom';

const frames = (n) =>
  new Promise((resolve) => {
    const go = (i) => (i === 0 ? resolve() : requestAnimationFrame(() => go(i - 1)));
    go(n);
  });
const text = (selector) => document.querySelector(selector)?.textContent;
const items = () => document.querySelectorAll('[data-item]').length;

export function install(app, store, acts) {
  const set = store.setState;
  const show = (shown) => set({ shown });
  const table = () => document.querySelector('[data-table]');
  const page = () => document.querySelector('[data-page]');
  // The change, and what it must change on screen.
  const ACTIONS = {
    open: [() => show(true), items],
    'toggle one': [acts.toggle, () => text('[data-item="5"] button')],
    'add or delete one': [acts.addOrRemove, items],
    'switch filter': [() => set((s) => ({ onlyOpen: !s.onlyOpen })), items],
    'edit one card': [acts.edit, () => text('[data-item="6"] b')],
    'move one card': [acts.move, () => document.querySelector('[data-item="6"]').closest('[data-column]').dataset.column],
    'filter cards': [() => set((s) => ({ onlyMatches: !s.onlyMatches })), items],
    // Hovering is done by the browser itself, see reactHover in ../../run.js.
    'drag divider': [() => set((s) => ({ divider: s.divider + 1 })), () => document.querySelector('.projects').offsetWidth],
    'type a letter': [() => document.execCommand('insertText', false, 'a'), () => text('[data-draft]')],
    'stream words': [acts.stream, () => text('[data-item="0"] p')],
    'scroll long page': [() => { page().scrollTop += 100; }, () => page().scrollTop],
    'change one deep value': [acts.metric, () => text('[data-item="7"] b')],
    'progress bar frame': [() => set((s) => ({ progress: (s.progress + 1) % 200 })), () => document.querySelector('[data-progress]').offsetWidth],
    'switch theme': [() => set((s) => ({ dark: !s.dark })), () => getComputedStyle(document.querySelector('.group')).backgroundColor],
    'live price tick': [() => set((s) => ({ tick: s.tick + 1 })), () => text('[data-tick]')],
    'sort 10,000 rows': [acts.sort, () => text('[data-item]')],
    'scroll table': [
      () => {
        table().scrollTop += 280;
        handled = table().scrollTop;
        table().dispatchEvent(new Event('scroll'));
      },
      () => table().scrollTop + text('[data-item]'),
    ],
  };

  // The browser fires its own scroll event a frame later. The sample has handled that position by
  // then, so keep it from the table.
  let handled = null;
  window.addEventListener('scroll', (e) => {
    if (e.isTrusted && e.target.scrollTop === handled) e.stopImmediatePropagation();
  }, true);

  // One sample: the change and layout are timed here, painting from the trace between the marks.
  window.step = async (name, k) => {
    const [change, value] = ACTIONS[name];
    if (name === 'open') flushSync(() => show(false));
    if (name === 'scroll table' && k === 0) flushSync(acts.unsort);
    if (name === 'type a letter' && k === 0) document.querySelector('input').focus();
    await frames(2);
    const old = value();
    performance.mark(`s:${k}`);
    const start = performance.now();
    flushSync(change);
    void document.body.offsetHeight;
    const ms = performance.now() - start;
    if (value() === old) throw new Error(`${name}: nothing changed, still ${old}`);
    await frames(2);
    performance.mark(`e:${k}`);
    return { ms, items: items() };
  };
}
