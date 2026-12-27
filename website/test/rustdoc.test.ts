import assert from 'node:assert/strict';
import { test } from 'node:test';
import { type MarkdownNode, remarkRustdoc } from '../lib/rustdoc.ts';

test('Rust blocks highlight as Rust and lose their hidden lines, other blocks stay', () => {
  const rust = [
    '# use rustyui::prelude::*;',
    '#',
    '#[widget]',
    'fn counter() -> impl View {',
    '    # let hidden = 1;',
    '    text("#")',
    '}',
    '# fn main() {}',
  ].join('\n');
  const tree: MarkdownNode = {
    type: 'root',
    children: [
      { type: 'mdxJsxFlowElement', children: [{ type: 'code', lang: 'rust,no_run', value: rust }] },
      { type: 'code', lang: 'rust,ignore', value: '# hidden\nfn f();' },
      { type: 'code', lang: 'toml', value: '# a comment\n[dependencies]' },
    ],
  };

  remarkRustdoc()(tree);

  assert.deepEqual(tree.children, [
    {
      type: 'mdxJsxFlowElement',
      children: [{ type: 'code', lang: 'rust', value: '#[widget]\nfn counter() -> impl View {\n    text("#")\n}' }],
    },
    { type: 'code', lang: 'rust', value: 'fn f();' },
    { type: 'code', lang: 'toml', value: '# a comment\n[dependencies]' },
  ]);
});
