#!/bin/bash
# Sovereign Portfolio Manager Demo Script

echo "=== Sovereign Portfolio Manager Demo ==="
echo ""

# Clean start
rm -rf ~/.local/share/sovereign

echo "1. Adding tokens to track..."
cargo run -- add-token -s BTC -c bitcoin -n Bitcoin
cargo run -- add-token -s ETH -c ethereum -n Ethereum
cargo run -- add-token -s SOL -c solana -n Solana
echo ""

echo "2. Listing tracked tokens..."
cargo run -- list-tokens
echo ""

echo "3. Recording purchase transactions..."
cargo run -- buy -s BTC -a 0.5 -p 45000
cargo run -- buy -s ETH -a 10 -p 3000
cargo run -- buy -s SOL -a 100 -p 100
echo ""

echo "4. Recording a second BTC purchase (dollar-cost averaging)..."
cargo run -- buy -s BTC -a 0.25 -p 48000
echo ""

echo "5. Viewing transaction history..."
cargo run -- list-transactions
echo ""

echo "6. Checking data location..."
cargo run -- data-location
echo ""

echo "7. Viewing the raw portfolio data..."
echo "Contents of portfolio.json:"
cat ~/.local/share/sovereign/portfolio.json
echo ""

echo "=== Demo Complete ==="
echo "Note: 'summary' command requires internet to fetch current prices from CoinGecko API"
