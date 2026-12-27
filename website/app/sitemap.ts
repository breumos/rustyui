import type { MetadataRoute } from 'next';
import { site } from '@/lib/site';
import { source } from '@/lib/source';

export default function sitemap(): MetadataRoute.Sitemap {
  const paths = ['/', ...source.getPages().map((page) => page.url)];
  return paths.map((path) => ({ url: new URL(path, site.url).href }));
}
