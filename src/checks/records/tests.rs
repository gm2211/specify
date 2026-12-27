use super::*;

#[test]
fn gate_stats_aggregate() {
    let run = |time: &str, host: &str, ms: u64, failures: Value| json!({"time":time,"host":host,"ms":ms,"pass":arr(&failures).is_empty(),"failures":failures});
    let records = [
        run("2026-12-20T23:59:59.000Z", "a", 100, json!([])),
        run(
            "2026-12-21T00:00:00.000Z",
            "a",
            300,
            json!([{"code":"verify:failed","id":"s/A"},{"code":"verify:failed","id":"s/B"}]),
        ),
        run(
            "2026-12-27T10:00:00.000Z",
            "b",
            200,
            json!([{"code":"verify:failed","id":"s/A"},{"code":"lock:stale"}]),
        ),
    ];
    let all = aggregate(&records, None);
    assert_eq!(
        (&all["runs"], &all["passed"], &all["passRate"]),
        (&json!(3), &json!(1), &json!(0.333))
    );
    assert_eq!((&all["p50Ms"], &all["p95Ms"]), (&json!(200), &json!(300)));
    // A run counts once per reason, however many checks share it.
    assert_eq!(
        all["failuresByReason"],
        json!([{"code":"verify:failed","runs":2},{"code":"lock:stale","runs":1}])
    );
    assert_eq!(
        all["failuresByCheck"][0],
        json!({"id":"s/A","code":"verify:failed","runs":2})
    );
    // 2026-12-20 is a Sunday, so it belongs to the week of the 14th.
    assert_eq!(all["byWeek"]["2026-12-14"]["runs"], 1);
    assert_eq!(all["byWeek"]["2026-12-21"]["runs"], 2);
    assert_eq!(all["byHost"]["a"]["passRate"], 0.5);
    let since = aggregate(&records, Some("2026-12-27"));
    assert_eq!(since["runs"], 1);
    let none = aggregate(&records, Some("2027-01-01"));
    assert_eq!(
        (&none["runs"], &none["passRate"]),
        (&json!(0), &Value::Null)
    );
}

#[test]
fn record_timestamps() {
    assert_eq!(timestamp(Duration::ZERO), "1970-01-01T00:00:00.000Z");
    assert_eq!(
        timestamp(Duration::from_millis(1_798_329_600_123)),
        "2026-12-27T00:00:00.123Z"
    );
    for day in ["2000-02-29", "2026-12-31", "2027-01-01"] {
        assert_eq!(days(day).map(date).as_deref(), Some(day));
    }
    assert_ne!(days("2026-02-30").map(date).as_deref(), Some("2026-02-30"));
}
