# Sovereign

Private portfolio manager with native position adviser

## Overview

Sovereign is a privacy-focused cryptocurrency portfolio manager designed to run entirely on your local machine. Track your token purchases, monitor gains and losses, and calculate your portfolio's current value - all without your data ever leaving your computer.

## Features

- 🔒 **Privacy First**: All data is stored locally on your machine. No external servers, no data sharing.
- 💰 **Portfolio Tracking**: Log your token purchases and track your holdings
- 📊 **Real-time Prices**: Fetches current market prices from CoinGecko API
- 📈 **Gains/Loss Calculation**: Automatically calculates profit/loss based on your purchase prices vs. current market prices
- 🖥️ **Cross-platform**: Works on both Linux and Windows
- ⚡ **Fast & Lightweight**: Written in Rust for optimal performance

## Installation

### Prerequisites

- Rust 1.70 or higher (Install from [rustup.rs](https://rustup.rs/))

### Building from Source

```bash
git clone https://github.com/teardrop-ai/sovereign.git
cd Sovereign
cargo build --release
```

The compiled binary will be available at `target/release/sovereign`.

### Installing

To install the binary to your system:

```bash
cargo install --path .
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

### 3. View Portfolio Summary

See your current portfolio value with real-time prices:

```bash
sovereign summary
```

This displays:
- Holdings for each token
- Average buy price vs. current price
- Total invested vs. current value
- Profit/loss (both absolute and percentage)

### 4. List All Tokens

View all tokens you're tracking:

```bash
sovereign list-tokens
```

### 5. View Transaction History

Review all your recorded transactions:

```bash
sovereign list-transactions
```

### 6. Find Data Location

Check where your portfolio data is stored:

```bash
sovereign data-location
```

## Data Storage

All portfolio data is stored locally in a JSON file:

- **Linux**: `~/.local/share/sovereign/portfolio.json`
- **Windows**: `%LOCALAPPDATA%\sovereign\portfolio.json`

This file contains:
- Your tracked tokens
- Transaction history (buys/sells)
- No sensitive private keys or API credentials

## Privacy & Security

- ✅ All calculations are performed locally on your machine
- ✅ Portfolio data is stored only on your local filesystem
- ✅ The only external API call is to fetch current token prices from CoinGecko (public, free API)
- ✅ No personal data, wallet addresses, or transaction details are ever sent to external servers

## Roadmap

Future enhancements planned:
- 📉 Support for sell transactions
- 📊 Historical portfolio value tracking
- 💹 Tax reporting features
- 🎨 Terminal UI (TUI) mode
- 📱 Export/import functionality
- 🔔 Price alerts

## Contributing

Contributions are welcome! Please feel free to submit a Pull Request.

## License

This project is open source. Please check the repository for license details.

## Disclaimer

This software is for tracking purposes only. It does not execute trades, hold funds, or manage private keys. Always verify your transaction data and consult with financial professionals for investment advice.
