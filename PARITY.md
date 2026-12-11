# PARITY.md — MetaIncomeHub: Django → Laravel for Rust (same-to-same)

Source: Django 6.0.5 project (uploaded zip, 2026-12-08), ~6,073 LOC Python + ~7,271 template lines.
Target: **laravel-rust 0.2.0** (crates.io `max_version` verified 2026-12-08), Laravel CLI 0.5.1, Rust 1.100.1.
Repo: https://github.com/turjaun985123/metaincomehub-rs (PUBLIC)

## Build / Host rule (user order 2026-12-08)
- **Build/test: CI only.** No local cargo build/test/clippy — GitHub Actions is the only judge.
- **Host: the downloaded CI artifact.** Every green CI run uploads `metaincomehub-rs-<sha>`
  (release binary + frontend assets + `.env.example` + `HOSTING.md`, tar.gz + sha256).
  Hosting = `gh run download` that artifact, verify sha256 + `file`, run THAT binary.
  Releases: the same tarball is attached as a GitHub Release asset on tags.
- After a hostable build: expose the locally-run CI artifact via **Cloudflare Tunnel**
  (`cloudflared tunnel --url http://localhost:8000`), curl-verify the link, report it.
  Host/tunnel die on VM restart — restart commands are in HOSTING.md.

## DB decision (evidence)
Source prod used PostgreSQL (`sslmode=require`). The `laravel new --rust` scaffold (0.2.0)
selected the `database-postgres` feature by default and its CI template provisions
Postgres 18 — the framework supports Postgres cleanly, so **Postgres is primary** for
dev/test/prod (no SQLite divergence). Timezone Asia/Dhaka, locale en-us.

## Security
- Byte-level check (2026-12-08): the Telegram bot token in the source is
  **env/settings-based — NO literal token was found** (bot-token pattern scan = 0).
  The only hard-coded credential in the source was the **Django SECRET_KEY** in
  `settings.py` / `settings.py.bak`; it must NOT be reused — this app uses its own
  `APP_KEY` via `.env`. All secrets via `.env` only, never committed/printed here.
  (If a bot token was ever committed anywhere else, rotating it via @BotFather
  remains the safe owner action.)
- Secret-scan (token patterns / `django-insecure`) runs before every push.

## Open account item
- User said "use jerinshop7 account": that GitHub user does **not exist** (API 404, search 0)
  and is not logged in on this machine. Work proceeds in `turjaun985123/metaincomehub-rs`
  (transferable later). NOT a code blocker.

## Theme (applies to public site AND custom admin panel — no redesign)
Dark bg `#0a0e17`; surfaces `#0f1520/#151d2e/#1c2640/#253252`; brand mint `#00e68a`
(palette 50 `#edfff7` → 900 `#07603e`); fonts Space Grotesk (body) + Outfit (display);
Font Awesome 6.5; glass cards `rgba(21,29,46,0.7)`; ambient green blobs + grid pattern;
accent scrollbar/glow. Source of truth: `home/base.html` + `static/css/base.css` + app templates.

## Design parity (user order 2026-12-09 — "make everything exactly as it was")

Audit finding: the first port re-created the look in a fresh 115-line
`resources/css/app.css` + Tailwind/inline styles instead of carrying the
original design over. This wave restores the original design wholesale:
`resources/css/app.css` now contains the original styles **verbatim** —
`home/base.html`'s `<style>` block (= `static/css/base.css`) plus every
page template's `extra_head` styles and the inline-style designs of the
standalone/result templates (converted to classes with identical values).
Where two templates reuse a class name with different rules, the rules
are scoped under that page's root wrapper class. Every page's markup was
rebuilt to its Django template (same structure, same class names, same
copy) while keeping the RS data wiring, routes, forms and behaviour.

Template → RS page mapping (all restored):

| Original template | RS page | Notes |
| --- | --- | --- |
| `home/base.html` | `components/Layout.tsx` | loader bar + overlay, ambient blobs, 60px grid w/ mask, `nav-glass` navbar (logo-text/dot, nav-link order incl. authed Profile/History/Payment Settings, avatar chip / Join Now, hamburger), slide-out mobile menu, `footer-glass` 4-column footer (social icons from shared props). Original's client-side Telegram-guard scripts are the RS telegram-gate middleware (server-side) — same behaviour, different layer. |
| `home/home.html` | `Home.tsx` | already faithful; kept (+ page title). Admin HomeButtons stay as outline CTAs. |
| `home/require_telegram.html` | `RequireTelegram.tsx` | standalone again (no site chrome): `.loader` verifying state inside Telegram, guide `.card` + `.steps` with the original copy, `.page-footer`. RS keeps its JSON tg-login call (original used a form POST to the same endpoint). |
| `home/banned.html` | `Banned.tsx` | standalone danger-theme card, `.info-box` (Reason / Until… / Permanent), original copy. |
| `templates/400/403/404/500.html` | `Error.tsx` | was the framework's default light page; now the original dark error-card (amber→red gradient code, per-status copy, contact box, Go Home / Contact Admin). |
| `coins/home.html` | `Coins/Home.tsx` | `.coins-header/.coins-grid/.coin-card/.coin-icon/.tier-tag/.card-receivers/.copy-btn/.card-cta/.empty-state`; `#`-shortcut on the track input restored; coin photo (live-only feature) renders inside `.coin-icon`. |
| `coins/coin_detail.html` | `Coins/Detail.tsx` | `.coin-detail-wrapper/.coin-hero/.tiers-table/.receiver-card/.submit-cta/.seller-note`. |
| `coins/order_form.html` | `Coins/OrderForm.tsx` | `.order-form-wrapper/.form-card/.price-display/.file-drop/.submit-btn/.submit-reqs` etc.; flash errors containing "already been used" render the original `.duplicate-error` block again. RS keeps saved-methods-only payment selection (port behaviour). |
| `coins/order_search.html` | `Coins/Search.tsx` | `.search-wrapper/.result-card/.status-badge…`; status shows the display label; `#`-shortcut restored. |
| `coins/order_success.html` | `Coins/Success.tsx` | template's inline styles as `.order-success-*` classes (incl. `@keyframes pop`). |
| `instagram_work/home.html` | `Instagram/Home.tsx` | `.sessions-grid/.session-card/.badge-open/.session-description/.btn-submit/.empty-state`. |
| `instagram_work/submit.html` | `Instagram/Submit.tsx` | `.submit-wrap/.session-info-bar/.col-spec/.error-box/.form-card/.form-file-label/.btn-submit-form/.submit-reqs`; identity block from shared `telegram_user` prop (original's unauthenticated username input is unreachable behind the RS gate — identity is session-derived); submit button disabled until file + method chosen, as in the original; loader overlay on submit (`data-loader-message`). Handler now fills `open_datetime`/`close_datetime` for the submit view (were empty strings). |
| `instagram_work/success.html` | `Instagram/Success.tsx` | `.ig-result-*`: icon rows w/ dividers, "Accepted", conditional "Duplicates Skipped". |
| `instagram_work/closed.html` | `Instagram/Closed.tsx` | `.ig-result-*` danger variant; info card (Status Inactive/Outside open hours, Opens/Closes daily) — `SessionView` gained `is_active` + real open/close datetimes for the closed view. |
| `alllinks/links.html` | `Links/Index.tsx` | section order restored: Social → APK Downloads → Work / Methods → Channels; `.links-wrap/.link-card/.method-card/.social-btn` (template applies class `tg` to every social button — mirrored). Social links now come from shared props (original context processor). |
| `alllinks/apk_links.html` / `channel_links.html` / `work_methods.html` | `Links/Apks|Channels|WorkMethods.tsx` | single `.section` + list cards (were invented grids/headings). |
| `alllinks/about_us.html` | `Links/AboutUs.tsx` | `.page-wrap/.page-icon/.page-content`; content rendered like Django `linebreaks` (paragraphs + `<br>`) without injecting raw HTML. |
| `payments/settings.html` | `Payments/Settings.tsx` | `.settings-wrap/.form-card/.chip(.selected/.blocked)/.saved-card/.badge-method`; original subtitle copy; feedback via the original `.toast` (was an inline error box); delete asks `confirm()` as in the original. RS keeps its used-today blocked-ids source. |
| `telegram_auth/profile.html` | `Telegram/Profile.tsx` | `.profile-wrap/.profile-card/.stats-row/.detail-row`; both original links restored (Payment Settings + "View Activity History"). |
| `telegram_auth/history.html` | `Telegram/History.tsx` | `.history-wrap/.tab-bar` (labels with counts, hash-synced tabs), order cards with screenshot split layout (original's aspect script mirrored), coin name (new additive `coin_names` prop), admin-response boxes, windowed numbered pagination, original empty states. |
| Django admin overrides (`coins/order/change_list.html`, `_order_card.html`, change form; instagram pick-date/process-report/delete-except-last) | `Admin/*` | the **custom** admin panel keeps all RS features; its order list/detail now use the original admin card design verbatim (`.admin-orders` scope: tab bar, order cards, status badges, number/amount copy chips, card actions). Remaining admin pages (Dashboard, Coins, CoinEdit, Sessions, SessionEdit, Submissions, Users, Configs, Broadcast, PickDate) restyled onto the same design language via `.adm-*` helpers (surface cards, Outfit headings, accent buttons, original input styling); AdminNav restyled to match. |

Shared props (framework-sanctioned `HandleInertiaRequests::share`):
`telegram_user` (first/last name, username, telegram id — the original
`telegram_user_context` processor) and `social_links` (active links in
`order` — `social_links_context`), used by the layout nav/footer, the
links index and the submit identity block.

Residual differences (all behaviour-preserving): (1) require-telegram
logs in via JSON fetch instead of the original's form POST (same
endpoint, same cookie result); (2) admin Orders tabs filter server-side
in one list (original rendered three pre-paginated panels) — the active
tab shows the filtered total, other tabs show no count; (3) About Us
content is escaped text with paragraph breaks, not raw `linebreaks`
HTML (stored content is plain text); (4) History dates/amounts use the
RS handlers' existing serialized formats.

## Inventory — routes (source → target, status)
Legend: [x] shipped+CI-green · [ ] pending wave · [L] live-proof only

### home
- [x] `GET /` (login-required, HomeButtons active ordered) · `GET /require-telegram/` · `GET /banned/` — Wave 3, CI run 48120121448
### telegram_auth (`/api/auth/`)
- [x] `POST tg-login/` — Telegram WebApp initData HMAC verify (WebAppData secret, 24h auth_date),
  get-or-create user `tg_<id>` + TelegramProfile, session `tg_web_token`, `tg_web_check` cookie (300s, JS refresh 30s)
- [x] `GET profile/` (orders + submissions counts) · `GET history/` (orders paginated 3/page, submissions grouped by session+date, report-processed flags)
- [x] Middleware: TelegramCheck (skip tg-login/require-telegram/admin/static/media) + BanCheck
  (permanent → /banned/, suspension expiry auto-clear)
### coins (`/coins/`)
- [x] `GET /` active coins + tiers + receiver accounts · `GET <id>/` detail + tiers_json
- [x] `GET <id>/order/` form (saved payment methods only) · `POST <id>/order/submit/` (tier price,
  screenshot ≤10MB upload → Telegram file_id + sha256 hash, OrderPayment rows, group notification thread)
- [x] `GET order/<order_id>/success/` · `GET api/calculate/?coin_id&amount` · `GET search/`
- [x] `GET order/<order_id>/screenshot/` proxy (hides bot token) · `POST telegram/webhook/`
  (secret-header verify; /start → BotStartMessage; approve/reject callbacks → status + keyboard edit + user notification)
- [x] Bot service: MarkdownV2 messages, order photo+caption, status notifications, Excel-to-group, /start message, payment report
  (payment-report command arrives with the admin wave; Excel-to-group shipped with Wave 5)
### instagram_work (`/instagram-work/`)
- [x] `GET /` currently-open sessions (daily window, overnight aware) · `GET submit/<id>/used-methods/`
- [x] `GET|POST submit/<id>/` — Excel (calamine, openpyxl equivalent) upload parsed by SessionColumns, duplicate detection,
  Submission + rows + payments, Excel report to Telegram group; closed page when inactive/out-of-window
- [x] Pricing tiers per OK count; ProcessedReport generation (admin, below)
### payments (`/payments/`)
- [x] `GET settings/` · `GET api/methods/` · `POST api/methods/save/` · `POST api/methods/<id>/delete/`
- [x] `GET api/methods/list-grouped/` · `POST api/methods/batch-save/` · `POST api/methods/batch-delete/` · `GET api/used-methods/`
### alllinks (`/all-links/`)
- [x] `GET /` (APK + work methods + channels) · `GET work-methods/` · `GET work-methods/<pk>/thumbnail/` (Telegram proxy; YouTube hqdefault fallback)
- [x] `GET apks/` · `GET channels/` · `GET about-us/` (singleton config)
### Custom admin panel (`/admin/`, bespoke — NOT Django admin/Unfold)
- [x] Dashboard + CRUD for all 23 models with inlines (PriceTier/ReceiverAccount on Coin;
  SessionColumn/PricingTier on Session; rows/payments on Submission)
- [x] Orders: card list + pagination (custom templates), change form, quick-action endpoint
  `admin/coins/order/<order_id>/quick-action/`, bulk approve/cancel, delete approved/cancelled
- [x] Instagram: process-report flow (pick-date → process-report, 700-line template behaviour),
  delete-except-last confirmation flow, ProcessedReport list
- [x] Users/TelegramProfiles: ban/unban, suspend 1h/6h/24h/7d actions; BotStartMessage singleton edit
- [x] Singletons: TelegramRequiredConfig, AboutUsConfig

## Models → migrations (Wave 2, shipped in foundation migration)
[x] users/sessions (scaffold) · home_buttons · global_payment_methods · user_payment_methods (unique user+method)
[x] telegram_profiles (telegram_id unique, ban fields + index) · bot_start_messages
[x] coins · price_tiers · receiver_accounts · orders (order_id unique `MIH-XXXXXXXXXX`, screenshot_hash/status/created_at indexes, coin+status composite)
[x] order_payments · submission_sessions · session_columns (unique session+index) · session_pricing_tiers
[x] submissions (target_date index) · submission_payments (unique submission+method) · submission_rows (is_ok index, row_data jsonb)
[x] processed_reports · apk_links · work_methods · channel_links · social_links · telegram_required_configs · about_us_configs

## Performance (structural, no unmeasured claims)
mimalloc allocator (scaffold), release profile in artifact job, eager loading / prefetch
equivalents for coin lists & history, deterministic pagination, preserved source indexes,
gzip/zstd asset compression via framework, Tailwind v4 build (no CDN Tailwind at runtime —
improvement over source, same visual theme).

## Waves
- Wave 1: survey + this PARITY + scaffold (laravel-rust 0.2.0, Postgres) + CI incl. artifact job.
- Wave 2: foundation migration (all tables above) + env/config + theme tokens.
- Wave 3: telegram_auth + middleware + home — SHIPPED, CI run 48120121448 green
  (Rust fmt/clippy/test, Frontend, Artifact all success; 10 tests passed).
  Artifact `metaincomehub-rs-258a397…` downloaded, sha256 OK, hosted locally
  against PostgreSQL 16: `/up` 200, guest `/` 302 → `/require-telegram`,
  `/require-telegram/` 200, `/banned/` 200. Cloudflare tunnel: DNS record
  `mih.turjaun.xyz` created, but this VM's egress blocks port 7844 (quick
  tunnel 403; named-tunnel pre-checks FAIL) — see HOSTING.md for restart
  commands; the public link is a live-proof item until run from an open network.
- Wave 4: coins + bot/webhook — shipped in the broadcast commit series (CI verdict recorded below).
- Wave 5: instagram_work (sessions, Excel submit + dedup + payments, used-methods, Telegram Excel forward) — shipped with Wave 4/broadcast fixes.
- Wave 6: payments (settings page + all 7 JSON APIs with the source's exact error strings and
  batch semantics) — shipped with the Wave 5 fix round.
- Wave 7: alllinks (hub + work methods + APKs + channels + about-us + thumbnail proxy) — shipped
  with the Wave 6 fix round.
- Wave 8a: custom admin part 1 — dashboard, order card list (filter/search/10-per-page) +
  detail, quick-action endpoint at the source URL with the source JSON contract, bulk
  approve/cancel with seller notifications, coin CRUD with price-tier/receiver inlines,
  toggle-sender-token, delete approved/cancelled orders per coin, coin photos (Wave 4.5).
- Wave 8b: custom admin part 2 — sessions CRUD + toggle, submissions list +
  delete-except-last, pick-date download (xlsx, duplicate highlighting) and
  process-report (OK-list matching, tier pricing, Telegram payment reports,
  report workbook), users/profiles ban/unban/suspend with the source field
  semantics, singleton configs, home-button/global-method/link CRUDs, manual
  ProcessedReport marks. Remaining: theme fidelity pass. Gaps roll forward.

## Live-only features (post-zip updates — same-to-same requirements)

The live deployment ("MIH premium shop" bot + live site) has features the
uploaded zip does NOT contain (verified: the zip has no `/admin` bot command,
no broadcast, and no Coin image field). Evidenced by the user's screenshots
of the live bot/site, 2026-12-08. Only these evidenced features are in
scope — the user's other post-zip updates live only on Render / the
suspended GitHub account and cannot be recovered from here; if more
live-only features surface, they get added to this list the same way.

- [x] **Bot `/admin` login**: sending `/admin` to the bot replies
  "🔐 Admin Login — Use the format: /admin username password — Replace
  `username` and `password` with your admin panel credentials."
  `/admin <username> <password>` authenticates against admin-panel
  credentials (framework users with `is_admin`) and opens a bot admin
  session (12h, DB-backed). Wording of success/failure replies is
  port-chosen (not evidenced).
- [x] **Broadcast** (bot + web admin): admins broadcast a message to all
  TelegramProfiles who started the bot, excluding banned users.
  - Bot surface: after `/admin` login, `/broadcast <text>` → audience
    count + explicit confirm (inline Send/Cancel) → queued send.
  - Web surface: `/admin/broadcast/` themed page — compose, preview,
    audience count, explicit confirm, live progress, delivery report;
    history list (who sent, when, text, counts).
  - Telegram limits done right: database queue job, chunked sending at
    the Bot API's ≈30 msg/s global cap for distinct private chats
    (≈1 msg/s per chat never binds — one message per user per
    broadcast), `429` `retry_after` honoured with backoff and RESUME
    (deliveries are per-user rows; a restarted job only ever touches
    `queued` rows — never restarts from zero), `403` (blocked/deactivated)
    marks the delivery blocked and the profile `bot_blocked` (excluded
    from future audiences), other errors retry up to 3 attempts then
    `failed`.
  - **Speed pass (user order 2026-12-09 — "fast lagbe… must sobar kache
    jete hobe"):** BEFORE: one-at-a-time sequential sends with a 40 ms
    minimum interval between starts (≤25 starts/s on paper, but each
    send awaited its full HTTP round trip, so real throughput was
    ~3 msg/s and a 1,000-user broadcast took minutes). AFTER: sends run
    through a shared pacer that starts at most one send every 34 ms
    (~29/s, just under the global cap) while up to 25 sends are in
    flight concurrently (`task::map`), so latency overlaps instead of
    serialising; chunk size 100 → 250 (~9 s per chunk). Removed: the
    sequential round-trip serialisation (the real bottleneck) and the
    40 ms sequential pacing. Kept: the ~29/s start-rate cap (Telegram's
    actual limit), the 1–60 s in-chunk 429 pause — now applied globally
    to the whole run via the pacer, not just to one delivery — and the
    job re-dispatch with the raw `retry_after` delay past the inline
    wait budget (3 waits per delivery). Counters are now recomputed
    from the delivery rows at chunk end (rows are the source of truth;
    concurrent workers never race on the broadcast row, and a crashed
    chunk self-heals on the next one). All reach-everyone guarantees
    are unchanged: per-recipient rows, 429 resume, 403 → `bot_blocked`,
    3-attempt failure policy, worker-restart resume. Tests:
    `tests/broadcast.rs` — 60-recipient audience fully delivered in one
    chunk; a run whose first 3 sends hit 429 still delivers all 10
    recipients (13 requests total).
  - Persistence: `broadcasts` (sender, text, status, total/sent/failed/
    blocked counters, timestamps) + `broadcast_deliveries` (per-user
    status/attempts/error) so progress survives restarts.
  - **Photo + caption broadcasts (workstream J, user order 2026-12-09)**:
    the panel composer has a Text / Photo selector. Photo mode takes an
    image upload (sniffed image type, ≤ 10 MB) + a caption (≤ 1024
    chars, Telegram's caption limit, validated server-side before any
    upload). At draft creation the photo is uploaded ONCE via the bot
    to Group 1 (same `sendPhoto` path as coin photos) and only the
    largest-size `file_id` is stored (`broadcasts.photo_file_id`,
    migration 000008); the caption lives in `broadcasts.text`. A failed
    Group-1 upload aborts with a clear error — no broken draft is
    created. Deliveries branch in the chunk processor: photo broadcasts
    send `sendPhoto` with the stored `file_id` + caption (no
    per-recipient upload, so the workstream-A pacing/concurrency and
    all reach-everyone guarantees apply unchanged). The detail page
    and history show the photo through the token-safe proxy
    `GET /media/broadcasts/{id}`. The bot-side `/broadcast` flow stays
    text-only (photo broadcasts are panel-only — no bot photo flow was
    evidenced or invented). Tests: `tests/broadcast.rs` — creation
    stores the largest file_id after exactly one Group-1 upload,
    >1024-char caption rejected before any Telegram call, deliveries
    assert `sendPhoto` + file_id + caption for every recipient, and a
    photo run whose first sends hit 429 still reaches everyone.
  - **Telegram text styles (user report 2026-12-09: "style kaj kore
    na")**: broadcasts previously went out with NO parse mode, so
    `**bold**`, `__underline__`, `~~strike~~`, `||spoiler||`, `` `code` ``
    and `[text](url)` arrived as raw symbols (and the panel preview
    showed them raw too). Now `src/services/telegram_format.rs`
    converts the admin's written text to SAFE MarkdownV2 — the
    constructs become entities, every other reserved character in
    plain text is escaped (so "v1.0 — Active!" is never rejected) —
    and both `sendMessage` and photo captions go out with
    `parse_mode=MarkdownV2`. If Telegram still answers a 400
    can't-parse-entities error for a delivery, that delivery is
    resent as PLAIN text (logged) — formatting never costs a
    delivery, and all workstream-A guarantees stand. The compose
    preview (a TS mirror of the same converter) and the broadcast
    detail page (`text_html` prop) render the constructs as HTML —
    bold/italic/underline/strike/code/link, spoiler as a covered
    span — so what the admin sees is what Telegram delivers; a hint
    under the composer lists the supported styles. Tests:
    converter unit tests (each construct, plain-text escaping, the
    user's sample message end-to-end) + `tests/broadcast.rs`
    (MarkdownV2 payload asserted, parse-error → plain fallback
    delivered, detail props carry rendered HTML).
  - **Bot start message styles (user order 2026-12-09 — "Bot
    message-eo puro style diye dao")**: deliberate deviation from the
    source, whose `_escape_mdv2` let only `*bold*` and code blocks
    render in the /start welcome message. The configurable
    BotStartMessage now goes through the same `telegram_format`
    converter as broadcasts (full style set, safe MarkdownV2), with
    the same plain-text resend if Telegram rejects the entities, so
    formatting never costs the /start reply; the WebApp button markup
    is unchanged. The Bot & Messages editor shows the same styles
    hint and live preview as the broadcast composer (one shared TS
    mirror of the converter). System templates are NOT touched: the
    bot /admin login instructions, order group notifications and the
    process-report DM keep their source formats. Tests:
    `tests/webhook_start.rs` (full-style payload asserted via the
    stubbed transport, parse-error → plain fallback, malformed style
    still delivers).
- [x] **Coin photos**: each coin card on the live site shows a distinct
  custom photo (Coinsta Coin logo, Top/Nitro follower images) in the
  card's icon slot, above the "Submit to Admin →" button; the zip has no
  image field (generic fa-coins icon). Port (mechanism corrected
  2026-12-09 per user order — "eita upload hobe telegram er group 1 e
  ebong database e file id save hobe"): upload/replace from the admin
  panel (`/admin/coins/`, sniffed image type, ≤ 5 MB port-chosen cap)
  sends the photo via the bot's `sendPhoto` to **Telegram Group 1**
  (`TELEGRAM_GROUP_CHAT_ID`) and stores only the returned largest-size
  `file_id` in `coins.image_file_id` (forward migration 000007). Cards
  render it through the server-side proxy `GET /media/coins/{id}`
  (getFile → stream bytes, `cache-control: public, max-age=3600`; the
  bot token is never exposed), at the icon slot's size/radius, with the
  fa-coins fallback when unset. A Telegram failure keeps the previous
  photo state and flashes an error; remove clears the file_id (the
  Group 1 message stays). This **supersedes the interim local-disk
  implementation** (`coins.image_path`, migration 000004, public disk
  `coins/` at `/storage/coins/…`), which is kept only as a fallback for
  the one pre-existing local upload. Tests: `tests/coin_image.rs` (8).

## Main rule: Telegram file_id storage (user order 2026-12-09 — workstream K)

**"kono prokar upload server e hobe na — sob kichui hobe telegram e,
file id diye sob jaygay bebohar hobe"**: NO upload is stored on the
server anywhere; everything goes through Telegram and the returned
`file_id` is used in every place (rendered via the token-safe media
proxies: `getFile` → stream bytes; the bot token is never exposed).

Upload audit (every upload point in the app, verified 2026-12-09):

| Upload point | Destination | Stored | Rendered via |
| --- | --- | --- | --- |
| Coin photo (admin) | Telegram Group 1 (`TELEGRAM_GROUP_CHAT_ID`) | `coins.image_file_id` | `/media/coins/{id}` proxy |
| Order payment screenshot (user) | Telegram Group 1 | `orders.screenshot_telegram_file_id` | `/coins/order/{order_id}/screenshot/` proxy |
| Broadcast photo (admin) | Telegram Group 1 | `broadcasts.photo_file_id` | `/media/broadcasts/{id}` proxy |
| Instagram submission Excel (user) | parsed in memory; rows stored in DB; a workbook generated from the rows is forwarded to Group 2 (`TELEGRAM_GROUP_CHAT_ID2`) via `sendDocument` | DB rows only — the uploaded file itself is never persisted | n/a (data, not a file) |
| Admin process-report OK list (.txt/.xlsx) | parsed in memory only | nothing stored | n/a |
| Work-method thumbnail | admin pastes an existing Telegram `file_id` | `work_methods.thumbnail_telegram_file_id` | `/all-links/work-methods/{id}/thumbnail/` proxy |
| Home buttons / links / socials | no file uploads exist (URL text fields only) | — | — |

The only local-disk remnants are legacy: `coins.image_path` (one
pre-rule upload; kept as a rendering fallback until the coin's photo
is re-uploaded through Telegram, at which point the local file is
deleted) and the framework's own build/static assets. No new upload
path may write user files to disk.

**No silent Telegram failures (workstream K)**: `bot_api` and both
`sendPhoto` helpers now log every Telegram failure with
`tracing::error!` (method/status/error body — never the token) before
returning their failure value. The order flow records the outcome on
the order itself: the send is awaited inline at order creation (a
retried queue job cannot hold the screenshot bytes without persisting
them on the server, which this rule forbids; the source's background
thread and this port's original fire-and-forget spawn both lost
failures silently — e.g. live order #1, whose group send failed
because the configured bot is not a member of Group 1 and nothing
anywhere said so). On failure the order still stands (money flow
never breaks), `orders.screenshot_hash` is retained, and
`orders.group_send_error` (migration 000009) holds the Telegram error
description, shown as a warning on the admin order detail page. On
success the `file_id` is saved and the error cleared. Tests:
`tests/coins.rs` — a stubbed 403 leaves the order created with an
empty file_id and the description recorded; a stubbed success saves
the file_id with no error.

## Gate & access rules (user order 2026-12-09 — "without telegram every page
will show required telegram, and for admin panel no need telegram requirement")

Deep audit of `src/http/middleware/telegram_gate.rs` + every handler's auth
extractor against the source's `metaincomehub/middleware.py`
(TelegramCheckMiddleware + BanCheckMiddleware, skip lists, cookie logic) and
the source views' `@login_required` map (`LOGIN_URL = '/require-telegram/'`).

| # | Rule | Original (Django) | RS before audit | Verdict |
|---|------|-------------------|-----------------|---------|
| 1 | Guests on public pages | Every public view `@login_required` → redirect to `/require-telegram/` | `Authenticated<User>` extractor → framework redirects to `require_telegram` (marked `#[auth::page(login)]`, the source's LOGIN_URL) | ✅ match |
| 2 | Telegram user outside the WebView | Profile holder whose `tg_web_check` cookie ≠ session `tg_web_token` → 302 `/require-telegram/`, cookie deleted | Identical check in `telegram_check` | ✅ match |
| 3 | Telegram user inside the WebView | Cookie == session token → request passes | Identical | ✅ match |
| 4 | Gate exemptions | tg-login, require-telegram, `/admin/`, `/static/`, `/media/` (ban gate also `/banned/`) | Same, plus `/build/` (Vite assets — the RS `/static/` equivalent) | ✅ match |
| 5 | Uploaded media | `/media/` skipped by BOTH middlewares | Uploads served at `/storage/` (coin photos) but **not** skipped | 🔧 **fixed** — `/storage/` added to both skip lists |
| 6 | Banned users | Banned profile → 302 `/banned/` on public pages; `/banned/` itself exempt from the ban gate | Identical in `ban_check` | ✅ match |
| 7 | Expired suspensions | Auto-cleared (`is_banned=False`, `banned_until=None`), request passes | Identical | ✅ match |
| 8 | Admin panel vs Telegram gate | Django admin entirely outside both gates, with its own username/password login | `/admin/` skipped by both gates ✅, but **no web login existed** — only Telegram initData sign-in, so the panel was unreachable from a browser | 🔧 **fixed** — web admin login added (below) |
| 9 | Admin authorization | Admin session only | Handlers require `Authenticated` + `is_admin` only; no TelegramProfile dependency (Inertia share treats the profile as optional) | ✅ match |
| 10 | Banned profile vs admin session | Ban gate skips `/admin/` — a banned profile cannot block the admin login | Identical; now test-proven (`gate_matrix.rs`) | ✅ match |
| 11 | Telegram webhook | Public URL, no session (bot-server calls) | Public route, secret-header verified | ✅ match |
| 12 | Work-method thumbnails | `thumbnail_proxy` has NO `@login_required` (public) | No auth extractor (public) | ✅ match (source behaviour kept) |
| 13 | Signed-in user without a Telegram profile (e.g. web admin) on public pages | Both middlewares bind profile holders only → passes; views need only a session | Identical | ⚠️ superseded by row 15 (user rule below) |
| 15 | Profile-less authenticated session (web admin) on public pages | Case could not arise (every source account came from a Telegram login, so every session had a profile) | `telegram_check` now treats a session whose user has NO linked TelegramProfile as "no Telegram" → 302 `/require-telegram/`; profile holders keep the cookie logic; guests unchanged (handler auth); `/admin/*` and all skip-list exemptions untouched | ✅ per user rule 2026-12-09 ("without telegram every page will show required telegram"); test: `gate_matrix.rs` |
| 16 | Telegram WebApp framing (Web/Desktop) | Source sent no framing headers of its own (Django defaults) | Framework default `SecurityHeaders` sent `X-Frame-Options: SAMEORIGIN` on everything, which makes Telegram Web's cross-origin iframe refuse to render (mobile WebViews tolerated it — user report 2026-12-09). `SecurityHeaders` moved into the web/api groups (framework docs' pattern) with a `telegram_framing` middleware outside it in the web group: non-admin responses drop X-Frame-Options and carry `Content-Security-Policy: frame-ancestors https://web.telegram.org https://*.telegram.org 'self'`; `/admin/*` keeps SAMEORIGIN | ✅ fixed in code; test: `tests/framing.rs`. Note: the ngrok free interstitial (ERR_NGROK_6024) independently breaks desktop opens on the current tunnel and is NOT fixable in code — it disappears only with durable hosting (own PC + Cloudflare tunnel, or Render) |
| 14 | `/api/version` | — (no such URL) | Framework scaffold endpoint in the API group; exposes only the framework version string, no app data | ⚪ kept (scaffold) |

Web admin login (row 8 fix, same wave): `GET /admin/login/` renders a login
page in the project's design language; `POST /admin/login/` authenticates
exactly like the bot `/admin` command (User by email or name, `is_admin`
required, framework hash check), establishes the web session via
`auth.login` (the tg-login mechanism) and redirects to `/admin/`; failures
return one generic "Invalid username or password." (no enumeration); the
POST is throttled (10/min, own bucket). `POST /admin/logout/` clears the
session; linked from the admin app-bar (see the app-shell deviation
below). The login page is deliberately NOT
marked `#[auth::page(login)]` — `require_telegram` keeps that mark so
guest redirects (row 1) are unchanged. Tests: `tests/admin_auth.rs` (7) +
`tests/gate_matrix.rs` (7) cover the matrix rows 1, 2, 3, 5, 6, 7, 8, 10.

## User-ordered deviations from the source

- **2026-12-09 — admin panel: two responsive app shells, no site
  chrome** (user orders: "admin panel e footer header kono kichu
  lagbe na… mobile apk jerokom sajano thake temon lagbe", then
  "duita design rakho — ekta mobile er jonno, ekta desktop er
  jonno"). All `/admin/*` pages render inside a dedicated
  `AdminLayout` with breakpoint-switched designs (CSS only, no
  separate routes): **mobile (<1024px)** — slim sticky top app-bar
  (brand + section title, admin identity chip, logout), page content,
  and a fixed **bottom tab bar** (Dashboard, Orders, Coins, Broadcast,
  plus a "More" bottom sheet grouping Users, Instagram, Submissions,
  Configs) with safe-area padding and active-tab highlighting;
  **desktop (≥1024px)** — a left **sidebar** with every section, a top
  bar (section title, identity, logout), and a wide content area; no
  bottom tab bar. The old pill `AdminNav` and the public site `Layout`
  (`.nav-glass` navbar + `.footer-glass` footer) no longer appear on
  admin pages; the public site keeps the restored original
  header/footer untouched. Theme is unchanged (dark #0a0e17, mint
  #00e68a, Space Grotesk/Outfit). The web login page stays a
  standalone card. The Dashboard landing was polished within the same
  design language: stat-card row (users, profiles, coins, pending /
  approved orders, submissions, broadcast messages sent, banned), a
  "Needs attention" quick-link row (pending orders, submissions, new
  broadcast), and a recent-orders activity list — all from data the
  handlers already expose (two cheap aggregates added: broadcasts-sent
  sum and the five newest orders). "View public site" links (mobile
  sheet + desktop sidebar) open in a **new tab**
  (`target="_blank" rel="noopener noreferrer"`) so the panel is never
  lost (user report 2026-12-09). The Users section gained the missing
  **search** (user order: "user section e user search option nai"):
  server-side `?q=` — partial, case-insensitive — over profile name,
  Telegram username, telegram_id, and the linked account's name/email,
  with 20-per-page pagination that preserves the query, a result count
  and a "No users found for '<q>'" empty state, following the Orders
  changelist's established pattern. Tests: `tests/admin_users.rs` (3).
- **2026-12-09 — admin Configs reorganized into group pages**
  (workstream I; user: "admin config section ta ekta total gozamil
  hoye gese"). Presentation only — no handler logic, fields, or save
  endpoints changed. The one endless Configs page is split into
  focused groups, each its own page under a pill sub-navigation that
  works in both admin shells: **Bot & Messages** (`/admin/configs/bot/`
  — bot start message), **Telegram Gate** (`/admin/configs/gate/` —
  telegram-required config), **About & Home** (`/admin/configs/about/`
  — about-us + home buttons), **Links** (`/admin/configs/links/` —
  APK, channel and social links), **Methods**
  (`/admin/configs/methods/` — work methods + global payment methods),
  and **Reports** (`/admin/configs/reports/` — processed-report marks;
  the five user-named groups do not cover it, so it keeps its own
  group rather than dropping the feature). `/admin/configs/` redirects
  to the first group. Each card carries a plain-language title and a
  one-line description of what it controls, with its own save. Save
  actions now redirect back to their own group page instead of the old
  single page. Each group handler passes ONLY its group's props (the
  page renders nothing else). Tests: `tests/admin_configs.rs` (each
  group page's props contain only its own forms) +
  `tests/admin_instagram.rs` redirect updates.
- **2026-12-09 — Configs Methods group split in two** (user order:
  "config er vitor method ar payment method alada section hobe").
  Presentation only, same discipline as the group-pages split: the
  pill nav now shows **Work Methods** (`/admin/configs/methods/` —
  work methods only) and **Payment Methods** (`/admin/configs/payments/`
  — global payment methods only, new `configs_payments` handler).
  Each handler passes only its own group's props; global-method
  save/delete now redirect to `/admin/configs/payments/` instead of
  `/admin/configs/methods/`. No endpoint URLs, field names, or CRUD
  logic changed. Tests: `tests/admin_configs.rs` (both pages render
  only their own card; save/delete redirects land on the right
  group).
- **2026-12-09 — `/start` registers the sender's profile** (user order:
  "/start dilei profile save koro"). The source's webhook answered `/start`
  with only the welcome message; profiles were created solely by WebApp
  (tg-login) auth, so the broadcast audience never included people who had
  merely started the bot. Now a private-chat `/start` (payload form
  `/start <ref>` included) upserts the sender's `TelegramProfile` from the
  update's `from` fields via the same `get_or_create_telegram_user` used by
  tg-login (same `tg_<id>@telegram.local` user convention), so bot starters
  join the broadcast audience. The shared upsert also clears a stale
  `bot_blocked` flag on any verified interaction (`/start` or WebApp
  login) — messaging the bot proves it is not blocked — while ban fields
  (`is_banned`, `banned_until`) are never touched: a banned user who
  `/start`s stays banned and out of the audience. Registration is
  best-effort in the webhook and never breaks the start-message reply.
  Tests: `tests/webhook_start.rs` (7).
- **2026-12-09 — price tiers are K-based with 6-decimal precision**
  (user order: "default value is one K; add tier e suru hobe 1K theke,
  1 theke noy; doshomiker por 6 songkha porjonto nite parbe — start
  tier, end tier and amount/K everywhere"). Before: coin `PriceTier`
  bounds were entered and stored as raw integer coin counts
  (`min_amount`/`max_amount` i64) with `price_per_k` at decimal(10,2);
  the RS admin form took raw counts (itself a deviation — the original
  Django admin form entered K via `min_k`/`max_k` DecimalFields).
  After: the admin form enters **K units** for start tier, end tier
  and price per K, each accepting **up to 6 decimal places**; more
  precision is **rejected with a clear error** (money-like inputs are
  never silently rounded), the minimum tier start is **1 (K units)**
  per the user's explicit order, and the add-tier form defaults the
  start to `1`. Storage keeps raw-coin semantics as exact Decimals so
  the calculator stays in one unit and existing integer rows convert
  exactly: migration `000010` widens `price_tiers.min_amount`/
  `max_amount` to decimal(18,6), `price_per_k` to decimal(16,6), and
  `orders.total_amount` to decimal(18,6) (6dp-derived totals no longer
  round to 2dp). The public calculator already did exact Decimal math
  (`amount/1000 × price_per_k`) and is unchanged in behaviour, now fed
  by exact bounds; tier ranges display in K with trailing zeros
  trimmed (`1.5K`, `1.000001K – 2.123456K`) via the shared
  `format_k` helper in admin and public pages. Instagram
  `SessionPricingTier` counts are discrete OK counts — no K unit
  exists there, so counts stay integral (flagged tension with the
  user's "everywhere": there is nothing to express in K), while
  `price_per_ok` gets the identical 6dp rule (column widened to
  decimal(16,6), >6dp rejected). Tests: `tests/coins.rs` (6dp
  exactness: 1.000001K–2.123456K at 0.000001/K ⇒ 2000 coins total
  exactly 0.000002), `tests/admin_orders.rs` (K entry stored as exact
  raw bounds; 7dp rejected; start below 1K rejected),
  `tests/admin_instagram.rs` (6dp `price_per_ok` saves; 7dp rejected).
  **Clarification 2026-12-09 (later the same day):** the user ruled
  the minimum-start rule is *not* required — "tiers start at 1K — the
  start cannot be below 1. this is not required but it will be
  calculate as K". The `start >= 1K` validation is removed; the
  add-tier default start stays `1` (= 1K) and the start must still be
  positive, but a start below 1K (e.g. 0.5K) is now accepted, stored
  exactly (raw 500) and priced by the calculator as K. Tests:
  `tests/admin_orders.rs` (start below 1K accepted + stored exactly +
  calculator-priced; 7dp still rejected).
- **2026-12-09 — Coins list Token toggle shows its state** (UX
  clarity fix, user order): the per-coin toggle for
  `require_sender_token` rendered identically ON and OFF, so an admin
  could not tell whether a toggle had saved. The button is now
  labelled "Token: ON" (mint-filled, matching the Orders segment
  active style) / "Token: OFF" (muted outline), the list props carry
  `require_sender_token` per coin, the state updates from the toggle
  response immediately, and the row meta line adds "Sender token
  required" while ON. Toggle endpoint and behaviour unchanged.
- **2026-12-09 — Coins list destructive buttons clarified + confirmed**
  (user report: "remove and delete icon why both of them there…
  clarify this and pop up for verify"): the row carried a bare
  trash-icon button (delete the coin, behind a plain
  `window.confirm`) next to a "Remove" button (remove the coin's
  photo, no confirmation at all) — indistinguishable. Both now carry
  text labels ("Delete coin" / "Remove photo") and both open an
  in-app styled confirmation modal (`ConfirmModal`, admin theme)
  naming the coin ("Delete coin "X" and its orders? This cannot be
  undone." / "Remove the photo for coin "X"?"); nothing is posted
  until the admin confirms, Cancel sends nothing. Endpoints and
  behaviour unchanged (existing delete/image-remove tests cover
  them); the modal is client-side and is verified in the built
  bundle + live click-through (Cancel leaves coin and photo intact).
- **2026-12-09 — Hide coin toggle + Hidden coins section** (new
  feature, user order: "Hide button + Hidden coins alada section-e
  (unhide kora jabe)" — working exactly like the Token ON/OFF
  toggle): coins gain an `is_hidden` flag (migration 000013, default
  false, both drivers). The admin Coins list carries a "Hide: ON"
  (mint-filled) / "Hide: OFF" (muted outline) toggle per coin on the
  same POST-toggle pattern as the sender-token toggle
  (`/admin/coins/{id}/toggle-hidden/` → `{ok, value}`); hiding moves
  the coin out of the main list into a separate "Hidden coins"
  section on the same page (rendered only while a hidden coin
  exists), where the same toggle unhides it. All row actions (Edit,
  Delete coin, Token, photo) work in both sections. Publicly a
  hidden coin behaves exactly like an inactive one: the home list
  filters it out and detail / calculate / order resolve through the
  same `active_coin` lookup, so they 404 / "No Coin matches" as for
  inactive coins. `is_hidden` is independent of `is_active` (whose
  semantics are unchanged), and existing orders of a later-hidden
  coin stay untouched. Tests: `tests/admin_orders.rs` (toggle flips
  + persists, props split between `coins` / `hidden_coins`, unhide
  restores, non-admin forbidden) and `tests/coins.rs` (home list
  excludes, detail 404s, calculate finds no coin).
- **2026-12-09 — Coins list row layout fix + admin-wide mobile
  row audit** (user screenshot, then: "mobile e design problem
  marattok problem"): a coin with a photo — five, now six, nowrap
  action buttons in a non-wrapping flex row — crushed the
  name/meta block into a word-by-word vertical stack. The Coins
  row is now two flex groups (`.adm-coin-info` / `.adm-coin-actions`
  in `app.css`, markup in `Admin/Coins.tsx`): the info block
  carries a protected flex basis (15rem) and minimum width
  (12rem), so the meta line ("Active · Custom photo set · …") can
  only ever wrap at phrase boundaries, and the actions group wraps
  onto its own line under the info block when the row no longer
  fits side by side — in both admin shells (mobile <1024px,
  desktop ≥1024px) and with all six actions (Upload/Replace, Edit,
  Token, Hide, Delete coin, Remove photo). Rows with and without a
  photo now keep one consistent, compact height. The same audit
  swept every other admin list/row at mobile widths and fixed the
  same failure family where it existed: the CoinEdit and
  SessionEdit price-tier editor rows (three fixed-width inputs +
  separators in a nowrap flex, ~420–445px of content in a ~320px
  card — inputs now carry a flexible basis and the rows wrap), the
  Users search input (can now shrink below its min-content size
  instead of overflowing the page when the Clear button shows),
  and the Orders card grid (track minimum is now
  `min(300px, 100%)` so a sub-300px viewport cannot overflow).
  Everything else checked was already safe and is unchanged:
  Orders cards/head (header wraps, label/value rows wrap, actions
  flex), Users rows + bulk bar, Sessions, Submissions, Broadcast
  history + delivery rows (truncate pattern), Configs row lists,
  Dashboard cards/recent orders, OrderDetail, PickDate. CSS/markup
  only; no endpoints or behaviour changed.
  **Polish pass (later the same day, user: "professional lagtache
  na"):** the wrapped flex actions still read as scattered — ragged
  widths, a stretched Delete button, uneven rows. The actions are
  now a uniform grid on their own line under the info block
  (`.adm-coin-actions`): equal-width, equal-height buttons — 3 per
  row on phones, 2 per row at ≤430px, one equal row from 768px up —
  grouped by kind as before (mint Replace/Upload, neutral Edit,
  muted toggles that fill mint when ON, red Delete coin / Remove
  photo). The thumbnail investigation found the markup innocent:
  the img kept its exact pre-fix classes and renders at 3.5rem with
  `object-fit: cover`; what the user saw inside it (a tiny "Edit"
  pill) is the centre slice of the coin's current photo, which is
  itself a 777×112 screenshot strip of this admin row uploaded at
  22:10. The thumb now uses a dedicated `.adm-coin-thumb` class
  (explicit 3.5rem square, cover) so its size no longer depends on
  utility-class cascade, and anchors wide uploads left
  (`object-position: left center`), where the coin artwork sits in
  such screenshot-style photos. CSS/markup only; the ConfirmModal
  wiring and toggle logic are untouched.
  **Same pass, two more phone-screenshot fixes:** (a) the mobile
  app-bar could overlap page content — its sticky positioning
  inside the flex shell with a translucent blurred background let
  content show half-hidden under it. On mobile the bar is now
  `position: fixed` with a solid `#0f1520` background, and
  `.admin-shell-main` reserves exactly its height
  (`3.5rem + safe-area`) as top padding, so content always starts
  below it on every admin page; the desktop shell keeps its
  in-flow sticky bar (now also solid) and needs no reservation.
  The public site's fixed header was checked and already reserves
  its height (`pt-16` on the content wrapper) — unchanged. The
  bar's contents were then redesigned outright (user's circled
  Broadcast screenshot: "Ei sob conflict thik koro" — the section
  title truncated to "BROADCA…" and collided with the avatar):
  below 1024px the bar now carries ONLY the brand on the left and
  avatar + logout on the right — the section title is removed from
  the mobile bar entirely (every page already has its own H1) and
  the user name is hidden (avatar initial alone); nothing in the
  bar can truncate or overlap even at 320px. The desktop shell
  keeps the title + user name in its top bar, where there is room,
  and small-phone spacing is tightened (≤640px). (b) The Configs pill
  sub-navigation wrapped as ragged uneven pills; it is now the
  same uniform grid language (equal cells, 2 per row on phones,
  4 from 768px up, active pill filled mint). Broadcast's two-pill
  mode switch shares the classes and fills its row of two.
- **2026-12-09 — List-page coin reorder** (user order: sitting on
  `/admin/coins/` itself, change the coins' display order there;
  the Order field inside Edit stays). Each visible coin row carries
  a slim rail on its left edge (`.adm-coin-rail`): a drag grip
  (the row becomes draggable only while the grip is held) plus
  ↑ / ↓ step buttons with 36px targets, first/last disabled at the
  ends. Dropping or stepping posts the visible ids in their new
  order to `POST /admin/coins/reorder/`, which merges them into the
  full list — the submitted sequence replaces the visible
  subsequence of all coins sorted by the existing `order` column,
  so hidden coins keep their exact slots — and renumbers 0..n-1.
  A payload whose id set no longer matches the visible set is
  refused (`{ok: false}`) and the client reloads, so the page never
  shows an order the database does not have. The public home list
  already sorts by the same `order` column, so the admin visible
  order and the public order always match. The Hidden coins section
  has no reorder controls. Tests: `tests/admin_orders.rs` (merge
  around a hidden coin + renumbering, admin props follow, stale
  payload refused without moving anything, non-admin forbidden,
  public home order follows).
- **2026-12-09 — Telegram-based forgotten password for the web admin
  panel, the user's own design** (user order: "Telegram diye
  forgot-password feature banao", then the user's revised design the
  same day, which supersedes an earlier linked-profile draft before
  it ever shipped). The original relied on Django admin's email
  password reset; this app has **no mail channel — Telegram is its
  channel**. Design: there is **no "forgot password" link on the
  login page**. Inside the panel, the Dashboard carries a **Security
  card** where the signed-in admin saves their **recovery Telegram
  ID** (`users.recovery_telegram_id`, migration `000012`) and copies
  the recovery URL — the advisory reads, in the user's sense:
  "Password vule jaoyar age telegram id ebong forgot password link
  ta copy kore rekhe din" (save the Telegram ID and the recovery
  link BEFORE you ever forget). The recovery page lives at the
  unlinked **`/admin/forgottenpassword`** URL (both slash spellings
  exempted from the admin guest gate). It accepts a **username or
  user ID**; on a match with an admin who has a recovery ID saved it
  generates a 6-digit code, stores only its SHA-256 hash
  (`admin_password_resets`, migration `000011`: user_id, code_hash,
  expires_at, attempts, used_at), and sends the code via the bot to
  the **saved** ID (a linked TelegramProfile does NOT substitute).
  Rules: 10-minute expiry, single-use, at most 5 verification
  attempts (wrong tries increment `attempts`), a fresh code
  invalidates earlier unused ones, resend cooldown 1/minute and cap
  5/hour per account; both POSTs throttled 10/min like the login
  POST. The reset step (same page) verifies hash + expiry +
  attempts; on success it sets the new password, burns the code,
  deletes the user's other outstanding codes and all their
  `bot_admin_sessions`; other **web** sessions are invalidated by
  the framework itself (each session carries a fingerprint of the
  password hash, so a changed hash fails their next request —
  framework behaviour, not app code). Every response is generic
  ("If that admin account exists and has a recovery Telegram ID
  saved, a reset code has been sent." / one generic "Invalid or
  expired code.") — no account enumeration; a match without a saved
  ID sends nothing and is logged server-side (recovery stays
  owner-assisted). Tests: `tests/admin_forgot.rs` (11: both URL
  spellings render for guests + old path 404, happy path with
  new/old password login checks, saved ID wins over a linked
  profile, match by user ID, wrong code + attempts counted, expired
  rejected, reuse rejected, non-admin / no-saved-ID / unknown
  username all generic with zero Telegram sends, Security-card save
  endpoint incl. non-numeric rejection and non-admin 403).
  **Amendment 2026-12-09 (later the same day):** the user ruled the
  recovery page works by **Telegram ID only** — "sudhu telegram id
  dilei kaj korbe, na hole je kew sudhu sudhu request pathate
  thakbe server problem hobe" (with a guessable username/user ID,
  anyone could spray meaningless requests at the server). The lookup
  now matches `users.recovery_telegram_id` + `is_admin` only;
  username/email/DB-id inputs create nothing and send nothing. The
  flow is also **two pages** (user: "ei page e code pathabe ebong
  reset code confirm hole porer page e jabe"): page 1 sends the code
  AND confirms it — a correct code stores the confirmed reset in the
  session (code NOT yet burned) and redirects to page 2
  (`/admin/forgottenpassword/password/`), which takes only the new
  password + confirmation; submitting sets the password and only
  then burns the code (expiry re-checked at that step). Page 2
  without a confirmed session state bounces to page 1. Tests:
  `tests/admin_forgot.rs` reworked to the ID-only two-page walk
  (wrong code burns an attempt on page 1, password page requires
  confirmation state, expiry enforced at both steps, username/user
  ID trigger nothing).
- **2026-12-09 — Submitter IP recorded on Instagram submissions**
  (parity gap found by the original-code research,
  `INSTAGRAM-RESEARCH.md` §3; user order: "jwgula missing oigula
  add kore deo"). The source stores `request.META['REMOTE_ADDR']`
  on every `Submission` (`instagram_work/views.py`); the port
  created submissions with `ip_address: None` even though the
  column exists (migration `000003`). `submit_store` now takes
  `ValidRequest<SubmitInput>` (the framework's documented pattern
  for handlers that need the request alongside validated input,
  `docs/validation.md` — "reading the request with the input",
  whose own example is an `ip_address` column) and stores
  `request.ip().to_string()`. `Request::ip()` returns the
  proxy-reported client address when proxies are trusted
  (`TrustProxies` middleware) and the direct peer address
  otherwise; this app configures no trusted proxies, so it records
  the direct peer — the same value Django's `REMOTE_ADDR` carried
  (e.g. `127.0.0.1` behind the local tunnel). No schema change;
  parsing, dedup, payments and the Group-2 forward are untouched.
  Test: `tests/instagram.rs` (`submit_dedups_and_links_payments`
  posts with `.with_ip([203, 0, 113, 7])` and asserts the stored
  `ip_address`; the default-IP resubmission asserts `127.0.0.1`).
- **2026-12-09 — Process-report SEND path restored to same-to-same**
  (user report: the report send system "ager moto nai" — forensic
  comparison of `process_report_view` + `send_user_payment_report`
  against `admin_instagram::report_process` +
  `telegram::send_user_payment_report`). Five genuine divergences
  found and fixed:
  1. **Admin success flash was missing.** The source flashes
     `Payment reports sent to {N} user(s) via Telegram.` whenever
     N > 0; Django messages survive the workbook-download response
     and surface on the next admin page. The port only wrote the
     count to stderr. Now `inertia::flash("status", …)` with the
     exact source wording (the Inertia handoff persists through the
     download response the same way); no flash when N = 0, as in
     the source.
  2. **DM amounts lost their `:.2f` format.** The source renders
     `৳{rate:.2f}` / `৳{total:.2f}`; the port passed the raw
     Decimal string (e.g. `2.5`, or `2.500000` for a 6dp tier). The
     DM now receives both amounts rounded to 2 places, matching the
     source's visible format.
  3. **Workbook money cells were text.** The source writes Total
     OK as an int cell and Rate/OK / Total Payment as float cells;
     the port wrote every cell as a string, so the columns could
     not be summed in Excel. The builder (extracted as
     `payment_report_workbook`) now writes those three columns with
     `write_number`. The white zebra fill also sat one row off
     (port: Excel rows 3, 5, …; source: rows 2, 4, 6, …) — now on
     the source's rows.
  4. **Deactivated payment methods vanished from DMs.** The source
     builds each user's payment map from all payments regardless of
     the method's `is_active`; the port resolved method names only
     among active methods, so a deactivated method printed as an
     empty name in the DM. Names are now resolved against all
     methods (workbook columns still come from the active set, as
     in the source).
  5. **DM payload dropped `disable_web_page_preview`.** The source
     sends it `true`; the port omitted it. Restored. Also aligned:
     the username → chat-id map now lets the last submission's
     profile win, as the source's overwriting dict does (the port
     kept the first).
  Verified already-identical, no change: OK-list parsing (.txt
  lines / .xlsx every cell, lowercased), the two error flashes
  ("Please upload a file." / "Only .txt or .xlsx files are
  accepted."), bad-date fallback to the session target date,
  reset-then-re-mark order, per-username aggregation, the pricing
  rule (incl. the ignored `max_count`), workbook headers/filename/
  column widths, DM text/template/recipient rule (linked profile +
  OK > 0), DM failures silently reducing the sent count, and no
  `ProcessedReport` row being created. One difference kept on
  purpose: a corrupt `.xlsx` OK list makes the source raise an
  unhandled 500; the port flashes "Could not read the Excel file."
  and redirects back — a graceful error instead of a crash, in line
  with the port's submit-flow handling.
  Tests: `tests/admin_instagram.rs` —
  `process_report_sends_payment_dm_and_flashes_count` (exact DM
  payload incl. text via the stubbed transport, download filename,
  flash on the next page),
  `process_report_without_oks_sends_nothing_and_flashes_nothing`,
  `process_report_dm_names_deactivated_payment_methods`; unit test
  in `admin_instagram.rs` asserts the workbook's money cells are
  numeric.
- **2026-12-09 — Admin Analytics section + Security becomes its own
  section** (user order: "Admin panel e analytics diye dio sundor
  kore; security dashboard e deoa lagbe na; configs er por security
  section toiri koro"). Two panel additions with no source
  counterpart (the source has no analytics page):
  1. **Analytics** at `/admin/analytics/`, nav right after Dashboard
     (desktop sidebar; in the mobile More sheet — the bottom tab bar
     keeps its four fixed tabs). Every number is computed from the
     live tables per request: total orders, approved revenue (sum of
     approved `total_amount`), Telegram profiles, broadcast messages
     sent (sum of `sent_count`), total Instagram OKs, coin count; a
     14-day orders chart and a 14-day submissions chart with
     **Asia/Dhaka day boundaries** (stored UTC timestamps converted
     into that zone before bucketing — the framework clock itself is
     UTC-only, `docs/time.md`); an order-status split
     (pending/approved/cancelled); and a per-coin orders + approved
     table. Pure CSS bars, no chart library; empty states render
     zeroed with "No orders in the last 14 days." Tests:
     `tests/admin_analytics.rs` (seeded two-day aggregates via clock
     travel, empty-DB render, non-admin 403).
  2. **Security** at `/admin/security/`, nav after Configs in both
     shells (mobile: More sheet). The password-recovery card moved
     off the Dashboard unchanged — same advisory text, same form,
     same `POST /admin/security/recovery-telegram/` endpoint; the
     save handler now redirects back to `/admin/security/` instead of
     `/admin/` so the flash lands on the page holding the form. The
     Dashboard keeps its stat cards, needs-attention links and
     recent orders, and no longer receives the
     `recovery_telegram_id` prop. Tests: the save-flow test in
     `tests/admin_forgot.rs` now targets the Security page (valid
     save, non-numeric rejection, non-admin 403 on both the page and
     the endpoint) and asserts the Dashboard prop is gone.
  3. **Removed the same day:** the Analytics section (item 1) was
     removed on the user's later order ("Analytics lagbe na",
     2026-12-09) — route, handler, page component, both nav entries,
     the `.ana-*` chart CSS and `tests/admin_analytics.rs` deleted;
     `/admin/analytics/` now returns 404. The Security move
     (item 2) stands unchanged.

## Upgrades

- **2026-12-09 — laravel-rust 0.2.0 → 0.3.0** (user order: "Wave shesh
  holei 0.3.0 upgrade koro", applied after the A–K wave shipped).
  Followed `.agents/skills/upgrading-laravel-rust` and the 0.3.0
  bundled `docs/upgrade.md` in full. Applied: (1) unified database
  API — `laravel::db::AnyTransaction` → `laravel::db::Transaction` in
  all 8 handwritten migrations (the cache/jobs tables use `tables!()`
  macros); full-text search for the guide's rename list
  (`AnyConnection`, `AnyQuery`, `AnyRow`, `AnyQueryResult`,
  `AnyResultSet`, `connection_for`, `default_connection_for`,
  `db::sqlx`, `sqlx::`, `*ConnectOptions`, `Backend`) found NO other
  hits in `src/`, `database/`, `tests/`; the in-repo
  `database-and-models` skill example was synced to the new names.
  (2) Fallback cleanups — the web fallback's
  `.without_middleware::<PreventRequestForgery>()` workaround removed
  (the same exemption on the tg-login and webhook routes is NOT a
  workaround — Telegram posts there carry no CSRF token — and stays);
  the api.rs fallback removed so the framework's JSON 404 answers
  unknown API URIs. (3) CSRF behaviour change — token mismatches now
  return **403 + `TokenMismatch` + `X-CSRF-Error` header** instead of
  419; the app had no 419/Page Expired handling anywhere (searched
  `src/`, `tests/`, `resources/`), so nothing to migrate. (4)
  PostgreSQL binding casts — no raw SQL with unhinted parameters
  exists in the app (the workstream-E user search filters in memory),
  so no `$1::text` fixes were needed. `DATABASE_URL` handling is
  unchanged in 0.3.0, so the session fix keeps working (the
  `session_database` test guards it). Noted behaviour change: the
  server now closes idle connections after 75 s (`SERVER_IDLE_TIMEOUT`
  can raise it if a proxy ever needs longer).

## Hosting decision: SQLite for local development (user ruling 2026-12-09)

Hosting decision only — **not** an app-behaviour change. Local
development hosting on this VM runs on **SQLite** (user ruling
2026-12-09 20:49 +06: "local development we will use sqlite; in the
end we will use, after full completion, postgres and verify
everything"). Rationale: VM replacements wipe everything outside
`~/workspace`, including the PostgreSQL install and its data; the
SQLite database file lives at `~/workspace/mih-host/data/mih.db` and
survives.

- The binary compiles both drivers (`database-postgres` +
  `database-sqlite` features, the combination shown in the framework's
  own `docs/database.md`); the driver is chosen by the `DATABASE_URL`
  scheme at runtime (`DB_CONNECTION=sqlite` +
  `sqlite://…` locally).
- CI gained a `Rust (SQLite)` job (full test suite against SQLite)
  and an `Artifact SQLite` job (`metaincomehub-rs-sqlite-<sha>`
  tarball) alongside the unchanged PostgreSQL jobs.
- All migrations and queries were already driver-agnostic (framework
  schema builder + typed queries; no raw SQL anywhere in `src/` or
  `database/`), so no migration behaviour changed on either driver.
- **PostgreSQL remains the final production target.** At full
  completion the app will be deployed on PostgreSQL and everything
  re-verified there; until then the PG path stays fully supported and
  CI-green.

## Parity status
- (a) Closable: **EMPTY — all items above are checked.** Full parity reached
  in CI run **48139279800** (2026-12-08, commit `252ba7c`): Rust job green
  (fmt + clippy `-D warnings` + **58 tests, 0 failed** — 8 lib unit, 6 admin
  Instagram, 5 admin orders, 7 broadcast, 4 coin image, 8 coins, 5 Instagram,
  4 links, 4 payments, 6 telegram auth, 1 api), Frontend job green (oxlint +
  oxfmt + tsc), Artifact job green. The artifact
  (`metaincomehub-rs-252ba7c…`, sha256 verified, ELF x86-64) was downloaded
  and hosted locally against PostgreSQL 16: all 7 migrations ran; `/up` 200,
  guest `/` 302 → `/require-telegram`, `/require-telegram/` 200, `/banned/`
  200; the served CSS bundle carries the project theme (#0a0e17, #00e68a,
  Space Grotesk + Outfit).
- (b) Live-proof only: real Telegram bot token/session + webhook registration
  against the live bot, production Postgres hosting, Cloudflare tunnel
  verification (this VM's egress blocks port 7844 — cloudflared pre-checks
  FAIL for QUIC and TCP; DNS `mih.turjaun.xyz` is prepared and returns 530
  until a tunnel connects from an open network), the jerinshop7 GitHub
  account (does not exist; work lives in turjaun985123/metaincomehub-rs and
  is transferable), and any other post-zip live-only features beyond the
  three evidenced ones (bot /admin + broadcast, coin photos) — none invented.
- (c) Framework-blocked: none.

## Audit fixes wave 3 (2026-12-10)

CI / config / repo hygiene only — no app-code behaviour changes, except
the Cargo feature trim noted below. Driven by the dependency +
configuration audit (`audit-deps-config.md`, findings F-D1, F-D3, F-C1,
F-C5, F-C9, F-H1):

- **F-D1** — new `advisories` CI job: RustSec check via
  `rustsec/audit-check@v2` plus `npm audit --audit-level=high`; new
  `.github/dependabot.yml` (cargo + npm + github-actions, weekly).
  The job carries `checks: write` (audit-check posts a check run);
  its `contents` stays read-only.
- **F-C9** — CI top-level `permissions` scoped to `contents: read`;
  `contents: write` only on the `artifact` job (its tag-only release
  step). Artifact uploads use the artifacts API and need no write.
- **F-H1** — `.gitignore`: `.env.*` ignored with `!.env.example`
  exception; `*.sqlite`, `*.sqlite3`, `*.db`, `*.log` ignored.
- **F-C1/F-C5** — `.env.example` ships `APP_ENV=production` /
  `APP_DEBUG=false` and pins `SESSION_SECURE_COOKIE=true`,
  `SESSION_HTTP_ONLY=true`, `SESSION_SAME_SITE=lax` (env names verified
  against laravel-rust-core 0.3.0 `src/config/session.rs`). HOSTING.md
  gained an explicit production-hardening step and its stale
  "Requires PostgreSQL" line now matches the SQLite local-hosting
  ruling.
- **F-D3** — `laravel-rust` features trimmed to `database-postgres` +
  `database-sqlite`; `redis` and `sqs` (and the AWS SDK stack sqs
  dragged in) dropped — all shipped defaults are database-backed and
  nothing in `src/` selected them.

## Audit fixes wave 1 (2026-12-10)

Coins / Telegram / bot / auth fixes from the 2026-12-09 audit
(`AUDIT-2026-12-09.md`). Behaviour changes:

- **B-H1** — `orders.coin_amount` widened to decimal(18,6)
  (migration `2026_12_10_000014`, mirroring 000010) and the order
  amount is exact Decimal end-to-end: the K input is parsed as
  Decimal and scaled ×1000 in Decimal (2.675K now stores exactly
  2675 raw and prices ৳133.75 at ৳50/K; an order at exactly a
  1.000001K tier start succeeds). `Order.coin_amount` and
  `OrderMessageParts.coin_amount` are Decimal; group captions and
  status DMs format K from Decimal with the established display
  format; success/search props carry the amount as a normalized
  decimal string (display unchanged).
- **S-F1** — the Telegram webhook fails closed: when the bot token
  is configured but `TELEGRAM_WEBHOOK_SECRET` is unset/empty, every
  webhook request is rejected 403 (error logged) instead of being
  processed unauthenticated.
- **S-F2/B-H6** — bot `/admin` hardening: handled only in private
  chats (ignored in groups/channels), and failed logins are
  throttled per Telegram ID — 5 failures within 15 minutes lock
  further attempts (generic reply, no credential check) until the
  window passes; a successful login clears the counter. The counter
  is an in-process `Mutex<HashMap>` (single-instance app; the
  framework cache store is database-backed and this guard is
  best-effort per-process by design).
- **S-F3/B-H2+B-H3** — webhook order callbacks: the callback's chat
  must equal the configured group chat id, otherwise the callback is
  ignored; only a PENDING order may transition — approve/reject on a
  non-pending order answers the callback but edits nothing and sends
  no seller DM.
- **B-H4a** — when the order insert fails on the screenshot-hash
  UNIQUE backstop (sibling migration), `submit_order` returns the
  same friendly duplicate-screenshot outcome as the pre-check
  instead of a 500 (constraint errors are recognised by the
  `screenshot_hash` column name both drivers report).
- **S-F5** — the order success page enforces owner-or-admin like
  the screenshot proxy (404 otherwise).
- **S-F6** — tg-login honours `next` only for local paths (starting
  with `/`, not `//`); anything else falls back to `/`.
- **S-F9** — the scaffold `example-channel` broadcast authorization
  (which allowed every user) is removed; nothing publishes to it.
- **B-M3** — forgotten-password: if the reset-code DM is not
  delivered (Telegram returns no message, or the send errors), the
  just-created reset row is deleted so the resend cooldown and
  hourly cap only count delivered codes, an error is logged, and an
  immediate retry is allowed. The user-facing generic message is
  unchanged.
- **B-M1/B-M2 (logging half)** — `send_order_status_notification`
  logs an error with order context when the seller DM is not
  delivered, and `send_excel_to_group` now checks the HTTP status
  and Telegram `ok` field and logs failures instead of discarding
  the result. No behaviour change beyond logging.
- **B-M4** — `fmt_timestamp` renders in Asia/Dhaka (stored UTC
  timestamps are converted with `Timestamp::in_tz` before
  formatting); existing format strings unchanged.
- **P-M1 (trivial half)** — the order screenshot proxy sends
  `Cache-Control: private, max-age=3600`.

## Audit fixes wave 2 (2026-12-10)

Admin / Instagram / broadcast / performance fixes from the
2026-12-09 audit (`AUDIT-2026-12-09.md`). Behaviour changes:

- **Migrations 000015/000016** — indexes on `orders(user_id)`,
  `submissions(user_id)`, `telegram_profiles(user_id)`,
  `submissions(session_id, target_date)` and
  `submission_rows(submission_id)`; `orders.screenshot_hash` is now
  UNIQUE (the DB backstop for the global screenshot dedup the order
  flow already assumed; NULL hashes stay exempt on both drivers).
  `order_payments.amount` widened to decimal(18,6) (B-M7), mirroring
  000010 — per-payment amounts now keep 6dp like order totals.
- **B-H2 (admin half)** — admin quick-action and bulk order actions
  transition only PENDING orders, via a conditional update: a stale
  action on a decided order changes nothing, sends no seller DM, and
  reports itself as not-transitioned; the bulk count is the number
  actually transitioned.
- **B-H5** — broadcast delivery claiming: the admin send endpoint
  claims the broadcast with ONE conditional update
  (`services::broadcast::claim_for_sending`) and only the winner
  dispatches the job; `process_chunk` claims its chunk's deliveries
  in one conditional bulk update (queued → sending, stamped with the
  chunk's microsecond claim time) and sends exactly the rows it
  claimed; non-final outcomes release the claim back to queued, and
  claims untouched for over 10 minutes are reclaimed at chunk start
  (crash recovery). Pacer (34 ms), 25-way concurrency, 250-row
  chunks, 429 handling and counter recomputation are unchanged. The
  bot callback confirm path still uses its check-then-update flow
  (sibling file; it can adopt `claim_for_sending` the same way).
- **P-H6/B-L7** — broadcast creation inserts deliveries in bulk
  chunks of 500 inside ONE transaction (a mid-creation failure rolls
  back instead of leaving an overstated draft), and the compose
  page's audience size is a COUNT query.
- **B-H7** — an OK-list .xlsx whose sheet cannot be range-read now
  aborts the report run with an error flash BEFORE any reset/re-mark;
  previously it silently wiped the day's OK marks behind a
  successful-looking report.
- **P-H3** — report processing is set-based: the session-date's rows
  load once, the is_ok reset and re-mark are one UPDATE each, and
  ok_count is recomputed per submission from the grouped counts.
  DM sends, flash text and the workbook output are unchanged.
- **S-F4/B-M16** — submission workbooks over 10,000 parsed rows are
  rejected with a form error (nothing stored); the report upload
  gained the same 10 MB size cap as the submission path.
- **P-H5/B-H4b** — submission dedup fetches the session-date's
  existing usernames with ONE subquery-shaped load, and the dedup
  check plus submission/payment/line creation run in ONE
  transaction, so concurrent submits cannot both pass the check.
- **P-H1** — the admin Orders list filters, counts and paginates in
  SQL (per-status COUNTs, LIMIT/OFFSET); text search uses the query
  builder's case-insensitive `contains` (LIKE/ILIKE), preserving the
  previous lowercase-substring semantics without raw SQL; the page
  slice's coins/profiles are batch-loaded (2 queries, no per-row
  lookups). Props shape unchanged.
- **P-H2** — the admin Users list searches and paginates in SQL
  (name/email matches resolved via a user-id pluck; a digits-only
  query also matches telegram_id as text, preserving the old
  substring-on-decimal behaviour); per-page order/submission counts
  come from ONE grouped query per table over the page's user ids.
- **P-M2/P-M3** — the dashboard's broadcasts_sent is a SQL SUM;
  the broadcast detail page loads only its deliveries' profiles.
- **P-M4** — the submissions list applies `?q=` in SQL before the
  200-row cap (older matches are no longer silently missed).
- **B-M8** — numeric Excel cells that are integral now format
  without the `.0` suffix when a submission is stored ("12345",
  matching the report matcher's formatting), so numeric usernames
  dedup and match OK lists identically.
- **B-M12** — malformed `tiers_json` / `receivers_json` (coin save)
  and `tiers_json` / `columns_json` (session save) are validation
  errors that change nothing, instead of parsing to an empty list
  that deleted all existing children on save.
- **B-M15** — the download and payment-report workbook builders
  propagate write errors; the handlers flash an error instead of
  panicking, and a failed save no longer serves a zero-byte 200
  download.

## Admin change password (user report 2026-12-10)

- The custom panel had no way to change the admin password (the
  source's Django admin did — this restores that capability).
  `/admin/security/` now carries a **Change password** card above
  Password recovery: current password + new password + confirm,
  posting to `POST /admin/security/change-password/` (admin-only,
  throttled 10/min like the login POST).
- The current password is verified against the account hash first;
  a wrong one flashes an error and changes nothing. New-password
  rules are the forgotten-password flow's, word for word (at least
  8 characters; confirmation must match).
- Success uses the framework's `auth.update_password`: this session
  stays signed in (fingerprint refreshed), every other web session
  is signed out on its next request, and bot admin sessions plus
  outstanding reset codes are dropped — the same cleanup a
  completed reset performs. The forgotten-password flow, recovery
  ID form and login are untouched.

## Audit open Mediums closed + change-password audit (2026-12-11)

User order: fix the remaining open Medium findings from the
2026-12-09 audit and audit the new change-password feature. No
user-visible behaviour changes except where noted; the 8 audit
decisions owed by the user were left untouched.

- **B-M9** — coin token/hide toggles and the session toggle are
  compare-and-swap flips (conditional update on the value read,
  bounded retry); coin reorder runs read-validate-write in one
  transaction with the coin rows locked. Concurrent clicks each
  flip exactly once; concurrent reorders serialise.
- **B-M10** — Telegram get-or-create creates user+profile in one
  transaction, adopts a pre-existing orphan `tg_<id>` user, and a
  unique-constraint loser re-reads the winner's profile instead of
  500ing.
- **B-M13** — webhook `update_id` dedup store
  (`processed_telegram_updates`, migration 000017): claim before
  processing, stamp on success, release on error so redelivery
  retries; a duplicate of a completed update is acknowledged
  without side effects, an in-flight duplicate gets 503 so
  Telegram redelivers, stale claims (>5 min) can be taken over,
  rows pruned after 7 days.
- **P-M1 (remainder)** — all four Telegram media proxies (order
  screenshot, coin photo, broadcast photo, work-method thumbnail)
  stream chunk-by-chunk instead of buffering whole files, and the
  resolved `getFile` path is cached server-side for 50 minutes
  (keyed by a hash of token+file_id), so repeat views skip the
  Bot API round-trip. Cache headers unchanged (screenshot private,
  others public, 1h).
- **P-M5** — cascade deletes are set-based in FK order with
  chunked IN lists inside one transaction: coin delete,
  coins delete-orders, submissions delete-except-last, and the
  coin/session children replacement deletes.
- **P-M7** — bulk order approve/cancel dispatches one
  `NotifyOrderStatuses` queue job for the transitioned orders
  instead of awaiting a Telegram round-trip per order in-request.
  (The queue worker must be running for seller DMs, as with
  broadcasts — HOSTING.md already requires it.)
- **D-M4** — `Referrer-Policy: strict-origin-when-cross-origin` on
  web+api responses; HSTS `max-age=31536000` (no
  includeSubDomains/preload) when the request arrived over HTTPS
  directly or `APP_URL` is https (the tunnel deployment). Bare `/admin` now keeps
  `X-Frame-Options: SAMEORIGIN` like `/admin/*`; Telegram
  frame-ancestors on public pages unchanged.
- **Change-password audit** — checked: admin-only (guest →
  panel login, non-admin → 403), CSRF-protected (not one of the
  two exempt routes), throttle 10/min keyed by authenticated user
  (per-account guessing cap; lockout affects only this endpoint),
  current-password error reveals nothing beyond the caller's own
  account, session fingerprint behaviour (this device stays,
  others out), bot sessions + reset codes dropped, recover.sh
  insert-only seed (panel-changed password survives recovery;
  fresh DB still seeds). Fixed: password length counted in
  characters not bytes (a 4-character Bengali password previously
  passed the 8-character rule — same fix in the reset flow),
  >72-byte passwords rejected (bcrypt silently truncates),
  new == current rejected, and verify+update+revocations are one
  transaction with the user row locked and set-based revocation
  deletes.
- Evidence: HEAD `7314633`, CI run 48789790198 job-level — Rust ✓,
  Rust (SQLite) ✓, Frontend ✓, Artifact ✓, Artifact SQLite ✓,
  Security audit ✓, Dependency advisories ✗ (known npm item,
  decision 8). SQLite artifact sha256-verified and deploy-prepared
  at `~/workspace/mih-host/app/metaincomehub-rs-sqlite-7314633/`
  (.env carried, live DB preserved, recover.sh repointed; migration
  000017 runs on next start). Site left OFF per user order.

## Deep backend analysis wave — fast + hot reload + realtime (2026-12-11)

User order: "Deep analysis on end to end backend making it fast hot
reload realtime updates". Full analysis (request lifecycle, query
counts per surface, framework capability evidence, ranked proposals):
goal files `BACKEND-DEEP-ANALYSIS-2026-12-11.md`. Behaviour identical
except the realtime additions; no endpoint semantics changed.

- **Realtime (SSE)**: `GET /admin/events/` — framework
  `EventStream` behind the admin gate + `is_admin` re-check (guest →
  panel login, non-admin → 403). Named events `orders`
  {pending, latest_order_id} and `broadcast` {id, status, sent,
  failed, blocked, total}, change-only, initial snapshot, heartbeat,
  bounded ~10 min stream with EventSource auto-reconnect. AdminLayout
  shows a pending-orders badge (sidebar + mobile tab) and re-emits
  events; BroadcastShow reloads on its broadcast's progress event,
  keeping 3 s polling only as stream-down fallback. Reverb/Echo
  deliberately not used: it needs a second always-on server + port +
  tunnel route this hosting doesn't have (decision D3 in the report).
- **Per-request diet (audit P-M6 closed)**: profile lookup memoized
  per request (`#[laravel::once] profile_for_user`, shared by both
  gates, Inertia share, order form/submit, banned page — 3-4 queries
  → 1); shared props skip telegram_user/social_links on `/admin/*`
  (admin shell never renders them); social links, home buttons and
  the gate bot-link cached 1 h with explicit forget on Configs CRUD.
- **Batching**: coin_views 2N → 2 queries; dashboard grouped status
  counts + batch recent orders (23 → ~11 queries); submissions
  download workbook lines batch-loaded chunked (audit P-M8 closed).
- **Compression**: tower-http gzip layer (framework docs' Tower
  pattern); default predicate excludes SSE + images.
- **Cache store**: `.env.example` CACHE_STORE=memory (single-server
  hosting; admin invalidation is in-process). Revisit for
  multi-instance PostgreSQL hosting (decision D2).
- **Hot reload**: already wired (`npm run dev` = nodemon backend
  restart + Vite HMR; `laravel dev` equivalent) — now documented in
  HOSTING.md with the local .env recipe. Dev-only, no prod impact.
- Open user decisions from the report: D1 order-submit spawn vs
  inline Telegram send (reverses Workstream K), D2 Redis at PG
  hosting, D3 Reverb, D4 user-side realtime.
- Evidence: HEAD `e9f679a`, CI run 48799513695 job-level — Rust ✓,
  Rust (SQLite) ✓, Frontend ✓, Artifact ✓, Artifact SQLite ✓,
  Security audit ✓, Dependency advisories ✗ (known npm item).
  SQLite artifact sha256-verified, deploy-prepared at
  `~/workspace/mih-host/app/metaincomehub-rs-sqlite-e9f679a/` (.env
  carried with CACHE_STORE=memory, live DB preserved untouched,
  recover.sh repointed; migration 000017 still pending next start).
  Site left OFF per user order.

## Decision D1 shipped — order submit respond-first (2026-12-11)

User approved D1 from the deep backend analysis on 2026-12-11
("D1 approve — order submit fast koro, sending marker shoho"),
reversing Workstream K's inline-await design. Order + payment rows
commit, the response returns immediately, and the Telegram group
send runs in `laravel::task::background` holding the screenshot
bytes in memory only (never on disk — the main rule stands; a
queued job still cannot hold the bytes).

Marker semantics (migration 000018, both drivers):
`orders.group_send_state` is persisted as 'sending' (with
`group_send_started_at`) BEFORE the response, then resolved by the
background task to 'sent' (file_id stored, error cleared) or
'failed' (Telegram reason in `group_send_error`, Workstream K
never-silent rule kept). Panics inside the send are caught via the
inner join handle and recorded as failed; if background admission
itself is refused (shutdown), the marker resolves to failed with
that reason. Admin order detail + list show sending… (with since
time) / sent / failed distinctly; legacy inline-era rows (empty
marker) derive sent/failed from file_id/error.

Process-death trade-off, stated plainly: if the process dies
mid-send (hard kill, VM replacement — graceful shutdown waits for
background work), the screenshot bytes are lost and the order's
marker stays on 'sending' forever. That stuck marker is the point:
the loss is visible in the admin panel ("ask the seller to send it
again") instead of the original silent failure. It is deliberately
never auto-cleared.

Tests: the two Workstream K inline tests were rewritten to the new
contract with equal-or-stronger assertions (submit returns in
<1.5 s against a 3 s-delayed fake Telegram send; marker then
resolves to 'sent' with file_id, or 'failed' with the recorded
error), plus admin-props coverage of sending/sent/failed and both
legacy derivations.
- Evidence: HEAD `f979dea` (implementation `de35284` + fix rounds
  `c2e08c9`, `f979dea`), CI run 48815675551 job-level — Rust ✓,
  Rust (SQLite) ✓, Frontend ✓, Artifact ✓, Artifact SQLite ✓,
  Security audit ✓, Dependency advisories ✗ (known npm item).
  SQLite artifact sha256-verified, deploy-prepared at
  `~/workspace/mih-host/app/metaincomehub-rs-sqlite-f979dea/` (.env
  carried from e9f679a, live DB preserved untouched, recover.sh
  repointed; migrations 000017 + 000018 apply on next start).
  Site left OFF per user order.

## Terminology ruling — buyer = owner, seller = user (2026-12-11)

User ruling 2026-12-11: "ekhane buyer ami ar seller holo user" —
the BUYER is the owner/admin; the SELLER is the user. Users sell
coins and Instagram work TO the owner. Any copy calling the user
the "buyer" (or the owner the "seller") is wrong and must be
flipped; future copy must use seller for the user.

Sweep of src/, resources/js/, tests/ (case-insensitive
buyer/seller, every hit reviewed in context):
- User-facing fixed: Admin/OrderDetail.tsx D1 sending banner
  "ask the buyer to send it again" → "ask the seller to send it
  again"; Admin/Coins.tsx reorder hint "the order buyers see" →
  "the order sellers see"; telegram.rs status-DM failure log
  "not delivered to the buyer" → "…to the seller".
- Comments/doc comments flipped: admin.rs (bulk notifications),
  coins.rs (callback no-op + notify), telegram.rs
  (notify_order_status, send_order_status_notification),
  jobs/notify_order_statuses.rs.
- Test fixtures/identifiers renamed buyer → seller throughout
  (coins.rs, admin_orders.rs, audit_mediums.rs,
  realtime_perf.rs, telegram.rs unit test) with assertions
  updated at equal strength (incl. mask_username("seller") ==
  "s****r").
- Already correct, kept: Coins/Detail.tsx `.seller-note` tip
  (addressed to the selling user; class name from the source
  template).
- No behaviour, route, or schema change. Earlier entries in
  this file that said "buyer DM" etc. were updated to the
  corrected terminology in the same sweep.
- Evidence: HEAD `c4ba3cb` (sweep `b5a9cbe` + mask-assertion fix
  `c4ba3cb`), CI run 48818471727 job-level — Rust ✓,
  Rust (SQLite) ✓, Frontend ✓, Artifact ✓, Artifact SQLite ✓,
  Security audit ✓, Dependency advisories ✗ (known npm item).
  SQLite artifact sha256-verified, deploy-prepared at
  `~/workspace/mih-host/app/metaincomehub-rs-sqlite-c4ba3cb/`
  (.env carried from f979dea, live DB preserved untouched,
  recover.sh repointed; migrations 000017 + 000018 still apply
  on next start). Site left OFF per user order.
