//! Catalog entries of the third set of blocks (ADR 0044, `docs/flow-blocks.md`), in the
//! palette's order after the first sets.

use crate::catalog::{
    celled, col, cols, db, di, dl, dp, ds, ed, item, items, keyed, node_ref, p, pick, req, sc,
    suggest, DynPorts, Hint, Item, NodeType, Param, CONDITION_PORTS, ENABLED, INPUTS, INTERVAL_MS,
    ITEMS, KEY, KEY_SCOPE,
};
use crate::modes::ParamTy;
use crate::progress::{RunOutput, StepInput, StepOutput, DEFAULT_PIPELINE};
use crate::repeat::map::MapOutput;
use crate::repeat::RepeatOutput;
use wyrm_core::meta::Editor;

/// A block with the input `in`, its parameters and `out`.
const fn unary(
    ty: &'static str,
    category: &'static str,
    description: &'static str,
    inputs: &'static [&'static str],
    outputs: &'static [&'static str],
    params: &'static [Param],
) -> NodeType {
    NodeType {
        ty,
        category,
        description,
        inputs,
        outputs,
        dyn_inputs: None,
        dyn_outputs: None,
        params,
    }
}

/// A one-number function of `in`, in degrees where it is an angle.
const fn trig(ty: &'static str, description: &'static str) -> NodeType {
    unary(ty, "Trigonometry", description, &["in"], &["out"], &[])
}

/// A statistic over the variable inputs.
const fn stat(ty: &'static str, description: &'static str) -> NodeType {
    NodeType {
        ty,
        category: "Statistics",
        description,
        inputs: &[],
        outputs: &["out"],
        dyn_inputs: Some(ITEMS),
        dyn_outputs: None,
        params: &[INPUTS],
    }
}

const PRECISION: Param = di(
    p(
        "precision",
        ParamTy::Number,
        "Places after the point, 0…20 (default 0: an integer).",
    ),
    0,
);

pub const TYPES: &[NodeType] = &[
    // ---------- math, rounding, formatting (ADR 0044 §1) ----------
    NodeType {
        ty: "constant",
        category: "Variables",
        description: "A mathematical constant, sent at start.",
        inputs: &["in.name"],
        outputs: &["out"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[pick(
            p("name", ParamTy::String, "Which constant: π, e, √2, ln 2, ln 10, log₂ e, log₁₀ e."),
            &["pi", "e", "sqrt2", "ln2", "ln10", "log2e", "log10e"],
            "pi",
        )],
    },
    unary("factorial", "Math", "n! of the whole part of in (below 1: 1; above 170: null).", &["in"], &["out"], &[]),
    unary(
        "log",
        "Math",
        "The logarithm of in to base (in at most 0: null).",
        &["in", "in.base"],
        &["out"],
        &[di(p("base", ParamTy::Number, "The base (default 10)."), 10)],
    ),
    unary(
        "power",
        "Math",
        "in to the power exponent.",
        &["in", "in.exponent"],
        &["out"],
        &[di(p("exponent", ParamTy::Number, "The exponent (default 2)."), 2)],
    ),
    unary(
        "root",
        "Math",
        "The degree-th root of in (an odd whole degree takes a negative in).",
        &["in", "in.degree"],
        &["out"],
        &[di(p("degree", ParamTy::Number, "Which root (default 2: the square root)."), 2)],
    ),
    unary(
        "bound",
        "Math",
        "in held inside min…max; input_out_of_range says whether it was outside.",
        &["in", "in.min", "in.max"],
        &["out", "input_out_of_range"],
        &[
            p("min", ParamTy::Number, "The lowest value (none: no lower bound)."),
            p("max", ParamTy::Number, "The highest value (none: no upper bound; min wins when it is above max)."),
        ],
    ),
    unary(
        "round_up",
        "Math",
        "in rounded up to precision places; text: the same with precision places.",
        &["in", "in.precision"],
        &["out", "text"],
        &[PRECISION],
    ),
    unary(
        "round_down",
        "Math",
        "in rounded down to precision places; text: the same with precision places.",
        &["in", "in.precision"],
        &["out", "text"],
        &[PRECISION],
    ),
    unary(
        "format_number",
        "Text",
        "in as text by a pattern: #,##0.00 (0 a digit always shown, # one shown when needed, a comma groups, % multiplies by 100).",
        &["in", "in.format", "in.decimal_separator", "in.group_separator"],
        &["out"],
        &[
            ds(p("format", ParamTy::String, "The pattern, at most 64 bytes, with text before and after it (default #,##0.###)."), "#,##0.###"),
            ds(p("decimal_separator", ParamTy::String, "Before the places (default a point)."), "."),
            ds(p("group_separator", ParamTy::String, "Between the groups (default a comma; empty: none)."), ","),
        ],
    ),
    unary(
        "parse_number",
        "Text",
        "The first number in a text (1,234.5 kg: 1234.5; #ff and 0xff are hexadecimal).",
        &["in"],
        &["out"],
        &[],
    ),
    // ---------- trigonometry, in degrees ----------
    trig("sin", "The sine of in degrees."),
    trig("cos", "The cosine of in degrees."),
    trig("tan", "The tangent of in degrees."),
    trig("cot", "The cotangent of in degrees (at 0: null)."),
    trig("asin", "The angle in degrees whose sine is in (outside −1…1: null)."),
    trig("acos", "The angle in degrees whose cosine is in (outside −1…1: null)."),
    unary(
        "atan",
        "Trigonometry",
        "The angle in degrees of the point (x, in): with x 1, the arc tangent of in.",
        &["in", "in.x"],
        &["out"],
        &[di(dp(p("x", ParamTy::Number, "The point's x (default 1)."), "X"), 1)],
    ),
    trig("to_degrees", "in radians as degrees."),
    trig("to_radians", "in degrees as radians."),
    // ---------- statistics (an input that holds a list gives its numbers) ----------
    stat("average", "The mean of the numbers of the inputs (a list on an input gives its numbers)."),
    stat("median", "The middle of the numbers of the inputs (an even count: the mean of the two middles)."),
    stat("mode", "The value that occurs most often among the inputs (a tie: the first to get there)."),
    stat("std_deviation", "The population standard deviation of the numbers of the inputs."),
    stat("variance", "The population variance of the numbers of the inputs."),
    // ---------- text and codecs ----------
    unary(
        "left",
        "Text",
        "The first length characters of in as text.",
        &["in", "in.length"],
        &["out"],
        &[di(p("length", ParamTy::Number, "How many characters (default 0)."), 0)],
    ),
    unary(
        "right",
        "Text",
        "The last length characters of in as text.",
        &["in", "in.length"],
        &["out"],
        &[di(p("length", ParamTy::Number, "How many characters (default 0)."), 0)],
    ),
    unary("trim", "Text", "in as text without the spaces at its start and end (null: empty text).", &["in"], &["out"], &[]),
    unary("base64_encode", "Codecs", "A text (as UTF-8) or bytes as Base64.", &["in"], &["out"], &[]),
    unary(
        "base64_decode",
        "Codecs",
        "Base64 (standard or URL alphabet, padding optional) as text (UTF-8) and as bytes; not Base64: null.",
        &["in"],
        &["out", "bytes"],
        &[],
    ),
    unary("url_encode", "Codecs", "A text percent-encoded as a URL component (A–Z a–z 0–9 - _ . ! ~ * ' ( ) stay).", &["in"], &["out"], &[]),
    unary("url_decode", "Codecs", "A URL component decoded: + is a space, a bad % stays as it is.", &["in"], &["out"], &[]),
    unary("to_camel_case", "Codecs", "A phrase as camelCase: Hello World-foo → helloWorldFoo.", &["in"], &["out"], &[]),
    unary("from_camel_case", "Codecs", "camelCase as words: each capital X becomes a space and x.", &["in"], &["out"], &[]),
    unary(
        "hash",
        "Codecs",
        "The digest of a text (as UTF-8) or of bytes, in lower-case hex.",
        &["in", "in.algorithm"],
        &["out"],
        &[pick(p("algorithm", ParamTy::String, "sha256, sha1 or md5 (a check sum, not a secret)."), &["sha256", "sha1", "md5"], "sha256")],
    ),
    unary(
        "json_parse",
        "Codecs",
        "A JSON text as a value (at most 256 KiB, 32 levels); parse_error says it was no JSON. A value that is no text passes.",
        &["in"],
        &["out", "parse_error"],
        &[],
    ),
    unary(
        "json_stringify",
        "Codecs",
        "A value as JSON text (bytes as Base64; at most 256 KiB).",
        &["in", "in.pretty"],
        &["out"],
        &[db(p("pretty", ParamTy::Bool, "Lines and indents (default false)."), false)],
    ),
    // ---------- date and time (ADR 0044 §3: microseconds since the epoch) ----------
    unary(
        "now",
        "Date and time",
        "The current time in microseconds since the epoch: at the start, every interval_ms, and on each sample of in (in is only a trigger: its value means nothing).",
        &["in", "in.interval_ms"],
        &["out"],
        &[di(
            p(
                "interval_ms",
                ParamTy::Number,
                "Gives the time at the start and every this many milliseconds (default 1000); 0: only on samples of in; else 100 … 86 400 000.",
            ),
            1000,
        )],
    ),
    unary(
        "date_time",
        "Date and time",
        "A time from its parts in time_zone, as a calendar counts (month 13 is January of the next year).",
        &["in.year", "in.month", "in.day", "in.hour", "in.minute", "in.second", "in.millisecond", "in.time_zone"],
        &["out"],
        &[
            di(p("year", ParamTy::Number, "The year (default 1970)."), 1970),
            di(p("month", ParamTy::Number, "1…12 (default 1)."), 1),
            di(p("day", ParamTy::Number, "1…31 (default 1)."), 1),
            di(p("hour", ParamTy::Number, "0…23 (default 0)."), 0),
            di(p("minute", ParamTy::Number, "Default 0."), 0),
            di(p("second", ParamTy::Number, "Default 0."), 0),
            di(p("millisecond", ParamTy::Number, "Default 0."), 0),
            TIME_ZONE,
        ],
    ),
    unary(
        "date_format",
        "Date and time",
        "A time as text by a pattern: yyyy-MM-dd HH:mm:ss.SSS, MMM/MMMM and E/EEEE names, h and a, xxx the offset, 'text' quoted.",
        &["in", "in.format", "in.time_zone"],
        &["out"],
        &[
            ds(p("format", ParamTy::String, "The pattern, at most 128 bytes (default yyyy-MM-dd'T'HH:mm:ss)."), "yyyy-MM-dd'T'HH:mm:ss"),
            ds(p("time_zone", ParamTy::String, "Europe/Kyiv, UTC, +02:00, or auto: the offset the input text has (default UTC)."), "UTC"),
        ],
    ),
    unary(
        "date_parse",
        "Date and time",
        "A time (microseconds or text) in its parts in time_zone; weekday 1 is Monday.",
        &["in", "in.time_zone"],
        &["time", "year", "month", "day", "hour", "minute", "second", "millisecond", "weekday"],
        &[TIME_ZONE],
    ),
    unary(
        "date_math",
        "Date and time",
        "A time after or before in by the parts: years, months and days on the calendar of time_zone, the rest as elapsed time.",
        &["in", "in.op", "in.year", "in.month", "in.day", "in.hour", "in.minute", "in.second", "in.millisecond", "in.time_zone"],
        &["out"],
        &[
            pick(p("op", ParamTy::String, "after adds, before subtracts."), &["after", "before"], "after"),
            di(p("year", ParamTy::Number, "Years (default 0)."), 0),
            di(p("month", ParamTy::Number, "Months; Jan 31 + 1 is the last day of February (default 0)."), 0),
            di(p("day", ParamTy::Number, "Calendar days (default 0)."), 0),
            di(p("hour", ParamTy::Number, "Hours (default 0)."), 0),
            di(p("minute", ParamTy::Number, "Minutes (default 0)."), 0),
            di(p("second", ParamTy::Number, "Seconds (default 0)."), 0),
            di(p("millisecond", ParamTy::Number, "Milliseconds (default 0)."), 0),
            TIME_ZONE,
        ],
    ),
    unary(
        "date_range",
        "Date and time",
        "The bounds of a range text (today, thisWeek, lastMonth, current3days, previous2hours, 2026, 2026-10, 2026-10-29, <a>/<b>) and its neighbours; next and previous move to them.",
        &["in", "next", "previous", "in.format", "in.range_delimiter", "in.keep_special", "in.week_start", "in.time_zone"],
        &["start", "end", "this_range", "next_range", "previous_range", "formatted", "duration"],
        &[
            ds(p("format", ParamTy::String, "The pattern of formatted (default yyyy-MM-dd'T'HH:mm:ss; empty: the input text)."), "yyyy-MM-dd'T'HH:mm:ss"),
            ds(p("range_delimiter", ParamTy::String, "Between the two ends of formatted (default /)."), "/"),
            pick(
                p("keep_special", ParamTy::String, "raw: formatted is the name of a named or relative range; formatted: one end when both read the same."),
                &["none", "raw", "formatted"],
                "none",
            ),
            pick(
                p("week_start", ParamTy::String, "The first day of a week (default monday)."),
                &["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"],
                "monday",
            ),
            TIME_ZONE,
        ],
    ),
    // ---------- logic and events ----------
    NodeType {
        ty: "router",
        category: "Logic",
        description: "in goes out on out.<case> of the first case that condition matches by op, else on else.",
        inputs: &["in", "condition", "in.op", "in.single_output"],
        outputs: &["else"],
        dyn_inputs: Some(ITEMS),
        dyn_outputs: Some(DynPorts {
            param: "inputs",
            prefix: "out.",
            default: &["0", "1"],
            keys: false,
            index: false,
        }),
        params: &[
            pick(
                p("op", ParamTy::String, "How condition is compared with each case: = != > < >= <= (as numbers), contains / starts_with / ends_with / regexp (as text)."),
                crate::blocks::CaseOp::NAMES,
                "=",
            ),
            db(p("single_output", ParamTy::Bool, "When the route changes, the output routed before goes back to null (default false: each output keeps its value)."), false),
            dl(
                p("inputs", ParamTy::Array, "Names of the cases, [A-Za-z0-9_]+, at most 64 (default 0, 1): each is an input in.<name> (its case value, a constant in values) and an output out.<name>."),
                &["0", "1"],
            ),
        ],
    },
    NodeType {
        ty: "event_gate",
        category: "Logic",
        description: "An event once every input changed at least once since the last reset; order says in which order.",
        inputs: &["reset", "in.log_order"],
        outputs: &["on_finish", "order"],
        dyn_inputs: Some(ITEMS),
        dyn_outputs: None,
        params: &[
            pick(
                p("log_order", ParamTy::String, "What order lists: none, each input at its first change, at its last change, or every change (the last 1000)."),
                &["none", "first_occurrence", "last_occurrence", "all"],
                "none",
            ),
            INPUTS,
        ],
    },
    NodeType {
        ty: "catch_error",
        category: "Logic",
        description: "The errors wired into it (the error events of readers and commands, or texts): the message, its code, which input, and an event.",
        inputs: &[],
        outputs: &["out", "code", "source", "on_error"],
        dyn_inputs: Some(ITEMS),
        dyn_outputs: None,
        params: &[INPUTS],
    },
    // ---------- readers (ADR 0044 §4) ----------
    NodeType {
        ty: "load_history",
        category: "Sources",
        description: "The historian's rows of a point in time_range as a table {t, v, q} (at most limit): at the start and when a field changes (auto_run), on trigger, every interval_ms; in.key names another point inside key_scope.",
        inputs: &[
            "trigger",
            "in.key",
            "in.interval_ms",
            "in.auto_run",
            "in.enabled",
            "in.time_range",
            "in.rollup",
            "in.window",
            "in.limit",
            "in.time_zone",
        ],
        outputs: &["out", "ok", "error", "running", "last_run"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[
            KEY,
            KEY_SCOPE,
            INTERVAL_MS,
            db(p("auto_run", ParamTy::Bool, "Read at the start and when the key or a query field changes (default true)."), true),
            ENABLED,
            ds(
                p("time_range", ParamTy::String, "A range text, as date_range reads it: today, lastWeek, current24hours, 2026-10, <a>/<b> (default today)."),
                "today",
            ),
            pick(
                p("rollup", ParamTy::String, "With window: how the rows of one window become one (none: the raw rows)."),
                crate::readers::ROLLUPS,
                "none",
            ),
            ds(p("window", ParamTy::String, "One row per window: 5m, 1h, 1d, 1w (empty: none)."), ""),
            di(p("limit", ParamTy::Number, "Rows at most, 1…10 000 (default 10 000; ok says truncated when the answer reached it)."), 10_000),
            TIME_ZONE,
        ],
    },
    NodeType {
        ty: "get_node",
        category: "Sources",
        description: "A node's summary {name, display, type, unit, enum, writable, is, has_children} and its actions as a table {name, display, group, level, params}: at the start and when the key changes (auto_run), on trigger, every interval_ms.",
        inputs: &["trigger", "in.key", "in.interval_ms", "in.auto_run", "in.enabled"],
        outputs: &["out", "actions", "ok", "error", "running", "last_run"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[
            sc(
                req(p("key", ParamTy::String, "A node of this site: downstream/<link>/…, storage/… (may be absent when in.key brings it).")),
                "key_scope",
            ),
            KEY_SCOPE,
            INTERVAL_MS,
            db(p("auto_run", ParamTy::Bool, "Read at the start and when the key changes (default true)."), true),
            ENABLED,
        ],
    },
    // ---------- tables (ADR 0044 §2: {columns, rows}; a list of maps is a table too) ----------
    NodeType {
        ty: "table",
        category: "Variables",
        description: "A table: sent at start, and again when in brings another. With in not wired it is a table the flow edits: table_add_row, table_edit_rows and table_remove_rows name it and change it, and it keeps the edited table over a restart until a deploy changes value.",
        inputs: &["in"],
        outputs: &["out"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[ed(p("value", ParamTy::Map, "The table at start, {columns, rows} (default an empty table)."), Editor::Textarea)],
    },
    NodeType {
        ty: "table_recorder",
        category: "Tables",
        description: "A row {t, <input>…} for each sample on an input, the last buffer_size rows; reset clears it.",
        inputs: &["reset", "in.enabled", "in.buffer_size", "in.time_window_s", "in.ignore_null"],
        outputs: &["out"],
        dyn_inputs: Some(ITEMS),
        dyn_outputs: None,
        params: &[
            db(p("enabled", ParamTy::Bool, "Recording (default true)."), true),
            di(p("buffer_size", ParamTy::Number, "Rows at most, 1…10 000 (default 1024)."), 1024),
            di(ed(p("time_window_s", ParamTy::Number, "Above 0: only the rows of the last this many seconds (default 0)."), Editor::Duration), 0),
            db(p("ignore_null", ParamTy::Bool, "A null records no row (default false)."), false),
            INPUTS,
        ],
    },
    table1("table_from_csv", "A CSV text as a table of texts; parse_error says it was none.", &["in", "in.with_header", "in.delimiter"], &["out", "parse_error"], &[
        db(p("with_header", ParamTy::Bool, "The first line names the columns (default true; else v1, v2, …)."), true),
        ds(p("delimiter", ParamTy::String, "Between two fields: its first character (default a comma)."), ","),
    ]),
    table1("table_to_csv", "A table as CSV text, one line per row, every line ending in a line break.", &["in", "in.with_header", "in.delimiter"], &["out"], &[
        db(p("with_header", ParamTy::Bool, "A first line of column names (default true)."), true),
        ds(p("delimiter", ParamTy::String, "Between two fields (default a comma)."), ","),
    ]),
    table1("table_from_json", "JSON (a text or a value) as a table: a list of objects (nested keys as a/b), one object, or {columns, rows}.", &["in", "in.selector"], &["out", "parse_error"], &[
        ds(p("selector", ParamTy::String, "Where the data is: data.items or a.b[0] (default: the whole value)."), ""),
    ]),
    table1("table_to_json", "The rows of a table as a JSON text of objects.", &["in", "in.pretty"], &["out"], &[
        db(p("pretty", ParamTy::Bool, "Lines and indents (default false)."), false),
    ]),
    table1("table_map_columns", "A table of new columns: each mapping copies a column or computes one per row.", &["in", "in.retain_columns"], &["out", "error"], &[
        db(p("retain_columns", ParamTy::Bool, "Keep the input's columns first (default false)."), false),
        items(ed(p("mapping", ParamTy::Dynamic, "[{name, from}]: from is a column, or = expr (a value), + expr (a number), & expr (a bool), rhai over row and index: = row.name + \"/\" + row.zone."), Editor::Textarea), &[
            item("name", ParamTy::String, "The new column.").required(),
            item("from", ParamTy::String, "A column, or = expr, + expr, & expr.").required().hint(Hint::Column { of: "in" }),
        ]),
    ]),
    table1("table_sort", "The rows sorted by one column; a cell with no value sorts last either way. error names a column the table lacks.", &["in", "in.column", "in.method", "in.order"], &["out", "error"], &[
        col(ds(p("column", ParamTy::String, "The column to sort by (none: the table as it is)."), ""), "in"),
        pick(p("method", ParamTy::String, "number, string (by code), natural (a2 before a10, no case)."), &["number", "string", "natural"], "number"),
        pick(p("order", ParamTy::String, "ascending or descending."), &["ascending", "descending"], "ascending"),
    ]),
    NodeType {
        ty: "table_filter",
        category: "Tables",
        description: "The rows that pass the conditions on out, the others on rest; count and total say how many. A condition compares a column with a value: a constant, or the port value.<n> of the condition (n from 0, a group's conditions in place). expr, when given, picks the rows instead. error says why there is no result (no column kw).",
        inputs: &["in", "in.match", "in.mode"],
        outputs: &["out", "rest", "count", "total", "error"],
        dyn_inputs: Some(CONDITION_PORTS),
        dyn_outputs: None,
        params: &[CONDITIONS_IN, MATCH, pick(p("mode", ParamTy::String, "keep: the rows that pass stay on out; remove: they go to rest (default keep)."), crate::blocks::tables::MODES, "keep"), ROW_EXPR],
    },
    table1("table_group_by", "One row per value of column, with aggregates of each group. error names a column the table lacks.", &["in", "in.column", "in.include_blank", "in.nested"], &["out", "error"], &[
        col(ds(p("column", ParamTy::String, "The column to group by."), ""), "in"),
        db(p("include_blank", ParamTy::Bool, "Rows with no value form a group with an empty key (default false: left out)."), false),
        db(p("nested", ParamTy::Bool, "A column rows with the group's rows as a table (default false)."), false),
        AGGREGATES,
    ]),
    table1("table_join", "left joined with right on left_column = right_column, one to one (the first match counts). The key column keeps the left name; another right column whose name left has is left out unless rename gives it a new name. error names a column a table lacks.", &["left", "right", "in.left_column", "in.right_column", "in.join"], &["out", "error"], &[
        col(ds(p("left_column", ParamTy::String, "The key column of left."), ""), "left"),
        col(p("right_column", ParamTy::String, "The key column of right (default: left_column)."), "right"),
        pick(p("join", ParamTy::String, "left (every left row), right (every right row), inner (rows both have), full (every row of both), exclude (left rows right lacks)."), crate::blocks::tables::JOINS, "left"),
        items(p("rename", ParamTy::Array, "[{from, to}]: a right column under another name, so it stays beside a left column of the same name."), &[
            item("from", ParamTy::String, "A column of right.").required().hint(Hint::Column { of: "right" }),
            item("to", ParamTy::String, "Its name in the result.").required(),
        ]),
    ]),
    NodeType {
        ty: "table_append",
        category: "Tables",
        description: "The rows of each input table one after another, in the order of the inputs; the columns in the order they first appear, a cell a table lacks is null. An input with no table adds nothing.",
        inputs: &[],
        outputs: &["out"],
        dyn_inputs: Some(ITEMS),
        dyn_outputs: None,
        params: &[INPUTS],
    },
    table1("table_page", "One page of rows; next, previous, first, last move it.", &["in", "next", "previous", "first", "last", "in.page_size", "in.page"], &["out", "current_page", "total_pages"], &[
        di(p("page_size", ParamTy::Number, "Rows per page (default 10; below 0: one page of all; 0: empty)."), 10),
        di(p("page", ParamTy::Number, "The page, from 0 (default 0)."), 0),
    ]),
    table1("table_rollup", "Rows in time buckets of interval, each value column reduced; the bucket's start in time_column.", &["in", "in.time_column", "in.interval", "in.round_time", "in.method", "in.week_start", "in.time_zone"], &["out"], &[
        col(ds(p("time_column", ParamTy::String, "The column of times: microseconds or date text (default t)."), "t"), "in"),
        suggest(ds(p("interval", ParamTy::String, "<n> and s, m, h, d, w, M (months) or y: 15m, 1h, 1d (default 1h)."), "1h"), &["1m", "5m", "15m", "1h", "1d", "1w", "1M", "1y"]),
        db(p("round_time", ParamTy::Bool, "Buckets on round times (default true; false: from the first row)."), true),
        pick(p("method", ParamTy::String, "Without aggregates: how each other column is reduced."), crate::blocks::tables::METHODS, "average"),
        AGGREGATES,
        pick(p("week_start", ParamTy::String, "The first day of a w bucket (default monday)."), &["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"], "monday"),
        TIME_ZONE,
    ]),
    table1("table_aggregate", "One value of a column by method. error names a column the table lacks.", &["in", "in.column", "in.method"], &["out", "error"], &[
        col(ds(p("column", ParamTy::String, "The column."), ""), "in"),
        pick(p("method", ParamTy::String, "first, last, count, sum, average, min, max, median, mode, std_deviation, variance, concat, concat_unique."), crate::blocks::tables::METHODS, "first"),
    ]),
    table1("table_select_rows", "The rows at indexes, in that order.", &["in", "in.indexes"], &["out"], &[
        ds(p("indexes", ParamTy::String, "0,2,5 or a list or one number (default 0)."), "0"),
    ]),
    table1("table_select_columns", "Only the named columns, in that order.", &["in", "in.columns"], &["out"], &[
        cols(ds(p("columns", ParamTy::String, "name,zone or a list."), ""), "in"),
    ]),
    table1("table_columns", "The columns of a table: a table {name, type}.", &["in"], &["out"], &[]),
    table1("table_row_cells", "One row as a map {<column>: <cell>}; count: the rows of the table.", &["in", "in.row"], &["out", "count"], &[
        di(p("row", ParamTy::Number, "The row, from 0 (default 0)."), 0),
    ]),
    table1("table_transpose", "Columns as rows: one row per column, one column per row.", &["in", "in.header_column", "in.include_headers", "in.header_prefix", "in.ignore_columns"], &["out"], &[
        col(ds(p("header_column", ParamTy::String, "A column whose cells name the new columns (default: none)."), ""), "in"),
        db(p("include_headers", ParamTy::Bool, "A first column headers with the old column names (default false)."), false),
        ds(p("header_prefix", ParamTy::String, "Without header_column: the new names are <prefix><n> (default c)."), "c"),
        cols(ds(p("ignore_columns", ParamTy::String, "Columns to leave out: a,b."), ""), "in"),
    ]),
    table1("table_from_map", "A map as a one-row table; a table or a list of maps passes as a table.", &["in"], &["out"], &[]),
    // table editors (ADR 0077 §1): trigger blocks that change a table variable of the flow
    NodeType {
        ty: "table_add_row",
        category: "Tables",
        description: "On trigger: adds one row to a table variable of this flow (a new key adds its column). The row is the config row, or the last map on in.row. ok and error are events; a variable whose in is wired is refused.",
        inputs: &["trigger", "in.row", "in.enabled"],
        outputs: &["ok", "error"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[TABLE_REF, keyed(p("row", ParamTy::Map, "The row: {<column>: <cell>} (a make_object gives one on in.row)."), Hint::Column { of: "table" }), ENABLED],
    },
    NodeType {
        ty: "table_edit_rows",
        category: "Tables",
        description: "On trigger: sets cells in the rows of a table variable that pass the conditions (no condition: every row). A cell is the constant in cells, or the last sample on its port cell.<column>; a new column is added. ok {rows} and error are events; a variable whose in is wired is refused.",
        inputs: &["trigger", "in.match", "in.enabled"],
        outputs: &["ok", "error"],
        dyn_inputs: Some(DynPorts {
            param: "cells",
            prefix: crate::edits::CELL_PORT,
            default: &[],
            keys: true,
            index: false,
        }),
        dyn_outputs: None,
        params: &[TABLE_REF, keyed(req(p("cells", ParamTy::Map, "{<column>: <value>}: what each matching row gets; each column has the port cell.<column>.")), Hint::Column { of: "table" }), CONDITIONS_TABLE, MATCH, ROW_EXPR, ENABLED],
    },
    NodeType {
        ty: "table_remove_rows",
        category: "Tables",
        description: "On trigger: removes the rows of a table variable that pass the conditions (no condition: every row). ok {rows} and error are events; a variable whose in is wired is refused.",
        inputs: &["trigger", "in.match", "in.enabled"],
        outputs: &["ok", "error"],
        dyn_inputs: Some(CONDITION_PORTS),
        dyn_outputs: None,
        params: &[TABLE_REF, CONDITIONS_TABLE, MATCH, ROW_EXPR, ENABLED],
    },
    // progress steps (ADR 0076): a pipeline of steps Studio draws, filled by the flow's work
    NodeType {
        ty: "step",
        category: "Progress",
        description: "One step of the flow's progress: running, done, failed and cancelled set its state (wire them to an action block's sent, ok and error), message its text; state and changed follow the step, whoever reports into it.",
        inputs: StepInput::NAMES,
        outputs: StepOutput::NAMES,
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[
            dp(req(p("id", ParamTy::String, "The step's name, unique in the flow: letters, digits and _ (made from the title, e.g. back_up_config).")), "Id"),
            p("title", ParamTy::String, "The step's name as Studio shows it."),
            p("stage", ParamTy::String, "A stage: steps of one stage share a column (default: from the graph)."),
            p("total", ParamTy::Number, "A step that repeats: done after this many done events, running until then (default: the first done)."),
            ds(p("pipeline", ParamTy::String, "The pipeline it belongs to: letters, digits and _ (default main)."), DEFAULT_PIPELINE),
        ],
    },
    NodeType {
        ty: "step_report",
        category: "Progress",
        description: "Reports into a step found by its id, from any place in the flow: running, done, failed, cancelled and message as on the step itself.",
        inputs: StepInput::NAMES,
        outputs: &[],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[
            dp(req(p("step", ParamTy::String, "The step's id (inside a custom block: the nearest step of that id, its own first).")), "Step"),
        ],
    },
    NodeType {
        ty: "run",
        category: "Progress",
        description: "A run of a pipeline: start sets every step pending and opens a new run; state follows the run (idle, running, done, failed), done and failed are events when it ends. Wire the work from the echo of start so it belongs to the run.",
        inputs: &["start"],
        outputs: RunOutput::NAMES,
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[
            ds(p("pipeline", ParamTy::String, "The pipeline it runs: letters, digits and _ (default main); one run block per pipeline."), DEFAULT_PIPELINE),
        ],
    },
    // repeat (ADR 0076 §1, owner 2026-12-20): a loop, one copy of an own block per row
    NodeType {
        ty: crate::repeat::TYPE,
        category: "Progress",
        description: "A loop: runs one copy of an own block for each row of the table on in. A copy is the row's number (0-based): every table runs every row again, changed or not, equal rows too (drop repeats first with distinct or group_by); a table with fewer rows stops the copies past its end. The block gets its row from columns (a column bound to an input) or from a map block inside it. out is a table of the copies' outputs (index, the key column, each output), count how many run; each step inside the block is one step per row (<repeat>/<row>/<id>). With a large or fast-changing table this makes a large pipeline that is hard to read: use it to follow the main stages of a pipeline, not for endless columns of data.",
        inputs: &["in"],
        outputs: RepeatOutput::NAMES,
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[
            dp(req(p("block", ParamTy::String, "The own block (of this flow's blocks) each row runs.")), "Symbol"),
            col(dp(p("key", ParamTy::String, "A column whose cell labels each copy (Studio shows it); it is no identity: copies are rows."), "Label column"), "in"),
            celled(dp(p("columns", ParamTy::Map, "Row binding: {<block input>: <column>}. Every other input of the block, but a read-only one, is shared by all rows: the input shared.<name> on this block, or a constant in values."), "Row binding"), Hint::Column { of: "in" }),
            p("values", ParamTy::Map, "Constants of the block's inputs: {<input>: <value>}, as an instance of an own block takes them."),
        ],
    },
    // map (ADR 0076 §1): inside an own block, the row of its copy in a repeat
    NodeType {
        ty: crate::repeat::map::TYPE,
        category: "Progress",
        description: "Inside an own block that a repeat runs: the row of this copy. row is the row as a map, index its number (0-based), label the cell of the repeat's key column, column.<name> the cell of each name in columns. Every table on the repeat sends them again. Outside a repeat every output is null (once, at the start).",
        inputs: &[],
        outputs: MapOutput::NAMES,
        dyn_inputs: None,
        dyn_outputs: Some(DynPorts {
            param: "columns",
            prefix: crate::repeat::map::COLUMN,
            default: &[],
            keys: false,
            index: false,
        }),
        params: &[
            p("columns", ParamTy::Array, "Columns with an output of their own, column.<name>: names [A-Za-z0-9_]+."),
        ],
    },
];

/// A table block.
const fn table1(
    ty: &'static str,
    description: &'static str,
    inputs: &'static [&'static str],
    outputs: &'static [&'static str],
    params: &'static [Param],
) -> NodeType {
    unary(ty, "Tables", description, inputs, outputs, params)
}

/// The advanced form of a row condition: a script, which wins over `conditions`.
const ROW_EXPR: Param = ed(
    p("expr", ParamTy::String, "Advanced, instead of conditions: rhai over row (the row as a map: row.kw) and index (from 0): row.kw > 5 && row.zone == \"A\"."),
    Editor::Textarea,
);

/// The operators of a condition, by the kind of value they suit.
const OP_GROUPS: &[(&str, &[&str])] = &[
    ("number", &["eq", "ne", "lt", "le", "gt", "ge", "between"]),
    (
        "text",
        &[
            "equals",
            "contains",
            "starts_with",
            "ends_with",
            "matches",
            "in",
        ],
    ),
    ("bool", &["is_true", "is_false"]),
    ("any", &["is_empty", "has_value"]),
    ("time", &["before", "after"]),
];

const CONDITIONS_TEXT: &str = "[{column, op, value}] and one level of groups {match, conditions}. op: eq, ne, lt, le, gt, ge, between (value [low, high]); equals, contains, starts_with, ends_with, matches (a pattern), in (a list, or a,b,c); is_true, is_false; is_empty, has_value; before, after (a time). value is a constant, or the port value.<n>.";

/// The fields of a condition whose column is one of the table on `of`.
const fn condition_items(of: &'static str) -> [Item; 5] {
    [
        item("column", ParamTy::String, "The column the condition reads.")
            .hint(Hint::Column { of }),
        item("op", ParamTy::String, "The operator.")
            .choices(crate::blocks::cond::CondOp::NAMES)
            .groups(OP_GROUPS)
            .alone(&["is_true", "is_false", "is_empty", "has_value"]),
        item(
            "value",
            ParamTy::Dynamic,
            "What the cell is compared with; the port value.<n> replaces it.",
        ),
        item(
            "match",
            ParamTy::String,
            "A group: how its conditions join (default all).",
        )
        .choices(crate::blocks::cond::Match::NAMES),
        item(
            "conditions",
            ParamTy::Array,
            "A group: its conditions (no groups inside).",
        ),
    ]
}

const CONDITION_ITEMS_IN: [Item; 5] = condition_items("in");
const CONDITION_ITEMS_TABLE: [Item; 5] = condition_items("table");

/// `conditions` over the table on `in`.
const CONDITIONS_IN: Param = items(
    p("conditions", ParamTy::Array, CONDITIONS_TEXT),
    &CONDITION_ITEMS_IN,
);
/// `conditions` over the table variable a table editor names.
const CONDITIONS_TABLE: Param = items(
    p("conditions", ParamTy::Array, CONDITIONS_TEXT),
    &CONDITION_ITEMS_TABLE,
);

const MATCH: Param = pick(
    p(
        "match",
        ParamTy::String,
        "all: every condition holds; any: one of them (default all).",
    ),
    crate::blocks::cond::Match::NAMES,
    "all",
);

/// The table variable a table editor changes.
const TABLE_REF: Param = node_ref(
    req(p("table", ParamTy::String, "The id of a table variable of this flow (inside a custom block: the nearest one of that id, its own first).")),
    "table",
);

const AGGREGATE_ITEMS: [Item; 3] = [
    item("column", ParamTy::String, "The column to reduce.")
        .required()
        .hint(Hint::Column { of: "in" }),
    item("method", ParamTy::String, "How it is reduced.")
        .required()
        .choices(crate::blocks::tables::METHODS),
    item(
        "as",
        ParamTy::String,
        "The result's column (default: column).",
    ),
];

const AGGREGATES: Param = items(
    ed(
        p("aggregates", ParamTy::Dynamic, "[{column, method, as}]: method one of first, last, count, sum, average, min, max, median, mode, std_deviation, variance, concat, concat_unique; as names the result (default: column)."),
        Editor::Textarea,
    ),
    &AGGREGATE_ITEMS,
);

const TIME_ZONE: Param = ds(
    p(
        "time_zone",
        ParamTy::String,
        "The zone of the wall time: Europe/Kyiv, UTC, +02:00 (default UTC).",
    ),
    "UTC",
);
