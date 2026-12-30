*This project was created as part of the 42 curriculum by Salim Berete (sberete).*

# SyncWatch

[![CI](https://github.com/sberete/SyncWatch/actions/workflows/ci.yml/badge.svg?branch=deploy-prod)](https://github.com/sberete/SyncWatch/actions/workflows/ci.yml)

## Description

SyncWatch is a platform for watching videos together, in real time, from
anywhere: shared rooms with synchronized playback, a live chat, and a
social layer (friends, profiles, online status). It is this project's
answer to the `ft_transcendence` subject's open brief — instead of Pong,
the real-time core is a shared watch-room.

SyncWatch never hosts or streams copyrighted content itself. It only
aggregates videos from sources that explicitly allow it through a public
API — the Internet Archive (public-domain films) and PeerTube (freely
licensed videos) — and hands the browser a direct link to the source. The
server never stores or proxies the video stream.

Key features:
- Account system (email/username + password, or Google/GitHub OAuth)
- Friends (requests, accept/decline, online status), with notifications
  for friend activity and room events
- A video catalogue aggregated live from legal sources, with search,
  filtering/sorting/pagination, and playback (MP4 and HLS)
- A hybrid (content + collaborative) recommendation system based on
  watch history
- A film bot ("CinéBot"): say what you feel like on the home page or in a
  watch room, it answers with three films from the catalogue and why
- Watch rooms with a real-time chat (WebSocket), synchronized playback
  (play/pause/seek shared across a room, clock sync and drift
  correction), and automatic cleanup when a room empties
- French and English, fully translated including both legal pages (the
  42 submission on `main` also ships Spanish, see the note below)
- Privacy Policy and Terms of Service pages
- Account security: change your password (which signs out every other
  session), a single-use password-reset link, delete your account and
  everything attached to it, and a set of hardening headers (CSP,
  X-Frame-Options, Referrer-Policy, HSTS) on every response
- The whole site served over HTTPS behind an nginx reverse proxy

> **Note on this branch**: `deploy-prod` is the version that goes online. It is
> `main` plus the production fixes (Caddy for real HTTPS, the site's own public
> URL instead of `localhost`, the visitor's real IP behind the proxy, a signup
> rate limit) and minus the Spanish locale: French and English only. The 42
> submission, with its three languages and 14 points, stays on `main`.

The code is under the MIT license (see [`LICENSE`](LICENSE)).

See "Modules" below for the exact, verified state of every claimed
module.

## Demo

![Home page](docs/screenshots/home.png)

| Film page | Catalogue search |
| --- | --- |
| ![A film page with its player](docs/screenshots/watch.png) | ![Search with filters](docs/screenshots/search.png) |

<p align="center">
  <img src="docs/screenshots/login.png" width="620" alt="Sign-in page">
  <img src="docs/screenshots/mobile.png" width="180" alt="Home page on a phone">
</p>

**A three-minute tour.** Nothing to configure beyond `make up` (see below).

1. Open **https://localhost:8080** and create an account: any username, a
   password of at least 8 characters.
2. The home page shows the catalogue's picks. Click a poster to open the
   film, or press play on it directly.
3. Create a room from a film page and copy the room code. Open the site in a
   second browser window (a private window signed in as a second account
   works) and join with that code. Play, pause and seek in one window: the
   other follows within a fraction of a second. The chat on the right is
   shared by the room.
4. Type something like *"un film qui fait peur mais pas trop"* in the CinéBot
   box at the bottom right. With `GEMINI_API_KEY` set it answers with three
   films from the catalogue and why; without a key it says it is off.
5. Profile page: change your avatar, change your password (your other
   sessions are signed out), and see the *delete my account* section, which
   asks for confirmation and really does erase the account.

Signing in with Google or GitHub only works once the OAuth keys are in
`.env` (see Setup); email and password needs no third-party service at all.

## Instructions

### Prerequisites

- Docker and Docker Compose
- `make`
- For native backend development only (optional): Rust/Cargo, Node.js

### Setup

```bash
git clone <this-repository>
cd SyncWatch
cp .env.example .env
```

Fill in `.env` with real values. At minimum, `POSTGRES_PASSWORD` should be
changed from the example. `GOOGLE_CLIENT_ID`/`GOOGLE_CLIENT_SECRET` and
`GITHUB_CLIENT_ID`/`GITHUB_CLIENT_SECRET` are optional — the OAuth buttons
stay visible but inactive without them. `GEMINI_API_KEY` is optional too: it
only switches on the film bot (see "Film bot" below). See the comments in `.env.example`
for where to obtain each value.

### Run everything in Docker (single command)

```bash
make up
```

Opens the site at **https://localhost:8080**. The certificate is
self-signed (generated at build time, not committed) — the browser will
show a security warning on first load; this is expected, accept it to
continue. `make down` stops everything, `make logs` tails every service,
`make clean` also removes the volumes (database and avatars are lost).

### Development mode

```bash
make dev
```

Runs PostgreSQL and the frontend in Docker, and the backend natively via
`cargo run` for fast recompiles. The site stays on the same address,
`https://localhost:8080` — nginx routes to the native backend instead of
the Docker one. Database migrations are applied automatically on backend
startup, in both modes.

`make dev` and `make up` cannot run at the same time in different
terminals: `make dev` stops the Docker backend container every time it
runs, so a `make up` left running elsewhere gets cut without warning.

### Tests

```bash
cargo test                 # unit tests, no database needed
cargo test -- --ignored    # + integration tests (needs the database running)
```

### Password reset

This project has no mail server, so the "forgot my password" link is written
to the backend log instead of being sent:

```bash
make up
docker compose logs backend | grep reset-password
```

The link is valid for one hour and works once; using it signs out every
device. To send it by email instead, replace the `log::info!` call in
`src/auth/reset.rs` with an SMTP send: the single-use hashed token, its
expiry and the rate limit are already in place around it.

### Putting it online

[`docs/deployment.md`](docs/deployment.md) is the runbook: a small VPS, a
domain, the Docker stack behind Caddy, the production `.env`, the OAuth
callbacks to update, the verification steps and how to get the backups off the
server.

## Resources

Classic references used while building this project (full annotated list
in [`docs/resources.md`](docs/resources.md)):

- Rust: [The Rust Book](https://doc.rust-lang.org/book/), [Rust by Example](https://doc.rust-lang.org/rust-by-example/)
- Tokio: [official tutorial](https://tokio.rs/tokio/tutorial)
- Axum: [repository and examples](https://github.com/tokio-rs/axum), [API docs](https://docs.rs/axum)
- SQLx + PostgreSQL: [SQLx repository](https://github.com/launchbadge/sqlx), [PostgreSQL docs](https://www.postgresql.org/docs/)
- WebSockets: [RFC 6455](https://www.rfc-editor.org/info/rfc6455), [MDN WebSocket API](https://developer.mozilla.org/en-US/docs/Web/API/WebSocket)
- Security: [MDN CORS](https://developer.mozilla.org/en-US/docs/Web/HTTP/Guides/CORS), [OWASP Cheat Sheet Series](https://github.com/OWASP/CheatSheetSeries), [RFC 9106 (Argon2)](https://www.rfc-editor.org/rfc/rfc9106)
- OAuth 2.0: [RFC 6749](https://www.rfc-editor.org/rfc/rfc6749), [Google OAuth docs](https://developers.google.com/identity/protocols/oauth2/web-server), [GitHub OAuth docs](https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/authorizing-oauth-apps)
- Frontend: [Vue 3 docs](https://vuejs.org/guide/introduction), [Vite docs](https://vite.dev), [Vue Router docs](https://router.vuejs.org/introduction)
- Playback: [hls.js](https://github.com/video-dev/hls.js)
- Catalogue sources: [Internet Archive Advanced Search API](https://archive.org/advancedsearch.php), [PeerTube REST API](https://docs.joinpeertube.org/api/rest-reference.html)
- Docker: [Compose file reference](https://docs.docker.com/reference/compose-file/)

### Use of AI

AI (Claude, through Claude Code) was used throughout this project as a
pair-programming assistant, not as an autonomous author:

- **Design**: discussing the concept, technology choices (Rust/Axum,
  PostgreSQL, Vue), and product decisions (e.g. the 4 room-behaviour
  choices in `docs/websocket.md` section 9) — always made or validated by
  me, never decided unilaterally by the AI.
- **Learning Rust**: a full set of warm-up exercises (not part of this
  repository) was used to learn the language before starting the project;
  those exercises were written and coded entirely by me, with the AI only
  providing the prompts, never the solutions.

## Author and credits

SyncWatch is my project: I designed it, made the product and architecture
calls, and wrote the application in this repository. The git history is
the record of what was done and when.

One teammate built two of the bonus modules. They are credited here
rather than folded into my own work:

| Contributor | Contribution |
|---|---|
| Salim Berete (sberete) | Author. Product, architecture, and the application: account system, OAuth, social features, video catalogue, real-time rooms/chat, recommendations, notifications, i18n, search, styling, testing, and the base infrastructure |
| Imran Barbouch (ibarbouc) | The two devops bonus modules: the Prometheus/Grafana monitoring stack, and the health check, status page, automated backups and disaster-recovery procedures |

The first weeks of the school project also saw teammates' commits on the
initial Docker/Compose and Cargo setup and an early version of the media
module; that history is still in the repository.

## Project Management

Work is organized as:

- **Feature branches per area**, not merged until the feature is
  stable: `rooms-rest`, `ws-core`, `frontend-chat`, `frontend-sync`,
  `compliance` for the core app; a separate `Imran` branch for the
  devops/observability track, merged into `main` once its own services
  (health check, backups, Prometheus/Grafana) were verified end-to-end.
- **Git history** as the record of what was done and when — commit
  messages explain the *why*, not just the *what*.
- A private working journal (outside this repository) tracking decisions,
  open questions, and a day-by-day log, kept up to date as the project
  evolves.

## Technical Stack

- **Backend**: Rust + [Axum](https://github.com/tokio-rs/axum) 0.8 (switched from Actix-web early on), on the
  [Tokio](https://tokio.rs) async runtime. Chosen to build real depth in a systems language
  rather than defaulting to something more familiar.
- **Database**: PostgreSQL 16, accessed through [SQLx](https://github.com/launchbadge/sqlx) with hand-written SQL
  (`sqlx::query_as`, `#[derive(sqlx::FromRow)]`) and compile-time query
  checking — a deliberate choice over an ORM, for direct control over the
  exact queries run. The "ORM for the database" module was dropped as a
  result, rather than retrofitting one into already-stable, tested
  queries for a single point; see "Modules" for its replacement.
- **Frontend**: [Vue 3](https://vuejs.org) (Composition API, `<script setup>`) + [Vue Router](https://router.vuejs.org) 4 +
  [Vite](https://vite.dev). [hls.js](https://github.com/video-dev/hls.js) for HLS playback in browsers that don't support
  it natively.
- **Styling**: [Tailwind CSS](https://tailwindcss.com) (via `@tailwindcss/vite`) alongside the existing
  hand-written design system (CSS custom properties for color/spacing
  tokens, scoped component styles) — utility classes for layout, and
  arbitrary-value classes (`bg-[var(--bg-hover)]`) to stay on the same
  design tokens rather than duplicating them in Tailwind's own theme.
- **Real time**: native WebSockets on Axum/Tokio (no Socket.IO or similar
  library) — connection handling, rate limiting, and custom close codes
  implemented directly against [RFC 6455](https://www.rfc-editor.org/info/rfc6455).
- **Infrastructure**: Docker Compose, 8 services — `db`, `backend`,
  `frontend` for the core app; `monitoring-db-init`, `postgres-exporter`,
  `prometheus`, `grafana` for observability; `backup` for automated
  dumps. nginx terminates HTTPS (self-signed certificate generated at
  image build time) and routes to the backend over the internal Docker
  network — the backend publishes no port of its own, and the internal
  metrics port (9091) is reachable only from Prometheus on that same
  network, never from the browser. A `Makefile` wraps the common
  commands.

## Database Schema

PostgreSQL 16, schema defined in `migrations/`, applied automatically on
backend startup.

```mermaid
erDiagram
  users ||--o{ sessions : "has"
  users ||--o{ oauth_accounts : "links"
  users ||--o{ friends : "sends"
  users ||--o{ rooms : "owns"
  rooms ||--o{ messages : "contains"
  users ||--o{ messages : "writes"
  users ||--o{ notifications : "receives"
  users ||--o{ watch_history : "watches"
  users {
    bigserial id PK
    varchar32 username UK
    varchar255 email UK
    text password_hash "NULL for OAuth-only accounts"
    text avatar_url
    timestamptz last_seen_at
    timestamptz created_at
  }
  oauth_accounts {
    varchar16 provider PK
    text provider_user_id PK
    bigint user_id FK
  }
  sessions {
    bigserial id PK
    bigint user_id FK
    text token_hash UK
    timestamptz expires_at
  }
  friends {
    bigint user_id PK
    bigint friend_id PK
    varchar16 status
  }
  rooms {
    bigserial id PK
    varchar64 name
    bigint owner_id FK
  }
  messages {
    bigserial id PK
    bigint room_id FK
    bigint sender_id FK
    text content
  }
  notifications {
    bigserial id PK
    bigint user_id FK
    varchar32 kind
    jsonb payload "denormalized at creation time"
    timestamptz read_at
    timestamptz created_at
  }
  watch_history {
    bigint user_id PK_FK
    varchar16 provider PK
    varchar100 media_id PK
    varchar255 title
    int year
    text thumbnail_url
    timestamptz watched_at
  }
```

Notes:
- A friendship is stored as two rows, one per direction, which keeps "my
  friends" a simple `WHERE user_id = me AND status = 'accepted'` query.
- `rooms` is deleted (cascading to its `messages`) as soon as its last
  member leaves — rooms are not meant to persist empty.
- A `videos` table exists in the first migration but is unused: uploading
  personal videos was considered and then dropped in favor of relying
  entirely on the external catalogue (see "Modules").
- `watch_history`'s primary key is `(user_id, provider, media_id)`, not a
  row id: one row per (user, video) pair, re-watching just bumps
  `watched_at` — it's the set the recommendation system reasons over, not
  an event log.
- `notifications.payload` is denormalized at creation time (e.g. the
  other user's username/avatar at that moment) so the notification list
  never needs a second query per row to render.

## Features List

Features below were designed and implemented by me, except the
status page, monitoring and backup work which is Imran's (see "Author
and credits" and "Individual Contributions").

| Feature | Description |
|---|---|
| Account system | Sign up / log in with email or username + password (Argon2, salted), log out, DB-backed sessions |
| OAuth login | Google and GitHub, popup-based flow, account linking on a verified email |
| Profile | View and edit username, upload an avatar (with progress bar and delete) |
| Friends | Send/accept/decline requests, friends list, online status |
| Notifications | Friend requests/accepts/removals, a friend starting a session, room ownership transfer — navbar bell, unread count, polling-based |
| Video catalogue | Search and browse videos aggregated from Internet Archive and PeerTube, with filter by source, sort, and pagination |
| Recommendations | Hybrid content (TF-IDF) + collaborative filtering based on watch history, shown on the home page |
| Playback | MP4 and HLS playback in-browser (hls.js), no server-side transcoding |
| Watch rooms | Create or join a room, WebSocket connection, live member list, synchronized playback (play/pause/seek, clock sync, drift correction, ownership transfer) |
| Chat | Real-time messages in a room, persisted history with pagination |
| Multi-language | French (default) and English — switcher in the navbar, full coverage including legal pages (Spanish on `main`) |
| Privacy Policy / Terms of Service | Accessible from the footer on every page |
| HTTPS | Entire site served over TLS through an nginx reverse proxy |
| Film bot (CinéBot) | A floating robot on the home page and in watch rooms: wishes in, three films from the real catalogue out, with a one-line reason each (Gemini + catalogue check, capped and keyless-safe) |
| Status page | Public `/status` page polling `GET /api/health` (a real `SELECT 1` against Postgres, not a static "ok"), with a manual retry button, translated in both languages |

### Film bot (CinéBot)

One engine, two entry points: a card on the home page (one person asks) and
a button above the room chat (the group asks; the answer is also posted in
the chat by a `cinebot` service account).

How it works, in three steps:

1. the wishes go to Gemini, which proposes nine titles with a one-line reason
   each — the model is only allowed to *propose*;
2. every title is searched in the real catalogue (Internet Archive and
   PeerTube) and kept only if that exact film is there: the title has to match
   from its first word and the years have to agree, so "The Kid" cannot turn
   into "Billy The Kid (1944) FRONTIER OUTLAWS";
3. the first three matches are returned with the model's reason; if fewer than
   three matched, one more round asks for other titles instead of padding the
   list.

Caps: 5 requests per minute per user, 150 per day for the whole site.
Without `GEMINI_API_KEY` the bot stays visible and answers "not configured";
the rest of the site is unaffected. The key stays server-side and is sent in
a header, never in a URL. Code: `src/bot/` (`engine`, `gemini`, `handlers`).

## Modules

Target: 14 points (major = 2, minor = 1). Status reflects what is
genuinely functional today, not what is planned — a module claimed here
that turns out broken or incomplete is worth 0 points per the subject, so
this table is kept honest rather than aspirational.

| Module | Category | Points | Status |
|---|---|---|---|
| Real-time features (WebSockets) | Web, Major | 2 | **Done** — rooms, presence, chat and synchronized playback all implemented, verified both end-to-end on the protocol and visually across two real browser sessions (clock sync, drift correction, ownership transfer on owner departure) |
| Allow users to interact (chat, profile, friends) | Web, Major | 2 | **Done** |
| Standard user management | User Management, Major | 2 | **Done** |
| Recommendation system (ML) | Artificial Intelligence, Major | 2 | **Done** — a hybrid of collaborative filtering (co-watch overlap between accounts) and content-based filtering (TF-IDF + cosine similarity over titles, implemented from scratch and unit-tested), fed by a single instrumented endpoint shared by solo and in-room playback. Zero-signal candidates are dropped rather than padded with a "most watched" fallback |
| File upload and management | Web, Minor | 1 | **Done** — avatar upload (type/size validated server-side by real file signature), a live progress indicator during upload, a delete action, and the previous file is cleaned up from disk on both replace and delete |
| Remote authentication (OAuth 2.0) | User Management, Minor | 1 | **Done** |
| Notification system | Web, Minor | 1 | **Done** — persistent notifications (friend requests/accepts/removals, a friend starting a session, room ownership transfer), surfaced via a navbar bell with an unread count, fetched by polling (the WebSocket connection is scoped to a room, not global to the app) |
| Support for additional browsers | Accessibility, Minor | 1 | **Done** — replaces the ORM module (dropped, see "Technical Stack"). A latent crash on browsers without `BroadcastChannel` support was fixed in the OAuth popup flow. Systematic pass run on real Firefox and Safari (signup/login, OAuth popup, search/filters, avatar upload with progress bar, joining a room by code, chat, and playback sync including mid-session join) — see `docs/browser-testing.md` for the filled-in grid |
| Advanced search | Web, Minor | 1 | **Done** — filter by source, sort by title/year/duration, and client-side pagination (12 results per page) on the search page |
| Support for multiple languages | Accessibility, Minor | 1 | **Done** — French (default) and English on this branch, via vue-i18n; a switcher in the navbar, the choice persisted in `localStorage`, and the `lang` attribute kept in sync. Covers the whole app including both legal pages, not just a partial pass. The 42 submission (`main`) also ships Spanish, meeting the subject's minimum of three languages; this deployment branch drops it. Replaces 2FA (dropped as a module choice) |

All 14 mandatory points are implemented and verified, including the
manual Firefox/Safari pass for "Support for additional browsers" (see
`docs/browser-testing.md`).

## Bonus

Per the subject (chap. VII), bonus is only evaluated once the mandatory
14 points are solid — true as of this submission — and each extra module
must be fully functional and justified here, in the README.

| Module | Category | Points | Status |
|---|---|---|---|
| Use a framework for both the frontend and backend | Web, Major | 2 | **Done** |
| Monitoring system with Prometheus and Grafana | Devops, Major | 2 | **Done** |
| Health check and status page system with automated backups and disaster recovery procedures | Devops, Minor | 1 | **Done** |

5/5 — at the subject's bonus cap (chap. VII); no module here is claimed
beyond what's verified working.

**Use a framework for both the frontend and backend** — Vue is explicitly listed as a frontend framework by
the subject (III.3), so that half isn't in question. Axum isn't in the
subject's example list for the backend half (Express, Fastify, NestJS,
Django, Flask, Rails) but meets the subject's own three-part definition
of a framework — structured architecture with conventions, built-in
functionality for common tasks, a complete ecosystem — not just a
different name for the same examples:
- **Structured architecture**: a handler must be `async`, take extractors
  as parameters, and return a type implementing `IntoResponse` — this
  isn't a convention you can ignore, non-conforming code doesn't compile.
  Sub-routers are assembled via `.nest()` (`src/routes/mod.rs`), not an
  ad hoc dispatch table — this is what let the backend stay split into 8
  independent modules (`auth`, `users`, `friends`, `media`, `rooms`, `ws`,
  `notifications`, `recommendations`), each testable on its own.
- **Built-in functionality for common tasks** (the subject's own examples
  — routing, database access, session management): `Router`/`.route()`
  for routing, `State<T>` for the shared connection pool, a custom
  `AuthUser` extractor (`src/auth/extractor.rs`) that turns any handler
  parameter `auth: AuthUser` into an authenticated-only route without
  repeating the check, `WebSocketUpgrade` for native WebSocket handling.
- **Inversion of control**, the property that actually separates a
  framework from a library per the subject's own definition: the Axum
  router decides when and with what arguments each handler gets called —
  the handler never calls Axum, Axum calls the handler.

Full argument, with more code examples, in `docs/axum-as-framework.md`.

**Monitoring system with Prometheus and Grafana** (by Imran) — the backend
exposes HTTP request counters/durations/in-flight gauges and two
app-level gauges (`syncwatch_active_rooms`, `syncwatch_room_members`,
updated live on join/leave) on an internal-only port (`src/monitoring/mod.rs`,
`src/ws/registry.rs`). Prometheus (`docker/prometheus/`) scrapes the
backend and a `postgres-exporter`, with alerting rules that are
unit-tested (`docker/prometheus/alerts.test.yml`) rather than
hand-verified once. Grafana (`docker/grafana/`) ships with a dashboard
baked into the image and provisioned automatically, Prometheus wired as
its default datasource, and access restricted (anonymous access and
self-signup disabled, bound to `127.0.0.1` only, admin password from an
env var — never exposed to the public internet).

**Health check and status page system with automated backups and
disaster recovery procedures** (by Imran) — `/api/health`
(`src/health/mod.rs`) runs a real `SELECT 1` against Postgres and returns
503 on failure rather than a static "ok"; `/status`
(`frontend/src/views/StatusView.vue`) is a real, translated (fr/en/es)
user-facing page polling it, with a manual retry button. `scripts/backup-db.sh`
dumps both the database (`pg_dump -Fc`) and the `uploads` volume on a
schedule, verifying the integrity of each archive (`pg_restore --list`,
`tar -tzf`) before publishing it and enforcing retention. `scripts/restore.sh`
is the disaster-recovery half: it validates a backup pair before
touching anything, takes a safety backup of the current state first,
restores the database in a single transaction (all-or-nothing), restores
the uploads, and restarts the backend even if the restore fails
(`trap ... EXIT`).

## Individual Contributions

Breakdown by area, per contributor (see "Author and credits").

### Salim Berete (sberete)

- **Backend foundations**: Axum server setup, PostgreSQL pool, migrations,
  modular routing (`src/routes`), the `ApiError` → HTTP response mapping.
- **Authentication**: password auth (Argon2, DB-backed sessions), OAuth
  2.0 for Google and GitHub (authorization-code flow, account linking on
  verified email, CSRF-safe `state` parameter).
- **Social features**: user profiles, avatar upload, the friends system
  (bidirectional rows, request/accept flow).
- **Video catalogue**: the aggregator (`src/media`), querying Internet
  Archive and PeerTube in parallel, normalizing their responses into one
  shared format.
- **Real-time core**: the WebSocket protocol (`docs/websocket.md`), its
  implementation (`src/ws`, `src/rooms`), and the frontend chat/room UI
  (`roomSocket.js` and related views), including synchronized playback
  (clock sync, drift correction, ownership transfer).
- **Recommendation system**: the hybrid scoring pipeline (`src/recommendations`),
  a hand-written TF-IDF + cosine similarity implementation
  (`scoring.rs`, unit-tested), and the single instrumentation point
  (`GET /media/{provider}/{id}`) feeding `watch_history` from both solo
  and in-room playback.
- **Notifications**: the persistent notification system (`src/notifications`),
  polling-based delivery on the frontend (no global WebSocket in this
  app), and the navbar bell UI.
- **Internationalization**: the vue-i18n setup (`frontend/src/i18n.js`),
  French/English translation of the entire app including both legal
  pages (Spanish on `main`), and the locale switcher.
- **Search**: filter by source, sort, and client-side pagination on top
  of the existing catalogue aggregator.
- **Styling**: the hand-written design system (CSS custom properties,
  scoped component styles) plus Tailwind CSS, added specifically to meet
  the subject's CSS-framework requirement (III.3) without rewriting what
  already worked.
- **Testing**: a formalized multi-user concurrency test suite
  (`tests/test_concurrency.py` — concurrent signups, room joins,
  ownership transfer, playback commands, rate-limit bursts), replacing
  ad hoc one-off scripts.
- **Infrastructure**: Docker Compose setup, the nginx reverse proxy and
  HTTPS termination, unifying the Docker and native-backend development
  workflows behind one URL; later hardened for Podman compatibility (see
  "Challenges faced").
- **Compliance**: Privacy Policy and Terms of Service pages, this README.

### Imran Barbouch

- **Health check and status page**: a real DB-aware health check
  (`src/health/mod.rs`), the translated `/status` page
  (`frontend/src/views/StatusView.vue`).
- **Backups and disaster recovery**: `scripts/backup-db.sh` (dual backup
  of the database and the uploads volume, integrity-checked, with
  retention) and `scripts/restore.sh` (the restore/DR procedure, with a
  safety backup taken before restoring and an all-or-nothing database
  restore).
- **Monitoring**: Prometheus/Grafana stack (`docker/prometheus`,
  `docker/grafana`), backend instrumentation (`src/monitoring/mod.rs`),
  and the live room-count gauges published from `src/ws/registry.rs`.

**Challenges faced and how they were resolved** (my part):
- *Choosing Rust mid-piscine without prior experience in the language*:
  resolved by completing a dedicated set of warm-up exercises covering
  ownership, borrowing, traits, and error handling before writing any
  project code.
- *A silently stale backend IP cached by nginx after a container
  restart*, surfacing as an infinite loading screen with no clear error:
  found by comparing `docker inspect`'s `OOMKilled` flag (false) against
  the assumption of a crash, then tracing it to nginx's one-time DNS
  resolution of the Docker service name; fixed with dynamic resolution
  through Docker's embedded DNS.
- *A page/API path collision* (`/friends` existing as both a frontend
  route and a backend endpoint) once the frontend and the API were merged
  behind a single HTTPS origin: resolved by prefixing every API call with
  `/api`.
- *The project wouldn't come up on the school's machines*, which run
  Podman instead of Docker: unqualified image names (`postgres:16-alpine`)
  made Podman prompt interactively for a registry, which blocks a
  detached `docker compose up -d` indefinitely — fixed by fully
  qualifying every image with `docker.io/library/`. Separately, nginx's
  `resolver` directive was hardcoded to Docker's embedded DNS address
  (`127.0.0.11`); Podman's own DNS listens elsewhere, so every proxied
  request (including both OAuth popups) hung until a timeout, then failed
  with 502 — fixed by switching to the official nginx image's
  `NGINX_ENTRYPOINT_LOCAL_RESOLVERS` mechanism, which reads the
  container's actual `/etc/resolv.conf` instead of assuming a fixed
  address, portable between Docker and Podman.
