//! The `status` and `error` leaves and the values of points: publish,
//! mark and mark stale.

use super::*;

pub(super) fn status_path(base: &str) -> String {
    format!("{base}/{STATUS}")
}

fn error_path(base: &str) -> String {
    format!("{base}/{ERROR}")
}

/// The `status` leaf: an enum of [`NodeState::LABELS`].
pub(super) fn status_meta() -> NodeMeta {
    NodeMeta::leaf(TypeCode::Enum)
        .is("wy:df-status")
        .enum_values(NodeState::LABELS)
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

/// Publish a point value when it or its quality changed, or (heartbeat,
/// [`Driver::republish`]) when the last sample is at least `republish` old.
pub(super) async fn put_point(
    ctx: &LinkCtx,
    path: &str,
    v: Value,
    q: Quality,
    qual: Option<&str>,
    republish: Option<Duration>,
    at_us: Option<u64>,
) {
    let fresh = |t: u64| {
        republish.is_none_or(|d| {
            now_us().saturating_sub(t) < u64::try_from(d.as_micros()).unwrap_or(u64::MAX)
        })
    };
    if ctx
        .last(path)
        .is_some_and(|s| s.v == v && s.q == q && fresh(s.t))
    {
        return;
    }
    let _ = ctx
        .update_sample(
            path,
            Sample {
                v,
                q,
                t: at_us.unwrap_or_else(now_us),
            },
            qual,
        )
        .await;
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
                let _ = ctx
                    .update_sample(
                        &p,
                        Sample {
                            v: s.v,
                            q,
                            t: now_us(),
                        },
                        Some(qual),
                    )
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
                    v: s.v,
                    q: Quality::Uncertain,
                    t: now_us(),
                };
                let _ = ctx.update_sample(&p, stale, Some(QUAL_STALE)).await;
            }
        }
    }
}
