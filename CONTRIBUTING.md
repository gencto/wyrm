# Contributing

Everyone who takes part follows the [Code of Conduct](CODE_OF_CONDUCT.md). Open an issue with one of the forms in `.github/ISSUE_TEMPLATE/` (bug report, feature request, new link) before a large change; a pull request fills in `.github/PULL_REQUEST_TEMPLATE.md`, whose checklist follows the rules below. [SUPPORT.md](SUPPORT.md) says where to ask a question. A security weakness never goes into an issue or a pull request: see [SECURITY.md](SECURITY.md).

- `spec/` is normative. Any change there: update `spec/fixtures/gen.py`, regenerate fixtures, make every SDK's compatibility test pass, add a line to `spec/CHANGELOG.md`.
- Unknown CBOR keys must be ignored by decoders; never remove or renumber a key.
- `cargo fmt`, `cargo clippy -D warnings`, `cargo test` before a PR.
- Architecture decisions go to `docs/adr/` (one file per decision).
- Tests: a Zenoh subscriber that the test does not read at once (it waits for something else first) uses `zenoh::handlers::RingChannel` or a callback, not the default FIFO. A full FIFO (256 samples) blocks the session's receive path, so every other query and subscriber on that session stops too (the `broker_restart_rto` flake, 2026-11-09). Product code follows the same rule; see "Zenoh handlers" below.

## Names people read (ADR 0042)

Keys of nodes, actions and parameters are wire names and never change for style. A person reads `display`:
1. Leave an action's or parameter's `display` out when the key says it: the SDK fills it with `wyrm_core::display::humanize` (`timeout_ms` → `Timeout (ms)`).
2. A `display` you write is in sentence case, short, without a dot at the end; an action starts with a verb, a parameter is a noun; units in brackets; acronyms as `wyrm_core::display::WORDS` writes them (`URL`, `ID`). A new product name goes to `WORDS`, `NAMES` or `PHRASES` there.
3. A node's name for people is `attr.display` (`NodeMeta::display`); on the driver framework users set it with the `display` field of Add and Edit.
4. `cargo test -p wyrmd --test e2e_broker every_action_has_a_name_people_read` must pass; it walks every built-in link. A new link that `wyrmd` does not embed lints its actions in its test host (`wyrm_core::display::lint`).

## Wire enums (code tables)

Every code table in `spec/tables.json` (type, perm, writable, quality, status, …) has exactly one Rust declaration, made with `wyrm_core::wire_enum!`:

```rust
wyrm_core::wire_enum! {
    /// Value quality (spec 03-val, key 1).
    #[derive(Default)]
    pub enum Quality {
        #[default]
        Good = 0 => "good",
        Uncertain = 1 => "uncertain",
        Bad = 2 => "bad",
    }
}
```

Rules:
1. Each variant carries its wire code and its spec name, the same name as in `tables.json`. Do not hand-write `TryFrom<u8>` or a second match table.
2. Use typed values in all logic: `Perm`, `Quality`, `TypeCode`, … Convert to `u8` only at the codec edge, with `.code()` or `u8::from(x)`. Convert back only with `T::try_from(u8)`. No `as u8` outside the macro.
3. An unknown code in a decoder is an error for security-relevant fields (`Perm` in `ptok` and `maxperm`): the message is refused, never widened. Status codes are the exception: unknown values travel as `StatusCode::User`/`Unknown`, and code that needs to act on them uses `StatusGroup`.
4. Ranges with a meaning (status groups, user-defined status range) get a name (`StatusGroup`, `status::USER_RANGE`), never a bare `0x20` at a call site.
5. Adding or changing a code: change `spec/tables.json` first (normative), then the `wire_enum!` declaration. `wire_enums_match_spec_tables` in `crates/wyrm-core/tests/fixtures.rs` fails until both agree; a new table also gets a `check!` line there.

## Zenoh handlers (product code and tests)

The default Zenoh handler is a FIFO of 256 items. When it is full, Zenoh waits for room on the session's receive path, so every other reply and sample of that session stops too (`zenoh/src/api/handlers/fifo.rs`). One slow consumer then freezes the whole session; for the gateway that is every user at once.

Rules:
1. Use the default FIFO (or `FifoChannel`) only for replies or samples that the same task reads at once, with no other await in between: a one-shot `get` read to its end, or the first reply of a `get` whose handler is then dropped.
2. A subscriber, liveliness subscriber or long `get` that is not read at once (it waits for another query first, it forwards with back-pressure, or its consumer is somebody else) uses a callback into a bounded buffer that the code owns, or `zenoh::handlers::RingChannel`. In `wyrm-client` that is `intake::Intake` with a `Feed`.
3. A callback never awaits, blocks or does I/O: one short `std::sync::Mutex` section or a `try_send`.
4. A full buffer follows a policy chosen for its stream kind, written down next to it and in `docs/links.md` ("Streams and a slow consumer"): values (`~val`) are delivered losslessly in order up to `VALUE_BUFFER` and only beyond it keep the newest per key until drained (a consumer that needs every sample must not lose one because it is one sample behind); queues (QoS 2/3) drop the oldest; `~meta` lists discard the buffer and read a fresh snapshot; action results end the stream with `resource_exhausted`. Each loss is counted (`EventStream::dropped`). Every buffer has a bound in items and, where it is keyed, in keys (`MAX_PENDING_KEYS`, `MAX_STREAM_KEYS`); a policy that reads again (a fresh snapshot) is bounded in rounds too (`MAX_RESYNCS`) and then ends the stream with `resource_exhausted`, never loops; filter what the consumer may not see before it is buffered, not after.
5. A buffer lives only as long as its reader: the handler holds it weakly (`Feed` holds a `Weak<Intake>`), and a long `get` gets a `CancellationToken` that is cancelled when the stream ends.
6. A test for a stream that can stall uses two sessions over loopback TCP (`crates/wyrm-client/tests/stall.rs`): in one session a local put calls the subscriber on the publisher's own task, and the stall does not show.
