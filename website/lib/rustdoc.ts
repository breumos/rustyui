/** The part of a Markdown tree that this plugin reads and changes. */
export interface MarkdownNode {
  type: string;
  lang?: string | null;
  value?: string;
  children?: MarkdownNode[];
}

/**
 * Rust blocks are written for rustdoc: `rust,no_run` is Rust, and a line that is `#` or starts with
 * `# ` is compiled but not shown.
 */
export function remarkRustdoc() {
  return (tree: MarkdownNode): void => {
    visit(tree);
  };
}

function visit(node: MarkdownNode): void {
  if (node.type === 'code' && node.lang && isRust(node.lang)) {
    node.lang = 'rust';
    node.value = shownLines(node.value ?? '');
  }
  node.children?.forEach(visit);
}

function isRust(lang: string): boolean {
  const [name] = lang.split(',');
  return name === 'rust' || name === 'rs';
}

function shownLines(code: string): string {
  return code
    .split('\n')
    .filter((line) => {
      const start = line.trimStart();
      return start.trimEnd() !== '#' && !start.startsWith('# ');
    })
    .join('\n')
    .replace(/^\n+|\n+$/g, '');
}
