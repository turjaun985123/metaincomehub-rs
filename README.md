# MetaIncomeHub — Laravel for Rust

Full same-to-same port of the MetaIncomeHub Django 6.0.5 app to **Laravel for Rust
(`laravel-rust` 0.2.0)**, with a **custom admin panel** and the project's own theme
(dark `#0a0e17`, mint `#00e68a`, Space Grotesk + Outfit) across site and admin.

- Parity tracker: [PARITY.md](PARITY.md)
- Hosting: [HOSTING.md](HOSTING.md) — **Build/test: CI only. Host: the downloaded CI artifact.**
- Stack: Rust 1.100.1 · Laravel CLI 0.5.1 · laravel-rust 0.2.0 · PostgreSQL · Inertia + React + Tailwind v4
- Features: Telegram WebApp login + ban gate, coin ordering with Telegram bot
  notifications, Instagram-work submissions with Excel reports, payment methods,
  links hub, bespoke admin panel.

Secrets live only in `.env` (see `.env.example`). Never commit a real token.
