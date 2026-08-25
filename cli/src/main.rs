use std::io::{self, Write};

use auto_credit_core::{
    calculate_monthly_payment, payment_warning, simulate_loan, validate_contributions,
    validate_config, yearly_summaries, CapitalContribution, LoanConfig, SimulationResult,
    Strategy,
};

fn read_input(prompt: &str) -> String {
    loop {
        print!("{}", prompt);

        io::stdout().flush().unwrap();

        let mut input = String::new();

        match io::stdin().read_line(&mut input) {
            Ok(_) => {
                let trimmed = input.trim();

                if !trimmed.is_empty() {
                    return trimmed.to_string();
                }

                println!("Input cannot be empty.");
            }

            Err(_) => {
                println!("Failed to read input. Please try again.");
            }
        }
    }
}

fn read_f64(prompt: &str) -> f64 {
    loop {
        let input = read_input(prompt);

        let normalized = input.replace(',', ".");

        match normalized.parse::<f64>() {
            Ok(value) if value.is_finite() && value >= 0.0 => {
                return value;
            }

            _ => {
                println!("Please enter a valid non-negative number.");
            }
        }
    }
}

fn read_positive_f64(prompt: &str) -> f64 {
    loop {
        let value = read_f64(prompt);

        if value > 0.0 {
            return value;
        }

        println!("Value must be greater than zero.");
    }
}

fn read_u32(prompt: &str) -> u32 {
    loop {
        let input = read_input(prompt);

        match input.parse::<u32>() {
            Ok(value) => return value,

            Err(_) => {
                println!("Please enter a valid whole number.");
            }
        }
    }
}

fn read_positive_u32(prompt: &str) -> u32 {
    loop {
        let value = read_u32(prompt);

        if value > 0 {
            return value;
        }

        println!("Value must be greater than zero.");
    }
}

fn read_yes_no(prompt: &str) -> bool {
    loop {
        let input = read_input(prompt).to_lowercase();

        match input.as_str() {
            "y" | "yes" => return true,
            "n" | "no" => return false,

            _ => {
                println!("Please enter yes or no.");
            }
        }
    }
}

fn read_strategy() -> Strategy {
    loop {
        println!();
        println!("Choose what happens after a capital contribution:");
        println!("1. Reduce loan term");
        println!("2. Reduce monthly payment");

        let option = read_u32("Option: ");

        match option {
            1 => return Strategy::ReduceTerm,
            2 => return Strategy::ReducePayment,

            _ => {
                println!("Invalid option. Please choose 1 or 2.");
            }
        }
    }
}

fn read_capital_contributions(
    original_term_months: u32,
    initial_balance: f64,
) -> Vec<CapitalContribution> {
    println!();
    println!("========================================");
    println!("CAPITAL CONTRIBUTIONS");
    println!("========================================");

    println!(
        "You can only schedule contributions between month 1 and month {}.",
        original_term_months
    );

    let contribution_count = read_u32("How many capital contributions do you want to add? ");

    let mut contributions = Vec::new();

    let mut estimated_balance = initial_balance;

    for index in 1..=contribution_count {
        println!();
        println!("Contribution {}", index);

        let month = loop {
            let month = read_positive_u32("Payment month for this contribution: ");

            if month <= original_term_months {
                break month;
            }

            println!(
                "Invalid month. The original loan only has {} months.",
                original_term_months
            );
        };

        let amount = loop {
            let amount = read_positive_f64("Contribution amount: $");

            if amount <= estimated_balance {
                break amount;
            }

            println!(
                "Contribution cannot be greater than the current estimated loan balance (${:.2}).",
                estimated_balance
            );
        };

        estimated_balance -= amount;

        contributions.push(CapitalContribution { month, amount });
    }

    contributions
}

fn print_monthly_table(result: &SimulationResult) {
    println!();
    println!(
        "========================================================================================================================"
    );
    println!("MONTHLY AMORTIZATION SCHEDULE");
    println!(
        "========================================================================================================================"
    );

    println!(
        "{:<6} {:<6} {:>14} {:>12} {:>12} {:>12} {:>14} {:>14} {:>14}",
        "MONTH",
        "YEAR",
        "BEGIN BAL",
        "PAYMENT",
        "INTEREST",
        "PRINCIPAL",
        "CONTRIBUTION",
        "INSURANCE",
        "END BAL"
    );

    println!("{}", "-".repeat(125));

    for record in &result.records {
        let insurance = record.life_insurance_added + record.car_insurance_added;

        println!(
            "{:<6} {:<6} ${:>12.2} ${:>10.2} ${:>10.2} ${:>10.2} ${:>12.2} ${:>12.2} ${:>12.2}",
            record.month,
            record.year,
            record.beginning_balance,
            record.scheduled_payment,
            record.interest,
            record.principal_payment,
            record.capital_contribution,
            insurance,
            record.ending_balance,
        );
    }
}

fn print_yearly_summary(result: &SimulationResult) {
    println!();
    println!("========================================");
    println!("YEARLY SUMMARY");
    println!("========================================");

    for summary in yearly_summaries(result) {
        println!();
        println!("Year {}", summary.year);

        println!("  Interest paid:        ${:.2}", summary.interest);

        println!("  Principal paid:       ${:.2}", summary.principal);

        println!("  Capital contributions:${:.2}", summary.contributions);

        println!("  Insurance financed:   ${:.2}", summary.insurance);

        println!("  Ending balance:       ${:.2}", summary.ending_balance);
    }
}

fn print_final_summary(config: &LoanConfig, result: &SimulationResult) {
    println!();
    println!("========================================");
    println!("FINAL SUMMARY");
    println!("========================================");

    println!("Initial loan balance:      ${:.2}", config.initial_balance);

    println!(
        "Annual interest rate:      {:.2}%",
        config.annual_interest_rate
    );

    println!(
        "Original loan term:        {} months",
        config.original_term_months
    );

    println!("Actual simulated term:     {} months", result.total_months);

    println!("Final loan balance:        ${:.2}", result.final_balance);

    println!("Total interest paid:       ${:.2}", result.total_interest);

    println!(
        "Scheduled principal paid:  ${:.2}",
        result.total_principal_paid
    );

    println!(
        "Capital contributions:     ${:.2}",
        result.total_capital_contributions
    );

    println!(
        "Insurance financed:        ${:.2}",
        result.total_insurance_financed
    );

    println!("Total money paid:          ${:.2}", result.total_paid);

    match config.strategy {
        Strategy::ReduceTerm => {
            let months_saved = config
                .original_term_months
                .saturating_sub(result.total_months);

            println!();
            println!("Strategy: REDUCE TERM");

            println!("Months saved: {}", months_saved);
        }

        Strategy::ReducePayment => {
            println!();
            println!("Strategy: REDUCE MONTHLY PAYMENT");

            if let Some(last_record) = result.records.last() {
                println!(
                    "Final monthly payment before payoff: ${:.2}",
                    last_record.scheduled_payment
                );
            }
        }
    }
}

fn main() {
    println!();
    println!("================================================");
    println!("ROBUST AUTO LOAN SIMULATOR");
    println!("================================================");

    println!();
    println!("LOAN INFORMATION");

    let initial_balance = read_positive_f64("Initial loan balance: $");

    let annual_interest_rate = read_f64("Annual interest rate (%): ");

    let original_term_months = read_positive_u32("Original loan term in months: ");

    println!();
    println!("MONTHLY PAYMENT");

    println!("Would you like the program to calculate the monthly payment?");

    let calculate_payment = read_yes_no("Yes/No: ");

    let initial_monthly_payment = if calculate_payment {
        let payment =
            calculate_monthly_payment(initial_balance, annual_interest_rate, original_term_months);

        println!("Calculated monthly payment: ${:.2}", payment);

        payment
    } else {
        read_positive_f64("Monthly payment: $")
    };

    println!();
    println!("INSURANCE SETTINGS");

    let insurance_enabled = read_yes_no("Do you want to finance insurance renewals? Yes/No: ");

    let (life_insurance_annual, car_insurance_annual, insurance_frequency_months) =
        if insurance_enabled {
            let life = read_f64("Annual life insurance cost: $");

            let car = read_f64("Annual car insurance cost: $");

            let frequency = read_positive_u32("Insurance renewal frequency in months: ");

            (life, car, frequency)
        } else {
            (0.0, 0.0, 0)
        };

    let strategy = read_strategy();

    let contributions = read_capital_contributions(original_term_months, initial_balance);

    let config = LoanConfig {
        initial_balance,
        annual_interest_rate,
        original_term_months,
        initial_monthly_payment,

        life_insurance_annual,
        car_insurance_annual,
        insurance_enabled,
        insurance_frequency_months,

        strategy,
    };

    println!();
    println!("Running simulation...");

    // The core never panics: every failure comes back as a LoanError.
    if let Err(error) = validate_config(&config) {
        println!();
        println!("ERROR: {error}");
        std::process::exit(1);
    }

    if let Err(error) = validate_contributions(&config, &contributions) {
        println!();
        println!("ERROR: {error}");
        std::process::exit(1);
    }

    if let Some(warning) = payment_warning(&config) {
        println!();
        println!("WARNING: {warning}");
    }

    let result = match simulate_loan(&config, &contributions) {
        Ok(result) => result,
        Err(error) => {
            println!();
            println!("ERROR: {error}");
            std::process::exit(1);
        }
    };

    print_final_summary(&config, &result);

    print_yearly_summary(&result);

    println!();
    let show_table = read_yes_no("Show the complete monthly amortization table? Yes/No: ");

    if show_table {
        print_monthly_table(&result);
    }

    println!();
    println!("Simulation complete.");
}
