//! The `status` and `error` leaves and the values of points: publish,
//! mark and mark stale.

use super::*;

pub(super) fn status_path(base: &str) -> String {
    format!("{base}/{STATUS}")
}

fn error_path(base: &str) -> String {
    format!("{base}/{ERROR}")
}

/// The `status` leaf: an enum of [`NodeState::labels`].
pub(super) fn status_meta() -> NodeMeta {
    NodeMeta::leaf(TypeCode::Enum)
        .is("wy:df-status")
        .enum_values(NodeState::labels())
}

/// The `status` leaf with a [`Driver::status_note`] as `attr.warning`.
pub(super) fn status_with(note: Option<&str>) -> NodeMeta {
    match note {
        Some(n) => status_meta().attr("warning", n),
        None => status_meta(),
    }
}

/// Publish the state; declare the `error` leaf while there is an error and
/// remove it when the error clears (DSA shows its `Error` the same way).
pub(super) async fn set_status(ctx: &LinkCtx, base: &str, state: NodeState, error: Option<&str>) {
    let _ = ctx
        .update(
            &status_path(base),
            Value::UInt(state as u64),
            Quality::Good,
            now_us(),
        )
        .await;
    let ep = error_path(base);
    match error {
        Some(e) => {
            if !ctx.has_node(&ep) {
                let meta = NodeMeta::leaf(TypeCode::String).is("wy:df-error");
                if ctx.declare_node(&ep, meta).await.is_err() {
                    return;
                }
            }
            let _ = ctx
                .update(&ep, Value::Str(e.into()), Quality::Good, now_us())
                .await;
        }
        None => {
            if ctx.has_node(&ep) {
                let _ = ctx.remove_node(&ep).await;
            }
        }
    }
}

/// Device times this much before the point's last one are of the same
/// moment: devices stamp in milliseconds, so two events may carry one time.
const SAME_MOMENT_US: u64 = 1000;

/// The time of a point's next sample: always later than `last`'s, because
/// a subscriber takes only a sample newer than the one it has.
///
/// `at` is the device's own time of the value `v`. It is kept when it lies
/// after the last sample and not after `now`. A value of the same moment as
/// the last one goes right behind it. Any other (no device time, the first
/// value of a point, a value of before the last sample, a device clock that
/// is ahead) is stamped `now`.
pub(super) fn next_time(last: Option<&Sample>, v: &Value, at: Option<u64>, now: u64) -> u64 {
    let Some(last) = last else {
        return now;
    };
    let behind = last.t.saturating_add(1);
    match at.filter(|at| *at <= now) {
        Some(at) if at > last.t => at,
        Some(at) if last.t - at < SAME_MOMENT_US && last.v != *v => behind,
        _ => now.max(behind),
    }
}

/// Publish a point value when it or its quality changed, or (heartbeat,
/// [`Driver::republish`]) when the last sample is at least `republish` old.
/// `at_us`: the device's time of the value ([`next_time`]).
pub(super) async fn put_point(
    ctx: &LinkCtx,
    path: &str,
    v: Value,
    q: Quality,
    qual: Option<&str>,
    republish: Option<Duration>,
    at_us: Option<u64>,
) {
    let now = now_us();
    let fresh = |t: u64| {
        republish.is_none_or(|d| {
            now.saturating_sub(t) < u64::try_from(d.as_micros()).unwrap_or(u64::MAX)
        })
    };
    let last = ctx.last(path);
    if last
        .as_ref()
        .is_some_and(|s| s.v == v && s.q == q && fresh(s.t))
    {
        return;
    }
    let t = next_time(last.as_ref(), &v, at_us, now);
    let _ = ctx.update_sample(path, Sample { v, q, t }, qual).await;
}

/// Re-publish the last values of `paths` with quality `q` (value kept).
pub(super) async fn mark(
    ctx: &LinkCtx,
    paths: impl IntoIterator<Item = String>,
    q: Quality,
    qual: &str,
) {
    for p in paths {
        if let Some(s) = ctx.last(&p) {
            if s.q != q {
                let t = next_time(Some(&s), &s.v, None, now_us());
                let _ = ctx
                    .update_sample(&p, Sample { v: s.v, q, t }, Some(qual))
                    .await;
            }
        }
    }
}

/// `uncertain/stale` for those of `paths` whose last sample is good (value
/// kept): a point never goes up in quality without an answer (final review
/// M1), so a `bad` point stays `bad`.
pub(super) async fn mark_stale(ctx: &LinkCtx, paths: impl IntoIterator<Item = String>) {
    for p in paths {
        if let Some(s) = ctx.last(&p) {
            if s.q == Quality::Good {
                let stale = Sample {
                    t: next_time(Some(&s), &s.v, None, now_us()),
                    v: s.v,
                    q: Quality::Uncertain,
                };
                let _ = ctx.update_sample(&p, stale, Some(QUAL_STALE)).await;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_800_000_000_000_000;

    fn next(last_t: u64, v: f64, at: Option<u64>) -> u64 {
        let last = Sample {
            v: Value::Float(1.0),
            q: Quality::Good,
            t: last_t,
        };
        next_time(Some(&last), &Value::Float(v), at, NOW)
    }

    #[test]
    fn without_a_device_time_the_sample_is_stamped_now() {
        assert_eq!(next_time(None, &Value::Null, None, NOW), NOW);
        assert_eq!(next(NOW - 5, 2.0, None), NOW);
        assert_eq!(next(NOW - 5, 1.0, None), NOW);
    }

    #[test]
    fn a_device_time_is_kept_between_the_last_sample_and_now() {
        let last = NOW - 10_000_000;
        assert_eq!(next(last, 2.0, Some(last + 1)), last + 1);
        assert_eq!(next(last, 2.0, Some(NOW)), NOW);
        // of before the last sample, or ahead of this host's clock
        assert_eq!(next(last, 2.0, Some(last - 3_600_000_000)), NOW);
        assert_eq!(next(last, 2.0, Some(NOW + 1)), NOW);
        // the first value of a point: what a subscriber saw before this
        // run of the link is not known here
        assert_eq!(
            next_time(None, &Value::Null, Some(NOW - 5_000_000), NOW),
            NOW
        );
    }

    #[test]
    fn samples_of_one_moment_follow_each_other() {
        let at = NOW - 10_000_000;
        assert_eq!(next(at, 2.0, Some(at)), at + 1);
        assert_eq!(next(at + 1, 2.0, Some(at)), at + 2);
        // the same value again (its quality changed, a heartbeat): now
        assert_eq!(next(at, 1.0, Some(at)), NOW);
    }

    #[test]
    fn the_time_always_grows() {
        for last in [NOW - 1, NOW, NOW + 1, NOW + 7_000_000] {
            for at in [None, Some(0), Some(last), Some(NOW), Some(u64::MAX)] {
                for v in [1.0, 2.0] {
                    assert!(next(last, v, at) > last, "{last} {at:?} {v}");
                }
            }
        }
    }
}
