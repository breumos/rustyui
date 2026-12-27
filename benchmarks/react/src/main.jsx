// React side of the RustyUI benchmark (see benchmarks/PLAN.md).
// Query params: impl=react|react_memo, mode=rows|list|counter, n=<initial items>, count=<virtual list size>.
import { memo, useEffect, useRef, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { flushSync } from 'react-dom';
import { create } from 'zustand';
import { useVirtualizer } from '@tanstack/react-virtual';

const params = new URLSearchParams(window.location.search);
const IMPL = params.get('impl') === 'react_memo' ? 'react_memo' : 'react';
const MODE = params.get('mode') || (params.get('scenario') === 'list_scroll' ? 'list' : 'rows');
const N0 = Number(params.get('n') || 0);
const COUNT = Number(params.get('count') || N0);
const ROW = 40;

const range = (n) => Array.from({ length: n }, (_, i) => i);

// App-wide state: the header counter (root state), one app-wide value shown in every item, and the keyed item list.
const useAppStore = create(() => ({ header: 0, shared: 0, ids: MODE === 'rows' ? range(N0) : [] }));

// Each item owns a local count and also shows the app-wide value.
function ItemView({ index }) {
  const [count, setCount] = useState(0);
  const shared = useAppStore((s) => s.shared);
  return (
    <div className="row" data-row={index}>
      <span>Item {index}</span>
      <span data-count={index}>{count + shared}</span>
      <button className="btn" data-add={index} onClick={() => setCount((c) => c + 1)}>Add</button>
    </div>
  );
}
const MemoItem = memo(ItemView);
const Item = IMPL === 'react_memo' ? MemoItem : ItemView;

function VirtualList({ count }) {
  const parentRef = useRef(null);
  const virtualizer = useVirtualizer({
    count,
    getScrollElement: () => parentRef.current,
    estimateSize: () => ROW,
    overscan: 5,
  });
  return (
    <div className="scroll" ref={parentRef} data-scroll>
      <div style={{ height: `${virtualizer.getTotalSize()}px`, position: 'relative' }}>
        {virtualizer.getVirtualItems().map((vi) => (
          <div
            key={vi.key}
            style={{ position: 'absolute', top: 0, left: 0, width: '100%', transform: `translateY(${vi.start}px)` }}
          >
            <Item index={vi.index} />
          </div>
        ))}
      </div>
    </div>
  );
}

function App() {
  const header = useAppStore((s) => s.header);
  const ids = useAppStore((s) => s.ids);
  useEffect(() => {
    window.__appReady = true;
  }, []);
  return (
    <div className="app">
      <div className="header">Header {header}</div>
      {MODE === 'list' ? (
        <VirtualList count={COUNT} />
      ) : (
        <div className="scroll" data-scroll>
          {ids.map((id) => (
            <Item key={id} index={id} />
          ))}
        </div>
      )}
    </div>
  );
}

function Counter() {
  const [c, setC] = useState(0);
  useEffect(() => {
    window.__appReady = true;
  }, []);
  return (
    <div className="app">
      <div className="header">Counter {c}</div>
      <button className="btn" onClick={() => setC(c + 1)}>Increment</button>
    </div>
  );
}

createRoot(document.getElementById('root')).render(MODE === 'counter' ? <Counter /> : <App />);

// ---- benchmark hooks, driven by bench.cjs ----
const textOf = (sel) => {
  const el = document.querySelector(sel);
  return el ? el.textContent : null;
};
const rowsNow = () => document.querySelectorAll('[data-row]').length;
const frames = (n) =>
  new Promise((resolve) => {
    const go = (i) => (i === 0 ? resolve() : requestAnimationFrame(() => go(i - 1)));
    go(n);
  });

// True when the element overlaps the visible part of the scroll area.
const onScreen = (sel) => {
  const el = document.querySelector(sel);
  if (!el) return false;
  const box = document.querySelector('[data-scroll]').getBoundingClientRect();
  const r = el.getBoundingClientRect();
  return r.bottom > box.top && r.top < box.bottom;
};

function verify(sc, n, mid, pre) {
  const pass = { ok: true, detail: '' };
  const fail = (want, got) => ({ ok: false, detail: `expected ${JSON.stringify(want)}, got ${JSON.stringify(got)}` });
  const rows = rowsNow();
  switch (sc) {
    case 'mount': {
      if (rows !== n) return fail(n, rows);
      const last = textOf(`[data-row="${n - 1}"] > span`);
      return last === `Item ${n - 1}` ? pass : fail(`Item ${n - 1}`, last);
    }
    case 'update_one': {
      const want = Number(pre.midText) + 1;
      const got = Number(textOf(`[data-count="${mid}"]`));
      if (got !== want) return fail(want, got);
      return onScreen(`[data-count="${mid}"]`) ? pass : fail('on screen', 'off screen');
    }
    case 'update_header': {
      const want = `Header ${pre.header + 1}`;
      const got = textOf('.header');
      if (got !== want) return fail(want, got);
      return rows === n ? pass : fail(n, rows);
    }
    case 'update_all': {
      const got = [...document.querySelectorAll('[data-count]')].map((e) => Number(e.textContent));
      const want = pre.counts.map((x) => x + 1);
      if (got.length !== want.length) return fail(want.length, got.length);
      const bad = got.findIndex((x, i) => x !== want[i]);
      return bad < 0 ? pass : fail(want[bad], got[bad]);
    }
    case 'remove_insert': {
      const present = !!document.querySelector(`[data-row="${mid}"]`);
      const wantRows = pre.midPresent ? n - 1 : n;
      if (present === pre.midPresent) return fail(`item ${mid} present=${!pre.midPresent}`, `present=${present}`);
      if (rows !== wantRows) return fail(wantRows, rows);
      return !present || onScreen(`[data-row="${mid}"]`) ? pass : fail('on screen', 'off screen');
    }
    case 'list_scroll': {
      const el = document.querySelector('[data-scroll]');
      const want = pre.scrollTop + 400;
      if (el.scrollTop !== want) return fail(want, el.scrollTop);
      const bottom = Math.floor(el.scrollTop / ROW) + 18; // 760 px visible = 19 rows
      const got = textOf(`[data-row="${bottom}"] > span`);
      return got === `Item ${bottom}` ? pass : fail(`Item ${bottom}`, got);
    }
    default:
      throw new Error(`unknown scenario ${sc}`);
  }
}

// One sample: untimed pre-state, timed state set + forced layout, untimed check, then two frames so the
// sample's frame is painted inside the trace window bounded by the bs:s:<k> and bs:e:<k> marks.
async function step(sc, n, k) {
  const mid = Math.floor(n / 2);
  if (sc === 'mount') {
    flushSync(() => useAppStore.setState({ ids: [] }));
    await frames(2);
  }
  // Untimed: put the row this sample touches on screen and let that paint settle, so the timed change is visible.
  // remove_insert's insert half has no row N/2 yet, so it anchors on row N/2-1.
  if (sc === 'update_one' || sc === 'remove_insert') {
    const anchor = document.querySelector(`[data-row="${document.querySelector(`[data-row="${mid}"]`) ? mid : mid - 1}"]`);
    anchor.scrollIntoView({ block: 'center' });
    await frames(2);
  }
  const st = useAppStore.getState();
  const pre = {
    header: st.header,
    ids: st.ids,
    midPresent: !!document.querySelector(`[data-row="${mid}"]`),
    midText: textOf(`[data-count="${mid}"]`),
    counts: sc === 'update_all' ? [...document.querySelectorAll('[data-count]')].map((e) => Number(e.textContent)) : null,
    scrollTop: document.querySelector('[data-scroll]') ? document.querySelector('[data-scroll]').scrollTop : 0,
  };
  let act;
  switch (sc) {
    case 'mount':
      act = () => flushSync(() => useAppStore.setState({ ids: range(n) }));
      break;
    case 'update_one':
      act = () => {
        const b = document.querySelector(`[data-add="${mid}"]`);
        flushSync(() => b.click());
      };
      break;
    case 'update_header':
      act = () => flushSync(() => useAppStore.setState({ header: pre.header + 1 }));
      break;
    case 'update_all':
      act = () => flushSync(() => useAppStore.setState({ shared: useAppStore.getState().shared + 1 }));
      break;
    case 'remove_insert':
      act = () =>
        flushSync(() =>
          useAppStore.setState({ ids: pre.midPresent ? pre.ids.filter((x) => x !== mid) : range(n) }),
        );
      break;
    case 'list_scroll':
      act = () => {
        const el = document.querySelector('[data-scroll]');
        el.scrollTop += 400;
        handledScrollTop = el.scrollTop;
        flushSync(() => el.dispatchEvent(new Event('scroll')));
      };
      break;
    default:
      throw new Error(`unknown scenario ${sc}`);
  }
  performance.mark(`bs:s:${k}`);
  const t0 = performance.now();
  act();
  void document.getElementById('root').offsetHeight;
  const ms = performance.now() - t0;
  const v = verify(sc, n, mid, pre);
  await frames(2);
  performance.mark(`bs:e:${k}`);
  return { ms, ok: v.ok, detail: v.detail };
}

// list_scroll: the browser also fires a real scroll event for our scrollTop write, one frame later, inside the
// sample's window. The sample already handled that position through the synthetic event, so drop the browser's copy
// before the virtualizer sees it. Synthetic events (isTrusted false) always pass.
let handledScrollTop = null;
window.addEventListener(
  'scroll',
  (e) => {
    if (e.isTrusted && handledScrollTop !== null && e.target.scrollTop === handledScrollTop) e.stopImmediatePropagation();
  },
  true,
);

window.__bench = { step };
