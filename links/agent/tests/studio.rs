//! Studio's part of the agent link (ADR 0058, amendment 2) with a fake model and a fake
//! Studio on one isolated Zenoh session: no network, no model, no Studio.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

use serde_json::{json, Value as Json};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use wyrm_client::{SigningTokens, TokenSource, WyrmClient};
use wyrm_core::{Perm, Status, Value};
use wyrm_link_agent::llm::{LlmClient, LlmFuture};
use wyrm_link_agent::{Agent, AgentConfig, AgentParams};
use wyrm_link_sdk::harness::{isolated_config, TEST_KEY_SEED};
use wyrm_link_sdk::{LinkConfig, LinkHandle};
use wyrm_mcp_core::json::{json_to_value, value_to_json};

const AGENT: &str = "wy/test/downstream/agent";
const ME: &str = "00112233445566778899aabbccddeeff";
const OTHER: &str = "ffeeddccbbaa99887766554433221100";

type Script = Box<dyn FnMut(&Json) -> Json + Send>;

/// A model that answers from the request it gets.
struct Model {
    script: Mutex<Script>,
    seen: Mutex<Vec<Json>>,
}

impl LlmClient for Model {
    fn messages(&self, body: Json) -> LlmFuture<'_> {
        let r = (self.script.lock().unwrap())(&body);
        self.seen.lock().unwrap().push(body);
        Box::pin(async move { Ok(r) })
    }
}

fn answer(content: Json, stop: &str) -> Json {
    json!({"content": content, "stop_reason": stop,
        "usage": {"input_tokens": 10, "output_tokens": 10}})
}

fn uses(name: &str, input: Json) -> Json {
    let call = json!([{"type": "tool_use", "id": "t", "name": name, "input": input}]);
    answer(call, "tool_use")
}

fn end() -> Json {
    answer(json!([{"type": "text", "text": "Done."}]), "end_turn")
}

/// A model with a list of answers.
fn listed(answers: Vec<Json>) -> Script {
    let mut answers = answers.into_iter();
    Box::new(move |_| answers.next().expect("one answer more"))
}

/// The tool result the request ends with: its text, and whether it is an error.
fn last_result(body: &Json) -> (String, bool) {
    let r = &body["messages"].as_array().unwrap().last().unwrap()["content"][0];
    assert_eq!(r["type"], "tool_result", "{r}");
    (
        r["content"].as_str().unwrap().to_owned(),
        r["is_error"].as_bool().unwrap(),
    )
}

fn args(j: Json) -> Value {
    json_to_value(&j).unwrap()
}

struct Env {
    session: zenoh::Session,
    agent: LinkHandle<Agent>,
    model: Arc<Model>,
}

impl Env {
    async fn start(script: Script) -> Self {
        let session = zenoh::open(isolated_config()).await.unwrap();
        let model = Arc::new(Model {
            script: Mutex::new(script),
            seen: Mutex::default(),
        });
        let mut cfg = LinkConfig::new("test", "agent");
        let key = ed25519_dalek::SigningKey::from_bytes(&TEST_KEY_SEED);
        cfg.admin_keys = vec![key.verifying_key()];
        cfg.answer_val = true;
        let start = AgentConfig {
            params: AgentParams::default(),
            llm: Some(model.clone()),
        };
        let agent = wyrm_link_sdk::spawn::<Agent>(session.clone(), cfg, start)
            .await
            .unwrap();
        Self {
            session,
            agent,
            model,
        }
    }

    fn tokens(&self, sub: &str, max: Perm) -> SigningTokens {
        let key = ed25519_dalek::SigningKey::from_bytes(&TEST_KEY_SEED);
        SigningTokens::new(key, "test").subject(sub).max(max)
    }

    fn client(&self, sub: &str, max: Perm) -> WyrmClient {
        WyrmClient::new(self.session.clone())
            .with_timeout(Duration::from_secs(5))
            .with_tokens(Arc::new(self.tokens(sub, max)))
    }

    fn me(&self) -> WyrmClient {
        self.client("user:op", Perm::Write)
    }

    /// `ask`: the task's id, and its stream read to the end beside the test.
    async fn ask(&self, a: Json) -> (String, tokio::task::JoinHandle<Vec<Json>>) {
        let mut s = self.me().invoke(AGENT, "ask", args(a)).await.unwrap();
        let first = value_to_json(&s.next().await.unwrap().unwrap().unwrap());
        let rest = tokio::spawn(async move {
            let mut items = Vec::new();
            while let Some(i) = s.next().await {
                items.extend(i.unwrap().map(|v| value_to_json(&v)));
            }
            items
        });
        (first["task"].as_str().unwrap().to_owned(), rest)
    }

    fn val(&self, id: &str) -> Json {
        value_to_json(&self.agent.ctx().last(&format!("tasks/{id}")).unwrap().v)
    }

    async fn state(&self, id: &str) -> Json {
        let key = format!("{AGENT}/tasks/{id}/~state");
        let att = wyrm_core::Attachment {
            ptok: self.tokens("user:op", Perm::Write).token(&key),
            ..Default::default()
        };
        let rx = self
            .session
            .get(&key)
            .attachment(wyrm_core::codec::to_vec(&att).unwrap())
            .await
            .unwrap();
        let reply = rx.recv_async().await.unwrap();
        let bytes = reply.result().unwrap().payload().to_bytes().to_vec();
        value_to_json(&wyrm_core::codec::from_slice(&bytes).unwrap())
    }

    /// The call that waits, as Studio finds it: `~val.studio`, then the record.
    async fn waiting(&self, id: &str) -> Json {
        for _ in 0..2000 {
            if let Some(n) = self.val(id)["studio"].as_u64() {
                let s = self.state(id).await;
                let calls = s["studio_calls"].as_array().unwrap();
                let open: Vec<_> = calls.iter().filter(|c| c["done"] == false).collect();
                assert_eq!(open.len(), 1, "one call at a time");
                assert_eq!(open[0]["id"], n);
                return open[0].clone();
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        panic!("no call: {}", self.val(id));
    }

    async fn answer_as(
        &self,
        who: &WyrmClient,
        id: &str,
        a: Json,
    ) -> Result<Option<Value>, wyrm_client::ClientError> {
        who.invoke_one(&format!("{AGENT}/tasks/{id}"), "studio_result", args(a))
            .await
    }

    async fn result(&self, id: &str, call: &Json, result: Json) {
        let a = json!({"id": call["id"], "instance": ME, "result": result});
        self.answer_as(&self.me(), id, a).await.unwrap();
    }

    /// The text of a draft, and in how many parts it came.
    async fn text(
        &self,
        who: &WyrmClient,
        id: &str,
        call: &Json,
        instance: &str,
    ) -> Result<(String, usize), wyrm_client::ClientError> {
        let a = args(json!({"id": call["id"], "instance": instance}));
        let mut s = who
            .invoke(&format!("{AGENT}/tasks/{id}"), "studio_args", a)
            .await?;
        let (mut text, mut n) = (String::new(), 0);
        while let Some(i) = s.next().await {
            match i? {
                Some(Value::Str(part)) => {
                    assert!(part.len() <= 48 * 1024);
                    text.push_str(&part);
                    n += 1;
                }
                None => {}
                v => panic!("{v:?}"),
            }
        }
        Ok((text, n))
    }

    async fn ended(&self, id: &str, state: &str) -> Json {
        for _ in 0..1000 {
            if self.val(id)["state"] == state {
                return self.state(id).await;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        panic!("not {state}: {}", self.state(id).await);
    }

    async fn stop(self) {
        self.agent.stop().await;
        let _ = self.session.close().await;
    }
}

fn studio(read: bool) -> Json {
    json!({"v": 1, "instance": ME, "catalog": "wyrm:views/0.1", "read": read,
        "project": "boilers", "page": "main"})
}

fn new_page(title: &str) -> Json {
    json!({"title": title, "project": "boilers", "changes": [{"kind": "page", "page": "p",
        "base": null, "title": "P", "doc": [{"version": "v0.9.1", "secret-body": 1}]}]})
}

/// The hash of the document the fake Studio serves (any will do: Studio alone compares it).
fn hash() -> String {
    "ab".repeat(32)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_long_document_is_read_in_parts_and_sent_back_whole() {
    // two and three bytes a character: no part may end inside one
    let mut page = String::from("<!doctype html>");
    while page.len() < 200_000 {
        page.push_str("<p class=\"a\">Котёл — 80 °C</p>\n");
    }
    // the model puts the parts together as it reads them, changes one word and sends it back
    let mut have = String::new();
    let script: Script = Box::new(move |body| {
        let turns = body["messages"].as_array().unwrap().len();
        let read = |from: usize| {
            uses(
                "studio_read",
                json!({"project": "boilers", "file": "plan.html", "from": from}),
            )
        };
        if turns == 1 {
            return read(0);
        }
        let (text, is_error) = last_result(body);
        assert!(!is_error, "{text}");
        if text.starts_with("{") {
            return end();
        }
        let (head, part) = text.split_once('\n').unwrap();
        have.push_str(part);
        match head.split_once("end, base ") {
            None => {
                let next = head.split_once("next ").unwrap().1;
                read(next.parse().unwrap())
            }
            Some((_, base)) => uses(
                "draft",
                json!({"title": "Plan", "project": "boilers", "changes": [{"kind": "artifact",
                    "file": "plan.html", "base": base, "title": "Plan", "reads": [],
                    "html": have.replacen("80", "90", 1)}]}),
            ),
        }
    });
    let env = Env::start(script).await;
    let (id, stream) = env
        .ask(json!({"task": "make it 90", "studio": studio(true)}))
        .await;
    let mut reads = 0;
    let draft = loop {
        let call = env.waiting(&id).await;
        if call["op"] == "draft" {
            break call;
        }
        assert_eq!(call["op"], "read");
        assert_eq!(call["args"]["file"], "plan.html");
        let from = usize::try_from(call["args"]["from"].as_u64().unwrap()).unwrap();
        let mut to = page.len().min(from + 48_000);
        while !page.is_char_boundary(to) {
            to -= 1;
        }
        let mut r = json!({"from": from, "to": to, "size": page.len(), "text": page[from..to]});
        match to == page.len() {
            true => r["base"] = hash().into(),
            false => r["next"] = to.into(),
        }
        env.result(&id, &call, r).await;
        reads += 1;
        // the next call has another number
        while env.val(&id)["studio"] == call["id"] {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    assert_eq!(reads, 5);

    // the record says how long the draft is and holds nothing of it
    assert!(draft.get("args").is_none(), "{draft}");
    let state = env.state(&id).await.to_string();
    assert!(!state.contains("Котёл") && state.len() < 10_000, "{state}");
    let (text, parts) = env.text(&env.me(), &id, &draft, ME).await.unwrap();
    assert_eq!(draft["bytes"], text.len());
    assert!(parts > 4);
    let sent: Json = serde_json::from_str(&text).unwrap();
    let change = &sent["changes"][0];
    assert_eq!(change["html"], page.replacen("80", "90", 1));
    assert_eq!(change["base"], hash());

    env.result(&id, &draft, json!({"ok": true, "id": "d-7", "faults": []}))
        .await;
    let s = env.ended(&id, "done").await;
    assert_eq!(s["studio_calls"].as_array().unwrap().len(), 6);
    assert!(env.val(&id).get("studio").is_none());
    assert_eq!(stream.await.unwrap().last().unwrap()["state"], "done");
    // the text went with the answer
    let e = env.text(&env.me(), &id, &draft, ME).await.unwrap_err();
    assert!(e.is(Status::InvalidParameter), "{e}");

    // what the model was told of Studio
    let seen = env.model.seen.lock().unwrap().clone();
    let first = seen[0]["messages"][0]["content"].as_str().unwrap();
    assert!(first.contains(r#"{"page":"main","project":"boilers"}"#));
    assert!(!seen[0]["system"].as_str().unwrap().contains("boilers"));
    assert_eq!(seen[0]["max_tokens"], 32_000);
    env.stop().await;
}

/// Takes the 60 s that Studio has for an answer.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn only_the_askers_studio_answers_once_and_in_time() {
    let answers = vec![
        uses("studio_projects", json!({})),
        uses("studio_open", json!({"flow": "f"})),
        uses("draft", new_page("Held")),
        end(),
    ];
    let env = Env::start(listed(answers)).await;
    let me = env.me();
    let (id, stream) = env.ask(json!({"task": "x", "studio": studio(true)})).await;

    let call = env.waiting(&id).await;
    let good = json!({"id": call["id"], "instance": ME, "result": [{"id": "boilers"}]});
    // another person, with more rights than the asker
    let boss = env.client("user:boss", Perm::Config);
    let e = env.answer_as(&boss, &id, good.clone()).await.unwrap_err();
    assert!(e.is(Status::PermissionDenied), "{e}");
    let mut other = good.clone();
    other["instance"] = OTHER.into();
    let e = env.answer_as(&me, &id, other).await.unwrap_err();
    assert!(e.is(Status::PermissionDenied), "{e}");
    let mut long = good.clone();
    long["result"] = json!([{"id": "x".repeat(64 * 1024)}]);
    let e = env.answer_as(&me, &id, long).await.unwrap_err();
    assert!(e.is(Status::InvalidParameter), "{e}");
    let mut both = good.clone();
    both["error"] = json!({"code": "closed"});
    assert!(env.answer_as(&me, &id, both).await.is_err());
    let unknown = json!({"id": call["id"], "instance": ME, "error": {"code": "tired"}});
    assert!(env.answer_as(&me, &id, unknown).await.is_err());
    assert_eq!(env.val(&id)["studio"], call["id"], "still open");
    env.answer_as(&me, &id, good.clone()).await.unwrap();
    let e = env.answer_as(&me, &id, good).await.unwrap_err();
    assert!(e.is(Status::InvalidParameter), "a second answer: {e}");

    // nobody answers: the model goes on after 60 s
    let call = env.waiting(&id).await;
    assert_eq!(call["op"], "open");
    let began = std::time::Instant::now();
    while env.val(&id)["studio"] == call["id"] {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!((55..70).contains(&began.elapsed().as_secs()));
    let late = json!({"id": call["id"], "instance": ME, "result": {"ok": true}});
    let e = env.answer_as(&me, &id, late).await.unwrap_err();
    assert!(e.is(Status::InvalidParameter), "a late answer: {e}");

    // a draft's text is for the asker's Studio, and ends with the task
    let draft = env.waiting(&id).await;
    assert_eq!(draft["op"], "draft");
    let e = env.text(&boss, &id, &draft, ME).await.unwrap_err();
    assert!(e.is(Status::PermissionDenied), "{e}");
    let e = env.text(&me, &id, &draft, OTHER).await.unwrap_err();
    assert!(e.is(Status::PermissionDenied), "{e}");
    env.text(&me, &id, &draft, ME).await.unwrap();
    me.invoke_one(&format!("{AGENT}/tasks/{id}"), "cancel", args(json!({})))
        .await
        .unwrap();
    env.ended(&id, "failed").await;
    assert!(env.val(&id).get("studio").is_none());
    let e = env.text(&me, &id, &draft, ME).await.unwrap_err();
    assert!(e.is(Status::InvalidParameter), "{e}");

    // the stream lived through the wait
    let items = stream.await.unwrap();
    assert!(items.iter().filter(|i| i["event"] == "wait").count() > 50);
    let seen = env.model.seen.lock().unwrap().clone();
    assert_eq!(
        last_result(&seen[1]),
        (r#"[{"id":"boilers"}]"#.to_owned(), false)
    );
    let (text, is_error) = last_result(&seen[2]);
    assert!(is_error && text.contains("Studio is closed"), "{text}");
    env.stop().await;
}

fn offered(body: &Json) -> Vec<&str> {
    let of_studio = ["ui_catalog", "draft"];
    body["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .filter(|n| of_studio.contains(n) || n.starts_with("studio_"))
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_model_sees_the_tools_the_ask_allows() {
    let answers = vec![
        // no `studio`: a call of such a tool is of no tool
        uses("draft", new_page("x")),
        end(),
        // `read: false`
        uses("studio_read", json!({"project": "boilers"})),
        uses("ui_catalog", json!({"part": "Grid"})),
        end(),
    ];
    let env = Env::start(listed(answers)).await;
    let (id, _) = env.ask(json!({"task": "x"})).await;
    let s = env.ended(&id, "done").await;
    assert!(s.get("studio_calls").is_none());
    let (id, _) = env.ask(json!({"task": "x", "studio": studio(false)})).await;
    env.ended(&id, "done").await;

    let seen = env.model.seen.lock().unwrap().clone();
    assert!(offered(&seen[0]).is_empty());
    assert!(!seen[0]["system"].as_str().unwrap().contains("Studio"));
    let (text, is_error) = last_result(&seen[1]);
    assert!(is_error && text.contains("unknown tool"), "{text}");
    assert_eq!(offered(&seen[2]), ["ui_catalog", "draft", "studio_open"]);
    let (text, is_error) = last_result(&seen[3]);
    assert!(is_error && text.contains("unknown tool"), "{text}");
    let (text, is_error) = last_result(&seen[4]);
    assert!(!is_error && text.contains("cells"), "{text}");

    // an ask of another form is refused, and makes no task
    let mut bad = studio(true);
    bad["v"] = 2.into();
    let a = args(json!({"task": "x", "studio": bad}));
    let e = env.me().invoke_one(AGENT, "ask", a).await.unwrap_err();
    assert!(e.is(Status::InvalidParameter), "{e}");
    env.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn five_drafts_a_cut_one_and_what_the_person_said() {
    let mut no_title = new_page("x");
    no_title.as_object_mut().unwrap().remove("title");
    let answers = vec![
        // cut in the middle: no draft, nothing of the turn is run, the task goes on
        answer(
            json!([
                {"type": "tool_use", "id": "a", "name": "studio_projects", "input": {}},
                {"type": "tool_use", "id": "b", "name": "draft"}
            ]),
            "max_tokens",
        ),
        // 1: refused by the contract, Studio never sees it
        uses("draft", no_title),
        // 2 to 5
        uses("draft", new_page("two")),
        uses("draft", new_page("three")),
        uses("draft", new_page("four")),
        uses("draft", new_page("five")),
        // the sixth
        uses("draft", new_page("six")),
        end(),
        // the follow-up
        end(),
    ];
    let env = Env::start(listed(answers)).await;
    let (id, _) = env.ask(json!({"task": "x", "studio": studio(true)})).await;
    for n in 1..=4 {
        let mut call = env.waiting(&id).await;
        while call["id"] != n {
            call = env.waiting(&id).await;
        }
        assert_eq!(call["op"], "draft");
        let r = match n {
            1 => json!({"ok": true, "id": "d-7", "faults": []}),
            _ => json!({"ok": false, "faults": [{"level": "bad", "text": format!("fault {n}")}]}),
        };
        env.result(&id, &call, r).await;
    }
    env.ended(&id, "done").await;
    let seen = env.model.seen.lock().unwrap().clone();
    let turn = seen[1]["messages"].as_array().unwrap();
    assert_eq!(turn[1]["content"][1]["input"], json!({}));
    let cut = turn[2]["content"].as_array().unwrap();
    assert_eq!(cut.len(), 2, "every call of the turn is answered");
    assert!(cut.iter().all(|r| r["is_error"] == true));
    assert!(cut[1]["content"].as_str().unwrap().contains("one by one"));
    let (text, is_error) = last_result(&seen[2]);
    assert!(!is_error && text.contains(r#""at":"title""#), "{text}");
    let (text, is_error) = last_result(&seen[7]);
    assert!(is_error && text.contains("fault 4"), "{text}");

    let follow = json!({"task": "go on", "parent": id, "studio": studio(true),
        "draft": {"id": "d-7", "accepted": false, "said": "too many lamps"}});
    let (id, _) = env.ask(follow).await;
    env.ended(&id, "done").await;
    let seen = env.model.seen.lock().unwrap().clone();
    let first = seen[8]["messages"][0]["content"].as_str().unwrap();
    assert!(first.contains(r#"declined your draft "d-7" and said: "too many lamps""#));
    assert!(first.contains(r#""drafts":[{"id":"d-7","title":"two"}]"#));
    env.stop().await;
}
