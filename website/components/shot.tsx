import Image from 'next/image';
import { readShot } from '@/lib/shot';

/** A screenshot of the widgets, light or dark after the theme of the site. */
export function Shot({ name, alt }: { name: string; alt: string }) {
  const light = readShot(name, 'light');
  const dark = readShot(name, 'dark');
  return (
    <figure className="shot not-prose">
      {/* Unoptimised: the shots are small, and a re-encoded copy makes their text soft. */}
      <Image {...light} alt={alt} unoptimized className="dark:hidden" />
      <Image {...dark} alt={alt} unoptimized className="hidden dark:block" />
    </figure>
  );
}
