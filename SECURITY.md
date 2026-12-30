# Security Summary

## Overview

This document outlines the security considerations and measures implemented in the Sovereign portfolio manager, including the optional local API used from phones and tablets.

## Security Analysis

### Data Privacy
✅ **SECURE**: Portfolio data and price history are stored locally
- Linux: `~/.local/share/sovereign/` (`portfolio.json`, `transactions.jsonl`, `history.db`, `api_key.txt`)
- Windows: `%LOCALAPPDATA%\sovereign\` (`portfolio.json`, `transactions.jsonl`, `history.db`, `api_key.txt`)
- Only public price queries leave the device; transaction details are not sent

### External API Communication
✅ **SECURE**: Limited to read-only price data from CoinGecko
- Uses HTTPS for all API requests
- Only fetches public market price information
- User-Agent header identifies the application
- No authentication tokens or API keys required
- No personal data transmitted

### Input Validation
✅ **SECURE**: All user inputs are validated
- CLI arguments are parsed and validated by the `clap` library
- Type safety enforced by Rust's type system
- Numeric values for amounts and prices are properly typed as `f64`
- The portfolio manager rejects unknown token symbols and sells larger than current holdings
- Token names/symbols are stored as supplied; there is no additional format validation

### File System Operations
✅ **SECURE**: Safe file operations with error handling
- Directory creation uses safe Rust filesystem APIs
- JSON serialization/deserialization with `serde`; SQLite access via bundled `rusqlite`
- Proper error handling for file and database operations
- No arbitrary file path access - only the predetermined data directory

### Dependency Security
✅ **SECURE**: All dependencies are from trusted sources
- All crates from crates.io (official Rust package registry)
- Well-maintained and widely-used dependencies:
  - `serde` - Serialization (185M+ downloads)
  - `reqwest` - HTTP client (90M+ downloads)
  - `clap` - CLI parsing (100M+ downloads)
  - `tokio` - Async runtime (120M+ downloads)
  - `chrono` - Date/time handling (95M+ downloads)
  - `rusqlite` - Bundled SQLite
  - `warp` - HTTP server framework
  - `rust_decimal` - Exact decimal arithmetic

### Code Quality
✅ **SECURE**: Rust's memory safety guarantees
- No buffer overflows or memory leaks
- No null pointer dereferences
- Thread safety enforced at compile time
- No unsafe code blocks used

## SSH Access

Recommended remote path for a single-user always-on host:

- Use SSH keys only: `PasswordAuthentication no`, `KbdInteractiveAuthentication no`, `PermitRootLogin no`.
- Restrict access with `AllowUsers <user>` and a VPN/firewall rule; do not expose port 22 publicly.
- Keep the private key passphrase-protected in an agent/keychain; use `IdentitiesOnly=yes`.
- On Linux: `/etc/ssh/sshd_config`, then `sudo systemctl restart ssh`.
- On Windows: `C:\ProgramData\ssh\sshd_config`, then restart `sshd`; restrict the firewall rule to the VPN interface.
- If SSH must be internet-facing, add fail2ban and keep the host patched.

## Local API Server

`sovereign serve` binds to `127.0.0.1` by default and exposes read-only `GET /api/portfolio` and `GET /api/history` endpoints. Use an HTTPS reverse proxy or VPN interface for remote access; `--bind 0.0.0.0` should be firewall-restricted. Requests must include `X-API-Key`, generated and stored in plaintext in `api_key.txt`.

⚠️ **The server itself uses plain HTTP, not HTTPS.** Terminate TLS at a reverse proxy or use a VPN tunnel; never port-forward it directly to the public internet. Rotate the key with `sovereign serve --reset-key` if it may have leaked.

## Potential Security Considerations

### 1. File Permissions
**Consideration**: `portfolio.json`, `transactions.jsonl`, `history.db`, and `api_key.txt` are created with default OS permissions.

**Mitigation**: On Unix-like systems, files in `~/.local/share` are typically owned by the user with mode 644 (readable by others). Users concerned about privacy should:
```bash
chmod 600 ~/.local/share/sovereign/portfolio.json
chmod 600 ~/.local/share/sovereign/transactions.jsonl
chmod 600 ~/.local/share/sovereign/history.db
chmod 600 ~/.local/share/sovereign/api_key.txt
```

**Future Enhancement**: Could set restrictive permissions programmatically on file creation.

### 2. CoinGecko API Availability
**Consideration**: Dependency on external API for price data.

**Mitigation**: 
- Application continues to work offline (except for price fetching)
- Portfolio data remains intact
- Clear error messages when API is unavailable
- No rate limiting implemented (relies on CoinGecko's free tier)

**Impact**: Low - only affects price fetching, not data integrity

### 3. Floating Point Precision
**Mitigation**: Amounts, prices, values, and P&L use `rust_decimal::Decimal`. `f64` remains only at the CoinGecko/JSON API boundary and for displayed percentages, so rounding does not accumulate in portfolio math.

## Security Testing

### Manual Testing Performed
✅ Input validation with various token symbols and amounts
✅ File creation and read/write operations
✅ Error handling for network failures
✅ Cross-platform path handling (Linux/Windows)

### Automated Testing
✅ Unit tests covering models, storage, and portfolio logic
✅ Clean compilation with `cargo clippy`
✅ No compiler warnings

## Compliance

### Data Protection
✅ **Data minimization**: No personal data collected; only public price lookups are transmitted
✅ **Privacy-First**: Portfolio data and price history remain local
✅ **Transparent**: Clear documentation about data storage locations and the optional API

## Recommendations for Users

1. **Backup Your Data**: Regularly back up `portfolio.json`, `transactions.jsonl`, and `history.db` (pruned to 365 days)
2. **Secure Your System**: Ensure your computer has proper security measures
3. **File Permissions**: Restrict permissions on `api_key.txt` and portfolio files
4. **Protect the API**: Keep `serve` on a trusted network; rotate the key if exposed
5. **Updates**: Keep the application updated for any security patches
6. **Verify Source**: Only download from the official repository

## Conclusion

The Sovereign portfolio manager has been designed with security and privacy as primary concerns. The application:
- Minimizes external dependencies
- Keeps all sensitive data local
- Uses secure communication channels (HTTPS)
- Leverages Rust's safety guarantees
- No known vulnerabilities at the time of this review; report suspected issues privately

**Security Status**: Reviewed for the intended use case; see considerations above.

Last Updated: 2026-12-29
