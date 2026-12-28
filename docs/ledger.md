# Scico rules ledger

Every rule, preference, constraint and decision the user stated, verbatim, in the order they said it.
Append-only: a changed rule gets a new row, and the old row's status becomes `superseded by U-xx`.
Kinds: business (filed where the project keeps its business rules), working (how we work; coding rules go to .claude/rules/ or .agent/rules/ when
the project uses them), constraint (scope, limits).

| id | said (verbatim) | kind | status | lives in |
|---|---|---|---|---|
| U-01 | "i m thinking to not make provider. State<T> for direct passing (or its simpler higher level alter in our framework) and Atims are eenough?" | business | active | docs/api.md, State |
| U-02 | "decision finalized. now design a high level api which a ts familiar user of our framework will write and this must be composable widgets with state management plan i told u with no extra juggling in performance things like parents rerender handling as i m dealing with gpui for this on upstream" | business | active | docs/api.md |
| U-03 | "ok this is good. but final list of widgets are are to build in alpha release tomorrow" | business | active | rules/alpha.md |
| U-04 | "use full names like column and row. why making them macro?" | business | active | docs/api.md, Widgets |
| U-05 | "this design is now finalized." | constraint | active | docs/api.md |
| U-06 | "make another api to reform this format like ts literals" | business | active | docs/api.md, Text with values |
| U-07 | "do we need flags really or any practical workaround?" | business | active | docs/api.md, Text with values (groups) |
| U-08 | "make widgets for heading also with heading1-heading6" | business | active | docs/api.md, Widgets |
| U-09 | "yes keep this. (#[widget] only for widgets with state or optional props)" | business | active | docs/api.md, Widgets you write |
| U-10 | "now start building it yourself and i m going to sleep." | working | active | docs/session/state.md |
| U-11 | "merge to main and report them as git issue on my name" | working | active | docs/session/state.md |
| U-12 | "ok now first update readme with a read beautiful looking app image instead of generic one." | business | active | README.md |
| U-13 | "and complete alpha with fixing issues." | working | active | docs/session/state.md |
| U-14 | "today i want alpha to be completed as quick as practical" | constraint | active | docs/session/state.md |
| U-15 | "run cheap agents for executing evals and working." | working | active | docs/session/state.md |
| U-16 | "make a draft proposal in gpui to solve this biggest problem." | working | superseded by U-17 | - |
| U-17 | "do not keep proposal on my repo. make it an issue in gpui repo" | constraint | active, supersedes U-16 | the gpui repo, not here |
| U-18 | "now start working towards 2rd alpha but first give me design api and things we will build" | working | active (alpha.2 is already on main, so read as 0.1.0-alpha.3; design first, then build after the user agrees) | docs/session/state.md |
| U-19 | "we will stay in alpha until speed on our side and design api with state management reach good maturity" | constraint | active | docs/session/state.md, ROADMAP answers |
| U-20 | "start working but first in side md cod, explain me react old architecture vs new architecture ... full detailed paper" | working | active (go for alpha.3; the paper comes first and, by U-17, stays out of the repo) | docs/session/architecture-paper.md |
| U-21 | "now what is roadmap towards beta? rememebr we have to put advanced animations and swipers and 3d path building support in built in framework" | business | active (built in before beta; exact meaning of 3D path building to confirm) | ROADMAP / docs/session/state.md |
| U-22 | "first 3 agree." | business | active (alpha.5: add `select` on atoms to react to one field; a widget's size as a value, no layout effect; list items stay a plain `Vec`, nothing special for the developer) | docs/session/state.md, then docs/api.md when designed |
| U-23 | "answer of fourth: we need to add this." | business | active (alpha.5: urgent and less urgent updates, like React's transitions) | docs/session/state.md, then docs/api.md when designed |
| U-24 | "Merge alpha.3" | working | done 2026-12-27 | main |
| U-25 | "our docs will be published in nextjs app. build that docs in repo." | business | active | website/ |
| U-26 | "Merge docs to main" | working | done 2026-12-27 | main |
| U-27 | "Publish docs on Vercel" | working | active | Vercel, root directory website |
| U-28 | "connect github repo there" | working | active | Vercel project rustyui, linked to breumos/rustyui |
| U-29 | "i currently do not care about api changes in alpha." | constraint | active, relaxes U-05 (the API may change freely during alpha, even heavily, for speed and higher abstractions) | docs/session/state.md |
| U-30 | "no, u do not worry about upstream. just focus here on rusty ui and no layer of workarounds." | constraint | active (work only in RustyUI; no own layout or skipping layer; GPUI work is the owner's) | docs/session/state.md |
| U-31 | "remember that limit can hit in between. I m to go to sleep and before morning, u keep working even after limit hitting, start automatically and keep working on alpha 4." | working | active (go for alpha.4; an hourly wake-up resumes the work, removed when done) | docs/session/state.md |
| U-32 | "~1.2x performance target reached." | business | active (RustyUI's cost against plain GPUI for the same screen; replaces the 1.5x step proposed for alpha.4) | rules/alpha.md |
| U-33 | "all blue and yellow areas of designing covered as compared with css parity with tailwindcss like sounding names of design functions but not exact like we have a difference in our api as .padding(xx)." | business | active (blue = in GPUI but not exposed, yellow = partly there; names sound like Tailwind but are full words, as `.padding(xx)`) | docs/api.md, Styling |
| U-34 | "achieve goal one by one. first keep agents to work on performance and then designing." | working | active | docs/session/state.md |
| U-35 | "merge to main with multiple prs" | working | active (alpha.4 goes to main as several pull requests, each merged once its checks are green) | docs/session/state.md |
| U-36 | "next time keep commits also on my name" | working | active (new commits: author and committer are the owner, with the GitHub no-reply address; commits already on main stay as they are) | git config of the checkout |
| U-37 | "yes start on all left over css parts on upstream gpui. fork its latest and then add features and make pr one by one. small prs. keep on my name and just mention your co authoring" | working | active, supersedes U-30 for the leftover CSS areas only (sticky, transform, filter and backdrop-filter, letter-spacing go into GPUI by small pull requests from a fork, one at a time; author is the owner, Claude only as co-author) | docs/session/state.md |
| U-38 | "build a plan to build these things in gpui" | working | active (plan only: reuse by default, start at the changed view, movable output, focus and accessibility kept with cached output, off-screen skipping, less memory per row; relaxes U-30 for this planning, no GPUI code until the owner says go) | docs/session/gpui/performance-plan.md |
