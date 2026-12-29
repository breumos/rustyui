// The three apps in React, as in production: a store with selectors, memo on repeated parts, a virtual table.
// Query: case=todo|board|trading, mode=run|idle.
import { memo, useRef } from 'react';
import { createRoot } from 'react-dom/client';
import { create } from 'zustand';
import { useVirtualizer } from '@tanstack/react-virtual';
import * as d from './data.js';
import { install } from './bench.js';

const query = new URLSearchParams(location.search);
const CASE = query.get('case');
const useStore = create(() => ({
  shown: query.get('mode') !== 'run',
  todos: d.range(d.TODOS).map((id) => ({ id, done: id % 3 === 0 })),
  onlyOpen: false,
  board: d.COLUMN_NAMES.map((_, at) => d.range(d.CARDS).filter((id) => id % 6 === at).map((id) => ({ id, edits: 0 }))),
  onlyMatches: false,
  tick: d.FIRST_TICK,
  order: d.range(d.STOCKS),
  byPrice: false,
}));
const set = useStore.setState;

const Button = ({ children, onClick, name }) => (
  <button className="button" onClick={onClick} data-name={name}>{children}</button>
);

// Todo

const toggle = (id) => set((s) => ({ todos: s.todos.map((t) => (t.id === id ? { ...t, done: !t.done } : t)) }));
const remove = (id) => set((s) => ({ todos: s.todos.filter((t) => t.id !== id) }));

function TodoApp() {
  const todos = useStore((s) => s.todos);
  const onlyOpen = useStore((s) => s.onlyOpen);
  const left = todos.filter((t) => !t.done).length;
  const shown = onlyOpen ? todos.filter((t) => !t.done) : todos;
  return (
    <div className="screen">
      <div className="bar"><b>Todos</b><span className="muted">{left} left</span></div>
      <div className="bar low">
        <Button onClick={() => set({ onlyOpen: false })}>All</Button>
        <Button onClick={() => set({ onlyOpen: true })}>Open</Button>
        <Button onClick={() => set((s) => ({ todos: s.todos.filter((t) => !t.done) }))}>Clear done</Button>
      </div>
      <div className="area grow">{shown.map((todo) => <TodoRow key={todo.id} todo={todo} />)}</div>
    </div>
  );
}

const TodoRow = memo(function TodoRow({ todo: { id, done } }) {
  return (
    <div className="todo" data-item={id}>
      <Button name="toggle" onClick={() => toggle(id)}>{done ? 'Done' : 'Open'}</Button>
      <span className={done ? 'grow cut done' : 'grow cut'}>{d.title(id)}</span>
      <span className="muted">{d.due(id)}</span>
      <Button onClick={() => remove(id)}>Delete</Button>
    </div>
  );
});

// Board

const edit = (id) =>
  set((s) => ({
    board: s.board.map((column) =>
      column.some((c) => c.id === id) ? column.map((c) => (c.id === id ? { ...c, edits: c.edits + 1 } : c)) : column,
    ),
  }));

// Moves a card to the top of the next column, or from the second back to the first.
const moveOn = (id) =>
  set((s) => {
    const at = s.board.findIndex((column) => column.some((c) => c.id === id));
    const to = at === 1 ? 0 : at + 1;
    const card = s.board[at].find((c) => c.id === id);
    const board = [...s.board];
    board[at] = board[at].filter((c) => c.id !== id);
    board[to] = [card, ...board[to]];
    return { board };
  });

const CardCount = () => {
  const count = useStore((s) => s.board.flat().filter((c) => !s.onlyMatches || d.matches(c.id)).length);
  return <span className="muted">{count} cards</span>;
};

function Board() {
  return (
    <div className="screen">
      <div className="bar line">
        <b>Sprint board</b>
        <CardCount />
        {['Filter', 'Group', 'Sort', 'Share', 'Export', 'New card'].map((it) => <Button key={it}>{it}</Button>)}
      </div>
      <div className="body">
        <div className="area projects">
          {d.range(d.PROJECTS).map((id) => (
            <div className="project" key={id}><span className="grow">Project {id}</span><span className="muted">{(id * 7) % 50}</span></div>
          ))}
        </div>
        <div className="columns">{d.COLUMN_NAMES.map((name, at) => <Column key={name} name={name} at={at} />)}</div>
      </div>
    </div>
  );
}

const Column = memo(function Column({ name, at }) {
  const all = useStore((s) => s.board[at]);
  const onlyMatches = useStore((s) => s.onlyMatches);
  const cards = onlyMatches ? all.filter((c) => d.matches(c.id)) : all;
  return (
    <div className="column">
      <div className="head"><b className="grow">{name}</b><span className="muted">{cards.length}</span></div>
      <div className="area grow cards" data-column={at}>{cards.map((card) => <Card key={card.id} card={card} />)}</div>
    </div>
  );
});

const Card = memo(function Card({ card: { id, edits } }) {
  return (
    <div className="card" data-item={id}>
      <b className="cut">{d.title(id)} v{edits}</b>
      <span className="muted cut">{d.description(id)}</span>
      <div className="tags">{[0, 1, 2].map((n) => <span className="tag" key={n}>{d.tag(id, n)}</span>)}</div>
      <div className="foot">
        <span className="grow">{d.person(id)}</span>
        <span className="muted">{d.points(id)}</span>
        <Button name="edit" onClick={() => edit(id)}>Edit</Button>
        <Button name="move" onClick={() => moveOn(id)}>Move</Button>
      </div>
    </div>
  );
});

// Trading

const Change = ({ id, tick, className = '' }) => {
  const change = d.change(id, tick);
  return <span className={`${change < 0 ? 'red' : 'green'} ${className}`}>{change.toFixed(2)}%</span>;
};

function Trading() {
  return (
    <div className="screen">
      <div className="bar line">
        <b>Markets</b>
        <TickText />
        {['1D', '1W', '1M', '1Y', 'Alerts', 'Export'].map((it) => <Button key={it}>{it}</Button>)}
      </div>
      <div className="tiles">{d.range(d.TILES).map((id) => <Tile key={id} id={id} />)}</div>
      <div className="body">
        <div className="area watchlist">{d.range(d.WATCHED).map((id) => <Watched key={id} id={id} />)}</div>
        <Quotes />
        <Trades />
      </div>
    </div>
  );
}

const TickText = () => <span className="muted" data-tick>Tick {useStore((s) => s.tick)}</span>;

const Tile = memo(function Tile({ id }) {
  const tick = useStore((s) => s.tick);
  return (
    <div className="tile">
      <span className="muted">{d.symbol(id)}</span>
      <b>{d.price(id, tick).toFixed(2)}</b>
      <Change id={id} tick={tick} />
    </div>
  );
});

const Watched = memo(function Watched({ id }) {
  const tick = useStore((s) => s.tick);
  return (
    <div className="watched">
      <span className="grow">{d.symbol(id)}</span>
      <span>{d.price(id, tick).toFixed(2)}</span>
      <Change id={id} tick={tick} />
    </div>
  );
});

function Trades() {
  const tick = useStore((s) => s.tick);
  return <div className="area trades">{d.range(d.TRADES).map((n) => <Trade key={tick - n} n={tick - n} />)}</div>;
}

const Trade = memo(({ n }) => <div className="trade"><span className="cut">{d.trade(n)}</span></div>);

function Quotes() {
  const order = useStore((s) => s.order);
  const area = useRef(null);
  const rows = useVirtualizer({
    count: order.length,
    getScrollElement: () => area.current,
    estimateSize: () => 28,
    overscan: 5,
  });
  return (
    <div className="quotes">
      <div className="names">
        {['Symbol', 'Change', 'Price', 'Bid', 'Ask', 'Volume', 'High', 'Low', 'Open', 'Cap'].map((it) => <b key={it}>{it}</b>)}
      </div>
      <div className="area grow" ref={area} data-table>
        <div style={{ height: rows.getTotalSize(), position: 'relative' }}>
          {rows.getVirtualItems().map((row) => (
            <div key={order[row.index]} className="place" style={{ transform: `translateY(${row.start}px)` }}>
              <Quote id={order[row.index]} />
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}

const Quote = memo(function Quote({ id }) {
  const tick = useStore((s) => s.tick);
  return (
    <div className="quote" data-item={id}>
      <span>{d.symbol(id)}</span>
      <Change id={id} tick={tick} />
      {d.cells(id, tick).map((cell, at) => <span key={at}>{cell}</span>)}
    </div>
  );
});

const SCREENS = { todo: TodoApp, board: Board, trading: Trading };

function Root() {
  const Screen = SCREENS[CASE];
  return useStore((s) => s.shown) ? <Screen /> : null;
}

createRoot(document.getElementById('root')).render(<Root />);
install(CASE, useStore, {
  sort: () => set((s) => ({ byPrice: !s.byPrice, order: d.sorted(s.order, !s.byPrice, s.tick) })),
  unsort: () => set({ order: d.range(d.STOCKS) }),
  addOrRemove: () => (useStore.getState().todos.length === d.TODOS
    ? set((s) => ({ todos: [{ id: d.TODOS, done: false }, ...s.todos] }))
    : remove(d.TODOS)),
  toggle: () => toggle(5),
  edit: () => edit(6),
  move: () => moveOn(6),
});
