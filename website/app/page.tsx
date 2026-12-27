import { ServerCodeBlock } from 'fumadocs-ui/components/codeblock.rsc';
import { HomeLayout } from 'fumadocs-ui/layouts/home';
import Image from 'next/image';
import Link from 'next/link';
import type { ReactNode } from 'react';
import { layoutOptions } from '@/components/layout-options';
import plannerDark from '@/public/images/planner-dark.png';
import plannerLight from '@/public/images/planner-light.png';
import { atoms, counter, reactLike } from '@/lib/examples';
import { site } from '@/lib/site';

const plannerAlt =
  'A week planner built with RustyUI: projects on the left, five days above the tasks of Tuesday in the middle, the open task on the right.';

const button = 'rounded-md px-4 py-2 text-sm font-semibold transition-colors';

export default function Home() {
  return (
    <HomeLayout {...layoutOptions} links={[{ text: 'Docs', url: '/docs', active: 'nested-url' }]}>
      <div className="mx-auto w-full max-w-7xl px-4 pb-16 sm:px-6">
        <section className="py-12 sm:py-16">
          <p className="font-mono text-sm text-fd-muted-foreground">{site.version}</p>
          <h1 className="mt-3 text-5xl font-semibold sm:text-6xl">{site.name}</h1>
          <p className="mt-4 max-w-xl text-lg text-fd-muted-foreground sm:text-xl">{site.description}</p>
          <div className="mt-8 flex flex-wrap gap-3">
            <Link href="/docs" className={`${button} bg-fd-primary text-fd-primary-foreground hover:bg-fd-primary/90`}>
              Get started
            </Link>
            <a href={site.github} className={`${button} border hover:bg-fd-accent`}>
              GitHub
            </a>
          </div>
        </section>

        <section aria-label="Example" className="grid items-start gap-6 xl:grid-cols-[35rem_minmax(0,1fr)]">
          <div className="min-w-0 [&>div>figure]:my-0">
            <Code title="src/main.rs: a counter" code={counter} />
          </div>
          <figure className="min-w-0">
            {/* Unoptimised: the lossless original is sharper than a re-encoded copy, mostly its text. */}
            <Image src={plannerLight} alt={plannerAlt} unoptimized className="h-auto w-full rounded-md border dark:hidden" />
            <Image
              src={plannerDark}
              alt={plannerAlt}
              unoptimized
              className="hidden h-auto w-full rounded-md border dark:block"
            />
            <figcaption className="mt-3 text-sm text-fd-muted-foreground">
              A larger example from the repository: <code className="font-mono">cargo run --example planner</code>
            </figcaption>
          </figure>
        </section>

        <div className="mt-16">
          <Feature title="Written like React components">
            <p>
              A widget is a function. It keeps state with <Mono>use_state</Mono> and runs effects with{' '}
              <Mono>use_effect</Mono>. Props are its arguments.
            </p>
            <Code code={reactLike} />
          </Feature>
          <Feature title="State and Atom without a provider">
            <p>
              Pass a <Mono>State</Mono> to a child, or declare an <Mono>atom</Mono> for the whole app. There is no
              provider and no context. A widget that reads a value draws again when it changes.
            </p>
            <Code code={atoms} />
          </Feature>
          <Feature title="Accessible widgets">
            <p>
              Buttons, inputs, dialogs, tabs and long lists are ready to use. A widget that a user can operate takes a
              name for screen readers (on a list or a scroll area you add it with <Mono>.label()</Mono>), and works with
              the keyboard. Tests check the accessibility tree that GPUI
              produces. Real screen readers are not tested yet.
            </p>
          </Feature>
          <Feature title="One codebase for Linux, macOS and Windows">
            <p>
              Your app code does not need GPUI, which draws the window, unless you use <Mono>raw</Mono>. So far it is tested on Linux only. CI compiles
              and tests it on macOS and Windows, but nobody has opened a window there yet.
            </p>
          </Feature>
        </div>

        <aside className="mt-4 rounded-md border border-l-4 border-l-fd-primary p-5">
          <h2 className="font-semibold">This is an alpha</h2>
          <p className="mt-2 text-fd-muted-foreground">
            Names and behavior can change, and it is not on crates.io. Not in the alpha: slider, date picker, table,
            menu, grid, combobox, navigation, animation, web, and mobile.
          </p>
          <Link href="/docs/limits" className="mt-3 inline-block text-sm font-semibold text-fd-primary underline">
            Status and known limits
          </Link>
        </aside>
      </div>
      <footer className="mt-auto border-t py-6 text-center text-sm text-fd-muted-foreground">
        <a href={`${site.github}/blob/main/LICENSE`} className="underline">
          MIT license
        </a>
      </footer>
    </HomeLayout>
  );
}

function Code({ code, title }: { code: string; title?: string }) {
  return (
    <div className="min-w-0 text-fd-foreground">
      <ServerCodeBlock code={code} lang="rust" codeblock={{ title }} />
    </div>
  );
}

function Feature({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="grid gap-x-10 gap-y-3 border-t py-8 lg:grid-cols-[minmax(0,5fr)_minmax(0,7fr)]">
      <h2 className="text-xl font-semibold">{title}</h2>
      <div className="min-w-0 text-fd-muted-foreground [&>div]:mt-4">{children}</div>
    </section>
  );
}

function Mono({ children }: { children: ReactNode }) {
  return <code className="font-mono text-[0.9em] text-fd-foreground">{children}</code>;
}
