# Hosting — CI artifact only

**Build/test: CI only. Host: the downloaded CI artifact. Never host a locally-built binary.**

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
Requires PostgreSQL (see `.env.example`): set `DATABASE_URL`, `APP_KEY`, and the
Telegram secrets (`TELEGRAM_BOT_TOKEN`, `TELEGRAM_WEBHOOK_SECRET`,
`TELEGRAM_GROUP_CHAT_ID`) in a local `.env` — never commit it.
```sh
cp .env.example .env   # then fill in real values locally
./metaincomehub-rs migrate --force   # if supported by this build; otherwise it migrates on boot per framework config
./metaincomehub-rs                   # serves on APP_URL host/port
curl http://localhost:8000/up        # health check
```

## Expose for verification (Cloudflare Tunnel — preferred over Pinggy)
```sh
~/.cloudflared/cloudflared tunnel --url http://localhost:8000
# or, if cloudflared is on PATH:
cloudflared tunnel --url http://localhost:8000
```
Report the `https://*.trycloudflare.com` link only after `curl` against it
returns the app (health `/up` or home page). Tunnel + host die on VM/session
restart; restart with the two commands above (run binary, then tunnel).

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
