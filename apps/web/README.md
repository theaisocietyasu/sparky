# apps/web

Landing site, web chat, settings and admin pages. Vite, React, TypeScript, Tailwind 4.

| Path | Page |
|---|---|
| `/` | landing |
| `/chat`, `/chat/:id` | home chat and threads |
| `/settings/:section` | profile, connected accounts, notifications, memories, appearance |
| `/admin` | admin pages |

```bash
just web          # dev server on :5173
just check-web    # eslint, tsc, vitest, build
```

The demo videos in `public/demo` are rendered from `src/demo` frame by frame: `CHROMIUM=/path/to/chrome npm run demo:record` (needs ffmpeg).

```mermaid
flowchart LR
    B["browser"] -->|"/api/engine/*"| F["api/engine.ts<br/>edge function"]
    F --> E["engine (ENGINE_URL)"]
```

| Where | What |
|---|---|
| `src/chat/` | engine client, streamed status line, smooth typing |
| `src/app/` | shared layout: `session.tsx`, `ChatFrame.tsx`, `ChatList.tsx`, `Frame.tsx` (admin), `motion.ts`, `theme.ts` |
| `src/components/sparky/` | the animated dragon and its moods (`cue.ts`) |
| `src/proxy/engine.ts` | the edge proxy |

- `VITE_ENGINE_URL` is read at build time (`/api/engine` on Vercel). Without it the chat says it is not set up.
- Answers are GitHub flavored markdown, no raw HTML, no remote images.
- Reduced motion turns animation off.
- App pages load lazily, so the landing page stays small.

Deploy: [deploy/README.md](../../deploy/README.md#web).
