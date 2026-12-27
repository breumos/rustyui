import { defineConfig } from 'fumadocs-mdx/config';
import { remarkRustdoc } from './lib/rustdoc.ts';

export default defineConfig({
  mdxOptions: {
    // First, so that highlighting, the copy button and search all see the shown code only.
    remarkPlugins: (plugins) => [remarkRustdoc, ...plugins],
    // Without `blockquote`: it is indexed from the source, hidden lines of its code included.
    // Its paragraphs are still indexed one by one.
    remarkStructureOptions: {
      types: ['heading', 'paragraph', 'table', 'mdxJsxFlowElement'],
      // Index the text inside components, not their tags: `<Shot />` has none.
      filterElement: () => false,
    },
  },
});
