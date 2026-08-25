//! WASM bindings for the browser app.
//!
//! Every exported function takes plain JSON (`JsValue`) in and returns plain
//! JSON out (or a `JsValue` error string), so the JavaScript side can do all
//! of its own rendering and error display without any shared types.

use auto_credit_core::{
    calculate_monthly_payment, payment_warning, simulate_loan, validate_contributions,
    validate_config, yearly_summaries, CapitalContribution, LoanConfig, Strategy,
};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[derive(Debug, Deserialize)]
struct WebInput {
    config: LoanConfig,
    #[serde(default)]
    contributions: Vec<CapitalContribution>,
}

#[derive(Debug, Serialize)]
struct WebOutput {
    config: LoanConfig,
    contributions: Vec<CapitalContribution>,
    result: auto_credit_core::SimulationResult,
    yearly: Vec<auto_credit_core::YearlySummary>,
}

fn to_js_error(error: &dyn std::fmt::Display) -> JsValue {
    JsValue::from_str(&error.to_string())
}

/// Calculates the standard amortization payment for the given loan.
#[wasm_bindgen]
pub fn calculate_payment(initial_balance: f64, annual_interest_rate: f64, term_months: u32) -> f64 {
    calculate_monthly_payment(initial_balance, annual_interest_rate, term_months)
}

/// Returns a non-fatal warning message if the payment barely covers interest,
/// or `undefined` when there is nothing to warn about.
#[wasm_bindgen]
pub fn payment_warning_message(initial_balance: f64, annual_interest_rate: f64, monthly_payment: f64) -> Option<String> {
    let config = LoanConfig {
        initial_balance,
        annual_interest_rate,
        original_term_months: 1,
        initial_monthly_payment: monthly_payment,
        life_insurance_annual: 0.0,
        car_insurance_annual: 0.0,
        insurance_enabled: false,
        insurance_frequency_months: 0,
        strategy: Strategy::ReduceTerm,
    };

    payment_warning(&config)
}

/// Runs the full simulation.
///
/// `input` must be JSON: `{ "config": {...}, "contributions": [{month, amount}, ...] }`.
/// Returns JSON `{ config, contributions, result, yearly }`, or a `JsValue`
/// error with a human-readable message.
#[wasm_bindgen]
pub fn simulate(input: JsValue) -> Result<JsValue, JsValue> {
    let web_input: WebInput = serde_wasm_bindgen::from_value(input).map_err(|e| {
        to_js_error(&format!("Invalid input JSON: {e}"))
    })?;

    validate_config(&web_input.config).map_err(|e| to_js_error(&e))?;

    let result = simulate_loan(&web_input.config, &web_input.contributions)
        .map_err(|e| to_js_error(&e))?;

    let yearly = yearly_summaries(&result);

    let output = WebOutput {
        config: web_input.config.clone(),
        contributions: web_input.contributions.clone(),
        result,
        yearly,
    };

    serde_wasm_bindgen::to_value(&output).map_err(|e| to_js_error(&e))
}

/// Validates the scheduled contributions (month range, amount vs. balance)
/// without running the full simulation.
///
/// `input` must be JSON: `{ "config": {...}, "contributions": [...] }`.
/// Returns an empty array when everything is fine, otherwise an array of
/// human-readable problem messages.
#[wasm_bindgen]
pub fn validate_input(input: JsValue) -> Result<JsValue, JsValue> {
    let web_input: WebInput = serde_wasm_bindgen::from_value(input).map_err(|e| {
        to_js_error(&format!("Invalid input JSON: {e}"))
    })?;

    let mut problems: Vec<String> = Vec::new();

    if let Err(error) = validate_config(&web_input.config) {
        problems.push(error.to_string());
    } else if let Err(error) = validate_contributions(&web_input.config, &web_input.contributions)
    {
        problems.push(error.to_string());
    }

    serde_wasm_bindgen::to_value(&problems).map_err(|e| to_js_error(&e))
}
