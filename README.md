# Auto Loan Simulator

A robust **auto loan amortization simulator** with capital contributions,
insurance financing, and two payoff strategies (reduce term / reduce payment).
Written in **Rust**, with two frontends:

- **Terminal CLI** (the original interactive program)
- **Static web app** compiled to **WebAssembly** — 100% client-side, with
  charts (ECharts), yearly/monthly tables and CSV export. Amounts in Mexican
  pesos (MX$).

No data ever leaves the browser.

## Project structure

```
auto_credit/
├── Cargo.toml              # Workspace root
├── .github/workflows/
│   └── deploy.yml          # CI: tests → wasm build → GitHub Pages deploy
├── core/                   # Pure simulation logic (shared, no I/O, no panics)
│   └── src/lib.rs
├── cli/                    # Terminal simulator (uses core)
│   └── src/main.rs
├── web/                    # WASM bindings + static site
│   ├── src/lib.rs          # wasm-bindgen API (JSON in / JSON out)
│   └── static/             # index.html, style.css, app.js
└── dist/                   # Built static site (generated, git-ignored)
```

**Error handling:** the `core` crate never panics — every failure is a
typed `LoanError` (bad balance/rate/term/payment, payment below interest,
contributions out of range or exceeding the balance). The CLI prints the
error and exits cleanly; the web app shows it in a visible error banner.
The JS layer additionally validates every field client-side and wraps all
WASM calls in `try/catch`.

## Local development

```bash
# Requires: rustup target add wasm32-unknown-unknown
#           cargo install wasm-pack

# Tests
cargo test

# Run the CLI
cargo run -p auto-credit-cli

# Build the web app into dist/ and serve it
wasm-pack build web --target web --release --out-dir dist
cp web/static/* dist/
cd dist && python3 -m http.server 8080
# → http://localhost:8080
```

## Deploying to GitHub Pages

Push to `main` (or `master`) and the workflow builds and deploys
automatically. In the repo, go to **Settings → Pages → Source: GitHub
Actions**. The site is served with relative paths, so it works both at the
repo root (`https://<user>.github.io/<repo>/`) and on a custom domain.

## Features

- Standard amortization (or manual monthly payment)
- Zero- and near-zero-rate loans handled safely
- Scheduled lump-sum capital contributions (validated against projected
  balance and the original term)
- Insurance renewals financed into the loan (life + car, custom frequency)
- Strategy: reduce term or reduce monthly payment
- Final summary, yearly summary, full monthly schedule
- ECharts balance/interest/contribution chart (graceful fallback if the CDN
  is unreachable — tables always work)
- CSV export of the full schedule
