import type { BaseLayoutProps } from 'fumadocs-ui/layouts/shared';
import { site } from '@/lib/site';
import { Logo } from './logo';

export const layoutOptions: BaseLayoutProps = {
  nav: { title: <Logo /> },
  githubUrl: site.github,
};
