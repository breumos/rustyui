import { HomeLayout } from 'fumadocs-ui/layouts/home';
import type { Metadata } from 'next';
import Link from 'next/link';
import { layoutOptions } from '@/components/layout-options';

export const metadata: Metadata = { title: 'Page not found' };

const places = [
  { href: '/docs', text: 'Introduction' },
  { href: '/docs/installation', text: 'Installation' },
  { href: '/docs/widgets', text: 'All widgets' },
  { href: '/', text: 'Home page' },
];

export default function NotFound() {
  return (
    <HomeLayout {...layoutOptions}>
      <div className="mx-auto w-full max-w-xl px-4 py-20">
        <p className="font-mono text-sm text-fd-muted-foreground">404</p>
        <h1 className="mt-2 text-3xl font-semibold">Page not found</h1>
        <p className="mt-3 text-fd-muted-foreground">
          Nothing is at this address. Search with Ctrl K (⌘ K on a Mac), or start at one of these pages.
        </p>
        <ul className="mt-6 space-y-2">
          {places.map((place) => (
            <li key={place.href}>
              <Link href={place.href} className="text-fd-primary underline">
                {place.text}
              </Link>
            </li>
          ))}
        </ul>
      </div>
    </HomeLayout>
  );
}
