# Implementation Summary

## Project: Sovereign - Private Portfolio Manager

**Status**: Implemented CLI, local storage, price history, and optional LAN API.

**Original implementation date**: 2026-02-16  
**Documentation refreshed**: 2026-12-29

---

## Overview

Sovereign is a Rust cryptocurrency portfolio manager. It records buys and sells, calculates unrealized and realized P&L, fetches current prices from CoinGecko, and stores all portfolio data locally. An optional read-only HTTP server lets a phone or tablet check the portfolio over a trusted LAN or VPN.

## Implemented Features

1. **Token Management**
   - Add tokens with symbol, name, and CoinGecko ID
   - List tracked tokens

2. **Transaction Logging**
   - Record buys and sells with amount and USD price
   - Validate token existence and sufficient holdings before selling
   - Show realized gain and percentage after a sale
   - List transaction history with buy/sell labels

3. **Portfolio Analysis**
   - Calculate holdings from transaction history
   - Fetch current USD prices from CoinGecko, plus ETH price for conversion
   - Calculate average buy price, allocation, current value, unrealized P&L, and realized gains
   - Show totals in USD and ETH
   - Render a colored allocation chart with `summary --distribution`

4. **Local Persistence**
   - `portfolio.json`: atomic snapshot of tokens and compacted transactions
   - `transactions.jsonl`: append-only journal of recent buys/sells
   - `portfolio.lock.db`: SQLite-backed cross-process write lock
   - `history.db`: timestamped USD/ETH price checks, pruned to 365 days / 200k rows
   - `api_key.txt`: generated key for the HTTP server

5. **Local HTTP API**
   - `GET /api/portfolio`: holdings, totals, and P&L as JSON
   - `GET /api/history[?symbol=BTC]`: recorded price checks
   - `X-API-Key` header authentication
   - 60s response and price cache for reads; cache invalidates on file changes or new token IDs
   - Cache hits do not call CoinGecko or write price history
   - `serve --interval <seconds>` refreshes prices and records history in the background
   - Stale cached prices are reused if a read refresh cannot reach CoinGecko
   - `serve --reset-key` rotates the API key

6. **User Experience**
   - `clap`-based CLI with colored output
   - Cross-platform data directories for Linux and Windows
   - Local data-location reporting

## Commands

| Command | Purpose |
|---|---|
| `add-token` | Register a token to track |
| `buy` | Record a purchase |
| `sell` | Record a sale and show realized return |
| `summary` | Show holdings and P&L; `--totals-only` or `--distribution` change output |
| `list-tokens` | Show tracked tokens |
| `list-transactions` | Show transaction history |
| `data-location` | Show the local data directory |
| `clear-portfolio` | Remove all portfolio data |
| `compact` | Recover malformed journal lines and compact the snapshot |
| `serve` | Start the read-only HTTP API (`--bind` defaults to `127.0.0.1`) |

## Architecture

```
CLI (main.rs)
    ↓
PortfolioManager (portfolio/manager.rs)
    ├── LocalStorage (storage/local.rs) → portfolio.json + transactions.jsonl
    ├── PriceHistoryStore (storage/history.rs) → history.db
    ├── CoinGeckoClient (api/coingecko.rs) → public price API
    └── chart.rs → allocation display

HTTP API (server.rs) → cached GET /api/portfolio, GET /api/history
```

The server is built with `warp` and Tokio. Price fetching uses `reqwest` blocking I/O inside blocking tasks. All portfolio calculations remain local.

## Technology Stack

- Rust 2021 edition
- CLI: `clap`, `colored`
- Serialization: `serde`, `serde_json`
- HTTP: `reqwest` for CoinGecko, `warp` for the local API
- Async runtime: `tokio`
- Storage: `rusqlite` (bundled SQLite) for price history
- Utilities: `chrono`, `dirs`, `anyhow`, `uuid`
- Money math: `rust_decimal` (amounts, prices, values, and P&L)

## Testing

Unit tests cover models, decimal transaction/holdings calculations, atomic snapshot persistence, journal replay/compaction, and SQLite price history. Manual workflows include add-token, buy, sell, summary, history, and server access. Run checks with:

```bash
cargo test
cargo clippy --all-targets
```

## Security and Privacy

- No private keys, wallet addresses, or exchange credentials are stored
- Transaction data is not sent to external services
- CoinGecko price requests use HTTPS and require no API key
- The optional API uses a generated `X-API-Key`, but transports it over plain HTTP
- `serve` binds to `0.0.0.0`; keep it on a trusted LAN or VPN, not the public internet

See [SECURITY.md](SECURITY.md).

## Known Limitations

1. Current prices require internet access to CoinGecko
2. CoinGecko free-tier rate limits apply
3. The HTTP API is read-only; write access is via the host CLI or SSH
4. The read-cache TTL is fixed at 60 seconds
5. Price history records price checks, not full historical portfolio snapshots
6. There is no native Android/iOS binary; mobile devices use SSH or the HTTP API

## Future Enhancements

- Tax reporting
- Price alerts
- Export/import
- Multiple portfolios
- Charts over recorded price history
- TUI mode
- Native mobile companion app
- Alternative price sources
