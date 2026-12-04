//! WYRM embedded historian (ADR 0014): watch groups record point values into
//! a day-partitioned redb store; queries return raw rows or rollups.

pub mod block;
pub mod engine;
pub(crate) mod jblock;
pub mod query;
pub mod rollup;
pub mod store;
pub mod time;

pub use engine::{
    Counters, GroupCfg, Historian, Logging, SessionOpener, SinkStats, WatchCfg, FOLLOWS_PER_SESSION,
};
pub use query::{parse_selector, HistoryRead, QueryError};
pub use rollup::{Folder, Rollup};
pub use store::{encode_row, Change, ChangeBatch, ChangeLimit, Row, SealReport, Store};
pub use wyrm_core::history::{HistoryParamError, HistoryQuery, TimeUs, Window};
