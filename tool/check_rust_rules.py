#!/usr/bin/env python3
"""Count what docs/rust-rules.md forbids, per file, against a baseline.

A count may only go down, and a file that is not in the baseline starts at
zero. A count that went down must be written down at once (`--lower`): the
check fails on a count above and on a count below its baseline, so a fixed
hit cannot be spent again by the next change. Two kinds of rules:

* D1, who may depend on whom (ADR 0082): never baselined;
* patterns C1..C15 and the counted exceptions A1..A6, read from the source
  (non-test code: `tests/`, `benches/`, `examples/` and `#[cfg(test)]` items
  are left out);
* clippy lints that are too costly to deny at once, counted from one
  `cargo clippy --lib --bins --all-features` run in JSON.

    python3 tool/check_rust_rules.py              check (CI)
    python3 tool/check_rust_rules.py --lower      write the counts that went down
    python3 tool/check_rust_rules.py --init       write the baseline from scratch
    python3 tool/check_rust_rules.py --no-clippy  patterns only (fast; clippy counts kept)
    python3 tool/check_rust_rules.py --clippy-json FILE   read a saved clippy run
    python3 tool/check_rust_rules.py --show C7    list the hits of one pattern

A line may carry `// rust-rules: allow(C4) <why>` (or the line above it) for
one pattern hit; the reason is required. Run from the repository root.
Python 3.11+ (tomllib), standard library only.
"""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys
import tomllib
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BASELINE = ROOT / "tool" / "rust_rules_baseline.json"

# Costly clippy lints, counted per file (docs/rust-rules.md, "Baselined lints").
CLIPPY = [
    "clippy::cast_possible_truncation",
    "clippy::cast_sign_loss",
    "clippy::cast_possible_wrap",
    "clippy::string_slice",
    "clippy::let_underscore_must_use",
    "clippy::map_err_ignore",
    "clippy::too_many_lines",  # threshold 150 in clippy.toml
]

# ---------- source views ----------


def mask(text: str, strings: bool = True) -> str:
    """`text` with comments blanked and, if `strings`, the insides of string
    and char literals too (newlines kept), so offsets and lines stay put."""
    out = list(text)
    i, n = 0, len(text)

    def blank(a: int, b: int, always: bool = True) -> None:
        if always or strings:
            for k in range(a, min(b, n)):
                if out[k] != "\n":
                    out[k] = " "

    def ident_before(k: int) -> bool:
        return k > 0 and (text[k - 1].isalnum() or text[k - 1] == "_")

    raw = re.compile(r'b?r(#*)"')
    while i < n:
        c = text[i]
        if text.startswith("//", i):
            j = text.find("\n", i)
            j = n if j < 0 else j
            blank(i, j)
            i = j
        elif text.startswith("/*", i):
            depth, j = 1, i + 2
            while j < n and depth:
                if text.startswith("/*", j):
                    depth, j = depth + 1, j + 2
                elif text.startswith("*/", j):
                    depth, j = depth - 1, j + 2
                else:
                    j += 1
            blank(i, j)
            i = j
        elif c in "br" and not ident_before(i) and raw.match(text, i):
            m = raw.match(text, i)
            close = '"' + m.group(1)
            j = text.find(close, m.end())
            j = n if j < 0 else j
            blank(m.end(), j, False)
            i = j + len(close)
        elif c == '"':
            j = i + 1
            while j < n and text[j] != '"':
                j += 2 if text[j] == "\\" else 1
            blank(i + 1, j, False)
            i = j + 1
        elif c == "'":
            # a char literal ('x', '\n', '\u{..}') or a lifetime ('a)
            if i + 1 < n and text[i + 1] == "\\":
                j = text.find("'", i + 2)
                j = n if j < 0 else j
                blank(i + 1, j, False)
                i = j + 1
            elif i + 2 < n and text[i + 2] == "'":
                blank(i + 1, i + 2, False)
                i += 3
            else:
                i += 1
        else:
            i += 1
    return "".join(out)


TEST_CFG = re.compile(r"#\[cfg\((?:test|all\((?:[^()]|\([^()]*\))*\btest\b(?:[^()]|\([^()]*\))*\))\)\]")
ITEM_KW = re.compile(
    r"\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([^)]*\))?\s+)?"
    r"(?:fn|mod|impl|struct|enum|trait|use|const|static|type|async|unsafe|extern|macro_rules!)\b"
)


def test_spans(masked: str) -> list[tuple[int, int]]:
    """Offsets of `#[cfg(test)]` (and `#[cfg(all(test, …))]`) items: from the
    attribute to the item's closing brace or semicolon. An item (`fn`, `mod`,
    `impl`, …) runs to its own end whatever commas its signature holds; a
    field, arm or statement ends at the `,`/`;` that ends it, never past the
    enclosing `}`."""
    spans = []
    for m in TEST_CFG.finditer(masked):
        j = m.end()
        item = ITEM_KW.match(masked, j) is not None
        depth = 0
        while j < len(masked):
            ch = masked[j]
            if ch in "([{":
                depth += 1
            elif ch in ")]}":
                if depth == 0:
                    break
                depth -= 1
                if depth == 0 and ch == "}":
                    j += 1
                    break
            elif depth == 0 and (ch == ";" or (ch == "," and not item)):
                j += 1
                break
            j += 1
        spans.append((m.start(), j))
    return spans


def blank_spans(text: str, spans: list[tuple[int, int]]) -> str:
    out = list(text)
    for a, b in spans:
        for k in range(a, b):
            if out[k] != "\n":
                out[k] = " "
    return "".join(out)


# A marker's reason must say something: at least this many characters.
MIN_REASON = 12
MARKER = re.compile(r"//\s*rust-rules:\s*allow\(([^)]*)\)\s*(.*)$")


class Source:
    def __init__(self, path: str, text: str):
        self.path = path
        self.text = text
        m = mask(text)
        spans = test_spans(m)
        self.masked = blank_spans(m, spans)  # code only, no tests
        self.code = blank_spans(mask(text, strings=False), spans)  # strings kept
        self.lines = text.split("\n")
        self.masked_lines = self.masked.split("\n")
        self.code_lines = self.code.split("\n")
        self.starts = [0]
        for line in self.lines:
            self.starts.append(self.starts[-1] + len(line) + 1)

    def line_of(self, offset: int) -> int:
        lo, hi = 0, len(self.starts) - 1
        while lo < hi:
            mid = (lo + hi + 1) // 2
            if self.starts[mid] <= offset:
                lo = mid
            else:
                hi = mid - 1
        return lo + 1

    def allowed(self, line: int, rule: str) -> bool:
        for ln in (line, line - 1):
            if 1 <= ln <= len(self.lines):
                m = MARKER.search(self.lines[ln - 1])
                if (
                    m
                    and rule in [r.strip() for r in m.group(1).split(",")]
                    and len(m.group(2).strip()) >= MIN_REASON
                ):
                    return True
        return False

    def hits(self, rule: str, offsets) -> list[int]:
        """The lines of `offsets`, without the ones a marker allows."""
        lines = (self.line_of(o) for o in sorted(set(offsets)))
        return [ln for ln in lines if not self.allowed(ln, rule)]


# ---------- the pattern rules ----------

INT = r"(?:u8|u16|u32|u64|u128|usize|i8|i16|i32|i64|i128|isize)"
NARROW = {"u8", "u16", "u32", "i8", "i16", "i32"}
FLOATY = re.compile(r"as_f64|as_f32|\bf64\b|\bf32\b|Float\(|\.round\(\)|\.floor\(\)|\.ceil\(\)|\.trunc\(\)")


# A `use` item to its `;`: an `as _` in it brings a trait into scope without a name, and is no
# cast. `use<'a>` (the captures of an `impl Trait`) is no item: a path starts with a name,
# `::`, `{` or `*`.
USE_ITEM = re.compile(r"\buse\s+[\w:{*][^;]*;")


def c1(s: Source) -> list[int]:
    """An integer cast that can lose or widen silently: `as u8/u16/u32/i8/i16/i32`, `as _`
    (the target is whatever the compiler infers), and any `as <int>` within six lines after
    a float (`as_f64`, `f64`, `Float(`, `.round()`…). The code tables are exempt, and so is
    the `as _` of an import (`use std::io::Write as _;`): it names no type at all."""
    if s.path == "crates/wyrm-core/src/wire.rs":
        return []
    hits = []
    imports = [m.span() for m in USE_ITEM.finditer(s.masked)]
    floaty = [i + 1 for i, line in enumerate(s.masked_lines) if FLOATY.search(line)]
    for m in re.finditer(rf"\bas\s+({INT}|_)(?![\w:])", s.masked):
        ln = s.line_of(m.start())
        if m.group(1) == "_" and any(a <= m.start() < z for a, z in imports):
            continue
        if m.group(1) in NARROW or m.group(1) == "_" or any(0 <= ln - f <= 6 for f in floaty):
            hits.append(m.start())
    return s.hits("C1", hits)


NAME_CMP = r"\.name\(\)\s*(?:==|!=|\.eq\()|(?:==|!=)\s*[\w.*&()]+\.name\(\)|\bname\(\s*\*?\w+\s*\)\s*(?:==|!=)"
NAME_ARM = re.compile(r'"[\w.:-]+"\s*(?:\|\s*"[\w.:-]+"\s*)*=>\s*(?:Some\(|Ok\()?\s*(?:Self|[A-Z]\w*)::[A-Z]\w*\b(?!\s*\()')


def c2(s: Source) -> list[int]:
    """A name looked up by hand: any `.name() == s` / `.name().eq(s)` / `name(*x) == s`
    comparison (in `find`, `position`, `filter`, `any`, …), and a `match` whose string arms
    give enum variants (`"read" => Perm::Read`), counted once per `match`. A type's own
    lookup counts too: a set is named once, by `wire_enum!`. The macro itself is exempt."""
    if s.path == "crates/wyrm-core/src/wire.rs":
        return []
    hits = [m.start() for m in re.finditer(NAME_CMP, s.masked)]
    seen_match = set()
    for m in NAME_ARM.finditer(s.code):
        # the arm's `match`: the last `match` keyword before it
        k = s.masked.rfind("match ", 0, m.start())
        if k not in seen_match:
            seen_match.add(k)
            hits.append(m.start())
    return s.hits("C2", hits)


STRINGY = (
    r"(?:Option<\s*)?(?:std::string::String|String|Box<\s*str\s*>|&\s*(?:'\w+\s+)?str|"
    r"(?:std::borrow::)?Cow<[^>]*str\s*>)(?:\s*>)?"
)
FIELD = re.compile(rf"^\s*(?:pub(?:\([^)]*\))?\s+)?([a-z_][a-z0-9_]*)\s*:\s*{STRINGY}\s*(?:,|$)")
ALTS = re.compile(
    r"`[\w.-]+`\s*(?:,|\||/|\bor\b)\s*`[\w.-]+`"
    r"|`[\w-]+(?:\s*\|\s*[\w-]+)+`"
    r'|"[\w.-]+"\s*(?:,|\||/|\bor\b)\s*"[\w.-]+"'
    # "one of `a`, …", "either `a` or `b`": the words with values after them. The words
    # alone are prose ("one of this site's sections", "every one of `names`", "in either
    # case").
    r"|\bone of:?\s+[`\"][\w.-]+[`\"]\s*(?:,|\||/|\bor\b)"
    r"|\beither\s+[`\"][\w.-]+[`\"]\s+or\b"
    r"|\b[a-z_]+, [a-z_]+(?:, [a-z_]+)*,? or [a-z_]+\b"
)


def doc_above(s: Source, i: int) -> str:
    doc, j = [], i - 1
    while j >= 0 and (s.lines[j].strip().startswith("///") or s.lines[j].strip().startswith("#[")):
        if s.lines[j].strip().startswith("///"):
            doc.append(s.lines[j])
        j -= 1
    return " ".join(doc)


# A struct literal's field (or an assignment to one) filled from an enum's `name()`:
# `mode: def.mode.name().to_owned()`, `.into()`, `.to_string()`, `String::from(x.name())`.
NAME_FILL = re.compile(
    r"(?:(?<![\w.:])(\w+)\s*:(?!:)|\.(\w+)\s*=(?!=))\s*"
    r"(?:String::from\(\s*)?[\w.:()&*]*?\.name\(\)\s*"
    r"(?:\.\s*(?:to_owned|to_string|into)\(\)|\))"
)

# Per crate: `(struct, field)` pairs filled from an enum's `name()` anywhere in the crate,
# filled by `measure_patterns` before the rules run (C3 counts the field's declaration).
CRATE_NAME_FIELDS: dict[str, set[tuple[str, str]]] = {}


def owner_of(code: str, at: int) -> str | None:
    """The type whose literal holds the field at `at` (`LinkInfo { … mode: … }`), `Self`
    resolved to its `impl`; `None` when no type literal encloses it."""
    depth, j = 0, at
    while j > 0:
        j -= 1
        ch = code[j]
        if ch == "}":
            depth += 1
        elif ch == "{":
            if depth == 0:
                m = re.search(r"([A-Za-z_]\w*)\s*$", code[max(0, j - 80) : j])
                if not m or not m.group(1)[0].isupper():
                    return None
                name = m.group(1)
                if name == "Self":
                    imp = None
                    for imp in re.finditer(r"\bimpl(?:\s*<[^>]*>)?\s+(?:[\w:]+\s+for\s+)?(\w+)", code[:j]):
                        pass
                    return imp.group(1) if imp else None
                return name
            depth -= 1
    return None


def name_fields(code: str) -> set[tuple[str, str]]:
    """`(struct, field)` pairs of `code` filled from an enum's `name()`: in a literal of the
    struct, or assigned (`x.field = e.name().into()`, struct unknown: `("", field)`)."""
    out = set()
    for m in NAME_FILL.finditer(code):
        if m.group(1):
            owner = owner_of(code, m.start())
            if owner:
                out.add((owner, m.group(1)))
        else:
            out.add(("", m.group(2)))
    return out


STRUCT = re.compile(r"\bstruct\s+(\w+)\s*(?:<[^>{]*>)?\s*(?:where[^{]*)?\{")
ENUM = re.compile(r"\benum\s+\w+\s*(?:<[^>{]*>)?\s*(?:where[^{]*)?\{")


def field_bodies(code: str) -> list[tuple[str, int, int]]:
    """`(name, open, end)` of every body that holds named fields: a `struct`, and each
    brace variant of an `enum` (`Denied { op: String, … }`, named by the variant)."""
    out = [(m.group(1), m.end() - 1, block_end(code, m.end() - 1)) for m in STRUCT.finditer(code)]
    for em in ENUM.finditer(code):
        end = block_end(code, em.end() - 1)
        depth, j = 0, em.end()
        while j < end - 1:
            ch = code[j]
            if ch == "{":
                if depth == 0:
                    v = re.search(r"(\w+)\s*$", code[em.end() : j])
                    if v:
                        out.append((v.group(1), j, block_end(code, j)))
                depth += 1
            elif ch == "}":
                depth -= 1
            j += 1
    return out


def c3_all(s: Source) -> list[int]:
    """A text field or `fn` argument whose doc lists its values: a closed set carried as
    text (`String`, `&str`, `Box<str>`, `Cow<str>`, also inside `Option`); and a text field,
    documented or not, that the crate fills from an enum's `name()` (the set is the enum)."""
    hits = []
    filled = CRATE_NAME_FIELDS.get(crate_of(s.path), set()) | name_fields(s.masked)
    if filled:
        for name, open_at, end in field_bodies(s.masked):
            for k in range(s.line_of(open_at + 1), s.line_of(end) + 1):
                fm = FIELD.match(s.lines[k - 1]) if s.masked_lines[k - 1].strip() else None
                if fm and ((name, fm.group(1)) in filled or ("", fm.group(1)) in filled):
                    hits.append(s.starts[k - 1])
    for i, line in enumerate(s.lines):
        if not s.masked_lines[i].strip():
            continue
        if FIELD.match(line) and ALTS.search(doc_above(s, i)):
            hits.append(s.starts[i])
            continue
        fm = re.match(r"\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?fn\s+\w+", line)
        if fm:
            doc = doc_above(s, i)
            sig = s.masked[s.starts[i] : s.masked.find("{", s.starts[i]) + 1 or s.starts[i] + 400]
            for arg in re.findall(rf"\b([a-z_][a-z0-9_]*)\s*:\s*{STRINGY}", sig):
                # the list is about the argument: in the sentence that names it
                if re.search(rf"`{arg}`(?:(?!\.\s)[^\n]){{0,120}}?(?:{ALTS.pattern})", doc):
                    hits.append(s.starts[i])
                    break
    return hits


def c3_item(s: Source, offset: int) -> str:
    """What a C3 hit is on: `Struct.field` (the struct, or the enum variant, that holds the
    field) or `fn name`. A second field of the same name in another struct of the file is
    another item."""
    line = s.lines[s.line_of(offset) - 1]
    fm = FIELD.match(line)
    if fm:
        owner = ""
        for name, open_at, end in field_bodies(s.masked):
            if open_at < offset < end:
                owner = name  # the innermost body is listed last for a nested one
        return f"{owner}.{fm.group(1)}"
    fn = re.search(r"\bfn\s+(\w+)", line)
    return f"fn {fn.group(1)}" if fn else ""


# Text that C3's pattern counts and that is not a closed set: `(file, item)` with the
# reason. C3 reads a doc comment, so it also counts a field whose doc gives examples of an
# open value (`w1`, `w2`, …), and an argument whose name stands near a list of something
# else. Such a hit is not fixed by rewording the doc and not hidden by a marker: it is
# named here as `(file, "Struct.field" | "fn name")`, with why its values are open, and
# counted as A4 (one hit per entry) so the list cannot grow unseen. An entry that no longer matches a C3 hit fails the check (the code changed:
# take the entry out). A field whose values ARE a fixed list never goes here: it becomes
# a `name_enum!`.
C3_OPEN: dict[tuple[str, str], str] = {
    ("crates/wyrm-core/src/time.rs", "fn parse_interval"): "the interval text `<n><unit>` this function parses: it is the decoder, and the listed letters are the units of its grammar",
    ("crates/wyrm-link-sdk/src/auth.rs", "fn perm_on"): "`key` is a Zenoh key; the doc speaks of a grant of level `none`, which is typed (`Perm`)",
    ("crates/wyrmd/src/announce.rs", "fn txt"): "the arguments are a site name and a host; the doc lists the keys of the TXT record the function writes",
    ("crates/wyrm-history/src/engine.rs", "WatchCfg.id"): "a watch's node id, numbered by the broker (`w<n>`); the doc gives two examples",
    ("crates/wyrm-admin/src/audit.rs", "AuditRecord.sub"): "a subject: `user:<id>`, `link:<id>`, `claimed:<text>`; it carries an id, so its values are open",
    ("crates/wyrm-packages/src/fetch.rs", "fn redirect"): "`location` is the URL of a Location header, read by `wyrm_core::weburl`",
    ("crates/wyrm-admin/src/history.rs", "fn query"): "`key` is a point key; the doc lists the columns of the rows it returns",
    ("crates/wyrm-flow/src/blocks.rs", "Block.range"): "`date_range`'s text: an ISO range, a named range or a relative one with a number (`last 7 days`), parsed by `date::range`",
    ("crates/wyrm-flow/src/blocks/date.rs", "Range.next"): "a range text for `date_range`: a name here, elsewhere `current3days` or `<date>/<date>`",
    ("crates/wyrm-flow/src/blocks/date.rs", "Range.previous"): "a range text like `Range.next`: a name, a relative range or `<date>/<date>`",
    ("crates/wyrm-flow/src/catalog.rs", "Param.display"): "a label for people; the doc gives two examples",
    ("crates/wyrm-flow/src/scope.rs", "Read.param"): "the name of a node type's parameter as its catalog entry declares it (125 types, each with its own names); the doc gives two examples",
    ("crates/wyrm-mcp-core/src/gateway.rs", "TreeParams.path"): "a node key; the doc gives examples for the model that calls the tool",
    ("links/agent/src/lib.rs", "AgentParams.agent_key_ref"): "the name of a secret; `raw or hex` is the form of the secret's bytes",
    ("links/agent/src/lib.rs", "Question.id"): "a question's id, numbered per task (`q<n>`); the doc gives two examples",
    ("links/agent/src/tools.rs", "Suggestion.id"): "a suggestion's id, numbered per task (`s<n>`); the doc gives two examples",
    ("links/wasm/src/lib.rs", "fn package_world"): "`name` is a package name; the doc names the worlds, which are typed (`ComponentWorld`)",
    ("links/prometheus/src/expo.rs", "Series.name"): "a metric name as the endpoint exposes it; the doc gives two examples",
    ("crates/wyrm-dql/src/engine.rs", "Progress.error"): "a message for people, made of keys and causes; the doc lists what it may speak of",
    ("crates/wyrm-messenger/src/api.rs", "Outgoing.origin"): "text for an error message, composed (`template <name>`, `<origin> → <recipient>`)",
    ("crates/wyrm-messenger/src/api.rs", "Platform.name"): "the link's own name: each messenger link crate brings its `Platform`, and the core branches on no platform name (ADR 0039)",
    ("crates/wyrm-messenger/src/api.rs", "Platform.identify"): "a method name of the platform's API, set by the link crate",
}
# The entries a run matched (a full run must match every one).
C3_OPEN_SEEN: set[tuple[str, str]] = set()


def c3_split(s: Source) -> tuple[list[int], list[int]]:
    """C3's hits as `(closed, open)`: an entry of `C3_OPEN` takes exactly one hit, the first
    of its item; a second hit on the same item (two functions of one name) stays in C3."""
    closed, opened, taken = [], [], set()
    for o in sorted(set(c3_all(s))):
        key = (s.path, c3_item(s, o))
        if key in C3_OPEN and key not in taken:
            taken.add(key)
            opened.append(o)
        else:
            closed.append(o)
    return closed, opened


def c3(s: Source) -> list[int]:
    return s.hits("C3", c3_split(s)[0])


def a4(s: Source) -> list[int]:
    """Every C3 hit that `C3_OPEN` names as open text, counted like an exception: one per
    entry, so the count is the length of the list and can only go down with it."""
    opened = c3_split(s)[1]
    C3_OPEN_SEEN.update((s.path, c3_item(s, o)) for o in opened)
    return [s.line_of(o) for o in opened]


# `stored_*` and `Type::stored(m, "x")`: the old readers of a stored map in a crate of C12
# (`links/alarm`, gone 2026-12-20: a reader over `wyrm_core::decode::Record` now, rule 7),
# still counted so that a field read by hand under those names does not come back. Not clap's attribute `#[arg(long, default_value = "x")]`: it
# declares a command-line argument and reads no `Value`.
ARG_HELPERS = (
    r"(?:(?<!#\[)\b(?:arg|arg_str|opt_str|req_str|get_str|get_u64|get_bool|get_f64|enum_arg|text_arg|choice|uint_arg|bool_arg|"
    r"stored_str|stored_req|stored_bool|stored_u64|stored_f64|stored_seconds)\(\s*[^;)]*?\""
    r"|::stored\(\s*\w+\s*,\s*\")"
)
# The codec of `Value` and the decoder behind `#[derive(Args)]`.
DECODERS = ("crates/wyrm-core/src/value.rs", "crates/wyrm-core/src/args.rs")
C4_SOME = r"\bSome\(\s*&?\s*Value::(?:Str|UInt|Int|Bool|Float|Map|Array|Bytes|Null)\b"
C4_PATTERNS = [
    C4_SOME,
    r"\bif\s+let\s+(?:Some\(\s*)?&?Value::(?:Str|UInt|Int|Bool|Float|Map|Array|Bytes)\(",
    r"\blet\s+(?:Some\(\s*)?&?Value::(?:Str|UInt|Int|Bool|Float|Map|Array|Bytes)\([^)]*\)\s*\)?\s*=",
    r'\.(?:get|get_mut|remove|contains_key)\(\s*&?\s*(?:"[^"\n]*"(?:\.to_\w+\(\))?|[A-Z][A-Z0-9_]+)\s*\)',
    # an index `m["x"]`: an expression (a name, a call, an index) right before the `[`; not
    # a slice pattern (`["links", id, ..]`, `([""], _)`) or a literal (`&["in"]`, `vec!["x"]`,
    # `: ["quic"]`, `= ["history"]`)
    r'(?<=[\w)\]])\[\s*"[^"\n]*"\s*\]',
    r"\bValue::as_\w+\b",
    ARG_HELPERS,
]
# What comes before a `Some(Value::…` that builds a value, never a pattern: an answer
# (`Ok(Some(Value::Map(…)))`, `return`, an arm's body after `=>`), a value given to a name
# (`x = …`, `let x = …`, a field `default: …`).
C4_BUILT_AFTER = re.compile(r"(?:\bOk\(|\bErr\(|\breturn|=>|(?<![=!<>])=|\b\w+:)\s*$")
# What follows a `Some(Value::…(..))` in a pattern: an arm (`=>`), a guard (`if`), another
# alternative (`|`), the value it is matched against (`let PAT =`, not `==`).
C4_PATTERN_BEFORE = re.compile(r"\s*(?:=>|if\b|\||=(?!=))")


def c4_builds(s: Source, at: int) -> bool:
    """The `Some(Value::…` at `at` builds a value (an answer, a default), so it reads no field:
    after `Ok(`, `Err(`, `return`, `=>`, `=` or `name:`, or as a whole statement or tail
    expression (after `{`, `;` or `}`); and in neither case the pattern of an arm or a `let`
    (`Ok(Some(Value::Str(s))) =>` reads)."""
    head = s.masked[max(0, at - 80) : at]
    if not (C4_BUILT_AFTER.search(head) or re.search(r"[{;}]\s*$", head)):
        return False
    j, depth = at + len("Some"), 0
    while j < len(s.masked):
        if s.masked[j] == "(":
            depth += 1
        elif s.masked[j] == ")":
            depth -= 1
            if depth == 0:
                break
        j += 1
    # past the parentheses that close around it (`Ok(…)`)
    j += 1
    while j < len(s.masked) and s.masked[j] in ") \t\n":
        j += 1
    return not C4_PATTERN_BEFORE.match(s.masked, j)


def c4(s: Source) -> list[int]:
    """A field of a `Value` map read by hand outside a decoder: `Some(Value::…` (not one that
    builds a value), `if let Value::…(`, `let Value::…(..) =`,
    `.get/get_mut/remove/contains_key("x" | CONST)`, `m["x"]`, `Value::as_*`, and the argument
    helpers (`arg_str(&args, "x")`, …)."""
    # a `decode.rs` is a decoder module; not in a crate of C12 (`C12_CRATES`), where an
    # action's struct is the decoder and C12 counts every other read of its arguments
    decoder = s.path.endswith("/decode.rs") or "/decode/" in s.path
    if (decoder and not s.path.startswith(C12_CRATES)) or s.path in DECODERS:
        return []
    hits = [
        m.start()
        for p in C4_PATTERNS
        for m in re.finditer(p, s.code)
        if p != C4_SOME or not c4_builds(s, m.start())
    ]
    return s.hits("C4", hits)


PUB_FN = re.compile(
    r"\bpub(?:\([^)]*\))?\s+(?:const\s+)?(?:async\s+)?(?:unsafe\s+)?(?:extern\s+\"C\"\s+)?fn\s+\w+"
)
TEXT_ERR = r"(?:std::string::String|String|&(?:'\w+)?str|Box<str>|(?:std::borrow::)?Cow<[^>]*str>)"
STRING_RESULT = rf"(?:(?:std|core)::result::)?Result<.*,{TEXT_ERR}>"


def signature_end(text: str, j: int) -> int:
    depth = 0
    while j < len(text):
        ch = text[j]
        if ch in "(<[":
            depth += 1
        elif ch in ")>]" and not (ch == ">" and text[j - 1] == "-"):
            depth -= 1
        elif depth <= 0 and (ch in "{;" or re.match(r"\bwhere\b", text[j:]) and not text[j - 1].isalnum()):
            break
        j += 1
    return j


# Per crate (its directory): names of type aliases that are a text error
# (`pub type Error = String;`), filled by `measure_patterns` before the rules run.
CRATE_TEXT_ERRORS: dict[str, set[str]] = {}


def crate_of(path: str) -> str:
    return path.split("/src/")[0] if "/src/" in path else path


def text_error_aliases(path: str, text: str) -> set[str]:
    out = set()
    for name, body in re.findall(r"\btype\s+(\w+)\s*=\s*([^;<]+);", mask(text)):
        if re.fullmatch(TEXT_ERR, re.sub(r"\s+", "", body)):
            out.add(name)
    return out


def c5(s: Source) -> list[int]:
    """A public `fn` (also a method of a `pub trait`) that returns `Result<_, String>` or
    another text error (`&str`, `Box<str>`, `Cow<str>`), also through an alias of this file
    (`type Out = Result<Json, String>`)."""
    aliases = [
        a
        for a, body in re.findall(r"\btype\s+(\w+)\s*(?:<[^=]*>)?\s*=\s*([^;]+);", s.masked)
        if re.fullmatch(STRING_RESULT, re.sub(r"\s+", "", body))
    ]
    # an error type of the crate that is text (`pub type Error = String;` in another file)
    errs = CRATE_TEXT_ERRORS.get(crate_of(s.path), set())
    err_alt = "".join(f"|(?:crate::|super::|\\w+::)*{e}" for e in sorted(errs))
    ret = (
        rf"(?:(?:std|core)::result::)?Result<.*,(?:{TEXT_ERR}{err_alt})>"
        + "".join(f"|{a}(?:<.*>)?" for a in aliases)
    )
    text = s.masked
    hits = []
    seen = set()
    for m in PUB_FN.finditer(text):
        seen.add(m.start())
        sig = re.sub(r"\s+", "", text[m.end() : signature_end(text, m.end())])
        if re.search(rf"->(?:{ret})$", sig):
            hits.append(m.start())
    for tm in re.finditer(r"\bpub(?:\([^)]*\))?\s+trait\s+\w+[^{]*\{", text):
        depth, j = 1, tm.end()
        while j < len(text) and depth:
            depth += {"{": 1, "}": -1}.get(text[j], 0)
            j += 1
        for fm in re.finditer(r"\bfn\s+\w+", text[tm.end() : j]):
            at = tm.end() + fm.start()
            if at in seen:
                continue
            e = tm.end() + fm.end()
            sig = re.sub(r"\s+", "", text[e : signature_end(text, e)])
            if re.search(rf"->(?:{ret})$", sig):
                hits.append(at)
    return s.hits("C5", hits)


ONLY_BEFORE = re.compile(r"\bonly\(\s*$")


def c6(s: Source) -> list[int]:
    """A closed set written as strings: an inline `["a", "b", …]` (with or without `&`,
    also `vec![…]`; but the key list of `Fields::only(&[…])`), `matches!(x, "a" | "b")`,
    `x == "a" || x == "b"`, and a `const`/`static` table of `&str` (also of tuples; not a
    trait's declaration of one, which holds no value). The bodies of the `name_enum!` and `wire_enum!` macros are exempt (only them, not the rest
    of their files): their `NAMES` is the one declaration of a set."""
    hits = []
    inline = r'(?:vec!)?&?\[\s*"[^"\n]*"(?:\s*,\s*"[^"\n]*")+\s*,?\s*\]'
    for m in re.finditer(inline, s.code):
        if not ONLY_BEFORE.search(s.code[max(0, m.start() - 40) : m.start()]):
            hits.append(m.start())
    hits += [m.start() for m in re.finditer(r'matches!\([^,]*,\s*"[^"\n]*"\s*\|\s*"', s.code)]
    hits += [m.start() for m in re.finditer(r'==\s*"[^"\n]*"\s*\|\|\s*[\w.]+\s*==\s*"', s.code)]
    consts = (
        r"\b(?:const|static)\s+[A-Z_][A-Z0-9_]*\s*:\s*(?:&\s*(?:'static\s+)?)?\[\s*"
        r"(?:&\s*(?:'static\s+)?str\b|\(\s*&\s*(?:'static\s+)?str\b)"
    )
    # a table holds values: an associated const's declaration (`const NAMES: &[&str];`
    # in a trait) writes none
    hits += [
        m.start()
        for m in re.finditer(consts, s.masked)
        if not re.match(r"[^=]*?\]\s*;", s.masked[m.end() :])
    ]
    spans = SET_MACROS.get(s.path)
    if spans:
        bodies = macro_bodies(s.masked, spans)
        hits = [h for h in hits if not any(a <= h < b for a, b in bodies)]
    return s.hits("C6", hits)


# The macros whose body declares a set's names (exempt from C6), by file.
SET_MACROS = {
    "crates/wyrm-core/src/named.rs": ("name_enum",),
    "crates/wyrm-core/src/wire.rs": ("wire_enum",),
}


def macro_bodies(text: str, names) -> list[tuple[int, int]]:
    """The spans of `macro_rules! <name> { … }` for each of `names` in `text`."""
    out = []
    for name in names:
        m = re.search(rf"macro_rules!\s*{name}\s*\{{", text)
        if not m:
            continue
        depth, j = 1, m.end()
        while j < len(text) and depth:
            depth += {"{": 1, "}": -1}.get(text[j], 0)
            j += 1
        out.append((m.start(), j))
    return out


def c7(s: Source) -> list[int]:
    """A selector, key or URL query written from values: a `format!`/`write!`/`writeln!`
    string (also raw) with `?x={…}`, `&x={…}`, `;x={…}`, `?{p}={…}` or `history={…}`, and a
    text piece that ends a parameter for a value to follow (`"&x="`, `"?x="` in a
    `push_str`, a `concat`, …)."""
    hits = []
    fmt = r'\b(?:format|write|writeln|format_args)!\(\s*(?:[\w.&*]+\s*,\s*)?r?#*"((?:[^"\\]|\\.)*)"'
    for m in re.finditer(fmt, s.code):
        if re.search(r"(?:[?&;][\w.{}]*=|\bhistory=)[^\"]*\{", m.group(1)):
            hits.append(m.start())
    hits += [m.start() for m in re.finditer(r'"[^"\n]*[?&;][\w.]+="', s.code)]
    return s.hits("C7", hits)


# The calls whose `Result` must never be dropped (docs/rust-rules.md rule 10): randomness,
# store writes, sealing, file modes and the secret store. Kept here, by name; `probe()` checks
# at every run that each one is caught when its result is dropped, so a name added here is
# known to work. A new security or persistence call that returns `Result` goes in this list.
PERSIST_CALLS = [
    r"getrandom::\w+",  # an RNG fill
    r"\.fill\(",  # SecureRandom::fill
    r"\.apply\(",  # a store's op
    r"\.write_record\(",  # the audit journal: a record on disk
    r"\.push_record\(",  # the audit journal: a record queued for its writer
    r"\.write_blocking\(",
    r"\.save\(",
    r"\.persist\(",
    r"\.sync_all\(",
    r"\.sync_data\(",
    r"\.flush\(",
    r"\brename\(",
    r"\.write_all\(",
    r"\bfs::write\(",
    r"\.commit\(",
    r"\bset_permissions\(",  # a private directory or file mode
    r"\bwrite_private\(",
    r"\bwrite_file\(",  # the OPC UA store's and `PrivateDir`'s writes
    r"\bprivate_dir\(",
    r"\bseal(?:_aad|_stream|_bytes|_in_place\w*)?\(",  # sealing (an RNG nonce inside)
    # the secret store, under any receiver: its own method names, and `set`/`remove` on a
    # receiver named for secrets (`secrets.`, `link_secrets.`, `self.ctl.secrets.`)
    r"\.(?:drop_link|replace_stashed|unstash)\(",
    r"\b\w*secrets?\w*\s*\.\s*(?:set|remove)\(",
    # files and directories that hold state: a key, a certificate, a role or update
    # marker, a backup, a package. A scratch file or directory is removed through
    # `wyrm_core::files::discard` (`discard_dir`), which logs what stays instead of dropping it.
    r"\bremove_file\(",
    r"\bremove_dir_all\(",
    r"\bcreate_dir_all\(",
    r"\bremove_any\(",  # wyrm-secret `nofollow`: a file or a directory, by its own name
    r"\bremove_dir\(",  # a directory, when empty (`files::discard_empty_dir` for scratch)
    # a portable app's store (`Host::store_put`): a lost cursor repeats work
    r"\.store_put\(",
]
PERSIST = "(?:" + "|".join(PERSIST_CALLS) + ")"


def c8(s: Source) -> list[int]:
    """A dropped security or persistence result (RNG fill, store `apply`, `save`, `persist`,
    `sync_all`, `flush`, `rename`, `write_all`, …): `let _ =`, `let _x =`, `let _: T =`,
    `_ =`, `drop(…)`, `….ok();` (also after `.await`), `if ….is_err() {}`, and
    `.unwrap_or_default()` on it; and an encode that turns its error into empty bytes
    (`to_vec(..).unwrap_or_default()` / `.ok()`: use `codec::encode_to_vec`)."""
    m_ = s.masked
    pats = [
        rf"\blet\s+_\w*\s*(?::[^=;]*)?=[^;]*?{PERSIST}",
        # `_ = …;` (not a `select!` arm `_ = fut => …`)
        rf"(?<![\w.=!<>])_\s*=(?![=>])(?:(?!=>)[^;])*?{PERSIST}",
        rf"(?<!fn )\bdrop\([^;]*?{PERSIST}",
        rf"{PERSIST}[^;]*?\)(?:\.await)?\s*\.ok\(\)\s*;",
        rf"\bif\s+[^{{;]*?{PERSIST}[^{{;]*\.is_err\(\)\s*\{{\s*\}}",
        rf"{PERSIST}[^;]*?\)(?:\.await)?\s*\.unwrap_or_default\(\)",
        # the error read as a plain answer: `.unwrap_or(false)`, `.unwrap_or(0)`, …
        rf"{PERSIST}[^;]*?\)(?:\.await)?\s*\.unwrap_or\(\s*(?:false|true|0|None|\(\))\s*\)",
        # the result read as a flag: `let ok = call().is_ok();`, `.ok().is_some()`,
        # `matches!(call(), Ok(_))`
        rf"\blet\s+\w+\s*(?::\s*bool\s*)?=[^;]*?{PERSIST}[^;]*?\)(?:\.await)?\s*\.is_ok\(\)\s*;",
        rf"{PERSIST}[^;]*?\)(?:\.await)?\s*\.ok\(\)\s*\.is_some\(\)",
        rf"\bmatches!\(\s*[^;]*?{PERSIST}[^;]*?,\s*Ok\(",
        # the error mapped to a value: `.unwrap_or_else(|_| …)`
        rf"{PERSIST}[^;]*?\)(?:\.await)?\s*\.unwrap_or_else\(\s*\|\s*_\w*\s*\|",
        r"\bto_vec\((?:[^()]|\((?:[^()]|\([^()]*\))*\))*\)\s*\.\s*(?:unwrap_or_default\(\)|ok\(\))",
    ]
    # a form ends within the block it starts in: `[^;]*?` must not run past the `}` of a
    # function whose last expression has no `;` and into the next one
    hits = [m.start() for p in pats for m in re.finditer(p, m_) if stays_in_block(m.group(0))]
    hits += c8_blocks(m_)
    # one hit per line, however many of the forms above match it
    return sorted(set(s.hits("C8", hits)))


def stays_in_block(span: str) -> bool:
    """`span` closes no `}` it did not open: it does not leave the block it starts in."""
    depth = 0
    for ch in span:
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
            if depth < 0:
                return False
    return True


def block_end(text: str, open_at: int) -> int:
    """The offset after the `}` that closes the `{` at `open_at` (or the end of text)."""
    depth, j = 0, open_at
    while j < len(text):
        if text[j] == "{":
            depth += 1
        elif text[j] == "}":
            depth -= 1
            if depth == 0:
                return j + 1
        j += 1
    return j


IF_OK = re.compile(r"\bif\s+(let\s+Ok\b[^{;]*|[^{;]*\.is_ok\(\)\s*)\{")
MATCH = re.compile(r"\bmatch\s+([^{;]*)\{")
# an `Err` arm that does nothing with the error: `{}`, `()`, `continue`, `break`, `None`,
# or a `return` of nothing, `None` or `Ok(..)`
ERR_NOTHING = re.compile(
    r"\bErr\(\s*_\w*\s*\)\s*=>\s*(?:\{\s*\}|\(\s*\)|continue\b|break\b|None\b"
    r"|return\s*(?:[;,}]|None\b|Ok\())"
)


def c8_blocks(text: str) -> list[int]:
    """The forms of C8 that need the extent of a block: `if let Ok(..) = call() { … }` and
    `if call().is_ok() { … }` with no `else` (bodies nested to any depth), and
    `match call() { …, Err(_) => {} }` (or `=> ()`)."""
    hits = []
    for m in IF_OK.finditer(text):
        if not re.search(PERSIST, m.group(1)):
            continue
        end = block_end(text, m.end() - 1)
        if not re.match(r"\s*else\b", text[end:]):
            hits.append(m.start())
    for m in MATCH.finditer(text):
        if not re.search(PERSIST, m.group(1)):
            continue
        body = text[m.end() - 1 : block_end(text, m.end() - 1)]
        if ERR_NOTHING.search(body):
            hits.append(m.start())
    return hits


# One sample call per entry of PERSIST_CALLS, in the same order.
PROBE_CALLS = [
    "getrandom::fill(&mut b)",
    "rng.fill(&mut b)",
    "store.apply(op)",
    "journal.write_record(rec)",
    "ctl.audit.push_record(rec).await",
    "journal.write_blocking(rec)",
    "db.save(&x)",
    "f.persist(p)",
    "f.sync_all()",
    "f.sync_data()",
    "w.flush()",
    "std::fs::rename(a, b)",
    "f.write_all(b)",
    "std::fs::write(p, b)",
    "tx.commit()",
    "std::fs::set_permissions(dir, perms)",
    "secret::write_private(&p, b)",
    "write_file(&store.join(TOFU_OK), b\"\", false)",
    "secret::private_dir(dir)",
    "format::seal_bytes(key, path, b)",
    "store.drop_link(&peer)",
    "link_secrets.remove(id, PEER_TOKEN)",
    "std::fs::remove_file(self.peer_ca_path(site))",
    "std::fs::remove_dir_all(&dir)",
    "std::fs::create_dir_all(dir)",
    "crate::nofollow::remove_any(&pending.join(name))",
    "std::fs::remove_dir(self.rollback_dir())",
    "host.store_put(&offset_key(bot), &o.to_le_bytes())",
]
# Every way of dropping the result (C8 must see each) and of handling it (it must not).
PROBE_DROPPED = [
    "let _ = {c};",
    "let _x = {c};",
    "let _: Result<(), E> = {c};",
    "_ = {c};",
    "drop({c});",
    "{c}.ok();",
    "{c}.unwrap_or_default();",
    "if {c}.unwrap_or(false) {{ go(); }}",
    "if {c}.is_err() {{}}",
    "if let Ok(v) = {c} {{ use_it(v); }}",
    "if let Ok(v) = {c} {{ if v {{ for x in xs {{ go(x); }} }} }}",
    "if {c}.is_ok() {{ done(); }}",
    "match {c} {{ Ok(v) => use_it(v), Err(_) => {{}} }}",
    "match {c} {{ Ok(()) => go(), Err(_e) => () }}",
    "let v = {c}.unwrap_or_else(|_| fallback());",
    "for x in xs {{ match {c} {{ Ok(v) => use_it(v), Err(_) => continue }} }}",
    "let v = match {c} {{ Ok(v) => Some(v), Err(_) => None }};",
    "match {c} {{ Ok(v) => use_it(v), Err(_) => return }};",
    "let ok = {c}.is_ok();",
    "if {c}.ok().is_some() {{ done(); }} else {{ other(); }}",
    "if matches!({c}, Ok(_)) {{ done(); }} else {{ other(); }}",
]
PROBE_HANDLED = [
    "{c}?;",
    "{c}.map_err(|e| e.to_string())?;",
    "if let Err(e) = {c} {{ tracing::error!(\"{{e}}\"); }}",
    "match {c} {{ Ok(v) => v, Err(e) => return Err(e.into()) }};",
    "if let Ok(v) = {c} {{ use_it(v); }} else {{ tracing::error!(\"lost\"); }}",
    "if {c}.is_ok() {{ done(); }} else {{ tracing::error!(\"lost\"); }}",
    "match {c} {{ Ok(v) => use_it(v), Err(e) => tracing::error!(\"{{e}}\") }}",
    "let v = {c}.unwrap_or_else(|e| fail(e));",
    "match {c} {{ Ok(v) => use_it(v), Err(e) => return Err(e.into()) }};",
    # returned as the function's last expression; the next function's forms are its own
    "{c}\n}}\nfn g(w: Option<Option<u8>>) {{ let v = w.unwrap_or(None); go(v);",
]


def probe() -> list[str]:
    """C8 against samples: every call of PERSIST_CALLS caught in every dropped form, and
    never in a handled one. The list of failures (empty = the rule works)."""
    bad = []
    if len(PROBE_CALLS) != len(PERSIST_CALLS):
        return ["PROBE_CALLS needs one sample per entry of PERSIST_CALLS"]
    for pat, call in zip(PERSIST_CALLS, PROBE_CALLS):
        if not re.search(pat, call):
            bad.append(f"sample {call!r} is not a call of {pat!r}")
        for forms, want in ((PROBE_DROPPED, 1), (PROBE_HANDLED, 0)):
            for form in forms:
                code = "fn f() {\n    " + form.format(c=call) + "\n}\n"
                got = len(c8(Source("probe.rs", code)))
                if got != want:
                    bad.append(f"C8 counts {got}, not {want}: {form.format(c=call)}")
    return bad


CLOCK_HEX = (
    r"(?:now(?:_(?:us|ms|s|ns|unix|secs|millis|micros|nanos))?|unix_\w+|timestamp\w*"
    r"|\w*hex\w*|\w*sha256\w*|\w*digest\w*)"
)
# a method (`&self`, `&mut self`, `self`): the host's clock behind a trait, an accessor
SELF_FIRST = re.compile(r"\s*(?:<[^>]*>)?\s*\(\s*(?:&\s*(?:'\w+\s+)?)?(?:mut\s+)?self\b")
# the constructor of a type of instants (`Instant::now`), which holds no Unix time
OWN_INSTANT = re.compile(r"\s*\(\s*\)\s*->\s*Self\b")


def c9(s: Source) -> list[int]:
    """A clock or hex/digest helper defined outside `wyrm-core`: a free `fn` or a closure
    (`let now = || …`) named `now`, `now_us`/`_ms`/`_s`/…, `unix_…`, `timestamp…`, or
    holding `hex`, `sha256` or `digest`. A method is not one (an implementation of
    `Host::now_us`, an artifact's `sha256()`), and neither is `fn now() -> Self`: C13 counts a
    helper's body wherever it is.
    A name with `now` in another sense (`first_tick_now`, `now_every`) is not one."""
    if s.path.startswith("crates/wyrm-core/"):
        return []
    hits = [
        m.start()
        for m in re.finditer(rf"\bfn\s+{CLOCK_HEX}\b", s.masked)
        if not SELF_FIRST.match(s.masked, m.end()) and not OWN_INSTANT.match(s.masked, m.end())
    ]
    hits += [m.start() for m in re.finditer(rf"\blet\s+{CLOCK_HEX}\s*=\s*(?:move\s*)?\|", s.masked)]
    return s.hits("C9", hits)


# The bodies of the helpers rule 11 keeps in one place, whatever a copy is named.
DIRECT_CLOCK = re.compile(r"\bSystemTime\s*::\s*now\s*\(|\bUNIX_EPOCH\b")
HAND_HEX = re.compile(r":0?2[xX]\}")
# a SHA-256 made by hand (`Sha256::new()`, `Sha256::digest(..)`, `<Sha256 as Digest>::digest`)
# and two hex digits read by hand (`to_digit(16)`, `u8::from_str_radix(.., 16)`)
HAND_SHA = re.compile(
    r"\bSha256\s*::\s*(?:new|new_with_prefix|digest)\s*\(|\bSha256\s+as\s+[\w:]*Digest\s*>\s*::"
)
HAND_UNHEX = re.compile(r"\bto_digit\s*\(\s*16\s*\)|\bu8\s*::\s*from_str_radix\s*\([^;]*?,\s*16\s*\)")
ONE_PLACE = {
    "crates/wyrm-core/src/clock.rs",
    "crates/wyrm-core/src/hex.rs",
    # HMAC-SHA-256 brings a long key to one block with the digest (RFC 2104)
    "crates/wyrm-core/src/mac.rs",
}


def c13(s: Source) -> list[int]:
    """A clock or hex helper written out again: a read of the system clock
    (`SystemTime::now()`, `UNIX_EPOCH`; a `use` line is not a read) outside
    `wyrm_core::clock`, and a two-digit hex format (`{b:02x}`, `%{b:02X}`) outside
    `wyrm_core::hex`, a SHA-256 made by hand (`Sha256::new()`, `Sha256::digest(..)`)
    and two hex digits read by hand (`to_digit(16)`, `u8::from_str_radix(.., 16)`).
    C9 goes by the helper's name; this goes by what it does."""
    if s.path in ONE_PLACE:
        return []
    hits = []
    for m in DIRECT_CLOCK.finditer(s.masked):
        line = s.masked_lines[s.line_of(m.start()) - 1].lstrip()
        if not line.startswith(("use ", "pub use ")):
            hits.append(m.start())
    # format strings: `code` keeps them (comments and tests are blank in it)
    hits += [m.start() for m in HAND_HEX.finditer(s.code)]
    hits += [m.start() for m in HAND_SHA.finditer(s.masked)]
    hits += [m.start() for m in HAND_UNHEX.finditer(s.masked)]
    return s.hits("C13", hits)


# An error turned into `None` and then into another error: the cause is gone, as with
# clippy's `map_err_ignore` (`map_err(|_| …)`), which does not see this form.
DROPPED_CAUSE = re.compile(r"\.ok\(\)\s*(?:\.map\(\s*Some\s*\)\s*)?\.ok_or(?:_else)?\(")


def c14(s: Source) -> list[int]:
    """A cause dropped by `.ok().ok_or(…)` / `.ok().ok_or_else(…)` (also with `.map(Some)`
    between them): keep it with `.map_err(|e| …)`. Not a `.ok()` whose `None` has a cause
    of its own after it (`.ok().and_then(…).ok_or(…)`: a lookup that can miss too)."""
    return s.hits("C14", [m.start() for m in DROPPED_CAUSE.finditer(s.masked)])


HAND_MADE_OUTCOMES = re.compile(r"\bVec(?:Deque)?\s*<\s*(?:\w+\s*::\s*)*Outcome\s*>")


def c15(s: Source) -> list[int]:
    """A driver keeps its outcomes in `Outcomes`, which a peer cannot make grow; a list of its
    own has an entry for each message that the driver drops."""
    if not s.path.startswith("links/"):
        return []
    return s.hits("C15", [m.start() for m in HAND_MADE_OUTCOMES.finditer(s.masked)])


# Calls into a library that draws randomness from the OS by itself, not through
# `wyrm_core::rand` (rule 10). None of them can be handed our source: each is named, with
# why, and every call is counted, so a new one shows in review. The second list is what
# has no call today and must stay so (a hit there is a new second source).
LIBRARY_RNG = [
    # rcgen's own key type opens a `ring::rand::SystemRandom` to make a key pair, to read
    # one and for every signature. The broker's keys are `wyrm_admin::eckey::EcKey` (ring
    # with `wyrm_core::rand::secure_random()`, handed to rcgen as its `SigningKey`), so any
    # use of the rcgen type is counted: a path, an import, a constructor.
    r"\brcgen\s*::\s*KeyPair\b",
    r"\brcgen\s*::\s*\{[^}]*\bKeyPair\b[^}]*\}",
    r"(?<![\w:])KeyPair\s*::\s*(?:generate\w*|from_\w+|try_from)\s*\(",
    r"\bgenerate_simple_self_signed\s*\(",
    # async-opcua makes the RSA key of an application certificate with its own source
    r"\bX509\s*::\s*cert_and_pkey\s*\(",
]
SECOND_RNG = [
    # any mention of the type: `RandomState::new()`, `::default()`, a field or a static
    # of the type filled by `Default::default()`, an import. The seed is OS randomness.
    r"\bRandomState\b",
    r"\bSigningKey\s*::\s*(?:generate|random)\s*\(",
    r"\bSecretKey\s*::\s*random\s*\(",
    r"\bRsaPrivateKey\s*::\s*new\s*\(",
    r"\bUuid\s*::\s*new_v[47]\s*\(",
    r"\bthread_rng\s*\(",
    r"\brand\s*::\s*(?:random|rng)\s*\(",
    r"\bfastrand\s*::",
]
LIBRARY_RNG_RE = re.compile("|".join(LIBRARY_RNG + SECOND_RNG))


def a5(s: Source) -> list[int]:
    """Every call of a library function that draws OS randomness by itself (rule 10),
    counted like an exception."""
    return [s.line_of(m.start()) for m in LIBRARY_RNG_RE.finditer(s.masked)]


DERIVE = re.compile(r"#\[derive\(([^\]]*)\)\]")
STRUCT_AFTER = re.compile(r"\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([^)]*\))?\s+)?struct\s+(\w+)[^{;]*\{")
# The name of a field (or the wire name of `#[param(name = "…")]`) that says it holds a
# secret: one of five words, alone or as the last word (`new_password`, `api_key`,
# `access_token`). Not `export_secrets`, `replace_keys`, `key_sha256`, `secret_name`.
SECRET_NAME = re.compile(r"^(?:\w+_)?(token|passphrase|password|secret|key)$")
# The secret types, by their last path segment, alone or in an `Option`.
SECRET_TYPES = {"Secret", "SecretBytes", "SecretLine"}
# A passphrase, a password or a key is never trimmed (`SecretLine` is a pasted token).
NOT_A_LINE = re.compile(r"(?:^|_)(passphrase|password|key)$")


def secret_type(ty: str) -> str | None:
    """The secret type `ty` is (`Option<…>` and a path taken off), or None."""
    t = re.sub(r"\s+", "", ty)
    m = re.fullmatch(r"(?:(?:std::option::|core::option::)?Option<)?((?:\w+::)*)(\w+)(>?)", t)
    if not m or (t.startswith(("Option<", "std::option::Option<", "core::option::Option<")) != (m.group(3) == ">")):
        return None
    return m.group(2) if m.group(2) in SECRET_TYPES else None


def body_fields(masked: str, code: str, at: int, end: int):
    """`(offset of the name, name, its attributes' text, its type)` of each field of the
    struct body between `at` (its `{`) and `end`, split at the commas of depth 0. The field
    is read from `masked` (no text of a string can look like one); its attributes from
    `code` (the wire name is a string)."""
    code, attrs_of = masked, code
    depth, start, k = 0, at + 1, at + 1
    while k <= end:
        ch = code[k] if k < len(code) else "}"
        if ch in "<([{":
            depth += 1
        elif ch in ">)]}" and not (ch == ">" and code[k - 1] == "-"):
            if depth == 0:
                ch = ","
            else:
                depth -= 1
        if ch == "," and depth == 0:
            chunk = code[start:k]
            f = re.search(r"(?:pub(?:\([^)]*\))?\s+)?\b([a-z_]\w*)\s*:\s*(.+?)\s*$", chunk, re.S)
            if f:
                yield start + f.start(1), f.group(1), attrs_of[start : start + f.start()], f.group(2)
            start = k + 1
            if k >= end - 1:
                break
        k += 1


def args_structs(masked: str):
    """`(name, body start, body end)` of every struct that derives `Args`, however the derive
    is written (`#[derive(Debug, Args)]`, `#[derive(wyrm_link_sdk::Args)]`, on several lines)."""
    for m in DERIVE.finditer(masked):
        if not re.search(r"(?:^|[\s,:])Args\s*(?:,|$)", m.group(1).strip()):
            continue
        st = STRUCT_AFTER.match(masked, m.end())
        if st:
            yield st.group(1), st.end() - 1, block_end(masked, st.end() - 1)


def c10(s: Source) -> list[int]:
    """A secret that is not kept in a secret type (exactly `Secret`, `SecretBytes` or
    `SecretLine`, alone or in an `Option`, with a path; a type alias of this file is
    followed): a `#[param(secret)]` field of a driver parameter (`Params`) or of an action
    argument (`Args`), and any field of an `Args` struct whose Rust name or wire name
    (`#[param(name = "…")]`) is `token`, `passphrase`, `password`, `secret` or `key`, alone
    or as its last word (`new_password`, `api_key`, `access_token`), with or without the
    attribute. A passphrase, a password or a key is never a `SecretLine` (a pasted token,
    trimmed). What is no secret by such a name (a fingerprint named `key` on the wire)
    carries `// rust-rules: allow(C10) <why>`, so the exception is named and counted."""
    aliases = dict(re.findall(r"\btype\s+(\w+)\s*=\s*([^;]+);", s.masked))

    def resolved(ty: str) -> str:
        for _ in range(4):
            ty = re.sub(r"\b\w+\b", lambda w: aliases.get(w.group(0), w.group(0)), ty)
        return ty

    hits = []
    for m in re.finditer(r"#\[param\(([^\]]*)\)\]", s.masked):
        if not re.search(r"\bsecret\b", m.group(1)):
            continue
        f = re.compile(r"\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([^)]*\))?\s+)?\w+\s*:\s*([^,}]+)").match(s.masked, m.end())
        if f and secret_type(resolved(f.group(1).strip())) is None:
            hits.append(m.start())
    for _, body_at, body_end in args_structs(s.masked):
        for at, name, attrs, ty in body_fields(s.masked, s.code, body_at, body_end):
            wire = re.search(r'#\[param\([^\]]*\bname\s*=\s*"([^"]*)"', attrs)
            names = [name] + ([wire.group(1)] if wire else [])
            if not any(SECRET_NAME.match(n) for n in names):
                continue
            kind = secret_type(resolved(ty))
            # with the attribute and no secret type it is counted above, once
            marked = re.search(r"#\[param\([^\]]*\bsecret\b", attrs)
            if (kind is None and not marked) or (
                kind == "SecretLine" and any(NOT_A_LINE.search(n) for n in names)
            ):
                hits.append(at)
    return s.hits("C10", hits)


def a6(s: Source) -> list[int]:
    """Every field typed `SecretLine`, the one secret that is trimmed (a token a person
    pastes as one line; docs/rust-rules.md §12): counted like an exception, so a new one
    shows in review. Its own module is not counted."""
    if s.path == "crates/wyrm-core/src/secret.rs":
        return []
    pat = r"\b[a-z_]\w*\s*:\s*(?:(?:std::option::)?Option\s*<\s*)?(?:\w+::)*SecretLine\b"
    return s.hits("A6", [m.start() for m in re.finditer(pat, s.masked)])


REASON = re.compile(r'\breason\s*=\s*"((?:[^"\\]|\\.)*)"', re.S)


def allow_attrs(s: Source):
    """`#[allow(…)]`, `#![allow(…)]` and `#[expect(…)]` attributes of this file, with their
    text (the `cfg_attr` form too), outside test code."""
    for m in re.finditer(r"#!?\[(?:cfg_attr\([^\[]*?,\s*)?(?:allow|expect)\(", s.masked):
        depth, j = 0, m.start()
        while j < len(s.masked):
            if s.masked[j] == "[":
                depth += 1
            elif s.masked[j] == "]":
                depth -= 1
                if depth == 0:
                    break
            j += 1
        yield m.start(), s.text[m.start() : j + 1]


def a1(s: Source) -> list[int]:
    """Every exception, counted so none is invisible: each `#[allow(…)]`/`#[expect(…)]` and
    each `// rust-rules: allow(Cn)` marker."""
    hits = [o for o, _ in allow_attrs(s)]
    hits += [s.starts[i] for i, line in enumerate(s.lines) if MARKER.search(line)]
    return s.hits("A1", hits)


def a2(s: Source) -> list[int]:
    """An exception without a real reason: an `allow`/`expect` with no `reason`, or one
    shorter than 12 characters, and a `rust-rules` marker whose reason is that short."""
    hits = []
    for o, attr in allow_attrs(s):
        r = REASON.search(attr)
        if not r or len(r.group(1).strip()) < MIN_REASON:
            hits.append(o)
    for i, line in enumerate(s.lines):
        mm = MARKER.search(line)
        if mm and len(mm.group(2).strip()) < MIN_REASON:
            hits.append(s.starts[i])
    return s.hits("A2", hits)


# Any mention of the helpers in code: a call, a function passed as a value
# (`.inspect_err(files::discard_dir)`), an import (`use …::files::{discard as rm}`), so no
# use of them escapes the count; a definition (`fn discard`) is not one.
DISCARD = re.compile(r"(?<!fn )\b(?:discard|discard_dir|discard_empty_dir)\b")


def a3(s: Source) -> list[int]:
    """Every removal whose error is only logged, counted like an exception so a new one shows
    in review: each mention of `wyrm_core::files::discard`, `discard_dir` and
    `discard_empty_dir` in code (a call, a function value, an import; scratch files only,
    rule 10). Their own file is not counted."""
    if s.path == "crates/wyrm-core/src/files.rs":
        return []
    return s.hits("A3", [m.start() for m in DISCARD.finditer(s.masked)])


URL_SPLIT = re.compile(
    r"(?:\b(?:split_once|rsplit_once|split|rsplit|split_terminator|rsplit_terminator|find|"
    r"rfind|contains|strip_prefix|starts_with|eq_ignore_ascii_case|match_indices|"
    r"rmatch_indices|matches|trim_start_matches|trim_matches|replace|replacen)\(\s*"
    # `splitn(2, "://")`: a count before the pattern
    r"|\b(?:splitn|rsplitn)\(\s*[^,()]+,\s*)"
    r"\"(?:[A-Za-z0-9+.-]*://|https?:?/{0,2}\")"
)


def c11(s: Source) -> list[int]:
    """A URL split by hand (review S4): `split_once("://")`, `find("://")`,
    `strip_prefix("https://")`, `starts_with("http")`, `splitn(2, "://")`,
    `match_indices("://")`, `trim_start_matches("https://")`, `replace("https://", …)`,
    … outside `wyrm_core::weburl`,
    the one parser of configured URLs (docs/rust-rules.md §11)."""
    if s.path == "crates/wyrm-core/src/weburl.rs":
        return []
    return s.hits("C11", [m.start() for m in URL_SPLIT.finditer(s.code)])


ADMIN = "crates/wyrm-admin/src/"
STORAGE = "crates/wyrm-storage/src/"
ALARM = "links/alarm/src/"
# The crates whose actions take their arguments only through `#[derive(Args)]` (C12); the
# others follow as they move (audit T3). A crate here has a C12 baseline of 0.
C12_CRATES = (ADMIN, STORAGE, ALARM)
C12_PATTERNS = [
    # an argument reader, defined or called (not a method: `cmd.arg(…)` of a process)
    r"(?<!\.)\b(?:arg|arg_str|arg_num|arg_ms|arg_bool|arg_bytes|opt_str|req_str|get_str|get_u64|"
    r"get_bool|\w+_arg|\w+_args|from_args|accepted)\s*(?:(?:::)?<[^>()]*>)?\(",
    # a parameter declared by hand, or an action made without a struct
    r"\bParamMeta\b",
    r"\.\s*param\(",
    r"\bActionMeta\s*::\s*(?:new|default)\s*\(",
    r"(?<!-> )\bActionMeta\s*\{",
    r":\s*ActionMeta\s*=",
    r"<\s*ActionMeta(?:\s+as\s+\w+)?\s*>\s*::",
    # the declared parameters of an action changed after the struct made them
    r"\.\s*params\s*\.\s*(?:entry|insert|retain|values_mut|get_mut|iter_mut|remove|append|extend|clear|"
    r"pop_first|pop_last|first_entry|last_entry|split_off|extract_if|drain\w*)\b",
    r"&mut\s+[\w.]*\bparams\b(?!\s*:)",
    r"\.\s*params\s*=(?!=)",
    # a decoder written by hand
    r"\bimpl\s+(?:[\w:]+::)?(?:Args|ArgValue|SecretArg|PastedSecretArg)\s+for\b",
    # a trait of this crate on `Value` (`impl Take for Value`): a method on the arguments
    r"\bimpl\s*(?:<[^>]*>)?\s*[\w:]+(?:<[^>]*>)?\s+for\s+&?\s*(?:'\w+\s+)?(?:[\w:]+::)?Value\b",
    # a dispatcher's name taken by a closure
    r"\blet\s+(?:mut\s+)?(?:invoke|decode)\s*(?::[^=;]*)?=\s*(?:move\s*)?\|",
    # a value taken apart in a parameter, and another name for the type itself
    r"\bValue::\w+\s*\([^()]*\)\s*:",
    r"\btype\s+\w+\s*=\s*&?\s*(?:'\w+\s+)?(?:[\w:]+::)?Value\s*;",
]
# `args` is the name of an action's arguments in a crate of C12, and of nothing else.
ARGS_WORD = re.compile(r"(?<![.\w])args\b")
ARGS_DECODE_BEFORE = re.compile(r"((?:[a-z_]\w*\s*::\s*)*)(?:\b(\w+)|<(\(\))>)\s*::\s*decode\(\s*$")
# a parameter, a struct field or a field of a struct literal (`args: argv`)
ARGS_FIELD_AFTER = re.compile(r"\s*:(?!:)")
ARGS_LET_BEFORE = re.compile(r"\blet\s+(?:mut\s+)?$")
# the hand-over: a function `invoke` of a module of this crate (`history::invoke(`)
INVOKE_PATH = re.compile(r"\b[a-z_]\w*\s*::\s*invoke$")
# the functions that take an action's arguments
ARGS_FN = re.compile(r"\bfn\s+(on_invoke|on_check|invoke|decode)\b")
ARGS_PARAM = re.compile(r"(?<![.\w])(?:mut\s+)?args\s*:\s*&?\s*Value\s*(?=[,)])")
# The outbound call of a portable link's `Host` (`wyrm-link-api`), which a link that wraps its
# host implements: `fn invoke(&mut self, key: &str, action: &str, request: Value) ->
# Result<ReqId, …>`. It is told by both: the call it sends is a `request` (never `args`; the
# trait names it so too), and it answers the handle of a request, which no action of a link
# does. It stays while a crate of C12 wraps its host (`links/alarm` `Counted`): there an
# `args` handed on to `self.host.invoke` would count as a use.
REQUEST_PARAM = re.compile(r"(?<![.\w])request\s*:\s*Value\s*(?=[,)])")
REQUEST_HANDLE = re.compile(r"\s*->\s*Result\s*<\s*ReqId\b")
# The structs that derive `Args` in each crate of C12 (by `crate_of`), each with the stems
# of the files that define it, filled by `measure_patterns` before the rules run:
# `X::decode(args)` is the struct's decoder only for a struct of the same crate, by a local
# path (`X`, `super::X`, `crate::…::X`, `<stem>::X` of the file that defines it). A struct
# of another crate of the list is no decoder here, whatever its name.
CRATE_ARGS: dict[str, dict[str, set[str]]] = {}


def stem_of(path: str) -> str:
    p = Path(path)
    return p.parent.name if p.name in ("mod.rs", "lib.rs") else p.stem


def local_decoder(path: str, name: str, known: dict[str, set[str]]) -> bool:
    """`path` + `name` (`restore_broker::` + `RestoreCheck`) is a struct of this crate."""
    if name not in known:
        return False
    segs = [x.strip() for x in path.split("::") if x.strip()]
    if not segs or segs[0] in ("super", "crate", "self"):
        return True
    return segs[-1] in known[name]


def enclosing_call(text: str, at: int) -> str:
    """The text before the `(` of the call whose argument list holds offset `at` (`…
    history::invoke` for `history::invoke(a, args)`), or "" when `at` is in no call."""
    depth, k = 0, at - 1
    while k >= 0:
        ch = text[k]
        if ch in ")]}":
            depth += 1
        elif ch in "([{":
            if depth == 0:
                return text[max(0, k - 80) : k].rstrip() if ch == "(" else ""
            depth -= 1
        elif ch == ";" and depth == 0:
            return ""
        k -= 1
    return ""


def args_uses(s: Source) -> list[int]:
    """Every `args` that is not: a parameter or a field (`args: Value`; never `let args:`),
    the one argument of the decoder of a struct of this crate that derives `Args`
    (`X::decode(args)`, `<()>::decode(args)`), or handed whole to a dispatcher of this crate
    (`history::invoke(…, args, …)`)."""
    text, hits = s.masked, []
    known = {k: set(v) for k, v in CRATE_ARGS.get(crate_of(s.path), {}).items()}
    for name, _, _ in args_structs(text):
        known.setdefault(name, set()).add(stem_of(s.path))
    for m in ARGS_WORD.finditer(text):
        a, b = m.start(), m.end()
        before = text[max(0, a - 160) : a]
        if ARGS_FIELD_AFTER.match(text, b) and not ARGS_LET_BEFORE.search(before):
            continue
        d = ARGS_DECODE_BEFORE.search(before)
        # rustfmt writes a long call over lines, with a comma after the one argument
        closed = re.match(r"\s*,?\s*\)", text[b : b + 40])
        if d and closed and (d.group(3) or local_decoder(d.group(1), d.group(2), known)):
            continue
        whole = re.search(r"[,(]\s*$", before) and re.match(r"\s*[,)]", text[b : b + 8])
        if whole and INVOKE_PATH.search(enclosing_call(text, a)):
            continue
        hits.append(a)
    return hits


def params_of(text: str, at: int) -> tuple[str, int]:
    """The generics and the parameter list of the `fn` whose name ends at `at`, and the
    offset where the list starts."""
    k = text.find("(", at)
    if k < 0:
        return "", at
    depth, j = 0, k
    while j < len(text):
        if text[j] == "(":
            depth += 1
        elif text[j] == ")":
            depth -= 1
            if depth == 0:
                break
        j += 1
    return text[at : j + 1], at


def args_fns(s: Source) -> list[int]:
    """A function that takes an action's arguments (`on_invoke`, `on_check`, `invoke`,
    `decode`) under another name or another type than `args: Value` / `args: &Value`: any
    other `Value` in its generics or parameters (`v: &'a Value`, `impl Into<Value>`,
    `Option<Value>`, `Arc<Value>`, `wyrm_core::value::Value`), and an `on_invoke`,
    `on_check` or `invoke` without `args: Value` at all. (A `decode` of another form, as
    `decode(b: &[u8])`, is no decoder of arguments; nor is the outbound `invoke` of a
    portable link's `Host`: `request: Value` in, `Result<ReqId, …>` out.)"""
    hits = []
    for m in ARGS_FN.finditer(s.masked):
        sig, at = params_of(s.masked, m.end())
        if m.group(1) == "invoke" and REQUEST_HANDLE.match(s.masked, at + len(sig)):
            rest, n = REQUEST_PARAM.subn("", sig)
            if n == 1 and not re.search(r"\bValue\b", rest):
                continue
        rest, n = ARGS_PARAM.subn("", sig)
        # any other `Value`; and a link's dispatcher without `args: Value` (an `invoke` or a
        # `decode` with no `Value` at all is about something else)
        if re.search(r"\bValue\b", rest) or (m.group(1) in ("on_invoke", "on_check") and n != 1):
            hits.append(m.start())
    return hits


def c12(s: Source) -> list[int]:
    """In a crate of `C12_CRATES` (`wyrm-admin`, `wyrm-storage`, `links/alarm`), an action's
    arguments read or
    declared outside its struct.
    `args` names an action's arguments and nothing else, and it has three uses: the
    parameter (`args: Value`), the decoder of a struct of this crate that derives `Args`
    (`X::decode(args)`; `<()>` for no parameters), and a whole hand-over to a dispatcher
    of this crate (`history::invoke(…, args, …)`). Every other `args` counts: a helper
    called with it (`text(&args, "x")`), a method on it (`args.get(…)`), a macro
    (`take!(args, "x")`), a new name for it (`let a = args`, `let args: T = …`), a second
    read (`X::decode(args.clone())`), the `decode` of anything else (`Raw::decode(args)`,
    `Self::decode(args)`, a type of another crate), a bare or closure `invoke(args)`.
    A function that takes the arguments (`on_invoke`, `on_check`, `invoke`, `decode`) has
    them as `args: Value` and holds no other `Value` in its parameters or generics; the
    names `invoke` and `decode` are no closure and no method. Also counted: an argument
    reader (`arg(…)`, `…_arg(…)`, `from_args(…)`), a parameter or an action written out
    (`ParamMeta`, `.param(…)`, `ActionMeta::new()`, `ActionMeta { … }`, `let a: ActionMeta =
    Default::default()`), a change of an action's declared parameters (`a.params.insert(…)`,
    `.entry`, `.retain`, `.values_mut()`, `&mut a.params`, `a.params = …`), a decoder
    written by hand (`impl Args for`), a `Value` taken apart in a parameter
    (`Value::Map(m): Value`) and a type alias of `Value`. An action's struct with
    `#[derive(Args)]` is the one declaration and the one decoder (docs/rust-rules.md §7)."""
    if not s.path.startswith(C12_CRATES):
        return []
    hits = [m.start() for p in C12_PATTERNS for m in re.finditer(p, s.masked)]
    return s.hits("C12", hits + args_uses(s) + args_fns(s))


PATTERNS = {
    "C1-int-cast": c1,
    "C2-name-lookup": c2,
    "C3-string-closed-set": c3,
    "C4-value-field-read": c4,
    "C5-string-error": c5,
    "C6-string-set": c6,
    "C7-selector-format": c7,
    "C8-dropped-result": c8,
    "C9-duplicate-helper": c9,
    "C10-plain-secret": c10,
    "C11-url-split": c11,
    "C12-admin-arg-read": c12,
    "C13-helper-body": c13,
    "C14-dropped-cause": c14,
    "C15-hand-made-outcomes": c15,
    "A1-allow": a1,
    "A2-short-reason": a2,
    "A3-scratch-discard": a3,
    "A4-open-text": a4,
    "A5-library-rng": a5,
    "A6-secret-line": a6,
}

# ---------- probes ----------

# Samples each rule must count (`hit`) or leave (`miss`), checked before every run so a
# change to a pattern cannot silently stop counting what it was written for.
PROBES = [
    # C1: a narrowing cast and `as _` count; the `as _` of an import is no cast
    ("C1", "x.rs", "fn f(n: u64) -> u8 { n as u8 }", 1),
    ("C1", "x.rs", "fn f(n: u64) -> usize { g(n as _) }", 1),
    ("C1", "x.rs", "use std::io::Write as _;\nfn f() { use std::os::unix::fs::OpenOptionsExt as _; }", 0),
    ("C1", "x.rs", "pub(crate) use a::{B as _, c::D as _};\nuse hmac::Mac as _;", 0),
    # an import ends at its `;`, and the captures of an `impl Trait` are no import
    ("C1", "x.rs", "use std::io::Write as _;\nfn f(n: u64) -> usize { g(n as _) }", 1),
    ("C1", "x.rs", "fn f<'a>(p: &'a P) -> impl Fn() + use<'a> { let n: u8 = p.n as _; move || n; }", 1),
    # C4: an argument helper counts; clap's attribute of the same name reads no `Value`
    ("C4", "x.rs", 'fn f(args: &Value) { let n = arg(args, "name"); }', 1),
    ("C4", "x.rs", '#[arg(long, conflicts_with = "base", value_name = "HEX")]\nname: Option<String>,', 0),
    ("C4", "x.rs", '#[arg(\n    long,\n    default_value = "flows"\n)]\nflows: String,', 0),
    ("C4", "x.rs", '#[arg(long)]\nname: String,\nfn f(args: &Value) { let n = arg_str(args, "name"); }', 1),
    # C4: an index by a literal reads a field; a slice pattern or a slice literal does not
    ("C4", "x.rs", 'fn f(m: &Map) -> &Value { &m["name"] }', 1),
    ("C4", "x.rs", 'fn f(m: &Map) -> &Value { &g(m)["name"] }', 1),
    ("C4", "x.rs", 'fn f(p: &[&str]) -> u8 { match p { ["links", id, ..] => 1, [""] => 2, _ => 0 } }', 0),
    ("C4", "x.rs", 'fn f(p: &[&str]) -> u8 { match (p, 1) { (["links"], _) => 1, _ => 0 } }', 0),
    ("C4", "x.rs", 'const N: [&str; 1] = ["h"];\nfn f() { g(&["in"]); let v = vec!["x"]; json!({ "a": ["quic"] }); }', 0),
    # C4: `Some(Value::…` in a pattern or a comparison reads a field; one that builds an
    # answer, an arm's value, a default or a tail expression does not
    ("C4", "x.rs", 'fn f(v: Option<&Value>) -> &str { match v { Some(Value::Str(s)) => s, _ => "" } }', 1),
    ("C4", "x.rs", "fn f(v: Option<&Value>) -> u8 { match v { None | Some(Value::Null) => 0, _ => 1 } }", 1),
    ("C4", "x.rs", 'fn f(r: R) -> &str { match r { Ok(Some(Value::Str(s))) => s, _ => "" } }', 1),
    ("C4", "x.rs", "fn f(v: Option<&Value>) -> bool { v == Some(&Value::Bool(true)) }", 1),
    ("C4", "x.rs", "fn f(v: Option<&Value>) -> bool { matches!(v, Some(Value::Map(_))) }", 1),
    ("C4", "x.rs", "fn f(m: Map) -> R { Ok(Some(Value::Map(m))) }", 0),
    ("C4", "x.rs", "fn f(x: u8) -> Option<Value> { match x { 0 => Some(Value::UInt(1)), _ => None } }", 0),
    ("C4", "x.rs", "fn f(v: Vec<Value>) -> Option<Value> { let n = v.len(); Some(Value::Array(v)) }", 0),
    ("C4", "x.rs", "fn f(p: &mut P) { p.default = Some(Value::Bool(false)); let q = P { default: Some(Value::UInt(0)) }; }", 0),
    # C12: wyrm-admin reads and declares an action's arguments only through its struct
    ("C12", ADMIN + "x.rs", 'fn f(args: &Value) { let n = arg_str(args, "name"); }', 2),
    ("C12", ADMIN + "x.rs", 'fn f(args: &Value) { let n = int_arg::<u32>(args, "n")?; }', 2),
    ("C12", ADMIN + "x.rs", "fn arg<'a>(args: &'a Value, name: &str) -> Option<&'a Value> { None }", 1),
    ("C12", ADMIN + "x.rs", 'fn f(args: &Value) { let p = passphrase_arg(args)?; }', 2),
    ("C12", ADMIN + "x.rs", "fn f(args: &Value) { let o = UpdateOpts::from_args(args)?; }", 2),
    ("C12", ADMIN + "x.rs", "fn f(args: &Value) -> bool { accepted(args) }", 2),
    ("C12", ADMIN + "x.rs", 'fn f(args: &BTreeMap<String, Value>) { let n = args.get("name"); }', 1),
    ("C12", ADMIN + "x.rs", "fn f(args: &Value) { match args { Value::Map(m) => go(m), _ => {} } }", 1),
    ("C12", ADMIN + "x.rs", "fn f(args: &Value) { let Value::Map(m) = args else { return }; }", 1),
    ("C12", ADMIN + "x.rs", "fn f(args: &Value) { if let Value::Map(m) = &args { go(m) } }", 1),
    ("C12", ADMIN + "x.rs", 'fn f(args: &Value) { let n = &args["name"]; }', 1),
    ("C12", ADMIN + "x.rs", "fn f() -> ParamMeta { ParamMeta::of(TypeCode::String) }", 2),
    ("C12", ADMIN + "x.rs", 'fn f() -> ActionMeta { ActionMeta::new().param("n", p()) }', 2),
    # the second audit of #136: the ways around the second C12, which trusted three names
    # (`invoke`, `decode`, `Value`). Each sample must count; the number is how many places.
    (
        "C12",
        ADMIN + "x.rs",
        'fn f(args: Value) { let invoke = |v: Value| { let m = v.as_map(); let k = "name".to_owned(); '
        "m.and_then(|m| m.get(&k)).and_then(|x| x.as_str()).map(str::to_owned) }; let n = invoke(args); }",
        2,
    ),
    (
        "C12",
        ADMIN + "x.rs",
        "trait Take { fn invoke(self, k: &str) -> Option<String>; }\n"
        "impl Take for Value { fn invoke(self, k: &str) -> Option<String> { self.as_map()?.get(k)?.as_str().map(str::to_owned) } }\n"
        "fn f(args: Value) { let k = key(); let n = Take::invoke(args, k); }",
        2,
    ),
    (
        "C12",
        ADMIN + "x.rs",
        "fn invoke<'a>(v: &'a Value, k: &str) -> Option<&'a str> { v.as_map()?.get(k)?.as_str() }\n"
        "fn f(args: &Value) { let n = invoke(args, NAME_KEY); }",
        2,
    ),
    (
        "C12",
        ADMIN + "x.rs",
        "fn invoke(v: impl Into<Value>, k: &str) -> Option<String> { let v: Value = v.into(); v.as_map()?.get(k)?.as_str().map(str::to_owned) }\n"
        "fn f(args: Value) { let n = invoke(args, key()); }",
        2,
    ),
    (
        "C12",
        ADMIN + "x.rs",
        "fn invoke(v: wyrm_core::value::Value, k: &str) -> Option<String> { v.as_map()?.get(k)?.as_str().map(str::to_owned) }\n"
        "fn f(args: Value) { let n = invoke(args, key()); }",
        2,
    ),
    (
        "C12",
        ADMIN + "x.rs",
        "type V = Value;\nfn invoke(v: V, k: &str) -> Option<String> { v.as_map()?.get(k)?.as_str().map(str::to_owned) }\n"
        "fn f(args: Value) { let n = invoke(args, key()); }",
        2,
    ),
    (
        "C12",
        ADMIN + "x.rs",
        "struct Raw(String);\nimpl Raw { fn decode<'a>(v: &'a Value) -> Option<Self> { Some(Raw(v.as_map()?.get(key())?.as_str()?.to_owned())) } }\n"
        "fn f(args: &Value) { let n = Raw::decode(args); }",
        2,
    ),
    (
        "C12",
        ADMIN + "x.rs",
        "struct Raw(String);\nimpl Raw { fn decode(v: wyrm_core::value::Value) -> Option<Self> { Some(Raw(v.as_map()?.get(key())?.as_str()?.to_owned())) } }\n"
        "fn f(args: Value) { let n = Raw::decode(args); }",
        2,
    ),
    (
        "C12",
        ADMIN + "x.rs",
        "struct Raw(String);\nimpl Raw { fn decode<T: Into<Value>>(v: T) -> Option<Self> { let v = v.into(); Some(Raw(v.as_map()?.get(key())?.as_str()?.to_owned())) } }\n"
        "fn f(args: Value) { let n = Raw::decode(args); }",
        2,
    ),
    ("C12", ADMIN + "x.rs", "fn f(args: &Value) { let a = A::decode(args.clone())?; let b = B::decode(args.clone())?; }", 2),
    ("C12", ADMIN + "x.rs", "fn f(args: Value) { let n = wyrm_state::Peek::decode(args); }", 1),
    ("C12", ADMIN + "x.rs", "fn f(args: Value) { let args: BTreeMap<String, Value> = todo(); }", 1),
    ("C12", ADMIN + "x.rs", "fn f(Value::Map(m): Value) {}", 1),
    ("C12", ADMIN + "x.rs", "async fn on_invoke(&mut self, path: &str, input: Arc<Value>) { read(input) }", 1),
    ("C12", ADMIN + "x.rs", "async fn on_invoke(&mut self, path: &str, input: Option<Value>) { read(input) }", 1),
    ("C12", ADMIN + "x.rs", "fn f() -> ActionMeta { let mut a: ActionMeta = Default::default(); a.display = Some(x()); a }", 1),
    ("C12", ADMIN + "x.rs", "fn f() -> ActionMeta { <ActionMeta as Default>::default() }", 1),
    ("C12", ADMIN + "x.rs", "fn f(args: Value) { let m: BTreeMap<String, Value> = BTreeMap::try_from(invoke(args))?; }", 1),
    ("C12", ADMIN + "x.rs", "impl X { fn go(args: Value) { let a = Self::decode(args); } }", 1),
    ("C12", ADMIN + "x.rs", "#[derive(Args)]\nstruct A {\n    n: u32,\n}\nfn f(args: Value) { let a = other::A2::decode(args); }", 1),
    ("C12", ADMIN + "x.rs", "async fn on_check(&mut self, path: &str) {}", 1),
    # third audit of #136: what is no argument stays out, the local path and rustfmt's comma
    ("C12", ADMIN + "x.rs", "type Answer = wyrm_link_sdk::Result<Option<Value>>;\ntype Rows = Vec<(String, Value)>;", 0),
    ("C12", ADMIN + "x.rs", "type V = wyrm_core::Value;\ntype R<'a> = &'a Value;", 1),
    ("C12", ADMIN + "x.rs", "impl Runner { fn invoke(&self, cmd: &Command) -> io::Result<()> { run(cmd) } }", 0),
    ("C12", ADMIN + "x.rs", "fn f(b: &[u8]) { let decoded = hex::decode(b); let decode = 1; let invoke = start(); }", 0),
    ("C12", ADMIN + "x.rs", "fn f() { let decode = move |v: &[u8]| hex(v); }", 1),
    ("C12", ADMIN + "x.rs", "impl<'a> Take for &'a wyrm_core::Value { fn take(self) {} }", 1),
    (
        "C12",
        ADMIN + "x.rs",
        "#[derive(Args)]\nstruct A {\n    n: u32,\n}\nfn f(args: Value) { let a = A::decode(\n        args,\n    )?; }",
        0,
    ),
    (
        "C12",
        ADMIN + "control/x.rs",
        "#[derive(Args)]\nstruct A {\n    n: u32,\n}\nfn f(args: Value) { let a = x::A::decode(args)?; let b = super::A::decode(args)?; }",
        0,
    ),
    (
        "C12",
        ADMIN + "x.rs",
        "#[derive(Args)]\nstruct Create {\n    n: u32,\n}\nfn f(args: Value) { let a = wyrm_storage::Create::decode(args)?; }",
        1,
    ),
    # C12 holds in wyrm-storage as in wyrm-admin, and nowhere else yet
    ("C12", STORAGE + "lib.rs", 'fn f(args: &Value) { let n = text_arg(args, "name"); }', 2),
    ("C12", STORAGE + "lib.rs", 'fn f() -> ActionMeta { ActionMeta::new().param("n", ParamMeta::of(TypeCode::Bool)) }', 3),
    ("C12", STORAGE + "lib.rs", "async fn on_invoke(&mut self, path: &str, action: &str, args: Value) { self.add(path, &args).await }", 1),
    (
        "C12",
        STORAGE + "lib.rs",
        "#[derive(Args)]\nstruct Delete {\n    recursive: bool,\n}\nasync fn on_invoke(&mut self, path: &str, args: Value) { self.delete(path, Delete::decode(args)?).await }",
        0,
    ),
    ("C12", "crates/wyrm-flow/src/engine.rs", 'fn f(args: &Value) { let n = name_arg(args); }', 0),
    # C12 holds in links/alarm, a portable link: its dispatcher is `actions::invoke`, and the
    # one other `invoke` is its host's outbound call (a `request` in, a `ReqId` out)
    ("C12", ALARM + "lib.rs", 'fn f(args: &Value) { let n = get_str(args, "name"); }', 2),
    ("C12", ALARM + "lib.rs", "fn on_invoke(&mut self, host: &mut dyn Host, path: &str, action: &str, args: Value, who: &Who) { actions::invoke(self, host, path, action, args, who) }", 0),
    ("C12", ALARM + "lib.rs", "fn on_invoke(&mut self, host: &mut dyn Host, path: &str, action: &str, args: Value, who: &Who) { self.invoke(host, path, action, args, who) }", 1),
    (
        "C12",
        ALARM + "limits.rs",
        "impl Host for Counted<'_> { fn invoke(&mut self, key: &str, action: &str, request: Value) -> Result<ReqId, AppError> { self.host.invoke(key, action, request) } }",
        0,
    ),
    # not the outbound call: it answers a value, it names the call `args`, it takes a second value
    ("C12", ALARM + "limits.rs", "fn invoke(&mut self, key: &str, action: &str, request: Value) -> Result<Value, AppError> { self.go(key, action, request) }", 1),
    ("C12", ALARM + "limits.rs", "fn invoke(&mut self, key: &str, action: &str, args: Value) -> Result<ReqId, AppError> { self.host.invoke(key, action, args) }", 1),
    ("C12", ALARM + "limits.rs", "fn invoke(&mut self, request: Value, more: Value) -> Result<ReqId, AppError> { self.go(request, more) }", 1),
    ("C12", ALARM + "limits.rs", "fn on_invoke(&mut self, path: &str, action: &str, request: Value) -> Result<ReqId, AppError> { self.go(request) }", 1),
    # the readers of a stored map there are no argument readers by name, and C4 counts them
    ("C12", ALARM + "model.rs", 'fn f(m: &Map) -> Option<String> { stored_str(m, "name").ok()? }', 0),
    ("C4", ALARM + "model.rs", 'fn f(m: &Map) -> Option<String> { stored_str(m, "name").ok()? }', 1),
    ("C4", ALARM + "model.rs", 'fn f(m: &Map) -> Option<u64> { stored_u64(m, "n").ok()? }', 1),
    ("C4", ALARM + "model.rs", 'fn f(m: &Map) -> R<u64> { Ok(stored_seconds(m, "to_alarm_s", 60)?.unwrap_or(0)) }', 1),
    ("C4", ALARM + "model.rs", 'fn f(m: &Map) -> R<T> { Ok(AlarmType::stored(m, "type")?.unwrap_or(T::Alert)) }', 1),
    # a reader by a name that comes from a reader (counted there), not by a literal
    ("C4", ALARM + "model.rs", 'fn f(m: &Map, p: &Map) -> R<A> { Algorithm::stored(&stored_req(m, "algorithm")?, p) }', 1),
    # rule 7, stored and replicated records in a crate of C12: one reader per shape over
    # `wyrm_core::decode::Record` is the declared form (no name read by hand, no argument
    # reader); a reader named `decode` with a `Value` stays C12's, a read by hand stays C4's
    (
        "C4",
        ADMIN + "control/replication.rs",
        "fn parse_part(v: Value) -> Result<Part, DecodeError> {\n"
        '    let mut r = Record::new(v)?;\n'
        '    Ok(Part { size: r.req("size")?, exec: r.or("exec", false)?, sha256: r.opt("sha256")? })\n'
        "}",
        0,
    ),
    (
        "C12",
        ADMIN + "control/replication.rs",
        "fn parse_part(v: Value) -> Result<Part, DecodeError> {\n"
        '    let mut r = Record::new(v)?;\n'
        '    Ok(Part { size: r.req("size")?, exec: r.or("exec", false)?, sha256: r.opt("sha256")? })\n'
        "}",
        0,
    ),
    ("C4", ALARM + "model.rs", 'fn read(v: Value) -> Result<S, DecodeError> { let mut m = Fields::new(v)?; Ok(S { n: m.items("classes")? }) }', 0),
    ("C12", ADMIN + "control/replication.rs", "fn decode(v: Value) -> Option<Part> { read(v) }", 1),
    ("C4", ADMIN + "control/replication.rs", 'fn parse_part(v: Value) -> Option<u64> { match v { Value::Map(m) => match m.get("size") { Some(Value::UInt(n)) => Some(*n), _ => None }, _ => None } }', 2),
    # a JSON document (rule 5: user files, the router ACL) is a `#[derive(Deserialize)]` struct
    ("C4", ADMIN + "control/declare.rs", 'fn f(acl: &serde_json::Value) -> Vec<&str> { acl["rules"].as_array() }', 1),
    ("C4", ADMIN + "control/declare.rs", "fn f(acl: &serde_json::Value) -> Option<AclShown> { AclShown::deserialize(acl).ok() }", 0),
    # C4 has no `.as_map()` / `?.as_str()` form: `Value` has neither method (only `as_f64`),
    # so such code does not compile; a key that is a variable is not counted (it would count
    # every map of the workspace)
    ("C4", "links/x/src/lib.rs", "fn f(m: &HashMap<String, u8>, k: &str) -> Option<u8> { m.get(k).copied() }", 0),
    # third audit of #136: C10 reads the last word of a name and the wire name, and the
    # exact secret types
    ("C10", "x.rs", "#[derive(Args)]\npub(super) struct A {\n    pub new_password: String,\n}\n", 1),
    ("C10", "x.rs", "#[derive(Args)]\npub(super) struct A {\n    pub api_key: String,\n}\n", 1),
    ("C10", "x.rs", "#[derive(Args)]\npub(super) struct A {\n    pub access_token: Option<String>,\n}\n", 1),
    ("C10", "x.rs", '#[derive(Args)]\npub(super) struct A {\n    #[param(name = "password")]\n    pub pw: String,\n}\n', 1),
    ("C10", "x.rs", "#[derive(Args)]\npub(super) struct A {\n    pub token: SecretName,\n}\n", 1),
    ("C10", "x.rs", "#[derive(Args)]\npub(super) struct A {\n    #[param(secret)]\n    pub pin: Option<SecretName>,\n}\n", 1),
    ("C10", "x.rs", "#[derive(Args)]\npub(super) struct A {\n    #[param(secret, trim, nonempty)]\n    pub passphrase: Option<SecretLine>,\n}\n", 1),
    ("C10", "x.rs", "#[derive(Args)]\npub(super) struct A {\n    #[param(secret, trim)]\n    pub api_key: SecretLine,\n}\n", 1),
    ("C10", "x.rs", "type NotSecretButNamed = String;\n#[derive(Args)]\npub(super) struct A {\n    pub password: NotSecretButNamed,\n}\n", 1),
    (
        "C10",
        "x.rs",
        "#[derive(Args)]\npub(super) struct A {\n    pub export_secrets: bool,\n    pub replace_keys: bool,\n"
        "    pub key_sha256: Option<String>,\n    pub secret_name: String,\n    pub params: BTreeMap<String, Value>,\n"
        "    pub access_token: Option<wyrm_link_sdk::Secret>,\n    pub value: SecretBytes,\n}\n",
        0,
    ),
    (
        "C10",
        "x.rs",
        '#[derive(Args)]\npub(super) struct A {\n    #[param(name = "key", trim)]\n'
        "    // rust-rules: allow(C10) a SHA-256 people compare, no secret\n    pub key_sha256: Option<String>,\n}\n",
        0,
    ),
    # A6: every field of the one secret that is trimmed
    ("A6", "x.rs", "struct A {\n    token: Option<SecretLine>,\n    other: wyrm_core::secret::SecretLine,\n}", 2),
    ("A6", "x.rs", "pub use wyrm_core::secret::{Secret, SecretBytes, SecretLine};\nfn f(t: &Secret) {}", 0),
    ("A6", "crates/wyrm-core/src/secret.rs", "pub struct SecretLine(pub Secret);\nfn f(v: SecretLine) {}", 0),
    # C10: an argument named as a secret is kept in a secret type, attribute or not
    ("C10", "x.rs", "#[derive(Debug, Args)]\nstruct A {\n    pub token: Option<String>,\n    name: String,\n}", 1),
    ("C10", "x.rs", "#[derive(\n    wyrm_link_sdk::Args,\n)]\npub(super) struct A {\n    key: Vec<u8>,\n    password: String,\n}", 2),
    (
        "C10",
        "x.rs",
        "#[derive(Args)]\nstruct A {\n    token: Option<SecretLine>,\n    passphrase: Option<Secret>,\n"
        "    key: SecretBytes,\n    key_sha256: Option<String>,\n    secret_name: String,\n}\nstruct B {\n    token: String,\n}",
        0,
    ),
    # the audit of #136: every way around the first C12 (it counted names, not uses)
    (
        "C12",
        ADMIN + "x.rs",
        "fn text<'a>(m: &'a Value, k: &str) -> Option<&'a str> { m.as_map()?.get(k)?.as_str() }\n"
        'fn f(args: &Value) { let n = text(&args, "name"); }',
        1,
    ),
    ("C12", ADMIN + "x.rs", 'fn f(args: &Value) { let n = decode::text(&args, "name"); let b = decode::flag(&args, "force"); }', 2),
    ("C12", ADMIN + "x.rs", 'fn f(args: &Value) { let n = args.text("name"); }', 1),
    ("C12", ADMIN + "x.rs", 'fn f(args: &Value) { let a = args; if let Value::Map(m) = a { let n = m.get("name"); } }', 1),
    ("C12", ADMIN + "x.rs", "fn f(args: &Value) { let a = args; let m = a.as_map().unwrap_or(&EMPTY); let n = m.get(NAME); }", 1),
    (
        "C12",
        ADMIN + "x.rs",
        "macro_rules! take { ($m:expr, $k:literal) => { $m.as_map().and_then(|m| m.get($k)) } }\n"
        'fn f(args: &Value) { let n = take!(args, "name"); }',
        1,
    ),
    ("C12", ADMIN + "x.rs", "fn f(args: &Value) { let raw: Raw = wyrm_core::codec::from_slice(&wyrm_core::codec::to_vec(args)?)?; }", 1),
    ("C12", ADMIN + "x.rs", "fn f(args: Value) { helper(args) }", 1),
    ("C12", ADMIN + "x.rs", "fn f(args: Value) { my::decode(args) }", 1),
    ("C12", ADMIN + "x.rs", "fn f(args: Value) { X::decode(strip(args)) }", 1),
    ("C12", ADMIN + "x.rs", "fn f(args: Value) { history::invoke(ctl, peek(&args), sub) }", 1),
    ("C12", ADMIN + "x.rs", 'async fn on_invoke(&mut self, path: &str, input: Value, who: &Caller) { read(input) }', 1),
    ("C12", ADMIN + "x.rs", 'pub(crate) async fn invoke(ctl: &Control, rest: &[&str], a: &Value) { read(a) }', 1),
    ("C12", ADMIN + "x.rs", 'fn f() -> ActionMeta { let mut a = X::action(); a.params.entry("extra".to_owned()).or_default().ty = Some(TypeCode::String); a }', 1),
    ("C12", ADMIN + "x.rs", 'fn f() -> ActionMeta { let mut a = X::action(); a.params.insert("extra".to_owned(), Default::default()); a }', 1),
    ("C12", ADMIN + "x.rs", 'fn f() -> ActionMeta { let mut a = X::action(); a.params.retain(|k, _| k != "secret"); a }', 1),
    ("C12", ADMIN + "x.rs", "fn f() -> ActionMeta { let mut a = X::action(); for p in a.params.values_mut() { p.ty = Some(TypeCode::Dynamic); } a }", 1),
    ("C12", ADMIN + "x.rs", "fn f() -> ActionMeta { let mut a = X::action(); let m = &mut a.params; m.clear(); a }", 1),
    ("C12", ADMIN + "x.rs", "fn f() -> ActionMeta { let mut a = X::action(); a.params = other(); a }", 1),
    ("C12", ADMIN + "x.rs", "fn f() -> ActionMeta { ActionMeta::new().display(\"X\") }", 1),
    ("C12", ADMIN + "x.rs", "fn f() -> ActionMeta { ActionMeta { params: p(), ..Default::default() } }", 1),
    ("C12", ADMIN + "x.rs", "impl Args for X { fn params() -> Vec<P> { vec![] } }", 1),
    ("C12", ADMIN + "x.rs", "impl X { fn decode(v: Value) -> Self { hand(v) } }", 1),
    # a codec of another form is no decoder of arguments
    ("C12", ADMIN + "x.rs", "fn decode(b: &[u8]) -> Result<Db, Error> { parse(b) }", 0),
    # a `decode.rs` in the admin is no decoder module: its reads count (C4)
    (
        "C4",
        ADMIN + "control/decode.rs",
        "pub fn text<'a>(m: &'a Value, k: &str) -> Option<&'a str> { match m { Value::Map(m) => match m.get(k) { Some(Value::Str(s)) => Some(s), _ => None }, _ => None } }",
        1,
    ),
    ("C4", "links/x/src/decode.rs", "pub fn text(m: &Value) -> Option<&str> { match m { Some(Value::Str(s)) => Some(s), _ => None } }", 0),
    # what stays: the parameter, the struct's decoder, a whole hand-over to a dispatcher,
    # a link's own `params`, a process's `args` field, a request built under another name
    (
        "C12",
        ADMIN + "x.rs",
        "async fn on_invoke(&mut self, path: &str, action: &str, args: Value, who: &Caller) {\n"
        "    match action {\n"
        '        "a" => self.a(A::decode(args)?).await,\n'
        '        "b" => { <()>::decode(args)?; self.b().await }\n'
        "        _ => crate::history::invoke(&self.ctl, &self.ctx, rest, action, args, &sub).await,\n"
        "    }\n}\n"
        "async fn on_check(&mut self, args: Value) { let a = A::decode(args)?; }\n"
        "#[derive(Debug, wyrm_link_sdk::Args)]\nstruct A {\n    n: u32,\n}\n"
        "pub(super) async fn invoke(ctl: &Control, args: Value) { sinks::invoke(ctl, args).await }\n"
        "fn g(d: &LinkDef, p: &PackageDef) { let v = decode_params(&d.params); let argv = p.args.clone(); "
        "let spec = ProcSpec { exe, args: argv }; cmd.args(argv); if d.params != other { } }\n"
        "fn h(a: UpdateParams) -> Value { Value::Map(a.params) }",
        0,
    ),
    # the typed way, a dispatcher that hands the map on, and a call built for another link
    (
        "C12",
        ADMIN + "x.rs",
        "#[derive(Args)]\nstruct A {\n    #[param(display = \"N\", min = 1)]\n    n: u32,\n}\n"
        "fn f(args: &Value) -> Result<A, ArgError> { A::decode(args) }\n"
        "fn g(args: &Value) { sinks::invoke(args); let mut request = BTreeMap::new(); request.insert(k, v); }\n"
        "fn h() -> ActionMeta { A::action().shown(\"n\", |p| p.placeholder(\"1\")) }",
        0,
    ),
    ("C12", "links/x/src/lib.rs", 'fn f(args: &Value) { let n = arg_str(args, "name"); }', 0),
    ("C12", ADMIN + "x.rs", '#[cfg(test)]\nmod tests { fn f(args: &Value) { arg_str(args, "n"); } }', 0),
    # C10: a secret argument is a secret type too
    ("C10", "x.rs", "#[derive(Args)]\nstruct A {\n    #[param(secret, nonempty)]\n    passphrase: Option<String>,\n}", 1),
    ("C10", "x.rs", "#[derive(Args)]\nstruct A {\n    #[param(secret, nonempty)]\n    passphrase: Option<Secret>,\n}", 0),
    ("C11", "x.rs", 'fn f(u: &str) { let (s, r) = u.split_once("://").unwrap(); }', 1),
    ("C11", "x.rs", 'fn f(u: &str) -> bool { u.strip_prefix("https://").is_some() }', 1),
    ("C11", "x.rs", 'fn f(u: &str) -> bool { u.starts_with("http") }', 1),
    ("C11", "x.rs", 'fn f(u: &str) -> Option<usize> { u.find("://") }', 1),
    ("C11", "x.rs", 'fn f(u: &str) -> String { format!("https://{u}") }', 0),
    ("C11", "x.rs", 'fn f(u: &str) { let mut p = u.splitn(2, "://"); }', 1),
    ("C11", "x.rs", 'fn f(u: &str) { let mut p = u.rsplitn(2, "://"); }', 1),
    ("C11", "x.rs", 'fn f(u: &str) { let p = u.split_terminator("://"); }', 1),
    ("C11", "x.rs", 'fn f(u: &str) { let p = u.match_indices("://"); }', 1),
    ("C11", "x.rs", 'fn f(u: &str) -> &str { u.trim_start_matches("https://") }', 1),
    ("C11", "x.rs", 'fn f(u: &str) -> &str { u.trim_start_matches("http") }', 1),
    ("C11", "x.rs", 'fn f(u: &str) -> String { u.replace("https://", "") }', 1),
    ("C11", "x.rs", 'fn f(u: &str) -> String { u.replacen("http://", "", 1) }', 1),
    ("C11", "x.rs", 'fn f(u: &str) { let p = u.splitn(2, \':\'); let q = u.split_terminator("/"); }', 0),
    ("C11", "x.rs", 'fn f(u: &str) -> String { u.replace("a", "b").trim_start_matches(\'/\').into() }', 0),
    ("C11", "crates/wyrm-core/src/weburl.rs", 'fn f(u: &str) { u.split_once("://"); }', 0),
    ("C11", "x.rs", '#[cfg(test)]\nmod tests { fn f(u: &str) { u.split_once("://"); } }', 0),
    # C3: a text field the code fills from an enum's `name()`, with no doc that lists it
    (
        "C3",
        "x.rs",
        "pub struct Info {\n    pub id: String,\n    pub mode: String,\n}\n"
        "fn f(d: &D) -> Info { Info { id: d.id.clone(), mode: d.mode.name().to_owned() } }",
        1,
    ),
    (
        "C3",
        "x.rs",
        "struct Info {\n    mode: String,\n}\nimpl Info { fn new(m: Mode) -> Self { Self { mode: m.name().into() } } }",
        1,
    ),
    (
        "C3",
        "x.rs",
        "struct Info {\n    mode: String,\n}\nfn f(i: &mut Info, m: Mode) { i.mode = String::from(m.name()); }",
        1,
    ),
    (
        "C3",
        "x.rs",
        "pub enum Event {\n    Denied {\n        user: String,\n        op: String,\n    },\n    Other(u8),\n}\n"
        "fn f(o: Op) -> Event { Event::Denied { user: String::new(), op: o.name().to_owned() } }",
        1,
    ),
    (
        "C3",
        "x.rs",
        "struct Info {\n    mode: Mode,\n    v: Value,\n    id: String,\n}\n"
        "fn f(m: Mode) -> Info { Info { mode: m, v: Value::Str(m.name().into()) } }",
        0,
    ),
    # A3: each scratch removal whose error is only logged
    (
        "A3",
        "x.rs",
        "fn f(p: &Path) {\n    wyrm_core::files::discard(p);\n    files::discard_dir(p);\n"
        "    wyrm_core::files::discard_empty_dir(p);\n}",
        3,
    ),
    ("A3", "crates/wyrm-core/src/files.rs", "pub fn discard(p: &Path) { log(p) }", 0),
    ("A3", "x.rs", "fn discard(p: &Path) {}\n// files::discard(p)", 0),
    ("A3", "x.rs", "fn f(r: io::Result<()>, p: &Path) { r.inspect_err(|_| ()); ps.iter().for_each(|p| ()); xs.for_each(wyrm_core::files::discard); }", 1),
    ("A3", "x.rs", "use wyrm_core::files::{discard_dir as rm, gone_ok};\nfn f(p: &Path) { rm(p); }", 1),
    # C3/A4: a field whose doc lists values is counted; one `C3_OPEN` names moves to A4
    ("C3", "x.rs", "pub struct R {\n    /// `a`, `b` or `c`.\n    pub kind: String,\n}", 1),
    ("A4", "x.rs", "pub struct R {\n    /// `a`, `b` or `c`.\n    pub kind: String,\n}", 0),
    (
        "C3",
        "crates/wyrm-history/src/engine.rs",
        "pub struct WatchCfg {\n    /// `w1`, `w2`, …\n    pub id: String,\n    /// `a`, `b` or `c`.\n    pub kind: String,\n}",
        1,
    ),
    (
        "A4",
        "crates/wyrm-history/src/engine.rs",
        "pub struct WatchCfg {\n    /// `w1`, `w2`, …\n    pub id: String,\n    /// `a`, `b` or `c`.\n    pub kind: String,\n}",
        1,
    ),
    # a field of the same name in another struct of the file is another item: it stays in C3
    ("C3", "crates/wyrm-history/src/engine.rs", "pub struct WatchCfg {\n    /// `w1`, `w2`, …\n    pub id: String,\n}\npub struct Other {\n    /// `a`, `b` or `c`.\n    pub id: String,\n}", 1),
    ("A4", "crates/wyrm-history/src/engine.rs", "pub struct WatchCfg {\n    /// `w1`, `w2`, …\n    pub id: String,\n}\npub struct Other {\n    /// `a`, `b` or `c`.\n    pub id: String,\n}", 1),
    # an entry takes one hit: a second item of the same key stays in C3
    ("C3", "crates/wyrm-packages/src/fetch.rs", "/// `location`: `a`, `b` or `c`.\nfn redirect(location: &str) {}\n/// `location`: `a`, `b` or `c`.\nfn redirect(location: &str, n: u8) {}", 1),
    ("A4", "crates/wyrm-packages/src/fetch.rs", "/// `location`: `a`, `b` or `c`.\nfn redirect(location: &str) {}\n/// `location`: `a`, `b` or `c`.\nfn redirect(location: &str, n: u8) {}", 1),
    # "one of" and "either" count with a value after them, not as prose
    ("C3", "x.rs", "pub struct R {\n    /// One of `a`, `b`.\n    pub kind: String,\n    /// Either `a` or `b`.\n    pub mode: String,\n}", 2),
    ("C3", "x.rs", "pub struct R {\n    /// One of this site's sections, in either case.\n    pub key: String,\n}", 0),
    ("C3", "x.rs", "/// Whether `key` is hex, in either case; every one of `names` is kept.\nfn f(key: &str, names: &str) {}", 0),
    ("C3", "x.rs", "/// `mode`: `hold`, `clear` or `keep`.\nfn f(mode: &str) {}", 1),
    ("C3", "x.rs", "/// Reads `key`. The rows have `time`, `value` and `quality`.\nfn f(key: &str) {}", 0),
    # the same item name in a file the list does not name stays in C3
    ("C3", "crates/wyrm-history/src/store.rs", "pub struct W {\n    /// `w1`, `w2`, …\n    pub id: String,\n}", 1),
    # C9: a helper by its name, as a free function or a closure
    ("C9", "x.rs", "fn now_us() -> u64 { 0 }\nfn hex_of(b: &[u8]) -> String { String::new() }", 2),
    ("C9", "x.rs", "pub(crate) fn token_sha256(t: &str) -> String { String::new() }\nfn unix_secs() -> i64 { 0 }", 2),
    ("C9", "x.rs", "fn f() { let now = || 0u64; let hex = move |b: u8| b; }", 2),
    ("C9", "x.rs", "impl Instant { fn now() -> Self { Self(0) } }\nfn now() -> u64 { 0 }", 1),
    ("C9", "x.rs", "pub fn digest_hex(d: &[u8; 32]) -> String { String::new() }\nfn timestamp() -> u64 { 0 }", 2),
    ("C9", "x.rs", "impl Host for H { fn now_us(&self) -> u64 { 0 } }\ntrait T { fn now_us(&mut self) -> u64; }", 0),
    ("C9", "x.rs", "impl A { pub fn sha256(&self) -> &str { &self.sha } fn now(self) -> u64 { 0 } }", 0),
    ("C9", "x.rs", "fn first_tick_now(&self) -> bool { true }\nfn backup_now() {}\nfn now_every() {}\nfn now_interval_ok() {}", 0),
    ("C9", "crates/wyrm-core/src/clock.rs", "pub fn now_us() -> u64 { 0 }", 0),
    # C13: the body of a clock or hex helper, under any name
    ("C13", "x.rs", "fn t() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }", 2),
    ("C13", "x.rs", "fn t() -> u64 { std::time::SystemTime :: now ().elapsed().map_or(0, |d| d.as_secs()) }", 1),
    ("C13", "x.rs", "use std::time::{SystemTime, UNIX_EPOCH};\npub use std::time::UNIX_EPOCH;", 0),
    ("C13", "x.rs", 'fn h(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }', 1),
    ("C13", "x.rs", 'fn p(b: u8, o: &mut String) { o.push_str(&format!("%{b:02X}")); write!(o, "{:02x}", b); }', 2),
    ("C13", "x.rs", 'fn f(n: u32) -> String { format!("{n:04x} {n:08X} {n:2} {n:02}") }', 0),
    ("C13", "x.rs", "fn t() -> u64 { wyrm_core::clock::now_s() } // SystemTime::now() and {b:02x}", 0),
    ("C13", "x.rs", '#[cfg(test)]\nmod tests { fn t() { let _ = SystemTime::now(); let _ = format!("{:02x}", 1); } }', 0),
    ("C13", "x.rs", "fn d(b: &[u8]) -> String { hex::encode(Sha256::digest(b)) }", 1),
    ("C13", "x.rs", "fn d(b: &[u8]) -> Vec<u8> { sha2::Sha256::digest(b).to_vec() }", 1),
    ("C13", "x.rs", "fn d(b: &[u8]) -> [u8; 32] { let mut h = Sha256::new(); h.update(b); h.finalize().into() }", 1),
    ("C13", "x.rs", "fn d(b: &[u8]) -> String { hex::encode(<sha2::Sha256 as sha2::Digest>::digest(b)) }", 1),
    ("C13", "x.rs", "fn d(b: &[u8]) -> [u8; 32] { wyrm_core::hex::sha256(b) }\ntype M = hmac::Hmac<Sha256>;", 0),
    ("C13", "x.rs", "fn k<D: Digest>(p: &[u8]) -> Vec<u8> { localize::<Sha256>(p); D::digest(p).to_vec() }", 0),
    # C15: a list of outcomes of its own in a driver
    ("C15", "links/x/src/client.rs", "struct S { outcomes: Vec<Outcome>, more: VecDeque<driver::Outcome> }", 2),
    ("C15", "links/x/src/client.rs", "struct S { outcomes: Outcomes }\nfn f() -> Vec<WireOutcome> { vec![] }", 0),
    ("C15", "crates/wyrm-link-portable/src/runtime.rs", "struct S { all: Vec<Outcome> }", 0),
    # C14: an error made `None` and then another error drops its cause
    ("C14", "x.rs", "fn f(v: &Value) -> R<u64> { v.to_int().ok().ok_or_else(|| bad(\"id\")) }", 1),
    ("C14", "x.rs", "fn f(n: u64) -> R<u8> { Ok(u8::try_from(n).ok().ok_or(E::Full)?) }", 1),
    ("C14", "x.rs", "fn f(v: &Value) -> R<Option<u64>> { v.to_int()\n    .ok()\n    .map(Some)\n    .ok_or_else(bad) }", 1),
    ("C14", "x.rs", "fn f(v: &Value) -> R<u64> { v.to_int().map_err(|e| bad(e)) }", 0),
    ("C14", "x.rs", "fn f(i: u64) -> R<&str> { usize::try_from(i).ok().and_then(|i| N.get(i).copied()).ok_or_else(bad) }", 0),
    ("C13", "crates/wyrm-core/src/mac.rs", "fn k(b: &[u8]) { Sha256::digest(b); }", 0),
    ("C13", "x.rs", "fn u(a: u8, b: u8) -> Option<u32> { Some(char::from(a).to_digit(16)? * 16 + (b as char).to_digit(16)?) }", 2),
    ("C13", "x.rs", "fn u(s: &str) -> Option<u8> { u8::from_str_radix(&s[0..2], 16).ok() }", 1),
    ("C13", "x.rs", "fn u(s: &str) -> Option<u32> { u32::from_str_radix(s, 16).ok()?; c.to_digit(10); u8::from_str_radix(s, 10).ok() }", 0),
    ("C13", "crates/wyrm-core/src/clock.rs", "pub fn now() -> SystemTime { SystemTime::now() }", 0),
    ("C13", "crates/wyrm-core/src/time.rs", "pub fn now() -> SystemTime { SystemTime::now() }", 1),
    # A5: a library that draws randomness itself
    ("A5", "x.rs", "fn k() -> R { let key = KeyPair::generate()?; p.signed_by(&key, &ca)?; p.self_signed(&key) }", 1),
    ("A5", "x.rs", "fn k() -> R { rcgen::KeyPair::generate_for(&ALG)?; rcgen::generate_simple_self_signed(names) }", 2),
    ("A5", "x.rs", "use rcgen::{CertificateParams, KeyPair, Issuer};\nstruct P { i: Issuer<'static, KeyPair> }", 1),
    ("A5", "x.rs", "fn k() -> R { let k = KeyPair::from_pem(pem)?; KeyPair::try_from(der) }", 2),
    ("A5", "x.rs", "fn k() -> R { p.serialize_request(&key)?; X509::cert_and_pkey(&data) }", 1),
    # the broker's own key type and ring's are not rcgen's
    ("A5", "x.rs", "fn k() -> R { let k = EcKey::generate()?; p.signed_by(&k, &ca)?; EcdsaKeyPair::generate_pkcs8(&ALG, &rng); ring::signature::KeyPair::public_key(&p) }", 0),
    ("A5", "x.rs", "fn k() { let h = RandomState::new(); let u = Uuid::new_v4(); let r = rand::random(); }", 3),
    ("A5", "x.rs", "struct S { seed: std::collections::hash_map::RandomState }\nfn n() -> S { S { seed: Default::default() } }", 1),
    ("A5", "x.rs", "fn k() -> u64 { std::hash::RandomState::default().hash_one(1) }", 1),
    ("A5", "x.rs", "static KEYS: LazyLock<RandomState> = LazyLock::new(Default::default);", 1),
    ("A5", "x.rs", "use std::hash::RandomState;", 1),
    ("A5", "x.rs", "fn k() { let m: HashMap<String, u8> = HashMap::new(); let r = MyRandomStateful; }", 0),
    ("A5", "x.rs", "fn k() { let k = SigningKey::generate(&mut r); let mut g = thread_rng(); fastrand::u8(..); }", 3),
    ("A5", "x.rs", "fn k() -> R { EcKey::from_pem(pem)?; wyrm_core::rand::bytes::<8>()?; SigningKey::from_bytes(&b) }", 0),
    ("A5", "x.rs", "#[cfg(test)]\nmod tests { fn k() { KeyPair::generate().unwrap(); } }", 0),
    ("C6", "x.rs", 'const NAMES: [&str; 2] = ["a", "b"];', 2),
    ("C6", "x.rs", "trait T { const NAMES: &'static [&'static str]; }", 0),
    ("C6", "x.rs", "trait T { const PAIRS: &'static [(&'static str, &'static str)]; }", 0),
    (
        "C6",
        "crates/wyrm-core/src/named.rs",
        'macro_rules! name_enum { () => { const NAMES: &[&str] = &[]; } }\nconst L: [&str; 2] = ["a", "b"];',
        2,
    ),
]


def self_test() -> list[str]:
    bad = []
    for rule, path, text, want in PROBES:
        fn = next(f for n, f in PATTERNS.items() if n.split("-")[0] == rule)
        got = len(fn(Source(path, text)))
        if got != want:
            bad.append(f"{rule} on {text!r}: {got} hits, {want} expected")
    # C12: a struct of wyrm-admin is no decoder in wyrm-storage, nor the other way round
    saved = dict(CRATE_ARGS)
    CRATE_ARGS.clear()
    CRATE_ARGS["crates/wyrm-admin"] = {"Install": {"actions"}}
    CRATE_ARGS["crates/wyrm-storage"] = {"Publish": {"actions"}}
    for path, text, want in [
        (STORAGE + "lib.rs", "fn f(args: Value) { let a = Install::decode(args)?; }", 1),
        (STORAGE + "lib.rs", "fn f(args: Value) { let a = Publish::decode(args)?; }", 0),
        (ADMIN + "control.rs", "fn f(args: Value) { let a = Publish::decode(args)?; }", 1),
        (ADMIN + "control.rs", "fn f(args: Value) { let a = actions::Install::decode(args)?; }", 0),
    ]:
        got = len(c12(Source(path, text)))
        if got != want:
            bad.append(f"C12 on {path}: {text!r}: {got} hits, {want} expected")
    CRATE_ARGS.clear()
    CRATE_ARGS.update(saved)
    return bad


# ---------- measuring ----------


def members() -> list[str]:
    with open(ROOT / "Cargo.toml", "rb") as f:
        return tomllib.load(f)["workspace"]["members"]


def test_module_files(path: Path, text: str) -> set[Path]:
    """Files of the `#[cfg(test)] mod x;` declarations in `path`: test code."""
    out = set()
    stem = path.parent if path.name in ("lib.rs", "main.rs", "mod.rs") else path.with_suffix("")
    for m in re.finditer(r"#\[cfg\(test\)\]\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*;", mask(text)):
        out |= {stem / f"{m.group(1)}.rs", stem / m.group(1) / "mod.rs"}
    return out


def sources():
    files = []
    for m in members():
        base = ROOT / m
        for dirpath, dirnames, names in os.walk(base):
            rel = Path(dirpath).relative_to(base).parts
            # test, bench and example code, and nested crates (fixtures)
            if rel and rel[0] in ("tests", "benches", "examples", "target"):
                dirnames[:] = []
                continue
            files += [Path(dirpath) / n for n in sorted(names) if n.endswith(".rs")]
    texts = {p: p.read_text(encoding="utf-8") for p in files}
    tests = set()
    for p, text in texts.items():
        tests |= test_module_files(p, text)
    for p in files:
        if p not in tests:
            yield p.relative_to(ROOT).as_posix(), texts[p]


def measure_patterns(show: str | None = None) -> dict[str, dict[str, int]]:
    out: dict[str, dict[str, int]] = {r: {} for r in PATTERNS}
    files = list(sources())
    CRATE_TEXT_ERRORS.clear()
    CRATE_NAME_FIELDS.clear()
    CRATE_ARGS.clear()
    for path, text in files:
        CRATE_TEXT_ERRORS.setdefault(crate_of(path), set()).update(text_error_aliases(path, text))
        masked = Source(path, text).masked  # code only, tests left out
        CRATE_NAME_FIELDS.setdefault(crate_of(path), set()).update(name_fields(masked))
        if path.startswith(C12_CRATES):
            known = CRATE_ARGS.setdefault(crate_of(path), {})
            for name, _, _ in args_structs(masked):
                known.setdefault(name, set()).add(stem_of(path))
    for path, text in files:
        s = Source(path, text)
        for name, rule in PATTERNS.items():
            lines = rule(s)
            if lines:
                out[name][path] = len(lines)
            if show and name.split("-")[0] == show:
                for ln in lines:
                    print(f"{path}:{ln}: {s.lines[ln - 1].strip()}")
    return out


def clippy_json() -> list[str]:
    cmd = ["cargo", "clippy", "--workspace", "--lib", "--bins", "--all-features", "--message-format=json", "--"]
    for lint in CLIPPY:
        cmd += ["-W", lint]
    p = subprocess.run(cmd, cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    if p.returncode != 0:
        sys.stderr.write(p.stderr[-4000:])
        sys.exit("rust rules: the clippy run failed")
    return p.stdout.splitlines()


def measure_clippy(lines) -> dict[str, dict[str, int]]:
    out: dict[str, dict[str, int]] = {lint: {} for lint in CLIPPY}
    seen = set()
    for line in lines:
        try:
            msg = json.loads(line)
        except json.JSONDecodeError:
            continue
        if msg.get("reason") != "compiler-message":
            continue
        m = msg["message"]
        code = (m.get("code") or {}).get("code")
        if code not in out:
            continue
        spans = [s for s in m["spans"] if s["is_primary"]]
        if not spans:
            continue
        sp = spans[0]
        # a span in a macro of another crate points there: keep ours only
        f = sp["file_name"]
        if f.startswith("/") or f.startswith(".."):
            continue
        key = (code, f, sp["line_start"], sp["column_start"])
        if key in seen:
            continue
        seen.add(key)
        out[code][f] = out[code].get(f, 0) + 1
    return out


# ---------- D1: who may depend on whom (ADR 0082) ----------

# The core of one feature's links: a dependency of `links/*` only.
FAMILY_CORES = {"wyrm-history-sync", "wyrm-messenger", "wyrm-uplink", "wyrm-filestore"}
# `wyrmd` checks the params of its built-in file stores with the core's `validate`.
FAMILY_ALLOWED = {("crates/wyrmd", "wyrm-filestore")}


def dependency_faults(root: Path) -> list[str]:
    """Every dependency (a build one too, not a dev one) of `crates/*` or `links/*` on a crate of `tools/*`, and
    of `crates/*` on the core of a link family."""
    workspace = tomllib.loads((root / "Cargo.toml").read_text())["workspace"]
    where = {n: d.get("path", "") for n, d in workspace["dependencies"].items() if isinstance(d, dict)}
    faults = []
    for member in workspace["members"]:
        if not member.startswith(("crates/", "links/")):
            continue
        manifest = tomllib.loads((root / member / "Cargo.toml").read_text())
        tables = [manifest, *manifest.get("target", {}).values()]
        kinds = ("dependencies", "build-dependencies")
        for name, dep in ((n, d) for t in tables for k in kinds for n, d in t.get(k, {}).items()):
            path = where.get(name, "")
            if isinstance(dep, dict) and "path" in dep:
                path = os.path.relpath((root / member / dep["path"]).resolve(), root.resolve())
            if path.startswith("tools/"):
                faults.append(f"{member} depends on the tool {path}")
            if (
                name in FAMILY_CORES
                and member.startswith("crates/")
                and (member, name) not in FAMILY_ALLOWED
            ):
                faults.append(f"{member} depends on {name}, the core of one feature's links")
    return faults


# ---------- baseline ----------


def read_baseline() -> dict[str, dict[str, int]]:
    if not BASELINE.exists():
        return {}
    return json.loads(BASELINE.read_text())


def write(counts: dict[str, dict[str, int]]) -> None:
    rules = list(PATTERNS) + CLIPPY
    data = {r: dict(sorted((counts.get(r) or {}).items())) for r in rules}
    BASELINE.write_text(json.dumps(data, indent=2) + "\n")


def main(argv: list[str]) -> int:
    os.chdir(ROOT)
    broken = probe() + self_test()
    if broken:
        sys.stderr.write("rust rules: a pattern no longer counts its probes\n")
        for b in broken:
            sys.stderr.write(f"  {b}\n")
        return 1
    if faults := dependency_faults(ROOT):
        sys.stderr.write("rust rules: D1, a dependency the wrong way (docs/adr/0082)\n")
        for f in faults:
            sys.stderr.write(f"  {f}\n")
        return 1
    if "--show" in argv:
        measure_patterns(argv[argv.index("--show") + 1])
        return 0
    C3_OPEN_SEEN.clear()
    now = measure_patterns()
    stale = sorted(set(C3_OPEN) - C3_OPEN_SEEN)
    if stale:
        sys.stderr.write("rust rules: C3_OPEN names text that C3 no longer counts: take the entry out\n")
        for f, item in stale:
            sys.stderr.write(f"  {f}: {item}\n")
        return 1
    use_clippy = "--no-clippy" not in argv
    if "--clippy-json" in argv:
        now.update(measure_clippy(Path(argv[argv.index("--clippy-json") + 1]).read_text().splitlines()))
    elif use_clippy:
        now.update(measure_clippy(clippy_json()))
    base = read_baseline()
    rules = list(PATTERNS) + (CLIPPY if use_clippy or "--clippy-json" in argv else [])

    if "--init" in argv:
        if not use_clippy:
            now.update({lint: base.get(lint, {}) for lint in CLIPPY})
        write(now)
        print(f"baseline written: {BASELINE.relative_to(ROOT)}")
        return 0

    over, under, lowered = [], [], {}
    for r in rules:
        b, n = base.get(r, {}), now.get(r, {})
        for f in sorted(set(b) | set(n)):
            c, was = n.get(f, 0), b.get(f, 0)
            if c > was:
                over.append(f"{r}  {f}: {c} (baseline {was})")
            elif c < was:
                under.append(f"{r}  {f}: {c} (baseline {was})")
        lowered[r] = {f: min(c, n[f]) for f, c in b.items() if n.get(f, 0) > 0}
    for r in set(list(PATTERNS) + CLIPPY) - set(rules):
        lowered[r] = base.get(r, {})

    if "--lower" in argv:
        if over:
            sys.stderr.write("not lowered: counts above the baseline first\n")
        else:
            write(lowered)
            print(f"baseline lowered: {BASELINE.relative_to(ROOT)}")
            return 0
    if not over and not under:
        totals = ", ".join(f"{r.split('-')[0]} {sum(now.get(r, {}).values())}" for r in rules)
        print(f"rust rules: every count is its baseline ({totals})")
        return 0
    if over:
        sys.stderr.write("rust rules: counts above the baseline (see docs/rust-rules.md)\n")
        for o in over:
            sys.stderr.write(f"  {o}\n")
    if under:
        # a fixed hit must not stay in the baseline, or the next change could spend it again
        sys.stderr.write(
            "rust rules: counts below the baseline: run `python3 tool/check_rust_rules.py --lower`"
            " and commit the baseline\n"
        )
        for u in under:
            sys.stderr.write(f"  {u}\n")
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
