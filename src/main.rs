mod api;
mod models;
mod portfolio;
mod server;
mod storage;

use anyhow::Result;
use clap::{Parser, Subcommand};
use colored::*;
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use std::net::IpAddr;

use portfolio::PortfolioManager;

#[derive(Parser)]
#[command(name = "sovereign")]
#[command(about = "Private portfolio manager with native position adviser", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Add a new token to track
    AddToken {
        /// Token symbol (e.g., BTC, ETH)
        #[arg(short, long)]
        symbol: String,

        /// CoinGecko ID for the token (e.g., bitcoin, ethereum)
        #[arg(short, long)]
        coingecko_id: String,

        /// Token name (e.g., Bitcoin, Ethereum)
        #[arg(short, long)]
        name: String,
    },

    /// Record a buy transaction
    Buy {
        /// Token symbol
        #[arg(short, long)]
        symbol: String,

        /// Amount of tokens purchased
        #[arg(short, long)]
        amount: Decimal,

        /// Price per token in USD at time of purchase
        #[arg(short, long)]
        price: Decimal,
    },

    /// Record a sell transaction
    Sell {
        /// Token symbol
        #[arg(short, long)]
        symbol: String,

        /// Amount of tokens to sell
        #[arg(short, long)]
        amount: Decimal,

        /// Price per token in USD at time of sale
        #[arg(short, long)]
        price: Decimal,
    },

    /// List all tracked tokens
    ListTokens,

    /// List all transactions
    ListTransactions,

    /// Show where portfolio data is stored
    DataLocation,

    /// Show portfolio summary with current prices
    Summary {
        /// Show only portfolio totals without individual holdings
        #[arg(long)]
        totals_only: bool,

        /// Show portfolio distribution as a colored segmented bar chart
        #[arg(long)]
        distribution: bool,
    },

    /// Clear all portfolio data (tokens and transactions)
    ClearPortfolio,

    /// Recover malformed journal lines and compact the portfolio snapshot
    Compact,

    /// Start the local API server for remote portfolio access
    Serve {
        /// Port to listen on
        #[arg(short, long, default_value = "7777")]
        port: u16,

        /// Address to bind; use VPN/reverse proxy for remote access
        #[arg(long, default_value = "127.0.0.1")]
        bind: IpAddr,

        /// Hosted mode: automatically check and record prices at this interval (seconds)
        #[arg(short, long)]
        interval: Option<u64>,

        /// Generate and save a fresh API key before starting
        #[arg(long)]
        reset_key: bool,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let mut manager = PortfolioManager::new()?;

    match cli.command {
        Commands::AddToken {
            symbol,
            coingecko_id,
            name,
        } => {
            manager.add_token(symbol.clone(), coingecko_id, name)?;
            println!(
                "{}",
                format!("✓ Token {} added successfully", symbol).green()
            );
        }

        Commands::Buy {
            symbol,
            amount,
            price,
        } => {
            manager.add_buy_transaction(symbol.clone(), amount, price)?;
            println!(
                "{}",
                format!(
                    "✓ Recorded purchase of {} {} at ${} per token",
                    amount, symbol, price
                )
                .green()
            );
        }

        Commands::Sell {
            symbol,
            amount,
            price,
        } => {
            let (realized_gain, gain_percentage) =
                manager.add_sell_transaction(symbol.clone(), amount, price)?;
            let gain_color = if realized_gain >= Decimal::ZERO {
                Color::Green
            } else {
                Color::Red
            };
            println!(
                "{}",
                format!(
                    "✓ Recorded sale of {} {} at ${} per token",
                    amount, symbol, price
                )
                .green()
            );
            println!(
                "  Net Return: {} ({:.2}%)",
                format!("${:.2}", realized_gain).color(gain_color),
                gain_percentage
            );
        }

        Commands::Summary {
            totals_only,
            distribution,
        } => {
            let summary = manager.get_summary()?;

            if distribution {
                portfolio::chart::render_distribution_chart(&summary.holdings);
                return Ok(());
            }

            if summary.holdings.is_empty() {
                println!(
                    "{}",
                    "No holdings found. Add tokens and record transactions to see your portfolio."
                        .yellow()
                );

                // Still show realized gains if any
                if summary.realized_gains.total_proceeds > Decimal::ZERO {
                    println!();
                    println!("{}", "--- REALIZED GAINS ---".bold());
                    let rg_color = if summary.realized_gains.net_gain >= Decimal::ZERO {
                        Color::Green
                    } else {
                        Color::Red
                    };
                    println!(
                        "Net Realized Gain: {} ({:.2}%)",
                        format!("${:.2}", summary.realized_gains.net_gain).color(rg_color),
                        summary.realized_gains.gain_percentage
                    );
                    println!(
                        "Total Proceeds: ${:.2}",
                        summary.realized_gains.total_proceeds
                    );
                    println!(
                        "Total Cost Basis: ${:.2}",
                        summary.realized_gains.total_cost_basis
                    );
                    println!();
                }
                return Ok(());
            }

            println!("\n{}", "=== PORTFOLIO SUMMARY ===".bold().cyan());
            println!();

            if !totals_only {
                for holding in &summary.holdings {
                    println!(
                        "{}",
                        format!("{}  ({})", holding.token_symbol, holding.token_name).bold()
                    );
                    println!("  Amount: {:.8}", holding.amount);
                    println!("  Portfolio %: {:.2}%", holding.portfolio_percentage);
                    println!(
                        "  Avg Buy Price: ${}",
                        format!("{:.15}", holding.average_buy_price)
                            .trim_end_matches('0')
                            .trim_end_matches('.')
                    );
                    println!(
                        "  Current Price: ${}",
                        format!("{:.15}", holding.current_price)
                            .trim_end_matches('0')
                            .trim_end_matches('.')
                    );
                    println!("  Total Invested: ${:.2}", holding.total_invested);
                    println!("  Current Value: ${:.2}", holding.current_value);

                    let pl_color = if holding.profit_loss >= Decimal::ZERO {
                        Color::Green
                    } else {
                        Color::Red
                    };

                    println!(
                        "  Profit/Loss: {} ({:.2}%)",
                        format!("${:.2}", holding.profit_loss).color(pl_color),
                        holding.profit_loss_percentage
                    );

                    if holding.realized_gain != Decimal::ZERO {
                        let rg_color = if holding.realized_gain >= Decimal::ZERO {
                            Color::Green
                        } else {
                            Color::Red
                        };
                        let gain_pct = if holding.total_cost_basis > Decimal::ZERO {
                            ((holding.realized_gain / holding.total_cost_basis)
                                * Decimal::new(100, 0))
                            .to_f64()
                            .unwrap_or(0.0)
                        } else {
                            0.0
                        };
                        println!(
                            "  Realized Gain: {} ({:.2}%)",
                            format!("${:.2}", holding.realized_gain).color(rg_color),
                            gain_pct
                        );
                    }

                    println!();
                }
            }

            println!("{}", "--- TOTALS ---".bold());
            println!("Total Invested: ${:.2}", summary.total_invested);
            println!("Current Value:  ${:.2}", summary.total_current_value);
            if summary.eth_price_usd > Decimal::ZERO {
                println!(
                    "Current Value:  {:.6} ETH  (1 ETH = ${:.2})",
                    summary.total_current_value_eth, summary.eth_price_usd
                );
            }

            let total_pl_color = if summary.total_profit_loss >= Decimal::ZERO {
                Color::Green
            } else {
                Color::Red
            };

            println!(
                "Total Profit/Loss: {} ({:.2}%)",
                format!("${:.2}", summary.total_profit_loss).color(total_pl_color),
                summary.total_profit_loss_percentage
            );

            // Show realized gains if any
            if summary.realized_gains.total_proceeds > Decimal::ZERO {
                println!();
                println!("{}", "--- REALIZED GAINS ---".bold());
                let rg_color = if summary.realized_gains.net_gain >= Decimal::ZERO {
                    Color::Green
                } else {
                    Color::Red
                };
                println!(
                    "Net Realized Gain: {} ({:.2}%)",
                    format!("${:.2}", summary.realized_gains.net_gain).color(rg_color),
                    summary.realized_gains.gain_percentage
                );
                println!(
                    "Total Proceeds: ${:.2}",
                    summary.realized_gains.total_proceeds
                );
                println!(
                    "Total Cost Basis: ${:.2}",
                    summary.realized_gains.total_cost_basis
                );
            }
            println!();
        }

        Commands::ListTokens => {
            let tokens = manager.list_tokens();

            if tokens.is_empty() {
                println!(
                    "{}",
                    "No tokens added yet. Use 'add-token' command to add tokens.".yellow()
                );
                return Ok(());
            }

            println!("\n{}", "=== TRACKED TOKENS ===".bold().cyan());
            println!();

            for token in tokens {
                println!("{}  ({})", token.symbol.bold(), token.name);
                println!("  CoinGecko ID: {}", token.coingecko_id);
                println!();
            }
        }

        Commands::ListTransactions => {
            let transactions = manager.list_transactions();

            if transactions.is_empty() {
                println!(
                    "{}",
                    "No transactions recorded yet. Use 'buy' command to record purchases.".yellow()
                );
                return Ok(());
            }

            println!("\n{}", "=== TRANSACTION HISTORY ===".bold().cyan());
            println!();

            for tx in transactions {
                let tx_type = match tx.transaction_type {
                    models::transaction::TransactionType::Buy => "BUY".green(),
                    models::transaction::TransactionType::Sell => "SELL".red(),
                };

                println!(
                    "{} {} {} @ ${:.2} on {}",
                    tx_type,
                    tx.amount,
                    tx.token_symbol.bold(),
                    tx.price_usd,
                    tx.timestamp.format("%Y-%m-%d %H:%M:%S UTC")
                );
            }
            println!();
        }

        Commands::DataLocation => {
            let data_location = manager.get_data_location();
            println!("\n{}", "=== DATA LOCATION ===".bold().cyan());
            println!("Portfolio data is stored locally at:");
            println!("{}", data_location.display().to_string().green());
            println!(
                "\n{}",
                "All data is kept private and never sent to external servers.".italic()
            );
            println!();
        }

        Commands::ClearPortfolio => {
            manager.clear_portfolio()?;
            println!(
                "{}",
                "✓ Portfolio cleared successfully. All tokens and transactions have been removed."
                    .green()
            );
        }

        Commands::Compact => {
            let recovered = manager.compact_storage()?;
            println!(
                "{}",
                format!(
                    "✓ Portfolio compacted. Recovered {} invalid journal line(s).",
                    recovered
                )
                .green()
            );
        }

        Commands::Serve {
            port,
            bind,
            interval,
            reset_key,
        } => {
            let rt = tokio::runtime::Runtime::new()?;
            rt.block_on(server::run_server(port, interval, reset_key, bind))?;
        }
    }

    Ok(())
}
