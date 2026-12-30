# Sovereign

Private portfolio manager with native position adviser

## Overview

Sovereign is a privacy-focused cryptocurrency portfolio manager. Track token purchases and sales, monitor gains and losses, and calculate your portfolio's current value. Calculations and portfolio data stay on your machine; only public price lookups go to CoinGecko.

## Features

- 🔒 **Privacy First**: Portfolio data, price history, and the local API key stay on your machine
- 💰 **Portfolio Tracking**: Log buys and sells and track current holdings
- 📊 **Real-time Prices**: Fetches current market prices from CoinGecko
- 📈 **Gains/Loss Calculation**: Exact decimal arithmetic for money, with unrealized/realized P&L and USD/ETH totals
- 📉 **Price History**: Records price checks locally in SQLite with 365-day/200k-row retention
- 🖥️ **Cross-platform**: Works on Linux and Windows (macOS likely works but is untested)
- 📱 **Local API**: Optional authenticated, read-only HTTP API with cached 60s reads; remote access via VPN/reverse proxy
- ⚡ **Fast & Lightweight**: Written in Rust

## Installation

### Prerequisites

- Rust 1.70 or higher (Install from [rustup.rs](https://rustup.rs/))

### Building from Source

```bash
git clone https://github.com/teardrop-ai/sovereign.git
cd Sovereign
cargo build --release
```

The compiled binary will be at `target/release/sovereign` on Linux/macOS or `target\release\sovereign.exe` on Windows.

### Installing

To install the binary to your system:

```bash
cargo install --path .
```

For development, use `cargo run --`:

```bash
cargo run -- summary --totals-only
```

## Usage

### 1. Add Tokens to Track

Before recording transactions, add the tokens you want to track:

```bash
sovereign add-token --symbol BTC --coingecko-id bitcoin --name Bitcoin
sovereign add-token --symbol ETH --coingecko-id ethereum --name Ethereum
```

To find the correct CoinGecko ID for a token, visit [CoinGecko](https://www.coingecko.com/) and search for your token. The ID is in the URL (e.g., for Bitcoin: `https://www.coingecko.com/en/coins/bitcoin` → ID is `bitcoin`).

### 2. Record Buy Transactions

Log your token purchases:

```bash
sovereign buy --symbol BTC --amount 0.5 --price 45000
sovereign buy --symbol ETH --amount 10 --price 3000
```

### 3. Record Sell Transactions

Record when you sell tokens and see your realized gains/losses:

```bash
sovereign sell --symbol BTC --amount 0.25 --price 50000
```

This immediately shows your net return (dollar amount and percentage) based on your average buy price.

### 4. View Portfolio Summary

See your current portfolio value with real-time prices:

```bash
sovereign summary
```

This displays:
- Holdings for each token, sorted by current value
- Portfolio percentage for each token
- Average buy price vs. current price
- Total invested vs. current value, in USD and ETH
- Profit/loss (both absolute and percentage)
- Realized gains from sales (if any)

Useful flags:

```bash
sovereign summary --totals-only     # totals only, no per-token rows
sovereign summary --distribution    # colored segmented bar chart of allocation
```

### 5. List All Tokens

View all tokens you're tracking:

```bash
sovereign list-tokens
```

### 6. View Transaction History

Review all your recorded transactions:

```bash
sovereign list-transactions
```

### 7. Find Data Location

Check where your portfolio data is stored:

```bash
sovereign data-location
```

### 8. Clear Portfolio

Remove all tokens and transactions:

```bash
sovereign clear-portfolio
```

### 9. Compact the Portfolio

```bash
sovereign compact
```

Recovers malformed journal lines and folds the journal into `portfolio.json`.

### 10. Start the Local API (optional)

```bash
sovereign serve --port 7777 --interval 300
```

`serve` binds to `127.0.0.1` by default. See [Remote access](#remote-access) before using it.

## Data Storage

All data is stored in the OS-specific application data directory:

- **Linux**: `~/.local/share/sovereign/`
- **Windows**: `%LOCALAPPDATA%\sovereign\`

Files:
- `portfolio.json` — atomically written snapshot of tokens and compacted transactions
- `transactions.jsonl` — append-only journal of recent buys/sells
- `portfolio.lock.db` — SQLite-backed cross-process write lock
- `history.db` — SQLite price checks recorded by `summary` or `serve --interval`, pruned to 365 days / 200k rows
- `api_key.txt` — generated key used by `serve` (only created after starting the server)

Buys and sells append one line to the journal instead of rewriting the whole snapshot. Malformed trailing lines are recovered automatically before the next write; the journal is compacted at 500 entries or with `sovereign compact`. No private keys, wallet addresses, or CoinGecko credentials are stored.

## Remote access

Sovereign's CLI runs on the host computer, not natively on Android/iOS. **Recommended: SSH.** With key-only SSH on the host, a phone can read and write the portfolio using the same CLI, with no API setup:

```bash
ssh user@home
sovereign summary
sovereign buy --symbol BTC --amount 0.1 --price 60000
```

Use a VPN or firewall rule for SSH; see [SECURITY.md](SECURITY.md#ssh-access).

Optional read-only API:

1. On the host, run `sovereign serve --port 7777 --interval 300` and copy the printed API key. It binds `127.0.0.1` by default.
2. For phone access, put an HTTPS reverse proxy (Caddy/Nginx) in front, forwarding to `127.0.0.1:7777`, or bind only your VPN interface with `sovereign serve --bind <vpn-ip>`.
3. On the phone, use an HTTP client that can set a custom header (a browser alone cannot set `X-API-Key`):

```bash
curl -H 'X-API-Key: <key>' http://<host-lan-ip>:7777/api/portfolio
curl -H 'X-API-Key: <key>' 'http://<host-lan-ip>:7777/api/history?symbol=BTC'
```

`/api/portfolio` returns current holdings, totals, P&L, and ETH values; `/api/history` returns recorded price checks. Both are read-only GET endpoints. Portfolio reads are cached for 60 seconds, so phone polling does not repeatedly call CoinGecko or write price history.

Sovereign serves plain HTTP on loopback by default. Terminate HTTPS at the reverse proxy and keep the API off the public internet. `--bind 0.0.0.0` is available but should be used only behind a firewall/VPN. Rotate the key with `sovereign serve --reset-key` if it may have leaked.

## Privacy & Security

- ✅ SSH access uses the existing CLI and leaves no extra API service exposed
- ✅ All calculations are performed locally on your machine
- ✅ Portfolio data and price history are stored only on your local filesystem
- ✅ The only external API call fetches public token prices from CoinGecko
- ✅ No personal data, wallet addresses, or transaction details are sent to CoinGecko
- ⚠️ `serve` exposes the read-only API over HTTP; protect the key and restrict the network

See [SECURITY.md](SECURITY.md) for details.

## Roadmap

Future enhancements planned:
- 💹 Tax reporting features
- 🎨 Terminal UI (TUI) mode
- 📦 Export/import functionality
- 🔔 Price alerts
- 📱 Native mobile companion app

## Contributing

Contributions are welcome! Please feel free to submit a Pull Request.

## License

This project is open source. Please check the repository for license details.

## Disclaimer

This software is for tracking purposes only. It does not execute trades, hold funds, or manage private keys. Always verify your transaction data and consult with financial professionals for investment advice.
