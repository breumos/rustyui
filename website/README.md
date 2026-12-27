# RustyUI website

The docs site: Next.js, Fumadocs and Tailwind. It needs Node 22.18 or later and pnpm. No environment variables.

```sh
pnpm install
pnpm dev         # http://localhost:3000
pnpm typecheck && pnpm test && pnpm build
pnpm start       # serves the build
```

**Add a page:** write `content/docs/<name>.mdx` with `title` and `description` frontmatter, and add `<name>` to
the `meta.json` of its folder. In Rust blocks, `# ` lines are hidden. `<Shot name="buttons" alt="..." />` shows
`public/images/shots/buttons-{light,dark}.png`, taken at 2x. A missing picture stops the build.

**Deploy:** the Vercel project `rustyui` builds this folder. A push to `main` publishes to
https://rustyui.vercel.app, and a push to another branch makes a preview.
