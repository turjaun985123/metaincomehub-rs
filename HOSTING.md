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
