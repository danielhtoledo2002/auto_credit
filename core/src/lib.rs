//! Pure loan-simulation logic shared by the CLI and the WASM web app.
//!
//! This crate intentionally has no I/O: every function either returns a
//! value or a [`LoanError`], so callers (terminal or browser) can handle
//! failures gracefully instead of crashing.

use serde::{Deserialize, Serialize};
use std::fmt;

pub const MAX_SIMULATION_MONTHS: u32 = 1200;
pub const MIN_BALANCE: f64 = 0.01;

/// What happens to the monthly payment after a capital contribution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Strategy {
    /// Keep the payment, pay off the loan earlier.
    ReduceTerm,
    /// Keep the term, lower the payment.
    ReducePayment,
}

/// A lump-sum capital contribution scheduled for a specific month.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct CapitalContribution {
    pub month: u32,
    pub amount: f64,
}

/// Full input for a simulation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoanConfig {
    pub initial_balance: f64,
    pub annual_interest_rate: f64,
    pub original_term_months: u32,
    pub initial_monthly_payment: f64,

    pub life_insurance_annual: f64,
    pub car_insurance_annual: f64,
    pub insurance_enabled: bool,
    pub insurance_frequency_months: u32,

    pub strategy: Strategy,
}

/// One month of the amortization schedule.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct MonthlyRecord {
    pub month: u32,
    pub year: u32,

    pub beginning_balance: f64,

    pub scheduled_payment: f64,
    pub interest: f64,
    pub principal_payment: f64,

    pub capital_contribution: f64,

    pub life_insurance_added: f64,
    pub car_insurance_added: f64,

    pub ending_balance: f64,
}

/// Aggregate results of a simulation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimulationResult {
    pub records: Vec<MonthlyRecord>,

    pub total_interest: f64,
    pub total_principal_paid: f64,
    pub total_capital_contributions: f64,
    pub total_insurance_financed: f64,
    pub total_paid: f64,

    pub final_balance: f64,
    pub total_months: u32,
}

/// Per-year aggregation, handy for summaries and charts.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct YearlySummary {
    pub year: u32,
    pub interest: f64,
    pub principal: f64,
    pub contributions: f64,
    pub insurance: f64,
    pub ending_balance: f64,
}

/// Errors that can occur while validating inputs or running a simulation.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "code")]
pub enum LoanError {
    #[serde(rename = "invalid_balance")]
    InvalidBalance { value: f64 },
    #[serde(rename = "invalid_rate")]
    InvalidRate { value: f64 },
    #[serde(rename = "invalid_term")]
    InvalidTerm { value: u32 },
    #[serde(rename = "invalid_payment")]
    InvalidPayment { value: f64 },
    #[serde(rename = "invalid_frequency")]
    InvalidInsuranceFrequency { value: u32 },
    #[serde(rename = "payment_below_interest")]
    PaymentBelowInterest { payment: f64, interest: f64 },
    #[serde(rename = "contribution_out_of_range")]
    ContributionOutOfRange { month: u32, term: u32 },
    #[serde(rename = "contribution_exceeds_balance")]
    ContributionExceedsBalance { month: u32, amount: f64, balance: f64 },
}

impl fmt::Display for LoanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoanError::InvalidBalance { value } => write!(
                f,
                "Invalid loan balance: ${:.2}. The balance must be a positive, finite amount.",
                value
            ),
            LoanError::InvalidRate { value } => write!(
                f,
                "Invalid annual interest rate: {value:.4}%. The rate must be a finite number between 0 and 100."
            ),
            LoanError::InvalidTerm { value } => {
                write!(f, "Invalid loan term: {value} months. The term must be at least 1 month.")
            }
            LoanError::InvalidPayment { value } => write!(
                f,
                "Invalid monthly payment: ${:.2}. The payment must be a positive, finite amount.",
                value
            ),
            LoanError::InvalidInsuranceFrequency { value } => {
                write!(
                    f,
                    "Invalid insurance renewal frequency: {value} months. It must be at least 1 month."
                )
            }
            LoanError::PaymentBelowInterest { payment, interest } => write!(
                f,
                "The monthly payment (${:.2}) does not fully cover the first month's interest (${:.2}). The loan balance would grow instead of shrinking — increase the payment to continue.",
                payment, interest
            ),
            LoanError::ContributionOutOfRange { month, term } => write!(
                f,
                "Contribution at month {month} is out of range: the original loan only has {term} months."
            ),
            LoanError::ContributionExceedsBalance {
                month,
                amount,
                balance,
            } => write!(
                f,
                "Contribution of ${:.2} at month {month} exceeds the estimated balance of ${:.2}.",
                amount, balance
            ),
        }
    }
}

impl std::error::Error for LoanError {}

/// Validates the basic loan configuration. Returns `Ok(())` or the first problem found.
pub fn validate_config(config: &LoanConfig) -> Result<(), LoanError> {
    if !config.initial_balance.is_finite() || config.initial_balance <= 0.0 {
        return Err(LoanError::InvalidBalance {
            value: config.initial_balance,
        });
    }

    if !config.annual_interest_rate.is_finite()
        || config.annual_interest_rate < 0.0
        || config.annual_interest_rate > 100.0
    {
        return Err(LoanError::InvalidRate {
            value: config.annual_interest_rate,
        });
    }

    if config.original_term_months == 0 {
        return Err(LoanError::InvalidTerm {
            value: config.original_term_months,
        });
    }

    if !config.initial_monthly_payment.is_finite() || config.initial_monthly_payment <= 0.0 {
        return Err(LoanError::InvalidPayment {
            value: config.initial_monthly_payment,
        });
    }

    if config.insurance_enabled
        && config.insurance_frequency_months == 0
    {
        return Err(LoanError::InvalidInsuranceFrequency {
            value: config.insurance_frequency_months,
        });
    }

    let first_month_interest = config.initial_balance * (config.annual_interest_rate / 100.0 / 12.0);

    if config.initial_monthly_payment <= first_month_interest {
        return Err(LoanError::PaymentBelowInterest {
            payment: config.initial_monthly_payment,
            interest: first_month_interest,
        });
    }

    Ok(())
}

/// Validates scheduled capital contributions.
///
/// Uses a no-contribution balance projection, so it is conservative: a
/// contribution is checked against the balance it would see if no earlier
/// contributions had been made.
pub fn validate_contributions(
    config: &LoanConfig,
    contributions: &[CapitalContribution],
) -> Result<(), LoanError> {
    if contributions.is_empty() {
        return Ok(());
    }

    let balances = project_balances(config, &[]);

    for contribution in contributions {
        if contribution.amount <= 0.0 || !contribution.amount.is_finite() {
            return Err(LoanError::ContributionExceedsBalance {
                month: contribution.month,
                amount: contribution.amount,
                balance: 0.0,
            });
        }

        if contribution.month == 0 || contribution.month > config.original_term_months {
            return Err(LoanError::ContributionOutOfRange {
                month: contribution.month,
                term: config.original_term_months,
            });
        }

        let balance_at_month = balances
            .get(contribution.month as usize - 1)
            .map(|record| record.beginning_balance)
            .unwrap_or(0.0);

        if contribution.amount > balance_at_month + f64::EPSILON {
            return Err(LoanError::ContributionExceedsBalance {
                month: contribution.month,
                amount: contribution.amount,
                balance: balance_at_month,
            });
        }
    }

    Ok(())
}

/// Projects the monthly schedule for `config` (used by validation and charts).
pub fn project_balances(config: &LoanConfig, contributions: &[CapitalContribution]) -> Vec<MonthlyRecord> {
    // A projection may hit a payment-below-interest corner case; in that case
    // we simply stop projecting rather than fail the caller.
    simulate_inner(config, contributions, true).unwrap_or_default()
}

/// Non-fatal warning shown when the payment barely covers interest.
pub fn payment_warning(config: &LoanConfig) -> Option<String> {
    let monthly_rate = config.annual_interest_rate / 100.0 / 12.0;
    let first_month_interest = config.initial_balance * monthly_rate;

    if config.initial_monthly_payment > first_month_interest
        && config.initial_monthly_payment < first_month_interest * 1.2
    {
        Some(format!(
            "Heads up: your monthly payment (${:.2}) only slightly covers the first month's interest (${:.2}). Payoff may take much longer than expected.",
            config.initial_monthly_payment, first_month_interest
        ))
    } else {
        None
    }
}

/// Standard amortization payment for `remaining_months` at `annual_interest_rate` (%).
pub fn calculate_monthly_payment(balance: f64, annual_interest_rate: f64, remaining_months: u32) -> f64 {
    if balance <= MIN_BALANCE || remaining_months == 0 {
        return 0.0;
    }

    let monthly_rate = annual_interest_rate / 100.0 / 12.0;

    if monthly_rate.abs() < f64::EPSILON {
        return balance / remaining_months as f64;
    }

    let growth = (1.0 + monthly_rate).powi(remaining_months as i32);

    balance * monthly_rate * growth / (growth - 1.0)
}

fn get_total_contribution_for_month(contributions: &[CapitalContribution], month: u32) -> f64 {
    contributions
        .iter()
        .filter(|contribution| contribution.month == month)
        .map(|contribution| contribution.amount)
        .sum()
}

/// Runs the full simulation.
///
/// Fails with [`LoanError`] on bad inputs or a payment that cannot cover
/// interest (never panics).
pub fn simulate_loan(config: &LoanConfig, contributions: &[CapitalContribution]) -> Result<SimulationResult, LoanError> {
    validate_config(config)?;
    validate_contributions(config, contributions)?;

    let records = simulate_inner(config, contributions, false)?;
    build_result(&records)
}

fn simulate_inner(
    config: &LoanConfig,
    contributions: &[CapitalContribution],
    lenient: bool,
) -> Result<Vec<MonthlyRecord>, LoanError> {
    let monthly_rate = config.annual_interest_rate / 100.0 / 12.0;

    let mut balance = config.initial_balance;
    let mut current_payment = config.initial_monthly_payment;
    let mut records = Vec::new();

    let mut month = 1;

    while balance > MIN_BALANCE && month <= MAX_SIMULATION_MONTHS {
        let beginning_balance = balance;
        let year = ((month - 1) / 12) + 1;
        let interest = balance * monthly_rate;

        let mut scheduled_payment = current_payment;

        if scheduled_payment < interest {
            if lenient {
                break;
            }
            return Err(LoanError::PaymentBelowInterest {
                payment: scheduled_payment,
                interest,
            });
        }

        let mut principal_payment = scheduled_payment - interest;

        if principal_payment > balance {
            principal_payment = balance;
            scheduled_payment = principal_payment + interest;
        }

        balance -= principal_payment;

        let requested_contribution = get_total_contribution_for_month(contributions, month);
        let actual_contribution = requested_contribution.min(balance);
        balance -= actual_contribution;

        let (life_insurance_added, car_insurance_added) = if config.insurance_enabled
            && config.insurance_frequency_months > 0
            && month % config.insurance_frequency_months == 0
            && balance > MIN_BALANCE
        {
            (config.life_insurance_annual, config.car_insurance_annual)
        } else {
            (0.0, 0.0)
        };

        balance += life_insurance_added + car_insurance_added;

        if let Strategy::ReducePayment = config.strategy {
            let remaining_months = config.original_term_months.saturating_sub(month);
            if remaining_months > 0 && balance > MIN_BALANCE {
                current_payment = calculate_monthly_payment(balance, config.annual_interest_rate, remaining_months);
            }
        }

        records.push(MonthlyRecord {
            month,
            year,
            beginning_balance,
            scheduled_payment,
            interest,
            principal_payment,
            capital_contribution: actual_contribution,
            life_insurance_added,
            car_insurance_added,
            ending_balance: balance,
        });

        if balance <= MIN_BALANCE {
            if let Some(last) = records.last_mut() {
                last.ending_balance = 0.0;
            }
            break;
        }

        month += 1;
    }

    Ok(records)
}

fn build_result(records: &[MonthlyRecord]) -> Result<SimulationResult, LoanError> {
    let total_interest = records.iter().map(|r| r.interest).sum();
    let total_principal_paid = records.iter().map(|r| r.principal_payment).sum();
    let total_capital_contributions = records.iter().map(|r| r.capital_contribution).sum();
    let total_insurance_financed = records
        .iter()
        .map(|r| r.life_insurance_added + r.car_insurance_added)
        .sum();
    let total_paid = records
        .iter()
        .map(|r| r.scheduled_payment + r.capital_contribution)
        .sum();
    let final_balance = records.last().map(|r| r.ending_balance).unwrap_or(0.0);

    Ok(SimulationResult {
        records: records.to_vec(),
        total_interest,
        total_principal_paid,
        total_capital_contributions,
        total_insurance_financed,
        total_paid,
        final_balance,
        total_months: records.len() as u32,
    })
}

/// Aggregates monthly records into per-year summaries.
pub fn yearly_summaries(result: &SimulationResult) -> Vec<YearlySummary> {
    let max_year = result.records.last().map(|record| record.year).unwrap_or(0);

    (1..=max_year)
        .map(|year| {
            let year_records: Vec<&MonthlyRecord> = result
                .records
                .iter()
                .filter(|record| record.year == year)
                .collect();

            YearlySummary {
                year,
                interest: year_records.iter().map(|r| r.interest).sum(),
                principal: year_records.iter().map(|r| r.principal_payment).sum(),
                contributions: year_records.iter().map(|r| r.capital_contribution).sum(),
                insurance: year_records.iter().map(|r| r.life_insurance_added + r.car_insurance_added).sum(),
                ending_balance: year_records.last().map(|r| r.ending_balance).unwrap_or(0.0),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_config() -> LoanConfig {
        LoanConfig {
            initial_balance: 300_000.0,
            annual_interest_rate: 12.0,
            original_term_months: 60,
            initial_monthly_payment: 6_712.92,
            life_insurance_annual: 0.0,
            car_insurance_annual: 0.0,
            insurance_enabled: false,
            insurance_frequency_months: 0,
            strategy: Strategy::ReduceTerm,
        }
    }

    #[test]
    fn simulates_a_clean_payoff() {
        let config = base_config();
        let result = simulate_loan(&config, &[]).expect("simulation should succeed");

        assert_eq!(result.final_balance, 0.0);
        assert!(result.total_months > 0 && result.total_months <= 60);
        assert!(result.total_interest > 0.0);
        assert!(result.total_paid > 300_000.0);
    }

    #[test]
    fn contribution_shortens_the_term() {
        let config = base_config();
        let without = simulate_loan(&config, &[]).unwrap();
        let with = simulate_loan(
            &config,
            &[CapitalContribution { month: 12, amount: 20_000.0 }],
        )
        .unwrap();

        assert!(with.total_months < without.total_months);
        assert!((with.total_capital_contributions - 20_000.0).abs() < f64::EPSILON);
    }

    #[test]
    fn payment_below_interest_is_an_error_not_a_panic() {
        let mut config = base_config();
        config.initial_monthly_payment = 10.0;

        let err = simulate_loan(&config, &[]).unwrap_err();
        assert!(matches!(err, LoanError::PaymentBelowInterest { .. }));
    }

    #[test]
    fn contribution_after_term_is_rejected() {
        let config = base_config();
        let err = simulate_loan(&config, &[CapitalContribution { month: 61, amount: 100.0 }]).unwrap_err();
        assert!(matches!(err, LoanError::ContributionOutOfRange { .. }));
    }

    #[test]
    fn zero_rate_amortizes_evenly() {
        let mut config = base_config();
        config.annual_interest_rate = 0.0;
        config.initial_monthly_payment = 300_000.0 / 60.0;

        let result = simulate_loan(&config, &[]).unwrap();
        assert_eq!(result.total_months, 60);
        assert!(result.total_interest.abs() < f64::EPSILON);
    }

    #[test]
    fn yearly_summaries_cover_all_years() {
        let config = base_config();
        let result = simulate_loan(&config, &[]).unwrap();
        let summaries = yearly_summaries(&result);
        assert_eq!(summaries.len(), (result.records.last().unwrap().year) as usize);
    }
}
