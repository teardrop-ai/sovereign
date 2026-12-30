# Sovereign Architecture

## Project Structure

```
Sovereign/
├── src/
│   ├── main.rs                 # CLI entry point and command handling
│   ├── server.rs               # Warp-based local HTTP API
│   ├── models/                 # Data models
│   │   ├── mod.rs
│   │   ├── token.rs            # Token representation
│   │   ├── transaction.rs      # Transaction model with buy/sell types
│   │   └── portfolio.rs        # Portfolio, holdings, and realized gains
│   ├── storage/                # Local data persistence
│   │   ├── mod.rs
│   │   ├── local.rs            # JSON portfolio storage
│   │   └── history.rs          # SQLite price history
│   ├── api/                    # External API clients
│   │   ├── mod.rs
│   │   └── coingecko.rs        # CoinGecko price API client
│   └── portfolio/              # Portfolio management
│       ├── mod.rs
│       ├── manager.rs          # High-level portfolio operations
│       └── chart.rs            # Terminal distribution chart
├── Cargo.toml                  # Rust dependencies
├── README.md                   # User documentation
├── QUICKSTART.md               # Quick start guide with examples
├── SECURITY.md                 # Security analysis and considerations
└── demo.sh                     # Demo script
```

## Module Architecture

### 1. Models (`src/models/`)

Core data structures representing the domain:

**Token** (`token.rs`)
- Represents a cryptocurrency token
- Fields: symbol, coingecko_id, name
- Used to track which tokens the user wants to monitor

**Transaction** (`transaction.rs`)
- Represents a buy or sell transaction
- Fields: id, token_symbol, amount, price_usd, timestamp, transaction_type
- Calculates total cost of transaction
- Generates unique ID for each transaction

**Portfolio** (`portfolio.rs`)
- Container for tokens and transactions
- Calculates current holdings from transaction history
- Computes average buy prices
- Filters out tokens with zero holdings

**Holding**
- Derived from portfolio transactions
- Shows current position: amount, average buy price, total invested

### 2. Storage (`src/storage/`)

Handles local data persistence:

**LocalStorage** (`local.rs`)
- Uses OS-specific data directories:
  - Linux: `~/.local/share/sovereign/`
  - Windows: `%LOCALAPPDATA%\sovereign\`
- Writes an atomic `portfolio.json` snapshot via temp-file + rename
- Appends buys/sells to `transactions.jsonl` instead of rewriting the snapshot
- Loads the snapshot and replays the journal, de-duplicating by transaction ID
- Serializes processes with `portfolio.lock.db`; recovers malformed journal lines before writes and compacts at 500 entries
- Creates data directory if it doesn't exist

**PriceHistoryStore** (`history.rs`)
- Stores timestamped price checks in `history.db` using SQLite
- Prunes to 365 days / 200k rows after each logged batch
- Records USD and ETH prices for each tracked token
- Supports querying all history or filtering by token symbol
- Written whenever `get_summary()` succeeds

### 3. API (`src/api/`)

External API integrations:

**CoinGeckoClient** (`coingecko.rs`)
- Fetches real-time cryptocurrency prices
- Uses free CoinGecko API (no authentication required)
- Supports batch price fetching for multiple tokens
- Uses HTTPS for secure communication
- Handles network errors gracefully

### 4. Portfolio Management (`src/portfolio/`)

Business logic layer:

**PortfolioManager** (`manager.rs`)
- Orchestrates storage, API, and models
- Public interface for portfolio operations:
  - `add_token()` - Register a new token to track
  - `add_buy_transaction()` - Record a purchase
  - `add_sell_transaction()` - Record a sale and calculate realized gain
  - `clear_portfolio()` - Remove all tokens and transactions
  - `get_summary()` - Calculate portfolio value with current prices and log history
  - `list_tokens()` - Show all tracked tokens
  - `list_transactions()` - Show transaction history
  - `get_data_location()` - Show where data is stored

**PortfolioSummary & HoldingSummary**
- View models for displaying portfolio state
- Combines holdings with current prices
- Uses `Decimal` for amounts, prices, values, and P&L; `f64` only for percentages and JSON API output

### 5. CLI (`src/main.rs`)

Command-line interface:

Built with `clap` crate for robust argument parsing:
- `add-token` - Add a token to track
- `buy` / `sell` - Record transactions and calculate gains
- `summary` - Show portfolio with P&L; `--totals-only` or `--distribution` change output
- `list-tokens` - Show tracked tokens
- `list-transactions` - Show transaction history
- `data-location` - Show data storage location
- `clear-portfolio` - Remove all portfolio data
- `compact` - Recover malformed journal lines and compact the snapshot
- `serve` - Start the local HTTP API (`--port`, `--interval`, `--reset-key`)

Uses `colored` crate for enhanced terminal output.

### 6. Local API Server (`src/server.rs`)

Built with `warp` and Tokio:
- `GET /api/portfolio` — current holdings, USD/ETH totals, and P&L
- `GET /api/history[?symbol=BTC]` — recorded price checks
- Requires the `X-API-Key` header; the key is stored in `api_key.txt`
- Binds to `127.0.0.1` by default; `--bind` selects another interface for VPN/reverse-proxy access
- `--interval <seconds>` periodically refreshes prices and records history
- Read-only: no endpoints mutate portfolio data
- Responses and prices cached for 60s; cache hits avoid CoinGecko and SQLite writes
- Cache is invalidated by `portfolio.json` / `transactions.jsonl` mtime/size changes or new token IDs
- Price fetches fall back to cached prices on network errors for reads
- Plain HTTP only; use a trusted LAN or VPN/tunnel, not public exposure

## Data Flow

### Adding a Token
```
User Input (CLI)
    ↓
main.rs (parse args)
    ↓
PortfolioManager::add_token()
    ↓
Portfolio::add_token()
    ↓
LocalStorage::save_portfolio()
    ↓
Disk (portfolio.json)
```

### Recording a Transaction
```
User Input (CLI)
    ↓
main.rs (parse args)
    ↓
PortfolioManager::add_buy_transaction() / add_sell_transaction()
    ↓
Transaction::new_buy() / new_sell() [generates UUID]
    ↓
Portfolio::add_transaction() [in-memory]
    ↓
LocalStorage::append_transaction_from() [fresh read under lock]
    ↓
Disk (transactions.jsonl)
```

### Viewing Summary
```
User Request (CLI or GET /api/portfolio)
    ↓
PortfolioManager::get_summary()
    ↓
Portfolio::get_holdings() [calculate positions]
    ↓
CoinGeckoClient::get_prices_with_eth() [fetch current prices]
    ↓
Calculate P&L for each holding
    ↓
PriceHistoryStore::log_price_check() [CLI summary or serve --interval only]
    ↓
Disk (history.db)
    ↓
Display formatted output or JSON response
```

API reads may be served from the 60s response cache instead of repeating this pipeline.

## Design Decisions

### Why JSON + SQLite for Storage?
- `portfolio.json` stays human-readable and compact; `transactions.jsonl` makes writes O(1)
- `history.db` handles frequent, timestamped price observations efficiently
- Both stay in the same OS-specific data directory
- `serde` and bundled `rusqlite` keep deployment simple

### Why CoinGecko API?
- Free tier with no API key required
- Comprehensive cryptocurrency coverage
- Reliable and well-documented
- Simple REST API
- HTTPS by default

### Why Rust?
- Memory safety without garbage collection
- Cross-platform compilation
- Excellent performance
- Strong type system prevents bugs
- Great CLI ecosystem (clap, colored)
- Native binaries (no runtime required)

### Why Blocking I/O in the Price Client?
- Simpler code for CLI commands and API route handlers
- Price fetches run in `spawn_blocking` tasks when called from the server
- Sequential command execution is natural for CLI

## Future Enhancement Possibilities

### Short Term
1. **Price Alerts** - Notify when tokens reach target prices
2. **Export/Import** - Backup/restore functionality
3. **Multiple Portfolios** - Track separate portfolios

### Medium Term
1. **Tax Reports** - Generate tax documents from transactions
2. **Price History Charting** - Visualize the recorded SQLite history
3. **Custom Price Sources** - Support multiple APIs

### Long Term
1. **TUI Mode** - Full terminal UI interface
2. **Native Mobile Companion** - Purpose-built app using the HTTP API
3. **DeFi Integration** - Track DEX positions

## Testing Strategy

### Unit Tests
- Core data models (Token, Transaction, Portfolio)
- Holdings calculation logic
- Average price calculations
- Transaction filtering

### Integration Tests
- End-to-end command execution
- Storage persistence
- API integration (with mocking)

### Manual Testing
- CLI usability
- Cross-platform compatibility
- Error handling
- Edge cases

## Dependencies

### Core Dependencies
- `serde` + `serde_json` - Serialization
- `chrono` - Date/time handling
- `reqwest` - HTTP client
- `anyhow` - Error handling
- `clap` - CLI parsing
- `colored` - Terminal colors
- `dirs` - OS directories
- `uuid` - Unique IDs and API keys
- `rust_decimal` - Exact decimal money arithmetic
- `rusqlite` - Bundled SQLite for price history
- `warp` + `tokio` - Async HTTP server

All dependencies are from crates.io and are widely used in the Rust ecosystem.

## Security Considerations

See [SECURITY.md](SECURITY.md) for comprehensive security analysis.

**Key Points:**
- Only public price data fetched from CoinGecko
- Portfolio and price history remain local
- `serve` exposes read-only JSON over plain HTTP on loopback by default with an `X-API-Key`
- Local storage uses OS-standard permissions; restrict `api_key.txt` on shared systems
- No unsafe code used
- Rust's memory safety guarantees

## Performance

- **Startup**: < 100ms
- **Add Token**: Instant (< 10ms)
- **Record Transaction**: Instant (< 10ms)
- **List Operations**: Instant (< 10ms)
- **Summary**: Depends on network (CoinGecko API response time)
- **Memory**: Minimal (< 5MB for typical portfolios)

## Compatibility

### Operating Systems
- ✅ Linux (all distributions)
- ✅ Windows 10/11
- ✅ macOS (should work, not explicitly tested)
- ✅ Other Unix-like systems (BSD, etc.)
- ⚠️ Android/iOS: no native binary; use the LAN HTTP API from a mobile client

### Rust Version
- Minimum: Rust 1.70
- Recommended: Latest stable
- Edition: 2021

## Build & Deployment

### Development Build
```bash
cargo build
```

### Release Build
```bash
cargo build --release
```

### Installation
```bash
cargo install --path .
```

### Cross-Compilation
Use `cross` for building for different platforms:
```bash
cargo install cross
cross build --target x86_64-pc-windows-gnu --release
```

## Maintenance

### Adding a New Command
1. Add command variant to `Commands` enum in `main.rs`
2. Implement command handler in `main()` match expression
3. Add method to `PortfolioManager` if needed
4. Update README with command documentation

### Adding a New Token Field
1. Add field to `Token` struct in `models/token.rs`
2. Update serialization (automatic with `serde`)
3. Existing data will deserialize with default value
4. Update CLI to accept new field

### Adding a New API Source
1. Create new module in `src/api/`
2. Implement price fetching interface
3. Add configuration to choose API source
4. Update documentation
