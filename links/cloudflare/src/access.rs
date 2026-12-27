//! Access to one address of the plant for a limited time (ADR 0081, amendment).
//!
//! The end is written into the route's comment at Cloudflare, not into a store here: it
//! outlives a restart, people read it in the dashboard, and any WYRM link of the account
//! closes what is due. A comment that somebody changed there is no such mark any more, and
//! its route is theirs.

use crate::api::{Api, ApiError};
use crate::decode::Network;
use jiff::Timestamp;
use std::time::Duration;

/// How often what is due is looked for.
pub const SWEEP: Duration = Duration::from_secs(30);

const MARK: &str = "WYRM access until ";

/// The comment of a route that ends at `until`.
pub fn mark(until: Timestamp) -> String {
    format!("{MARK}{until}")
}

/// When the route ends; `None` for one without an end.
pub fn until(n: &Network) -> Option<Timestamp> {
    n.comment.strip_prefix(MARK)?.parse().ok()
}

/// This moment, in whole seconds.
pub fn this_second() -> Timestamp {
    Timestamp::from_second(wyrm_core::clock::now_s_signed()).unwrap_or(Timestamp::MAX)
}

/// What is open for a time, as a point shows it: `192.168.10.5 until 2026-12-27T10:00:00Z`.
pub fn shown(all: &[Network]) -> String {
    let mut open: Vec<String> = all
        .iter()
        .filter_map(|n| Some(format!("{} until {}", address(&n.network), until(n)?)))
        .collect();
    open.sort();
    open.join(", ")
}

/// One address without its `/32`.
pub fn address(network: &str) -> &str {
    network.strip_suffix("/32").unwrap_or(network)
}

/// Close every route of the account whose end has come, now and every `every`, as long as
/// the account's connection stands.
pub async fn sweep(api: Api, every: Duration) {
    let mut tick = tokio::time::interval(every);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tick.tick().await;
        if let Err(e) = close_due(&api).await {
            tracing::warn!("routes that are due were not looked for, the next try follows: {e}");
        }
    }
}

async fn close_due(api: &Api) -> Result<(), ApiError> {
    let now = this_second();
    for n in api.networks(None).await? {
        if until(&n).is_none_or(|end| end > now) {
            continue;
        }
        let address = address(&n.network);
        // one that stays must not keep the others open
        match api.delete_network(&n.id).await {
            Ok(()) => tracing::info!("access to {address} ended"),
            Err(e) => tracing::warn!("access to {address} is due and still open: {e}"),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test code")]
    use super::*;

    fn net(network: &str, comment: &str) -> Network {
        Network {
            id: String::new(),
            network: network.into(),
            comment: comment.into(),
            tunnel_id: String::new(),
        }
    }

    #[test]
    fn a_mark_is_read_back_and_nothing_else_is_one() {
        let end: Timestamp = "2026-12-27T10:00:00Z".parse().unwrap();
        assert_eq!(mark(end), "WYRM access until 2026-12-27T10:00:00Z");
        assert!(mark(end).len() <= 100, "Cloudflare's bound on a comment");
        assert_eq!(until(&net("10.0.0.1/32", &mark(end))), Some(end));
        for other in [
            "",
            "made by WYRM",
            "WYRM access until",
            "WYRM access until noon",
        ] {
            assert_eq!(until(&net("10.0.0.1/32", other)), None, "{other}");
        }
    }

    #[test]
    fn a_point_shows_only_what_ends() {
        let all = [
            net("192.168.1.9/32", "WYRM access until 2026-12-27T10:00:00Z"),
            net("192.168.2.0/24", "made by WYRM"),
        ];
        assert_eq!(shown(&all), "192.168.1.9 until 2026-12-27T10:00:00Z");
        assert_eq!(shown(&[]), "");
    }
}
