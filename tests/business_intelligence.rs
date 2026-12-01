use commandagi::business::*;
use commandagi::client::{CommandAGI, Request, Response, Transport};
use std::cell::RefCell;
use std::rc::Rc;

struct FakeTransport {
    calls: Rc<RefCell<Vec<String>>>,
}

impl Transport for FakeTransport {
    fn send(&self, request: &Request) -> Result<Response, String> {
        self.calls.borrow_mut().push(request.body.clone().unwrap_or_default());
        Ok(Response {
            status: 200,
            body: r#"{"jsonrpc":"2.0","id":1,"result":{"content":[{"type":"text","text":"{\"ok\":true,\"threadId\":\"th_rs_1\"}"}]}}"#
                .to_string(),
        })
    }
}

#[test]
fn unit_economics_and_market_share_compute_accurately() {
    let econ = compute_unit_economics(&UnitEconomicsInput {
        currency: "usd".into(),
        mrr_usd: 100_000.0,
        active_customers: Some(500.0),
        new_customers: Some(50.0),
        sales_marketing_spend_usd: Some(25_000.0),
        gross_margin_pct: Some(80.0),
        monthly_churn_rate: Some(0.02),
        starting_mrr_usd: Some(90_000.0),
        expansion_mrr_usd: 15_000.0,
        churned_mrr_usd: 5_000.0,
        ..Default::default()
    });
    assert_eq!(econ.arr_usd, 1_200_000.0);
    assert_eq!(econ.cac_usd, Some(500.0));
    assert_eq!(econ.ltv_usd, Some(8000.0));
    assert_eq!(econ.ltv_to_cac, Some(16.0));
    assert_eq!(econ.net_dollar_retention_pct, Some(111.11));

    let market = compute_market_share(
        "Cloud CAD",
        "sensor_tower",
        &[CompetitorSnapshot {
            id: "inc".into(),
            name: "Incumbent".into(),
            is_self: false,
            estimated_monthly_revenue_usd: 400_000.0,
            provenance: ProvenanceStatus::Modeled,
        }],
        Some(CompetitorSnapshot {
            id: "self".into(),
            name: "Venture".into(),
            is_self: true,
            estimated_monthly_revenue_usd: 100_000.0,
            provenance: ProvenanceStatus::Observed,
        }),
    );
    assert_eq!(market.self_rank, Some(2));
    assert_eq!(market.self_share_pct, Some(20.0));
    assert_eq!(market.concentration, "concentrated");
}

#[test]
fn revenue_funnel_experiments_and_command_guardrails() {
    let funnel = analyze_revenue_funnel(
        &[
            RevenueFunnelStepInput { id: "visit".into(), name: "Visit".into(), visitors: 4000, benchmark_conversion_rate: None, recommended_action: None },
            RevenueFunnelStepInput { id: "checkout".into(), name: "Checkout".into(), visitors: 400, benchmark_conversion_rate: Some(0.15), recommended_action: Some("Fix CTA".into()) },
            RevenueFunnelStepInput { id: "paid".into(), name: "Paid".into(), visitors: 200, benchmark_conversion_rate: None, recommended_action: None },
        ],
        100.0,
        0.25,
    );
    assert_eq!(funnel.biggest_leak_step_id.as_deref(), Some("checkout"));
    assert!(funnel.total_revenue_at_risk_usd > 0.0);

    let exp = evaluate_experiment(
        "Annual Toggle",
        &ExperimentArm { visitors: 3000, conversions: 120, revenue_usd: 12_000.0 },
        &ExperimentArm { visitors: 3000, conversions: 180, revenue_usd: 21_600.0 },
        10_000,
    );
    assert_eq!(exp.decision, "ship_variant");
    assert!(exp.estimated_annual_impact_usd > 300_000.0);

    let unsafe_cmd = BusinessCommand {
        id: "cmd-bad".into(),
        title: "Unsafe".into(),
        intent: "Unsafe".into(),
        target: "ads:meta".into(),
        action: "scale".into(),
        spend_limit_usd: 5000.0,
        risk_class: RiskClass::High,
        approval_policy: ApprovalPolicy::AutoWithinLimit,
        expected_impact_usd: 10_000.0,
        rollback_plan: "Pause".into(),
        evidence_refs: vec![],
    };
    assert!(unsafe_cmd.validate().is_err());

    let calls = Rc::new(RefCell::new(Vec::new()));
    let cagi = CommandAGI::with_transport("cagi_test", FakeTransport { calls: calls.clone() });
    let safe_cmd = BusinessCommand {
        approval_policy: ApprovalPolicy::OwnerReview,
        ..unsafe_cmd
    };
    assert_eq!(safe_cmd.expected_roi_multiple(), Some(2.0));
    let res = cagi.commands().submit(&safe_cmd).unwrap();
    assert_eq!(res.get("threadId").and_then(|v| v.as_str()), Some("th_rs_1"));
    assert_eq!(calls.borrow().len(), 1);
    assert!(calls.borrow()[0].contains("owner_review"));

    let rollup = cagi.telemetry().rollup(
        &[
            TelemetryEvent { session_id: "s1".into(), kind: "pageview".into(), path: "/pricing".into(), latency_ms: None },
            TelemetryEvent { session_id: "s1".into(), kind: "rage_click".into(), path: "/pricing".into(), latency_ms: None },
            TelemetryEvent { session_id: "s1".into(), kind: "web_vital".into(), path: "/pricing".into(), latency_ms: Some(320.0) },
        ],
        &[("s1".into(), 149.0)],
    );
    assert_eq!(rollup.revenue_observed_usd, 149.0);
    assert_eq!(rollup.rage_clicks, 1);
    assert_eq!(rollup.p95_latency_ms, Some(320.0));
}
