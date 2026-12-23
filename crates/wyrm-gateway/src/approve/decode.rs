//! The typed readers of an approval (docs/rust-rules.md rule 7): what the client sends
//! (`{steps, plan}`) and the agent link's task record (`~state`), each field taken by name
//! into its type. The rules of the module above decide what the values mean.

use wyrm_core::decode::{item, list, DecodeError, Record};
use wyrm_core::Value;

/// The client's `approve` arguments, before their rules.
pub(super) struct AskArgs {
    /// `None`: absent or `null`; `Err`: not a list of step numbers.
    pub steps: Option<Result<Vec<u64>, DecodeError>>,
    pub plan: Option<String>,
    /// A name other than `steps` and `plan` that holds a value.
    pub unknown: Option<String>,
}

/// `args` as the client sent them; `None` when they are no map.
pub(super) fn ask(args: &Value) -> Option<AskArgs> {
    let mut r = Record::new(args.clone()).ok()?;
    let steps = r
        .any("steps")
        .map(|v| list("args.steps", v, |path, v| item::<u64>(&path, v)));
    // a plan hash of another type is no hash: refused as an absent one
    let plan = r.opt::<String>("plan").ok().flatten();
    // a `null` is not given (spec 05 0.2.38): `approvals: null` is taken as its absence is
    let unknown = r
        .rest()
        .into_iter()
        .find(|(_, v)| *v != Value::Null)
        .map(|(k, _)| k);
    Some(AskArgs {
        steps,
        plan,
        unknown,
    })
}

/// Does `args` hold a value (not `null`) under `name`?
pub(super) fn given(args: &Value, name: &str) -> bool {
    Record::new(args.clone()).is_ok_and(|r| r.has(name))
}

/// The task record (`tasks/<id>/~state`), as far as an approval reads it.
pub(super) struct TaskRecord {
    pub state: String,
    /// Absent on an agent link older than ADR 0049: it knows no step numbers.
    pub plan_hash: String,
    pub replaced_by: Option<String>,
    /// The steps as stored: their hash is made from them as they are.
    pub plan: Vec<Value>,
}

/// `None`: no task record of a link that takes approvals from the gateway.
pub(super) fn task(doc: &Value) -> Result<Option<TaskRecord>, DecodeError> {
    let Ok(mut r) = Record::new(doc.clone()) else {
        return Ok(None);
    };
    let (Some(state), Some(plan_hash), Some(plan)) = (
        r.opt::<String>("state")?,
        r.opt::<String>("plan_hash")?,
        r.any("plan"),
    ) else {
        return Ok(None);
    };
    Ok(Some(TaskRecord {
        state,
        plan_hash,
        replaced_by: r.opt("replaced_by")?,
        plan: list("plan", plan, |_path, v| Ok(v))?,
    }))
}

/// What a step does, in the `wyrm-agent run` format.
pub(super) enum Does {
    /// `{set: <node>, value}`.
    Set { node: String, value: Value },
    /// `{invoke: <node>, action, args}`.
    Invoke {
        node: String,
        action: Option<String>,
        args: Value,
    },
    /// `{deploy: <dataflows>, def, proposal}`.
    Deploy {
        node: String,
        def: Value,
        shown: Option<Shown>,
    },
    /// `wait`, `expect` or `sleep_s`: it sends nothing.
    Nothing,
    /// None of these.
    Other,
}

/// What the `proposal` of a deploy tells the person about its definition.
pub(super) struct Shown {
    pub kind: String,
    pub id: String,
    pub change: String,
    /// The version it was written on.
    pub base: Option<u64>,
    pub blocks: u64,
    /// Each with the name of its level.
    pub targets: Vec<(String, String)>,
    pub sources: Vec<String>,
}

fn shown(mut r: Record) -> Result<Shown, DecodeError> {
    Ok(Shown {
        kind: r.req("kind")?,
        id: r.req("id")?,
        change: r.req("change")?,
        base: r.opt_record("base", |mut b| b.req("version"))?,
        blocks: r.req("blocks")?,
        targets: r.records("targets", |mut t| Ok((t.req("key")?, t.req("level")?)))?,
        sources: r.items("sources")?,
    })
}

wyrm_core::name_enum! {
    /// The names a step is known by: exactly one of them, or a reader that looks for them in
    /// another order would show the person another step than the one signed.
    enum Verb as "step verb" without codec {
        Set => "set",
        Invoke => "invoke",
        Deploy => "deploy",
        Wait => "wait",
        Expect => "expect",
        Sleep => "sleep_s",
    }
}

/// One stored step, as far as an approval reads it.
pub(super) struct StepRecord {
    pub n: Option<u64>,
    pub does: Does,
    pub level: Option<String>,
    pub approval: bool,
}

/// A step of the plan; a field of the wrong type is refused with its name.
pub(super) fn step(v: &Value) -> Result<StepRecord, DecodeError> {
    let mut r = Record::new(v.clone())?;
    let does = if Verb::NAMES.iter().filter(|k| r.has(k)).count() > 1 {
        Does::Other
    } else if let Some(node) = r.opt::<String>("set")? {
        Does::Set {
            node,
            value: r.any("value").unwrap_or(Value::Null),
        }
    } else if let Some(node) = r.opt::<String>("invoke")? {
        Does::Invoke {
            node,
            action: r.opt("action")?,
            args: r.any("args").unwrap_or(Value::Null),
        }
    } else if let Some(node) = r.opt::<String>("deploy")? {
        Does::Deploy {
            node,
            def: r.any("def").unwrap_or(Value::Null),
            shown: r.opt_record("proposal", shown)?,
        }
    } else if r.present("wait").is_some()
        || r.present("expect").is_some()
        || r.present("sleep_s").is_some()
    {
        Does::Nothing
    } else {
        Does::Other
    };
    Ok(StepRecord {
        n: r.opt("n")?,
        level: r.opt("level")?,
        approval: r.or("approval", false)?,
        does,
    })
}
