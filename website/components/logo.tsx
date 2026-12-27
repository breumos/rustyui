import { site } from '@/lib/site';

export function Logo() {
  return (
    <span className="flex items-center gap-2 font-semibold tracking-tight">
      <svg viewBox="0 0 32 32" className="size-5" aria-hidden="true">
        <rect width="32" height="32" rx="7" className="fill-fd-primary" />
        <path
          d="M11 24V8h6.5a5 5 0 0 1 0 10H11m7 0 4 6"
          fill="none"
          strokeWidth="3"
          className="stroke-fd-primary-foreground"
        />
      </svg>
      {site.name}
    </span>
  );
}
