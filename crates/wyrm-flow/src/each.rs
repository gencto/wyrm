//! List expansion at deploy (ADR 0076 amendment 2026-12-21, spec 06 0.2.47): an instance of
//! a custom block with `each: {items, input?}` is made once per item.
//!
//! - Copy `n` (the item's position in the list, from 0) is the instance `<instance>/<n>`: its
//!   nodes are `<instance>/<n>/<inner>`, its steps `<instance>/<n>/<id>`.
//! - The segment [`ITEM`] in the `path` of an `invoke` or `set` anywhere inside a copy becomes
//!   the copy's item; with `input`, the item is also the constant of that block input.
//! - It all happens in [`crate::def::parse`]: after it, a copy's target is an ordinary static
//!   target, so the deploy proofs, step 7b (ADR 0075), the flow's tokens and the rights of
//!   `trigger`, `watch` and `ports` see every copy's target as if it were written out. An item
//!   is one key segment, so it never changes a key's shape, only one segment's name.

pub(crate) mod decode;

use wyrm_core::keyspace::KeyError;

/// The key of an instance that makes it once per item.
pub const KEY: &str = "each";
/// The segment of a command path that a copy's item fills.
pub const ITEM: &str = "{item}";
/// Items of one list at most: step 8's node bound (each copy is charged against it too).
pub const MAX_ITEMS: usize = crate::def::MAX_NODES;
/// The longest item, in bytes.
pub const MAX_ITEM_BYTES: usize = 128;

wyrm_core::name_enum! {
    /// The fields of `each`.
    pub enum EachField as "each field" {
        /// The list: one copy per item.
        Items => "items",
        /// The block input that gets the item as its constant.
        Input => "input",
    }
}

wyrm_core::name_enum! {
    /// The node types whose `path` an item fills: the command blocks.
    pub enum Filled as "command block" {
        Invoke => "invoke",
        Set => "set",
    }
}

/// An instance's `each`, as read.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Each {
    /// One copy per item, in this order.
    pub items: Vec<String>,
    /// The block input that gets the item as its constant in each copy.
    pub input: Option<String>,
}

/// Why an instance's `each` is refused; the text follows `nodes.<id>.each`.
#[derive(Debug, PartialEq, thiserror::Error)]
pub enum EachError {
    #[error(": expected a map {{items: [<text>], input?: <block input>}}")]
    Shape,
    #[error(".{field}: unknown field (each takes items and input)")]
    UnknownField { field: String },
    #[error(".items: required, a list of texts")]
    Items,
    #[error(".items: {count} items, at most {MAX_ITEMS}")]
    TooMany { count: usize },
    #[error(".items[{index}]: expected a text")]
    NotText { index: usize },
    #[error(".items[{index}]: {error}")]
    Item { index: usize, error: KeyError },
    #[error(".items[{index}]: longer than {MAX_ITEM_BYTES} bytes")]
    Long { index: usize },
    #[error(".items[{index}]: {item} is in the list twice")]
    Twice { index: usize, item: String },
    #[error(".input: expected the name of an input of the block")]
    InputText,
    #[error(".input: {block} has no input {input}")]
    NoInput { block: String, input: String },
    #[error(".input: {block}.{input} is read-only: an item comes from outside the block")]
    ReadOnly { block: String, input: String },
    #[error(".input: {input} has a constant in values too")]
    InValues { input: String },
    #[error(": an instance inside a copy takes no each ({{item}} would name two items)")]
    Nested,
    #[error(
        ": an instance inside the block of repeat {repeat} takes no each \
         (a repeat's block is compiled once, its targets are the same for every row)"
    )]
    InRepeat { repeat: String },
}

#[cfg(test)]
mod tests;
