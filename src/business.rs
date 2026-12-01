//! BUSINESS & ENTREPRENEUR INTELLIGENCE LAYER FOR THE COMMANDAGI RUST SDK.
//!
//! Zero external dependencies: strongly-typed pure analytics engines (unit economics, market share,
//! revenue funnels with dollars at risk, RPV experiments, bounded business commands, and
//! subordinated developer telemetry rollup) plus ergonomic client handles wired onto
//! [`crate::client::CommandAGI`].

use crate::client::{CommandAGI, Error};
use crate::design::Json;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProvenanceStatus {
    Observed,
    Derived,
    Modeled,
    Planned,
}

impl ProvenanceStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Observed => "observed",
            Self::Derived => "derived",
            Self::Modeled => "modeled",
            Self::Planned => "planned",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RiskClass {
    Low,
    Medium,
    High,
    Critical,
}

impl RiskClass {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Critical => "critical",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApprovalPolicy {
    AutoWithinLimit,
    OwnerReview,
    DualApproval,
    ManualOnly,
}

impl ApprovalPolicy {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::AutoWithinLimit => "auto_within_limit",
            Self::OwnerReview => "owner_review",
            Self::DualApproval => "dual_approval",
            Self::ManualOnly => "manual_only",
        }
    }
}

fn round_n(v: f64, places: i32) -> f64 {
    let f = 10_f64.powi(places);
    (v * f).round() / f
}

/// Executive unit economics input.
#[derive(Clone, Debug, Default)]
pub struct UnitEconomicsInput {
    pub currency: String,
    pub mrr_usd: f64,
    pub gmv_usd: Option<f64>,
    pub revenue_usd: Option<f64>,
    pub cogs_usd: Option<f64>,
    pub active_customers: Option<f64>,
    pub new_customers: Option<f64>,
    pub sales_marketing_spend_usd: Option<f64>,
    pub monthly_churn_rate: Option<f64>,
    pub gross_margin_pct: Option<f64>,
    pub starting_mrr_usd: Option<f64>,
    pub expansion_mrr_usd: f64,
    pub contraction_mrr_usd: f64,
    pub churned_mrr_usd: f64,
    pub net_burn_usd: Option<f64>,
    pub net_new_arr_usd: Option<f64>,
}

/// Computed executive unit economics.
#[derive(Clone, Debug, PartialEq)]
pub struct UnitEconomics {
    pub currency: String,
    pub mrr_usd: f64,
    pub arr_usd: f64,
    pub gmv_usd: Option<f64>,
    pub take_rate_pct: Option<f64>,
    pub gross_margin_pct: Option<f64>,
    pub arpu_usd: Option<f64>,
    pub cac_usd: Option<f64>,
    pub ltv_usd: Option<f64>,
    pub ltv_to_cac: Option<f64>,
    pub payback_months: Option<f64>,
    pub net_dollar_retention_pct: Option<f64>,
    pub gross_dollar_retention_pct: Option<f64>,
    pub burn_multiple: Option<f64>,
    pub provenance: ProvenanceStatus,
}

pub fn compute_unit_economics(input: &UnitEconomicsInput) -> UnitEconomics {
    let currency = if input.currency.trim().is_empty() {
        "USD".to_string()
    } else {
        input.currency.trim().to_uppercase()
    };
    let mrr = input.mrr_usd;
    let arr = mrr * 12.0;
    let revenue = input.revenue_usd.unwrap_or(mrr);

    let gross_margin = input.gross_margin_pct.or_else(|| {
        if revenue > 0.0 {
            input.cogs_usd.map(|c| ((revenue - c) / revenue) * 100.0)
        } else {
            None
        }
    });
    let take_rate = input.gmv_usd.and_then(|g| if g > 0.0 { Some((revenue / g) * 100.0) } else { None });
    let arpu = input.active_customers.and_then(|a| if a > 0.0 { Some(mrr / a) } else { None });
    let cac = match (input.sales_marketing_spend_usd, input.new_customers) {
        (Some(s), Some(n)) if n > 0.0 => Some(s / n),
        _ => None,
    };
    let margin_frac = gross_margin.map(|g| (g / 100.0).clamp(0.0, 1.0)).unwrap_or(1.0);
    let gp_per_cust = arpu.map(|a| a * margin_frac);
    let ltv = match (gp_per_cust, input.monthly_churn_rate) {
        (Some(gp), Some(c)) if c > 0.0 => Some(gp / c),
        _ => None,
    };
    let ltv_to_cac = match (ltv, cac) {
        (Some(l), Some(c)) if c > 0.0 => Some(l / c),
        _ => None,
    };
    let payback = match (cac, gp_per_cust) {
        (Some(c), Some(gp)) if gp > 0.0 => Some(c / gp),
        _ => None,
    };
    let ndr = input.starting_mrr_usd.and_then(|s| {
        if s > 0.0 {
            Some(((s + input.expansion_mrr_usd - input.contraction_mrr_usd - input.churned_mrr_usd) / s) * 100.0)
        } else {
            None
        }
    });
    let gdr = input.starting_mrr_usd.and_then(|s| {
        if s > 0.0 {
            Some(((s - input.contraction_mrr_usd - input.churned_mrr_usd) / s) * 100.0)
        } else {
            None
        }
    });
    let burn_multiple = match (input.net_burn_usd, input.net_new_arr_usd) {
        (Some(b), Some(a)) if a > 0.0 => Some(b / a),
        _ => None,
    };

    UnitEconomics {
        currency,
        mrr_usd: round_n(mrr, 2),
        arr_usd: round_n(arr, 2),
        gmv_usd: input.gmv_usd.map(|v| round_n(v, 2)),
        take_rate_pct: take_rate.map(|v| round_n(v, 2)),
        gross_margin_pct: gross_margin.map(|v| round_n(v, 2)),
        arpu_usd: arpu.map(|v| round_n(v, 2)),
        cac_usd: cac.map(|v| round_n(v, 2)),
        ltv_usd: ltv.map(|v| round_n(v, 2)),
        ltv_to_cac: ltv_to_cac.map(|v| round_n(v, 2)),
        payback_months: payback.map(|v| round_n(v, 1)),
        net_dollar_retention_pct: ndr.map(|v| round_n(v, 2)),
        gross_dollar_retention_pct: gdr.map(|v| round_n(v, 2)),
        burn_multiple: burn_multiple.map(|v| round_n(v, 2)),
        provenance: ProvenanceStatus::Derived,
    }
}

/// One competitor entry for market share analysis.
#[derive(Clone, Debug, PartialEq)]
pub struct CompetitorSnapshot {
    pub id: String,
    pub name: String,
    pub is_self: bool,
    pub estimated_monthly_revenue_usd: f64,
    pub provenance: ProvenanceStatus,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RankedCompetitor {
    pub rank: usize,
    pub id: String,
    pub name: String,
    pub is_self: bool,
    pub estimated_monthly_revenue_usd: f64,
    pub share_pct: f64,
    pub provenance: ProvenanceStatus,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MarketShareEstimate {
    pub category_name: String,
    pub lens: String,
    pub total_monthly_revenue_usd: f64,
    pub hhi: f64,
    pub concentration: &'static str,
    pub self_rank: Option<usize>,
    pub self_share_pct: Option<f64>,
    pub competitors: Vec<RankedCompetitor>,
}

pub fn compute_market_share(
    category_name: &str,
    lens: &str,
    competitors: &[CompetitorSnapshot],
    own: Option<CompetitorSnapshot>,
) -> MarketShareEstimate {
    let mut entries = competitors.to_vec();
    if let Some(me) = own {
        if !entries.iter().any(|e| e.is_self) {
            entries.push(me);
        }
    }
    entries.sort_by(|a, b| b.estimated_monthly_revenue_usd.total_cmp(&a.estimated_monthly_revenue_usd));
    let total: f64 = entries.iter().map(|e| e.estimated_monthly_revenue_usd.max(0.0)).sum();
    let ranked: Vec<RankedCompetitor> = entries
        .into_iter()
        .enumerate()
        .map(|(i, e)| {
            let share = if total > 0.0 { (e.estimated_monthly_revenue_usd / total) * 100.0 } else { 0.0 };
            RankedCompetitor {
                rank: i + 1,
                id: e.id,
                name: e.name,
                is_self: e.is_self,
                estimated_monthly_revenue_usd: round_n(e.estimated_monthly_revenue_usd, 2),
                share_pct: round_n(share, 2),
                provenance: e.provenance,
            }
        })
        .collect();
    let hhi = round_n(ranked.iter().map(|r| r.share_pct * r.share_pct).sum(), 1);
    let concentration = if hhi >= 2500.0 {
        "concentrated"
    } else if hhi >= 1500.0 {
        "moderate"
    } else {
        "fragmented"
    };
    let self_row = ranked.iter().find(|r| r.is_self);
    MarketShareEstimate {
        category_name: category_name.to_string(),
        lens: lens.to_string(),
        total_monthly_revenue_usd: round_n(total, 2),
        hhi,
        concentration,
        self_rank: self_row.map(|r| r.rank),
        self_share_pct: self_row.map(|r| r.share_pct),
        competitors: ranked,
    }
}

/// Revenue funnel step with optional industry benchmark conversion rate.
#[derive(Clone, Debug)]
pub struct RevenueFunnelStepInput {
    pub id: String,
    pub name: String,
    pub visitors: u64,
    pub benchmark_conversion_rate: Option<f64>,
    pub recommended_action: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RevenueFunnelStep {
    pub id: String,
    pub name: String,
    pub visitors: u64,
    pub drop_off_count: u64,
    pub conversion_rate_pct: f64,
    pub cumulative_rate_pct: f64,
    pub revenue_at_risk_usd: f64,
    pub recoverable_revenue_usd: f64,
    pub recommended_action: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RevenueFunnel {
    pub entry_visitors: u64,
    pub converted_visitors: u64,
    pub overall_conversion_rate_pct: f64,
    pub observed_revenue_usd: f64,
    pub total_revenue_at_risk_usd: f64,
    pub total_recoverable_revenue_usd: f64,
    pub biggest_leak_step_id: Option<String>,
    pub steps: Vec<RevenueFunnelStep>,
}

pub fn analyze_revenue_funnel(
    steps: &[RevenueFunnelStepInput],
    avg_order_value_usd: f64,
    recoverable_capture_rate: f64,
) -> RevenueFunnel {
    if steps.is_empty() {
        return RevenueFunnel {
            entry_visitors: 0,
            converted_visitors: 0,
            overall_conversion_rate_pct: 0.0,
            observed_revenue_usd: 0.0,
            total_revenue_at_risk_usd: 0.0,
            total_recoverable_revenue_usd: 0.0,
            biggest_leak_step_id: None,
            steps: Vec::new(),
        };
    }
    let first_v = steps[0].visitors;
    let final_v = steps[steps.len() - 1].visitors;
    let mut evaluated = Vec::with_capacity(steps.len());
    for (i, s) in steps.iter().enumerate() {
        let prev_v = if i == 0 { s.visitors } else { steps[i - 1].visitors };
        let step_conv = if i == 0 {
            1.0
        } else if prev_v > 0 {
            (s.visitors as f64 / prev_v as f64).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let cum_rate = if first_v > 0 {
            (s.visitors as f64 / first_v as f64).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let drop = if i == 0 { 0 } else { prev_v.saturating_sub(s.visitors) };
        let downstream = if s.visitors > 0 {
            (final_v as f64 / s.visitors as f64).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let at_risk = if i == 0 { 0.0 } else { drop as f64 * downstream * avg_order_value_usd };
        let recoverable = if i > 0 && drop > 0 {
            if let Some(bench) = s.benchmark_conversion_rate {
                if bench > step_conv {
                    let target = (prev_v as f64 * bench.clamp(0.0, 1.0)).round() as u64;
                    target.saturating_sub(s.visitors) as f64 * downstream * avg_order_value_usd
                } else {
                    at_risk * recoverable_capture_rate.clamp(0.0, 1.0)
                }
            } else {
                at_risk * recoverable_capture_rate.clamp(0.0, 1.0)
            }
        } else {
            0.0
        };
        evaluated.push(RevenueFunnelStep {
            id: s.id.clone(),
            name: s.name.clone(),
            visitors: s.visitors,
            drop_off_count: drop,
            conversion_rate_pct: round_n(step_conv * 100.0, 2),
            cumulative_rate_pct: round_n(cum_rate * 100.0, 2),
            revenue_at_risk_usd: round_n(at_risk, 2),
            recoverable_revenue_usd: round_n(recoverable, 2),
            recommended_action: s.recommended_action.clone(),
        });
    }
    let biggest = evaluated
        .iter()
        .skip(1)
        .max_by(|a, b| a.revenue_at_risk_usd.total_cmp(&b.revenue_at_risk_usd))
        .filter(|s| s.revenue_at_risk_usd > 0.0)
        .map(|s| s.id.clone());

    RevenueFunnel {
        entry_visitors: first_v,
        converted_visitors: final_v,
        overall_conversion_rate_pct: if first_v > 0 {
            round_n((final_v as f64 / first_v as f64) * 100.0, 2)
        } else {
            0.0
        },
        observed_revenue_usd: round_n(final_v as f64 * avg_order_value_usd, 2),
        total_revenue_at_risk_usd: round_n(evaluated.iter().map(|s| s.revenue_at_risk_usd).sum(), 2),
        total_recoverable_revenue_usd: round_n(evaluated.iter().map(|s| s.recoverable_revenue_usd).sum(), 2),
        biggest_leak_step_id: biggest,
        steps: evaluated,
    }
}

/// Experiment evaluation in Revenue per Visitor (RPV) and annualized dollars.
#[derive(Clone, Debug)]
pub struct ExperimentArm {
    pub visitors: u64,
    pub conversions: u64,
    pub revenue_usd: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExperimentReadout {
    pub name: String,
    pub rpv_control_usd: f64,
    pub rpv_variant_usd: f64,
    pub rpv_lift_pct: Option<f64>,
    pub estimated_monthly_impact_usd: f64,
    pub estimated_annual_impact_usd: f64,
    pub z_score: f64,
    pub p_value: f64,
    pub statistically_significant: bool,
    pub decision: &'static str,
}

fn two_tailed_p_value(z: f64) -> f64 {
    let abs_z = z.abs() / std::f64::consts::SQRT_2;
    let t = 1.0 / (1.0 + 0.3275911 * abs_z);
    let poly = ((((1.061405429 * t - 1.453152027) * t + 1.421413741) * t - 0.284496736) * t + 0.254829592) * t;
    (poly * (-abs_z * abs_z).exp()).clamp(0.0, 1.0)
}

pub fn evaluate_experiment(name: &str, control: &ExperimentArm, variant: &ExperimentArm, monthly_traffic: u64) -> ExperimentReadout {
    let rate_c = if control.visitors > 0 { control.conversions as f64 / control.visitors as f64 } else { 0.0 };
    let rate_v = if variant.visitors > 0 { variant.conversions as f64 / variant.visitors as f64 } else { 0.0 };
    let rpv_c = if control.visitors > 0 { control.revenue_usd / control.visitors as f64 } else { 0.0 };
    let rpv_v = if variant.visitors > 0 { variant.revenue_usd / variant.visitors as f64 } else { 0.0 };
    let rpv_delta = rpv_v - rpv_c;
    let rpv_lift = if rpv_c > 0.0 { Some((rpv_delta / rpv_c) * 100.0) } else { None };
    let monthly = rpv_delta * monthly_traffic as f64;
    let total_v = control.visitors + variant.visitors;
    let pooled = if total_v > 0 { (control.conversions + variant.conversions) as f64 / total_v as f64 } else { 0.0 };
    let se = if control.visitors > 0 && variant.visitors > 0 && pooled > 0.0 && pooled < 1.0 {
        (pooled * (1.0 - pooled) * (1.0 / control.visitors as f64 + 1.0 / variant.visitors as f64)).sqrt()
    } else {
        0.0
    };
    let z = if se > 0.0 { (rate_v - rate_c) / se } else { 0.0 };
    let p = if se > 0.0 { two_tailed_p_value(z) } else { 1.0 };
    let sig = p < 0.05 && control.visitors >= 30 && variant.visitors >= 30;
    let decision = if sig && rpv_delta > 0.0 {
        "ship_variant"
    } else if sig && rpv_delta < 0.0 {
        "keep_control"
    } else if control.visitors >= 500 && variant.visitors >= 500 && !sig {
        "inconclusive"
    } else {
        "keep_running"
    };
    ExperimentReadout {
        name: name.to_string(),
        rpv_control_usd: round_n(rpv_c, 4),
        rpv_variant_usd: round_n(rpv_v, 4),
        rpv_lift_pct: rpv_lift.map(|v| round_n(v, 2)),
        estimated_monthly_impact_usd: round_n(monthly, 2),
        estimated_annual_impact_usd: round_n(monthly * 12.0, 2),
        z_score: round_n(z, 3),
        p_value: round_n(p, 4),
        statistically_significant: sig,
        decision,
    }
}

/// Closed-loop bounded business command with spend limits, risk class, approval policy, and rollback plan.
#[derive(Clone, Debug, PartialEq)]
pub struct BusinessCommand {
    pub id: String,
    pub title: String,
    pub intent: String,
    pub target: String,
    pub action: String,
    pub spend_limit_usd: f64,
    pub risk_class: RiskClass,
    pub approval_policy: ApprovalPolicy,
    pub expected_impact_usd: f64,
    pub rollback_plan: String,
    pub evidence_refs: Vec<String>,
}

impl BusinessCommand {
    pub fn validate(&self) -> Result<(), String> {
        let mut problems = Vec::new();
        if self.title.trim().is_empty() {
            problems.push("command requires a non-empty title");
        }
        if self.target.trim().is_empty() {
            problems.push("command requires a target");
        }
        if !self.spend_limit_usd.is_finite() || self.spend_limit_usd < 0.0 {
            problems.push("spend_limit_usd must be non-negative and finite");
        }
        if matches!(self.risk_class, RiskClass::High | RiskClass::Critical)
            && self.approval_policy == ApprovalPolicy::AutoWithinLimit
        {
            problems.push("high or critical risk commands cannot use AutoWithinLimit approval policy");
        }
        if self.risk_class != RiskClass::Low && self.rollback_plan.trim().is_empty() {
            problems.push("medium, high, and critical commands require an explicit rollback_plan");
        }
        if problems.is_empty() {
            Ok(())
        } else {
            Err(format!("invalid business command: {}", problems.join("; ")))
        }
    }

    pub fn expected_roi_multiple(&self) -> Option<f64> {
        if self.spend_limit_usd > 0.0 {
            Some(round_n(self.expected_impact_usd / self.spend_limit_usd, 2))
        } else {
            None
        }
    }
}

/// Subordinated developer telemetry rollup into business revenue & friction hotspots.
#[derive(Clone, Debug)]
pub struct TelemetryEvent {
    pub session_id: String,
    pub kind: String,
    pub path: String,
    pub latency_ms: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TelemetryRollup {
    pub total_events: usize,
    pub unique_sessions: usize,
    pub pageviews: usize,
    pub rage_clicks: usize,
    pub dead_clicks: usize,
    pub errors: usize,
    pub p95_latency_ms: Option<f64>,
    pub revenue_observed_usd: f64,
    pub friction_by_path: BTreeMap<String, usize>,
}

pub fn rollup_telemetry_to_business(events: &[TelemetryEvent], orders_usd: &[(String, f64)]) -> TelemetryRollup {
    let mut sessions = BTreeSet::new();
    let mut latencies = Vec::new();
    let mut friction_by_path: BTreeMap<String, usize> = BTreeMap::new();
    let (mut pageviews, mut rage_clicks, mut dead_clicks, mut errors) = (0, 0, 0, 0);

    for e in events {
        if !e.session_id.is_empty() {
            sessions.insert(e.session_id.clone());
        }
        match e.kind.as_str() {
            "pageview" | "view" => pageviews += 1,
            "rage_click" => {
                rage_clicks += 1;
                *friction_by_path.entry(e.path.clone()).or_insert(0) += 3;
            }
            "dead_click" => {
                dead_clicks += 1;
                *friction_by_path.entry(e.path.clone()).or_insert(0) += 2;
            }
            "error" => {
                errors += 1;
                *friction_by_path.entry(e.path.clone()).or_insert(0) += 5;
            }
            "web_vital" | "latency" => {
                if let Some(ms) = e.latency_ms {
                    if ms >= 0.0 && ms.is_finite() {
                        latencies.push(ms);
                    }
                }
            }
            _ => {}
        }
    }
    let mut rev = 0.0;
    for (sid, amt) in orders_usd {
        if !sid.is_empty() {
            sessions.insert(sid.clone());
        }
        rev += amt;
    }
    latencies.sort_by(|a, b| a.total_cmp(b));
    let p95 = if latencies.is_empty() {
        None
    } else {
        let idx = ((latencies.len() as f64) * 0.95) as usize;
        Some(round_n(latencies[idx.min(latencies.len() - 1)], 1))
    };
    TelemetryRollup {
        total_events: events.len(),
        unique_sessions: sessions.len(),
        pageviews,
        rage_clicks,
        dead_clicks,
        errors,
        p95_latency_ms: p95,
        revenue_observed_usd: round_n(rev, 2),
        friction_by_path,
    }
}

// ── CLIENT HANDLES WIRED ONTO `CommandAGI` ──────────────────────────────────────────────────────

pub struct BusinessClient<'a> {
    pub(crate) client: &'a CommandAGI,
}

impl BusinessClient<'_> {
    pub fn overview(&self) -> Result<Json, Error> {
        self.client.call("business_overview", Json::obj())
    }
}

pub struct IntelligenceClient<'a> {
    pub(crate) client: &'a CommandAGI,
}

impl IntelligenceClient<'_> {
    pub fn sessions(&self, site: &str) -> Result<Json, Error> {
        self.client.call("site_sessions", Json::obj().with("site", site))
    }

    pub fn competitors(&self, query: &str) -> Result<Json, Error> {
        self.client.call("web_search", Json::obj().with("query", query))
    }
}

pub struct DatasetsClient<'a> {
    pub(crate) client: &'a CommandAGI,
}

impl DatasetsClient<'_> {
    pub fn list(&self) -> Result<Json, Error> {
        self.client.call("market_list", Json::obj())
    }
}

pub struct EconomicsClient<'a> {
    pub(crate) client: &'a CommandAGI,
}

impl EconomicsClient<'_> {
    pub fn unit_economics(&self, input: &UnitEconomicsInput) -> UnitEconomics {
        compute_unit_economics(input)
    }

    pub fn revenue_series(&self) -> Result<Json, Error> {
        self.client.call("billing_charges", Json::obj())
    }
}

pub struct ExperimentsClient<'a> {
    pub(crate) client: &'a CommandAGI,
}

impl ExperimentsClient<'_> {
    pub fn evaluate(&self, name: &str, control: &ExperimentArm, variant: &ExperimentArm, monthly_traffic: u64) -> ExperimentReadout {
        evaluate_experiment(name, control, variant, monthly_traffic)
    }

    pub fn propose(&self, name: &str, hypothesis: &str, target: &str, spend_limit_usd: f64) -> Result<Json, Error> {
        let title = format!("Experiment: {name}");
        let intent = format!("{hypothesis} (target: {target}, spendLimitUsd: {spend_limit_usd:.2})");
        self.client.call("create_thread", Json::obj().with("title", title.as_str()).with("intent", intent.as_str()))
    }
}

pub struct CommandsClient<'a> {
    pub(crate) client: &'a CommandAGI,
}

impl CommandsClient<'_> {
    pub fn submit(&self, cmd: &BusinessCommand) -> Result<Json, Error> {
        cmd.validate().map_err(|msg| Error {
            tool: "create_thread".to_string(),
            message: msg,
            detail: None,
        })?;
        let intent = format!(
            "[{} | {} | limit=${:.2} | expectedImpact=${:.2}] {}\nTarget: {}\nAction: {}\nRollback: {}",
            cmd.risk_class.as_str().to_uppercase(),
            cmd.approval_policy.as_str(),
            cmd.spend_limit_usd,
            cmd.expected_impact_usd,
            cmd.intent,
            cmd.target,
            cmd.action,
            cmd.rollback_plan
        );
        self.client.call(
            "create_thread",
            Json::obj().with("title", cmd.title.as_str()).with("intent", intent.as_str()),
        )
    }
}

pub struct TelemetryClient<'a> {
    pub(crate) client: &'a CommandAGI,
}

impl TelemetryClient<'_> {
    pub fn rollup(&self, events: &[TelemetryEvent], orders_usd: &[(String, f64)]) -> TelemetryRollup {
        rollup_telemetry_to_business(events, orders_usd)
    }

    pub fn capture(&self, site: &str, event_type: &str, path: &str) -> Result<Json, Error> {
        self.client.call(
            "site_event_capture",
            Json::obj().with("site", site).with("type", event_type).with("path", path),
        )
    }
}
