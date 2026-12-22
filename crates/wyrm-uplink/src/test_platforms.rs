//! A platform for the core's own tests: nothing of a real one. It has one field of its own and
//! sends every sample as JSON to one topic, so the tests of this crate cover what every
//! platform gets from the core (ADR 0074: no branch on a platform's name in the core).

use wyrm_core::{TypeCode, Value};
use wyrm_link_api::Host;

use crate::platform::{
    check_topic_part, f, text, Ctx, Def, Field, Map, ParseError, Platform, MQTT_SESSION,
};
use crate::{Lost, Up};

pub struct Plain;

const FIELDS: &[Field] = &[f(
    "topic",
    TypeCode::String,
    false,
    "Topic",
    "Where every sample goes (default plain).",
    "plain",
)];

impl Platform for Plain {
    const NAME: &'static str = "uplink-plain";
    const VERSION: &'static str = "0.0.0";
    const KIND: &'static str = "plain";
    const DISPLAY: &'static str = "Plain";
    const SECRET_ABOUT: &'static str = "The MQTT password.";
    const FIELDS: &'static [&'static [Field]] = &[FIELDS, MQTT_SESSION];
    type Link = ();

    fn parse(
        m: &Map,
        _site: Option<&str>,
        extra: &mut Map,
        _url: &mut Option<String>,
    ) -> Result<(), ParseError> {
        let topic = text(m, "topic")?.unwrap_or_else(|| "plain".into());
        check_topic_part(&topic, "topic")?;
        extra.insert("topic".into(), Value::Str(topic));
        Ok(())
    }

    fn new(_def: &Def, _ctx: Ctx<'_>) -> Self {
        Plain
    }

    fn flush(
        &mut self,
        up: &mut Up,
        host: &mut dyn Host,
        now: u64,
        _ctx: Ctx<'_>,
        _link: &(),
    ) -> Result<(), Lost> {
        let topic = up.def.str("topic").to_owned();
        while !up.queue.is_empty() {
            let (body, n) = up.json_batch(crate::SEND_CHUNK);
            let Some(frame) = up.publish_frame(now, &topic, body.as_bytes(), 0, false) else {
                break;
            };
            up.send(host, now, &frame)?;
            up.published += n;
            up.last_publish = now;
        }
        Ok(())
    }
}
