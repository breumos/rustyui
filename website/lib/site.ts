const productionHost = process.env.VERCEL_PROJECT_PRODUCTION_URL;

export const site = {
  name: 'RustyUI',
  version: '0.1.0-alpha.3',
  description: 'Desktop apps in Rust, with a widget API that feels familiar after React.',
  url: productionHost ? `https://${productionHost}` : 'http://localhost:3000',
  github: 'https://github.com/breumos/rustyui',
} as const;

export function editUrl(pagePath: string): string {
  return `${site.github}/blob/main/website/content/docs/${pagePath}`;
}
