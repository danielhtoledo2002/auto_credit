// Auto Loan Simulator — frontend.
// All heavy lifting happens in the Rust/WASM module; this file only handles
// input collection, validation UX, rendering and error display.

import init, {
  simulate,
  validate_input,
  calculate_payment,
  payment_warning_message,
} from "./auto_credit_web.js";

// ---------------------------------------------------------------------------
// Small utilities
// ---------------------------------------------------------------------------

const peso = new Intl.NumberFormat("es-MX", { style: "currency", currency: "MXN" });
const num = new Intl.NumberFormat("es-MX", { minimumFractionDigits: 2, maximumFractionDigits: 2 });

const fmt = (value) => peso.format(Number.isFinite(value) ? value : 0);
const fmtNum = (value) => num.format(Number.isFinite(value) ? value : 0);
const fmtPct = (value) => `${num.format(Number.isFinite(value) ? value : 0)}%`;

const $ = (id) => document.getElementById(id);

const els = {
  errorBanner: $("error-banner"),
  warningBanner: $("warning-banner"),
  wasmStatus: $("wasm-status"),
  results: $("results-section"),
  runBtn: $("run-btn"),
  exportCsv: $("export-csv"),
  calcPayment: $("calc-payment"),
  monthlyPayment: $("monthly-payment"),
  paymentPreview: $("payment-preview"),
  insuranceEnabled: $("insurance-enabled"),
  insuranceFields: $("insurance-fields"),
  contributions: $("contributions"),
  addContribution: $("add-contribution"),
  finalSummary: $("final-summary"),
  balanceChart: $("balance-chart"),
  balanceChartFallback: $("balance-chart-fallback"),
  yearlyTable: $("yearly-table"),
  monthlyTable: $("monthly-table"),
  monthlyTableNote: $("monthly-table-note"),
};

let wasmReady = false;
let lastResult = null; // { config, contributions, result, yearly }
let chart = null;

// ---------------------------------------------------------------------------
// Error / warning display (never throws)
// ---------------------------------------------------------------------------

function showError(message) {
  els.errorBanner.textContent = `⚠ ${message}`;
  els.errorBanner.classList.remove("hidden");
  els.warningBanner.classList.add("hidden");
  els.errorBanner.scrollIntoView({ behavior: "smooth", block: "nearest" });
}

function clearError() {
  els.errorBanner.textContent = "";
  els.errorBanner.classList.add("hidden");
}

function showWarning(message) {
  els.warningBanner.textContent = `ⓘ ${message}`;
  els.warningBanner.classList.remove("hidden");
}

function clearWarning() {
  els.warningBanner.textContent = "";
  els.warningBanner.classList.add("hidden");
}

function showBanner(el, message) {
  el.textContent = message;
  el.classList.remove("hidden");
}

function hideBanner(el) {
  el.textContent = "";
  el.classList.add("hidden");
}

// ---------------------------------------------------------------------------
// WASM bootstrap (with friendly failure modes)
// ---------------------------------------------------------------------------

async function loadWasm() {
  showBanner(els.wasmStatus, "Loading WebAssembly module…");
  try {
    await init();
    wasmReady = true;
    hideBanner(els.wasmStatus);
    onWasmReady();
  } catch (err) {
    console.error("WASM initialization failed:", err);
    showError(
      `The WebAssembly module could not be loaded (${
        err && err.message ? err.message : "unknown error"
      }). ` +
        "This usually happens when the site is opened directly from disk (file://) " +
        "or the .wasm file is missing. Please open the page through a web server " +
        "(e.g. GitHub Pages or: python3 -m http.server)."
    );
    els.runBtn.disabled = true;
    hideBanner(els.wasmStatus);
  }
}

function onWasmReady() {
  updatePaymentPreview();
  // Re-validate anything the user may have typed while loading.
  els.runBtn.disabled = false;
}

// ---------------------------------------------------------------------------
// Input helpers
// ---------------------------------------------------------------------------

function readNumber(id, { required = true, min = null, max = null, label = "" } = {}) {
  const input = $(id);
  const raw = input.value.trim();
  input.classList.remove("field-invalid");

  if (raw === "") {
    if (required) {
      input.classList.add("field-invalid");
      throw new Error(`${label || id}: this field is required.`);
    }
    return 0;
  }

  const value = Number(raw);

  if (!Number.isFinite(value)) {
    input.classList.add("field-invalid");
    throw new Error(`${label || id}: please enter a valid number.`);
  }
  if (min !== null && value < min) {
    input.classList.add("field-invalid");
    throw new Error(`${label || id}: the value must be at least ${min}.`);
  }
  if (max !== null && value > max) {
    input.classList.add("field-invalid");
    throw new Error(`${label || id}: the value cannot exceed ${max}.`);
  }

  return value;
}

function collectConfig() {
  const initialBalance = readNumber("initial-balance", {
    required: true,
    min: 0.01,
    label: "Initial loan balance",
  });
  const annualRate = readNumber("annual-rate", {
    required: true,
    min: 0,
    max: 100,
    label: "Annual interest rate",
  });
  const termMonths = Math.round(
    readNumber("term-months", { required: true, min: 1, max: 1200, label: "Loan term" })
  );

  let monthlyPayment;
  if (els.calcPayment.checked) {
    monthlyPayment = calculate_payment(initialBalance, annualRate, termMonths);
    if (!Number.isFinite(monthlyPayment) || monthlyPayment <= 0) {
      throw new Error("Could not calculate a valid monthly payment for this loan.");
    }
    els.monthlyPayment.value = monthlyPayment.toFixed(2);
  } else {
    monthlyPayment = readNumber("monthly-payment", {
      required: true,
      min: 0.01,
      label: "Monthly payment",
    });
  }

  const insuranceEnabled = els.insuranceEnabled.checked;

  const config = {
    initial_balance: initialBalance,
    annual_interest_rate: annualRate,
    original_term_months: termMonths,
    initial_monthly_payment: monthlyPayment,
    life_insurance_annual: insuranceEnabled
      ? readNumber("life-insurance", { required: false, min: 0, label: "Life insurance" })
      : 0,
    car_insurance_annual: insuranceEnabled
      ? readNumber("car-insurance", { required: false, min: 0, label: "Car insurance" })
      : 0,
    insurance_enabled: insuranceEnabled,
    insurance_frequency_months: insuranceEnabled
      ? Math.round(readNumber("insurance-frequency", { required: true, min: 1, label: "Insurance frequency" }))
      : 0,
    strategy: document.querySelector('input[name="strategy"]:checked')?.value ?? "reduce_term",
  };

  return config;
}

function collectContributions() {
  const term = Math.round(
    Number($("term-months").value) || 0
  );

  const contributions = [];
  const rows = els.contributions.querySelectorAll(".contribution-row");

  rows.forEach((row, index) => {
    const monthInput = row.querySelector(".contrib-month");
    const amountInput = row.querySelector(".contrib-amount");
    const monthRaw = monthInput.value.trim();
    const amountRaw = amountInput.value.trim();

    if (monthRaw === "" && amountRaw === "") return; // empty row: skip

    const label = `Contribution #${index + 1}`;
    monthInput.classList.remove("field-invalid");
    amountInput.classList.remove("field-invalid");

    if (monthRaw === "") {
      monthInput.classList.add("field-invalid");
      throw new Error(`${label}: please enter the month for this contribution (or clear the whole row).`);
    }
    if (amountRaw === "") {
      amountInput.classList.add("field-invalid");
      throw new Error(`${label}: please enter the amount for this contribution (or clear the whole row).`);
    }

    const month = Number(monthRaw);
    const amount = Number(amountRaw);

    if (!Number.isInteger(month) || month < 1) {
      monthInput.classList.add("field-invalid");
      throw new Error(`${label}: the month must be a whole number starting at 1.`);
    }
    if (term > 0 && month > term) {
      monthInput.classList.add("field-invalid");
      throw new Error(`${label}: month ${month} is outside the original term of ${term} months.`);
    }
    if (!Number.isFinite(amount) || amount <= 0) {
      amountInput.classList.add("field-invalid");
      throw new Error(`${label}: the amount must be a positive number.`);
    }

    contributions.push({ month, amount });
  });

  return contributions;
}

// ---------------------------------------------------------------------------
// Contribution rows (add / remove)
// ---------------------------------------------------------------------------

let contributionCounter = 0;

function addContributionRow() {
  contributionCounter += 1;
  const id = `contrib-${contributionCounter}`;

  const row = document.createElement("div");
  row.className = "contribution-row";
  row.innerHTML = `
    <span class="row-label">Contribution</span>
    <input type="number" class="contrib-month" min="1" step="1" placeholder="Month (e.g. 12)" inputmode="numeric" />
    <input type="number" class="contrib-amount" min="0.01" step="0.01" placeholder="Amount (MX$)" inputmode="decimal" />
    <button type="button" class="btn btn-danger" title="Remove contribution">✕</button>
  `;

  row.querySelector(".btn-danger").addEventListener("click", () => {
    row.remove();
  });

  els.contributions.appendChild(row);
  return row;
}

// ---------------------------------------------------------------------------
// Live payment preview
// ---------------------------------------------------------------------------

function updatePaymentPreview() {
  if (!wasmReady) return;
  if (!els.calcPayment.checked) {
    els.monthlyPayment.placeholder = "e.g. 6700.00";
    els.monthlyPayment.disabled = false;
    els.paymentPreview.textContent = "";
    return;
  }

  els.monthlyPayment.disabled = true;
  els.monthlyPayment.placeholder = "auto";

  try {
    const balance = Number($("initial-balance").value);
    const rate = Number($("annual-rate").value);
    const term = Math.round(Number($("term-months").value));

    if (balance > 0 && Number.isFinite(rate) && rate >= 0 && Number.isInteger(term) && term > 0) {
      const payment = calculate_payment(balance, rate, term);
      els.monthlyPayment.value = Number.isFinite(payment) ? payment.toFixed(2) : "";
      els.paymentPreview.textContent = Number.isFinite(payment)
        ? `Calculated payment: ${fmt(payment)}`
        : "";
    } else {
      els.monthlyPayment.value = "";
      els.paymentPreview.textContent = "Fill in balance, rate and term to calculate.";
    }
  } catch (err) {
    console.error("Payment preview failed:", err);
    els.paymentPreview.textContent = "Payment preview unavailable right now.";
  }
}

// ---------------------------------------------------------------------------
// Rendering
// ---------------------------------------------------------------------------

function summaryCard(label, value, tone = "") {
  const card = document.createElement("div");
  card.className = "summary-card";
  card.innerHTML = `
    <div class="label"></div>
    <div class="value ${tone}"></div>
  `;
  card.querySelector(".label").textContent = label;
  card.querySelector(".value").textContent = value;
  return card;
}

function renderFinalSummary(output) {
  const { config, result, contributions } = output;

  els.finalSummary.replaceChildren();

  const monthsSaved = Math.max(0, config.original_term_months - result.total_months);
  const years = Math.floor(result.total_months / 12);
  const months = result.total_months % 12;

  const cards = [
    summaryCard("Initial balance", fmt(config.initial_balance)),
    summaryCard("Annual interest rate", fmtPct(config.annual_interest_rate)),
    summaryCard("Monthly payment", fmt(config.initial_monthly_payment)),
    summaryCard(
      "Actual term",
      `${years}y ${months}m (${result.total_months} months)`
    ),
    summaryCard(
      config.strategy === "reduce_term" ? "Months saved" : "Strategy",
      config.strategy === "reduce_term" ? `${monthsSaved} months` : "Reduced payment",
      config.strategy === "reduce_term" && monthsSaved > 0 ? "positive" : ""
    ),
    summaryCard("Total interest paid", fmt(result.total_interest), result.total_interest > 0 ? "negative" : "positive"),
    summaryCard("Capital contributions", fmt(result.total_capital_contributions)),
  ];

  if (config.insurance_enabled) {
    cards.push(summaryCard("Insurance financed", fmt(result.total_insurance_financed)));
  }

  cards.push(summaryCard("Total money paid", fmt(result.total_paid)));

  if (result.final_balance > 0.01) {
    cards.push(
      summaryCard(
        "⚠ Remaining balance",
        `${fmt(result.final_balance)} after ${result.total_months} months — increase the payment to pay off on time.`,
        "negative"
      )
    );
  }

  if (contributions.length > 0) {
    cards.push(
      summaryCard(
        "Contributions scheduled",
        contributions.map((c) => `m${c.month}`).join(", ")
      )
    );
  }

  cards.forEach((card) => els.finalSummary.appendChild(card));
}

function tableRow(cells, activity = false) {
  const tr = document.createElement("tr");
  cells.forEach((cell) => {
    const td = document.createElement("td");
    td.textContent = cell;
    if (activity) td.classList.add("has-activity");
    tr.appendChild(td);
  });
  return tr;
}

function renderYearlyTable(yearly) {
  els.yearlyTable.replaceChildren();

  const thead = document.createElement("thead");
  const head = tableRow(["Year", "Interest", "Principal", "Contributions", "Insurance", "Ending balance"]);
  thead.appendChild(head);
  els.yearlyTable.appendChild(thead);

  const tbody = document.createElement("tbody");
  yearly.forEach((y) => {
    const hasActivity = y.contributions > 0.005 || y.insurance > 0.005;
    tbody.appendChild(
      tableRow(
        [String(y.year), fmt(y.interest), fmt(y.principal), fmt(y.contributions), fmt(y.insurance), fmt(y.ending_balance)],
        hasActivity
      )
    );
  });
  els.yearlyTable.appendChild(tbody);
}

const MONTHLY_LIMIT = 500;

function renderMonthlyTable(records) {
  els.monthlyTable.replaceChildren();

  const shown = records.slice(0, MONTHLY_LIMIT);

  els.monthlyTableNote.textContent =
    records.length > MONTHLY_LIMIT
      ? `Showing the first ${MONTHLY_LIMIT} of ${records.length} months. Use “Export table (CSV)” for the full schedule.`
      : `${records.length} months total.`;

  const thead = document.createElement("thead");
  thead.appendChild(
    tableRow(["Month", "Year", "Begin bal", "Payment", "Interest", "Principal", "Contribution", "Insurance", "End bal"])
  );
  els.monthlyTable.appendChild(thead);

  const tbody = document.createElement("tbody");
  const frag = document.createDocumentFragment();

  shown.forEach((r) => {
    const insurance = r.life_insurance_added + r.car_insurance_added;
    const hasActivity = r.capital_contribution > 0.005 || insurance > 0.005;
    frag.appendChild(
      tableRow(
        [
          String(r.month),
          String(r.year),
          fmt(r.beginning_balance),
          fmt(r.scheduled_payment),
          fmt(r.interest),
          fmt(r.principal_payment),
          fmt(r.capital_contribution),
          insurance > 0 ? fmt(insurance) : "",
          fmt(r.ending_balance),
        ],
        hasActivity
      )
    );
  });

  tbody.appendChild(frag);
  els.monthlyTable.appendChild(tbody);
}

function renderChart(records, config) {
  hideBanner(els.balanceChartFallback);

  if (typeof window.echarts === "undefined") {
    els.balanceChart.classList.add("hidden");
    showBanner(
      els.balanceChartFallback,
      "Charts are unavailable (the ECharts CDN could not be reached). All the tables below are still complete and accurate."
    );
    return;
  }

  els.balanceChart.classList.remove("hidden");

  try {
    if (!chart) {
      chart = window.echarts.init(els.balanceChart);
      window.addEventListener("resize", () => chart && chart.resize());
    }

    const months = records.map((r) => r.month);
    const balances = records.map((r) => +r.ending_balance.toFixed(2));
    const interest = records.map((r) => +r.interest.toFixed(2));
    const contributions = records.map((r) => +r.capital_contribution.toFixed(2));

    chart.setOption({
      backgroundColor: "transparent",
      animation: false,
      tooltip: { trigger: "axis" },
      legend: { data: ["Balance", "Monthly interest", "Contribution"], textStyle: { color: "#e2e8f0" } },
      grid: { left: 70, right: 30, top: 50, bottom: 40 },
      xAxis: {
        type: "category",
        name: "Month",
        data: months,
        axisLabel: { color: "#94a3b8" },
      },
      yAxis: [
        {
          type: "value",
          name: "MX$",
          axisLabel: { color: "#94a3b8", formatter: (v) => num.format(v) },
        },
      ],
      series: [
        {
          name: "Balance",
          type: "line",
          data: balances,
          showSymbol: false,
          lineStyle: { width: 2.5, color: "#38bdf8" },
          itemStyle: { color: "#38bdf8" },
        },
        {
          name: "Monthly interest",
          type: "line",
          data: interest,
          showSymbol: false,
          lineStyle: { width: 1.5, color: "#f87171" },
          itemStyle: { color: "#f87171" },
        },
        {
          name: "Contribution",
          type: "bar",
          data: contributions,
          itemStyle: { color: "#4ade80" },
        },
      ],
    });
  } catch (err) {
    console.error("Chart rendering failed:", err);
    els.balanceChart.classList.add("hidden");
    showBanner(els.balanceChartFallback, "Chart rendering failed in this browser. Tables below are complete.");
  }
}

function renderResults(output) {
  els.results.classList.remove("hidden");
  renderFinalSummary(output);
  renderChart(output.result.records, output.config);
  renderYearlyTable(output.yearly);
  renderMonthlyTable(output.result.records);
  els.exportCsv.disabled = false;
  els.results.scrollIntoView({ behavior: "smooth", block: "start" });
}

// ---------------------------------------------------------------------------
// CSV export
// ---------------------------------------------------------------------------

function csvEscape(value) {
  const s = String(value);
  return /[",\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
}

function exportCsv() {
  if (!lastResult) {
    showError("Nothing to export yet — run a simulation first.");
    return;
  }

  try {
    const rows = [["Month", "Year", "Beginning balance", "Payment", "Interest", "Principal", "Contribution", "Insurance", "Ending balance"]];

    for (const r of lastResult.result.records) {
      rows.push([
        r.month,
        r.year,
        r.beginning_balance.toFixed(2),
        r.scheduled_payment.toFixed(2),
        r.interest.toFixed(2),
        r.principal_payment.toFixed(2),
        r.capital_contribution.toFixed(2),
        (r.life_insurance_added + r.car_insurance_added).toFixed(2),
        r.ending_balance.toFixed(2),
      ]);
    }

    const csv = rows.map((row) => row.map(csvEscape).join(",")).join("\n");
    const blob = new Blob(["\ufeff" + csv], { type: "text/csv;charset=utf-8" });
    const url = URL.createObjectURL(blob);

    const a = document.createElement("a");
    a.href = url;
    a.download = `amortization_${Date.now()}.csv`;
    document.body.appendChild(a);
    a.click();
    a.remove();
    URL.revokeObjectURL(url);
  } catch (err) {
    console.error("CSV export failed:", err);
    showError("CSV export failed in this browser. You can still copy data from the tables.");
  }
}

// ---------------------------------------------------------------------------
// Run simulation
// ---------------------------------------------------------------------------

async function runSimulation() {
  clearError();
  clearWarning();
  els.runBtn.disabled = true;

  try {
    if (!wasmReady) {
      throw new Error("The WASM module is not loaded yet. Please reload the page.");
    }

    const config = collectConfig();
    const contributions = collectContributions();

    // Fast pre-validation in Rust (friendly messages).
    const problems = validate_input({ config, contributions });
    if (Array.isArray(problems) && problems.length > 0) {
      throw new Error(problems.join(" "));
    }

    const warning = payment_warning_message(
      config.initial_balance,
      config.annual_interest_rate,
      config.initial_monthly_payment
    );
    if (warning) showWarning(warning);

    const output = simulate({ config, contributions });
    lastResult = output;
    renderResults(output);
  } catch (err) {
    console.error("Simulation failed:", err);
    const message =
      err && typeof err === "string"
        ? err
        : err && err.message
          ? err.message
          : "The simulation failed unexpectedly. Please check your inputs and try again.";
    showError(message);
    els.results.classList.add("hidden");
  } finally {
    els.runBtn.disabled = false;
  }
}

// ---------------------------------------------------------------------------
// Wiring
// ---------------------------------------------------------------------------

function bindEvents() {
  els.runBtn.addEventListener("click", runSimulation);
  els.exportCsv.addEventListener("click", exportCsv);
  els.addContribution.addEventListener("click", addContributionRow);

  els.calcPayment.addEventListener("change", () => {
    updatePaymentPreview();
  });

  ["initial-balance", "annual-rate", "term-months"].forEach((id) => {
    $(id).addEventListener("input", updatePaymentPreview);
  });

  els.insuranceEnabled.addEventListener("change", () => {
    els.insuranceFields.classList.toggle("disabled", !els.insuranceEnabled.checked);
  });

  document
    .querySelectorAll('input[name="strategy"]')
    .forEach((radio) => radio.addEventListener("change", clearWarning));
}

async function main() {
  try {
    bindEvents();
    addContributionRow();
    await loadWasm();
  } catch (err) {
    // Last-resort guard: even a bug in the UI bootstrap must not leave
    // the page looking healthy.
    console.error("Startup failed:", err);
    showError(`The page could not start up (${err && err.message ? err.message : "unknown error"}). Please reload.`);
  }
}

main();
