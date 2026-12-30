# Sovereign

Private portfolio manager with native position adviser

## Overview

Sovereign is a privacy-focused cryptocurrency portfolio manager. Track token purchases and sales, monitor gains and losses, and calculate your portfolio's current value. Calculations and portfolio data stay on your machine; only public price lookups go to CoinGecko.

## Features

- 🔒 **Privacy First**: Portfolio data, price history, and the local API key stay on your machine
- 💰 **Portfolio Tracking**: Log buys and sells and track current holdings
- 📊 **Real-time Prices**: Fetches current market prices from CoinGecko
- 📈 **Gains/Loss Calculation**: Unrealized and realized P&L, with USD and ETH totals
- 📉 **Price History**: Records price checks locally in SQLite
- 🖥️ **Cross-platform**: Works on Linux and Windows (macOS likely works but is untested)
- 📱 **LAN API**: Optional authenticated, read-only HTTP API for phone/tablet access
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

### 9. Start the Local API (for phone access)

```bash
sovereign serve --port 7777 --interval 300
```

`serve` binds to all interfaces and prints the API key. See [Mobile access](#mobile-access) before using it.

## Data Storage

All data is stored in the OS-specific application data directory:

- **Linux**: `~/.local/share/sovereign/`
- **Windows**: `%LOCALAPPDATA%\sovereign\`

Files:
- `portfolio.json` — tracked tokens and buy/sell transactions
- `history.db` — SQLite price checks recorded by `summary`, `/api/portfolio`, or `serve --interval`
- `api_key.txt` — generated key used by `serve` (only created after starting the server)

No private keys, wallet addresses, or CoinGecko credentials are stored.

## Mobile access

Sovereign's CLI runs on the host computer, not natively on Android/iOS. To check a portfolio from a phone:

1. On the host, run `sovereign serve --port 7777 --interval 300` and copy the printed API key.
2. Find the host's LAN IP (`ipconfig` on Windows; `hostname -I` on Linux/macOS) and allow inbound TCP 7777 on the private network.
3. On the phone, use an HTTP client that can set a custom header (a browser alone cannot set `X-API-Key`):

```bash
curl -H 'X-API-Key: <key>' http://<host-lan-ip>:7777/api/portfolio
curl -H 'X-API-Key: <key>' 'http://<host-lan-ip>:7777/api/history?symbol=BTC'
```

`/api/portfolio` returns current holdings, totals, P&L, and ETH values; `/api/history` returns recorded price checks. Both are read-only GET endpoints.

The server uses plain HTTP and binds `0.0.0.0`. Use it only on trusted LANs or behind a VPN/tunnel such as Tailscale. Do not port-forward it to the public internet. Use `sovereign serve --reset-key` if the key may have leaked.

## Privacy & Security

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
