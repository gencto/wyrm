//! Why a DQL text, a key pattern, a CEL expression or a DSA text is refused. `Display` is the
//! message a person reads (the stage's message of a [`crate::ParseError`], an action's answer).

use wyrm_core::keyspace;

use crate::cel::{MAX_EXPR, MAX_LIST_LITERAL, MAX_LOOKUPS, MAX_MACROS, MAX_REGEX, MAX_VALUE_ITEMS};

/// Why a text does not split into its parts ([`crate::parse::split_top`], the words of a stage).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LexError {
    #[error("a quote is not closed")]
    Quote,
    #[error("brackets do not match")]
    Brackets,
}

impl From<LexError> for String {
    fn from(e: LexError) -> Self {
        e.to_string()
    }
}

/// Why a text is no full node key ([`crate::pattern::check_key`]).
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum KeyError {
    #[error("{0}: a full key wy/<site>/… (at least a section)")]
    NotFull(String),
    #[error("{key}: {seg:?} {error:?}")]
    Seg {
        key: String,
        seg: String,
        error: keyspace::KeyError,
    },
}

impl From<KeyError> for String {
    fn from(e: KeyError) -> Self {
        e.to_string()
    }
}

/// Why a text is no key pattern ([`crate::pattern::Pattern`]).
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum PatternError {
    #[error("{0:?}: a full key pattern wy/<site>/<section>/… (wildcards * and **)")]
    NotFull(String),
    /// A segment of a full pattern that is no key segment.
    #[error("{text:?}: {seg:?}: {error:?}")]
    Seg {
        text: String,
        seg: String,
        error: keyspace::KeyError,
    },
    #[error("{0:?}: the site and the section are fixed (no wildcard before wy/<site>/<section>)")]
    Wildcard(String),
    #[error("a relative pattern below the row (./*, ./**, a/*)")]
    NoRelative,
    #[error("{0:?}: a sublist stays below the row")]
    Above(String),
    /// A segment of a relative pattern that is no key segment.
    #[error("{seg:?}: {error:?}")]
    RelativeSeg {
        seg: String,
        error: keyspace::KeyError,
    },
}

impl From<PatternError> for String {
    fn from(e: PatternError) -> Self {
        e.to_string()
    }
}

/// Why a node named from a row is no key ([`crate::pattern::resolve`]).
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ResolveError {
    /// A full key that is none.
    #[error("{0}")]
    Key(#[from] KeyError),
    #[error("{target:?} from {row}: leaves the site")]
    Leaves { target: String, row: String },
    #[error("{target:?} from {row}: {error}")]
    Below {
        target: String,
        row: String,
        error: Box<KeyError>,
    },
}

impl From<ResolveError> for String {
    fn from(e: ResolveError) -> Self {
        e.to_string()
    }
}

/// Why a CEL expression is refused, or why one evaluation of it failed ([`crate::cel`]).
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum CelError {
    #[error("an empty expression")]
    Empty,
    #[error("an expression is at most {MAX_EXPR} bytes")]
    TooLong,
    /// The first line of the parser's report.
    #[error("CEL: {0}")]
    Syntax(String),
    #[error("CEL: a macro inside another macro: chain them instead (list.filter(…).map(…))")]
    NestedMacro,
    #[error("CEL: at most {MAX_MACROS} macros in an expression")]
    Macros,
    #[error(
        "CEL: no + in a macro's range (it would run the macro on a longer list than a value holds)"
    )]
    RangeGrows,
    #[error("CEL: no + inside a macro (it would grow each item)")]
    BodyGrows,
    #[error("CEL: no list literal inside a macro")]
    ListInMacro,
    #[error("CEL: a list literal of at most {MAX_LIST_LITERAL} items")]
    ListLiteral,
    #[error("CEL: no map literal inside a macro")]
    MapInMacro,
    #[error("CEL: no struct literal inside a macro")]
    StructInMacro,
    #[error("CEL: matches() takes its pattern as literal text")]
    PatternNotLiteral,
    #[error("CEL: matches(): the pattern is too large (at most {MAX_REGEX} bytes compiled)")]
    PatternTooLarge,
    #[error("CEL: matches(): {0}")]
    Pattern(regex::Error),
    #[error("CEL: too costly for one row ({MAX_LOOKUPS} variable lookups or the time bound)")]
    TooCostly,
    /// The evaluation's own error.
    #[error("{0}")]
    Run(#[from] ::cel::ExecutionError),
    #[error("a result of more than {MAX_VALUE_ITEMS} items (text counts one per 16 bytes)")]
    ResultTooLarge,
    #[error("not a finite number")]
    NotFinite,
    #[error("a function ({0}), not a value")]
    Function(String),
    #[error("not a plain value")]
    NotPlain,
}

impl From<CelError> for String {
    fn from(e: CelError) -> Self {
        e.to_string()
    }
}

/// Why a DSA filter or a DSA DQL text has no WYRM form ([`crate::dsa`]).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DsaError {
    #[error("{0}")]
    Lex(#[from] LexError),
    #[error("{0:?}: not part of a filter")]
    NotFilter(char),
    #[error("filter <tests>")]
    NoTests,
    #[error("a ) without its (")]
    Unopened,
    #[error("( is not closed")]
    Unclosed,
    #[error("#: a quoted column name")]
    HashName,
    #[error("a list ends with ]")]
    ListEnd,
    /// What stands where a value belongs, as the lexer names it.
    #[error("expected a value, found {0}")]
    NoValue(String),
    /// What stands where a test belongs, as the lexer names it.
    #[error("expected a test, found {0}")]
    NoTest(String),
    #[error("{0}(: arguments end with )")]
    ArgsEnd(String),
    #[error(
        "{0}: a segment with a wildcard inside it has no WYRM form (use where name.matches(…))"
    )]
    WildcardInside(String),
    #[error("site: one segment")]
    Site,
    #[error("invoke <action>(…)")]
    InvokeForm,
    /// A refused stage, counted from 1.
    #[error("stage {0}: {1}")]
    Stage(usize, Box<DsaError>),
}

impl From<DsaError> for String {
    fn from(e: DsaError) -> Self {
        e.to_string()
    }
}
