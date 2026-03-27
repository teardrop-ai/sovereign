use crate::portfolio::manager::HoldingSummary;
use colored::Color;

const CHART_WIDTH: usize = 60;

// Palette of distinct ANSI colors, cycled by asset index
const COLORS: &[Color] = &[
    Color::Cyan,
    Color::Magenta,
    Color::Yellow,
    Color::Blue,
    Color::Green,
    Color::White,
];

/// Render a colored segmented bar chart showing portfolio distribution.
/// Displays each asset as a proportional segment with a legend below.
pub fn render_distribution_chart(holdings: &[HoldingSummary]) {
    println!("\n{}", "=== PORTFOLIO DISTRIBUTION ===".bold().cyan());
    println!();

    // Edge case: no holdings
    if holdings.is_empty() {
        println!(
            "{}",
            "No holdings found. Add tokens and record transactions to see your portfolio."
                .yellow()
        );
        println!();
        return;
    }

    // Defensive sort: ensure holdings are sorted by current_value descending (largest position first).
    // While manager.rs should already sort, this ensures chart rendering is independent and robust.
    let mut sorted_holdings = holdings.to_vec();
    sorted_holdings.sort_by(|a, b| {
        b.current_value
            .partial_cmp(&a.current_value)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    // Compute segment widths from percentages
    let mut segments: Vec<(usize, &HoldingSummary)> = sorted_holdings
        .iter()
        .map(|h| {
            let width = (h.portfolio_percentage / 100.0 * CHART_WIDTH as f64).round() as usize;
            (width, h)
        })
        .collect();

    // Fix rounding: ensure total width equals CHART_WIDTH by adjusting last segment
    let total_width: usize = segments.iter().map(|(w, _)| w).sum();
    if total_width < CHART_WIDTH {
        if let Some((last_width, _)) = segments.last_mut() {
            *last_width += CHART_WIDTH - total_width;
        }
    } else if total_width > CHART_WIDTH {
        if let Some((last_width, _)) = segments.last_mut() {
            *last_width = last_width.saturating_sub(total_width - CHART_WIDTH);
        }
    }

    // Print the colored segmented bar
    print!("  ");
    for (i, (width, _)) in segments.iter().enumerate() {
        let color = COLORS[i % COLORS.len()];
        let segment = "█".repeat(*width);
        print!("{}", segment.color(color));
    }
    println!();
    println!();

    // Print legend with colored square + symbol, name, percentage, value
    for (i, holding) in sorted_holdings.iter().enumerate() {
        let color = COLORS[i % COLORS.len()];
        let square = "■".color(color);
        println!(
            "  {} {:<8} ({:<20}) {:>6.2}%  ${:>10.2}",
            square,
            holding.token_symbol,
            holding.token_name,
            holding.portfolio_percentage,
            holding.current_value
        );
    }
    println!();
}

// Re-export traits needed for colored output (already in scope from imports, but explicit for clarity)
use colored::Colorize;
