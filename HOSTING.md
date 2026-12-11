# Hosting — CI artifact only

**Build/test: CI only. Host: the downloaded CI artifact. Never host a locally-built binary.**

## Local hosting on this VM: SQLite (user ruling 2026-12-09)

Local development hosting runs the **SQLite** artifact
(`metaincomehub-rs-sqlite-<sha>`, built by the CI `artifact-sqlite` job)
so the database is a single file under `~/workspace/mih-host/data/` and
survives VM replacements — PostgreSQL installed outside the workspace
did not. Local `.env`:

```ini
DB_CONNECTION=sqlite
DATABASE_URL=sqlite:///home/hatch/workspace/mih-host/data/mih.db?mode=rwc&journal_mode=wal&busy_timeout=5000
```

The binary compiles both database drivers; the framework selects the
driver from the `DATABASE_URL` scheme at runtime. **PostgreSQL remains
the production target:** at full completion the app will be deployed on
PostgreSQL (the `metaincomehub-rs-<sha>` artifact) and everything
re-verified there. The PG CI job and artifact are unchanged.

## Download the exact CI-built artifact
```sh
gh run download <RUN_ID> -R turjaun985123/metaincomehub-rs -n metaincomehub-rs-<FULL_SHA> -D /tmp/mih-artifact
cd /tmp/mih-artifact
sha256sum -c metaincomehub-rs-*.tar.gz.sha256
tar -xzf metaincomehub-rs-*.tar.gz
cd metaincomehub-rs-<SHORT_SHA>
file ./metaincomehub-rs   # expect: ELF 64-bit LSB pie executable, x86-64
```

## Run it
Requires a database (see `.env.example`): PostgreSQL for production, or
SQLite for local hosting per the ruling above. Set `DATABASE_URL`, `APP_KEY`, and the
Telegram secrets (`TELEGRAM_BOT_TOKEN`, `TELEGRAM_WEBHOOK_SECRET`,
`TELEGRAM_GROUP_CHAT_ID`) in a local `.env` — never commit it.
```sh
cp .env.example .env   # then fill in real values locally
# Production hardening (required before exposing the app): the shipped
# example already defaults to these — confirm they survived your edits:
#   APP_ENV=production
#   APP_DEBUG=false
#   APP_URL=https://<your-public-host>   # https, so session cookies are Secure
./metaincomehub-rs migrate --force   # if supported by this build; otherwise it migrates on boot per framework config
./metaincomehub-rs serve             # serves on APP_URL host/port
./metaincomehub-rs queue:work        # REQUIRED second process — see below
curl http://localhost:8000/up        # health check
```

**Two always-on processes are required:** `serve` (HTTP) **and**
`queue:work` (the database queue worker). Broadcasts are dispatched as
queue jobs (`SendBroadcast`); without a running worker they sit in
`queued` state forever and are never delivered — this exact omission
stalled a live broadcast on 2026-12-09. Run the worker from the same
artifact directory with the same `.env`, and restart it whenever the
server is restarted or a new artifact is deployed.

## Expose for verification (Cloudflare Tunnel — preferred over Pinggy)
```sh
~/.cloudflared/cloudflared tunnel --url http://localhost:8000
# or, if cloudflared is on PATH:
cloudflared tunnel --url http://localhost:8000
```
Report the `https://*.trycloudflare.com` link only after `curl` against it
returns the app (health `/up` or home page). Tunnel + host die on VM/session
restart; restart with the two commands above (run binary, then tunnel).

## Verified 2026-12-08 on this VM (full-parity build 252ba7c, CI run 48139279800)

- Artifact `metaincomehub-rs-252ba7c6c63edb75f9d89cac449c269c6ddd5e62`:
  sha256 read-back OK, binary is ELF 64-bit x86-64. All 7 migrations ran
  against local PostgreSQL 16 (database `laravel`; the local `.env`'s
  `DATABASE_URL` must use the `postgres://` scheme and a reachable host —
  the committed example's compose-style host does not resolve here).
- Served on :8000 — `GET /up` → 200, guest `GET /` → 302 →
  `/require-telegram`, `GET /require-telegram/` → 200, `GET /banned/` →
  200. The served CSS bundle contains the theme tokens (#0a0e17, #00e68a,
  Space Grotesk, Outfit).
- Cloudflare tunnel re-checked 2026-12-08: still blocked on this VM —
  cloudflared pre-checks FAIL (QUIC/UDP and HTTP2/TCP on port 7844) and
  `https://mih.turjaun.xyz/up` returns 530. The tunnel config was
  recreated at `/tmp/mih-cloudflared.yml` (tunnel
  `4c78b4cd-c5be-4382-aaa3-843df0a23d3d`, credentials in
  `~/.cloudflared/`). From a network where 7844 is open:
  `./metaincomehub-rs serve` in the artifact dir, then
  `~/workspace/tools/cloudflared tunnel --config /tmp/mih-cloudflared.yml --protocol http2 run`,
  then `curl https://mih.turjaun.xyz/up` (expect 200).

## Verified 2026-12-08 on this VM (foundation build d7f1c4a)

- PostgreSQL 16 installed locally (`pg_ctlcluster 16 main start`), database
  `laravel` created; the artifact binary ran `key:generate`, `migrate`
  (4 migrations, 32 public tables) and `serve` — `GET /up` → 200, `GET /` → 200.
- The artifact package must include `resources/views/` (the binary resolves
  `./resources/views/app.html` relative to the working directory); the CI
  package step copies it.
- Cloudflare quick tunnels (`--url`) returned 403 from this VM, and the named
  tunnel could not connect: this VM's egress blocks port 7844 (cloudflared
  pre-checks FAIL for both QUIC/UDP and HTTP2/TCP). The DNS record
  `mih.turjaun.xyz` → tunnel `4c78b4cd-c5be-4382-aaa3-843df0a23d3d` was
  created. To bring the public link up from a network where 7844 is open:

  ```sh
  # /tmp/mih-cloudflared.yml: same tunnel id + credentials-file,
  # ingress: mih.turjaun.xyz -> http://127.0.0.1:8000, fallback http_status:404
  cloudflared tunnel --config /tmp/mih-cloudflared.yml --protocol http2 run
  curl https://mih.turjaun.xyz/up   # expect 200 once the tunnel connects
  ```

## Local development loop — hot reload (documented 2026-12-11)

The framework's dev loop (laravel-rust docs/development.md) is already
wired in `package.json`; it was simply undocumented. On a machine with
Rust + Node (the user's PC — this VM builds/tests in CI only):

```sh
cp .env.example .env   # then set a local DATABASE_URL (SQLite file is
                       # fine), APP_DEBUG=true, APP_ENV=local, and the
                       # Telegram values if you need the bot paths
npm install
npm run dev            # server + queue worker + Vite, one command
```

What reloads how:

- **Frontend** (`resources/js`, `resources/css`): Vite HMR — edits apply
  in the browser without a page reload (`dev:vite`, `vp dev`).
- **Templates** (`resources/views/**`): full page reload via
  laravel-vite-plugin `refresh` (vite.config.ts).
- **Backend** (`src/`, `database/migrations`, `database/schema`,
  `Cargo.toml`, `Cargo.lock`, `.env`): nodemon rebuilds and restarts
  both the server (`dev:server`) and the queue worker (`dev:queue`)
  with SIGTERM + 300 ms debounce. Rust has no in-process hot swap —
  restart-on-change is the supported loop; the shared cargo build
  cache (`.cargo/config.toml`) keeps rebuilds to this crate only.
- Run pieces separately with `npm run dev:server` / `dev:queue` /
  `dev:vite`, or use the framework CLI's equivalent `laravel dev` if
  installed (same three processes; also refreshes the browser when
  the server is back).
- Verification stays CI-only per the standing law: `cargo test`,
  `cargo fmt`, clippy and the frontend checks run in GitHub Actions,
  not on this VM.
