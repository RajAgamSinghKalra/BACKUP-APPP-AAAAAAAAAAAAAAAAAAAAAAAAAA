use crate::types::{IdleDecision, IdleMetrics, IdlePolicy};

pub fn evaluate_idle(
    policy: &IdlePolicy,
    metrics: IdleMetrics,
    currently_running: bool,
) -> IdleDecision {
    if !policy.enabled {
        return IdleDecision::StayPaused;
    }

    let below_thresholds = metrics.cpu_percent <= policy.cpu_percent_threshold as f32
        && metrics.gpu_percent <= policy.gpu_percent_threshold as f32
        && metrics.memory_percent <= policy.memory_percent_threshold as f32
        && metrics.drive_percent <= policy.drive_percent_threshold as f32;

    match (currently_running, below_thresholds) {
        (false, true) => IdleDecision::StartEligible,
        (true, false) => IdleDecision::PauseRequired,
        _ => IdleDecision::StayPaused,
    }
}

#[cfg(test)]
mod tests {
    use super::evaluate_idle;
    use crate::types::{IdleDecision, IdleMetrics, IdlePolicy};

    #[test]
    fn requests_start_only_when_all_metrics_are_under_threshold() {
        let decision = evaluate_idle(
            &IdlePolicy::default(),
            IdleMetrics {
                cpu_percent: 20.0,
                gpu_percent: 19.0,
                memory_percent: 30.0,
                drive_percent: 14.0,
            },
            false,
        );
        assert_eq!(decision, IdleDecision::StartEligible);
    }
}
