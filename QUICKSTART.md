# Sovereign - Quick Start Guide

## Example Workflow

This guide walks through a complete example of using Sovereign to manage your cryptocurrency portfolio.

## Step 1: Check Where Data Will Be Stored

```bash
$ sovereign data-location

=== DATA LOCATION ===
Portfolio data is stored locally at:
/home/user/.local/share/sovereign

All data is kept private and never sent to external servers.
```

Portfolio data stays local; price lookups do go to CoinGecko. See [README.md](README.md#privacy--security).

## Step 2: Add Your First Token

Let's add Bitcoin to track:

```bash
$ sovereign add-token --symbol BTC --coingecko-id bitcoin --name Bitcoin
✓ Token BTC added successfully
```

Add Ethereum:

```bash
$ sovereign add-token --symbol ETH --coingecko-id ethereum --name Ethereum
✓ Token ETH added successfully
```

## Step 3: View Your Tracked Tokens

```bash
$ sovereign list-tokens

=== TRACKED TOKENS ===

BTC  (Bitcoin)
  CoinGecko ID: bitcoin

ETH  (Ethereum)
  CoinGecko ID: ethereum
```

## Step 4: Record Your First Purchase

You bought 0.5 BTC at $45,000 per coin:

```bash
$ sovereign buy --symbol BTC --amount 0.5 --price 45000
✓ Recorded purchase of 0.5 BTC at $45000 per token
```

You bought 10 ETH at $3,000 per coin:

```bash
$ sovereign buy --symbol ETH --amount 10 --price 3000
✓ Recorded purchase of 10 ETH at $3000 per token
```

## Step 5: View Transaction History

```bash
$ sovereign list-transactions

=== TRANSACTION HISTORY ===

BUY 0.5 BTC @ $45000.00 on 2024-03-15 14:30:22 UTC
BUY 10 ETH @ $3000.00 on 2024-03-15 14:31:05 UTC
```

## Step 6: Check Your Portfolio Summary

This fetches current prices and shows your gains/losses:

```bash
$ sovereign summary

=== PORTFOLIO SUMMARY ===

BTC  (Bitcoin)
  Amount: 0.50000000
  Avg Buy Price: $45000.00
  Current Price: $52000.00
  Total Invested: $22500.00
  Current Value: $26000.00
  Profit/Loss: $3500.00 (15.56%)

ETH  (Ethereum)
  Amount: 10.00000000
  Avg Buy Price: $3000.00
  Current Price: $3400.00
  Total Invested: $30000.00
  Current Value: $34000.00
  Profit/Loss: $4000.00 (13.33%)

--- TOTALS ---
Total Invested: $52500.00
Current Value: $60000.00
Total Profit/Loss: $7500.00 (14.29%)
```

## Step 7: Record Additional Purchases (Dollar-Cost Averaging)

You buy more BTC at a different price:

```bash
$ sovereign buy --symbol BTC --amount 0.25 --price 48000
✓ Recorded purchase of 0.25 BTC at $48000 per token
```

Now your average buy price will be automatically calculated:

```bash
$ sovereign summary

=== PORTFOLIO SUMMARY ===

BTC  (Bitcoin)
  Amount: 0.75000000
  Avg Buy Price: $46000.00  # Average of $45000 and $48000 weighted by amounts
  Current Price: $52000.00
  Total Invested: $34500.00  # $22500 + $12000
  Current Value: $39000.00
  Profit/Loss: $4500.00 (13.04%)
  
...
```

## Step 8: Record a Sale

Sell part of the BTC position and see the realized gain:

```bash
$ sovereign sell --symbol BTC --amount 0.25 --price 50000
✓ Recorded sale of 0.25 BTC at $50000 per token
  Net Return: $1000.00 (4.35%)
```

`summary` now includes a `REALIZED GAINS` section, and `list-transactions` labels the row as `SELL`.

## Step 9: Check the Portfolio From a Phone

Recommended: SSH into the always-on host and run the CLI directly:

```bash
ssh user@home
sovereign summary --totals-only
sovereign buy --symbol BTC --amount 0.1 --price 60000
```

Key-only SSH over VPN/firewall is the simplest read/write setup. See [SECURITY.md](SECURITY.md#ssh-access).

Optional read-only API:

```bash
$ sovereign serve --port 7777 --interval 300
```

Copy the printed API key. The server binds `127.0.0.1` by default; for phone access, use an HTTPS reverse proxy to `127.0.0.1:7777` or bind only a VPN interface with `--bind <vpn-ip>`. Then use an HTTP client that supports custom headers:

```bash
curl -H 'X-API-Key: <key>' http://<host-lan-ip>:7777/api/portfolio
curl -H 'X-API-Key: <key>' 'http://<host-lan-ip>:7777/api/history?symbol=BTC'
```

The API is read-only JSON. Portfolio reads are cached for 60 seconds; `--interval` drives fresh price checks and history logging, not each phone poll. It uses plain HTTP, so keep it on a trusted LAN or VPN/tunnel; do not expose it publicly. See [README.md](README.md#mobile-access).

## Popular CoinGecko IDs

Here are some common cryptocurrencies and their CoinGecko IDs:

| Symbol | Name | CoinGecko ID |
|--------|------|--------------|
| BTC | Bitcoin | bitcoin |
| ETH | Ethereum | ethereum |
| BNB | Binance Coin | binancecoin |
| SOL | Solana | solana |
| ADA | Cardano | cardano |
| DOT | Polkadot | polkadot |
| MATIC | Polygon | matic-network |
| LINK | Chainlink | chainlink |
| UNI | Uniswap | uniswap |
| AVAX | Avalanche | avalanche-2 |

To find any token's CoinGecko ID:
1. Go to https://www.coingecko.com/
2. Search for your token
3. Look at the URL - the ID is the last part (e.g., `/coins/bitcoin` → `bitcoin`)

## Tips

1. **Regular Updates**: Run `sovereign summary` regularly to track your portfolio's performance
2. **Backup Your Data**: Back up both `portfolio.json` and `transactions.jsonl`; together they are your portfolio
3. **Multiple Purchases**: If you use dollar-cost averaging (buying the same token at different prices), Sovereign automatically calculates your average buy price
4. **Price History**: `summary` and `serve --interval` record prices in `history.db`; cached `/api/portfolio` reads do not. Old entries are pruned automatically.
5. **Privacy**: Your transaction data never leaves your computer - only price lookups are made to CoinGecko

## Troubleshooting

### "Token not found in portfolio"

If you get this error when recording a buy:
```bash
Error: Token XYZ not found in portfolio. Please add the token first.
```

Solution: First add the token using `add-token`:
```bash
sovereign add-token --symbol XYZ --coingecko-id xyz-token --name "XYZ Token"
```

### "Failed to send request to CoinGecko"

This usually means:
- No internet connection
- CoinGecko API is temporarily down
- Firewall is blocking the request

The portfolio data is still safe - you just can't fetch current prices at the moment. Try again later.

### Finding the Data File

To manually view or backup your portfolio data:
```bash
sovereign data-location
```

`portfolio.json` is plain JSON and can be viewed with any text editor. Recent transactions live in `transactions.jsonl`; use the CLI to change data.
