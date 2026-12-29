//! `testdev` as a component of world `wyrm:driver/framework-driver`, and two drivers that a host
//! must not trust.

mod testdev;

#[cfg(not(any(feature = "tcp", feature = "wild")))]
wyrm_link_guest::export_driver!(testdev::TestDev);

/// Each call of the world, `testdev`'s own but where `$name` says otherwise.
#[cfg(any(feature = "tcp", feature = "wild"))]
mod raw {
    use crate::testdev::TestDev;
    use wyrm_link_guest::bindings::driver as world;
    use wyrm_link_guest::driver as real;

    thread_local! {
        static CELL: real::Cell<TestDev> = real::cell::<TestDev>();
    }

    type Answer = Result<Vec<u8>, Vec<u8>>;

    struct Raw;

    impl world::Guest for Raw {
        fn describe() -> Vec<u8> {
            real::describe::<TestDev>()
        }
        #[cfg(not(feature = "wild"))]
        fn check(level: u8, configs: Vec<u8>) -> Answer {
            real::check::<TestDev>(level, &configs)
        }
        /// Periods of nothing, a meta with what is the framework's, more answers than configs
        /// for a point that `spin`s, and the facts of another level for one that `eat`s.
        #[cfg(feature = "wild")]
        fn check(level: u8, configs: Vec<u8>) -> Answer {
            use wyrm_core::{ActionMeta, NodeMeta, Value};
            use wyrm_driver_api::wire::{decode, encode, Checked, Config, DevFacts};
            let asked: Vec<Config> = decode("configs", &configs, usize::MAX).unwrap();
            let honest = real::check::<TestDev>(level, &configs)?;
            let mut all: Vec<Checked> = decode("checked", &honest, usize::MAX).unwrap();
            for (c, a) in asked.iter().zip(&mut all) {
                if let Some(c) = &mut a.conn {
                    c.io_timeout_us = u64::MAX;
                    c.max_devices = u64::MAX;
                }
                if let Some(d) = &mut a.dev {
                    d.ping_us = Some(0);
                    d.republish_us = Some(0);
                }
                let Some(p) = &mut a.point else { continue };
                let mut m = NodeMeta::number();
                m.actions = Some([("evil".to_owned(), ActionMeta::new())].into());
                m.cfg = Some([("evil".to_owned(), Value::Null)].into());
                m.children = Some(vec!["evil".into()]);
                p.meta = encode(&m);
                let Value::Map(params) = &c.params else {
                    continue;
                };
                if params.get("scale") == Some(&Value::Float(1.0)) {
                    p.poll_us = 0;
                }
                if params.get("does") == Some(&Value::from("eat")) {
                    a.dev = Some(DevFacts::new(None, false, None));
                }
            }
            if asked.iter().any(|c| {
                matches!(&c.params, Value::Map(m) if m.get("does") == Some(&Value::from("spin")))
            }) {
                all.push(Checked::default());
            }
            Ok(encode(&all))
        }
        fn convert(action: String, args: Vec<u8>, folder: bool) -> Answer {
            real::convert::<TestDev>(&action, &args, folder)
        }
        fn open(conn: Vec<u8>) -> Answer {
            #[cfg(feature = "tcp")]
            world::wyrm::io::tcp::close(1);
            #[cfg(feature = "wild")]
            for _ in 0..1000 {
                world::wyrm::io::log::write(2, &"noise\n".repeat(1000));
            }
            real::open::<TestDev>(&CELL, &conn)
        }
        fn set_plan(id: u32, dev: Vec<u8>, points: Vec<u8>) -> Result<(), Vec<u8>> {
            real::set_plan::<TestDev>(&CELL, id, &dev, &points)
        }
        fn drop_plan(id: u32) {
            real::drop_plan::<TestDev>(&CELL, id)
        }
        fn ping(dev: Vec<u8>) -> Answer {
            real::ping::<TestDev>(&CELL, &dev)
        }
        #[cfg(not(feature = "wild"))]
        fn poll(plan: u32) -> Answer {
            real::poll::<TestDev>(&CELL, plan)
        }
        /// Readings of its point, of points that are not asked for, and of a key outside its
        /// device; and the word that tasks run.
        #[cfg(feature = "wild")]
        fn poll(_plan: u32) -> Answer {
            use wyrm_core::Value;
            use wyrm_driver_api::wire::{encode, Readings, Reply, WireOutcome};
            use wyrm_driver_api::Reading;
            let read = |id: &str| Reading::untimed(id.into(), Ok(Value::UInt(1)));
            thread_local!(static POLLS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) });
            POLLS.set(POLLS.get() + 1);
            // a point of the device that another plan has
            let m = Reading::untimed("m".into(), Ok(Value::UInt(POLLS.get())));
            Ok(encode(&Reply {
                result: Readings(vec![read("../../sys/evil"), read("ghost"), read("n"), m]),
                cut: false,
                outcomes: vec![WireOutcome::Count(4_000_000_000); 10_000],
                came: Vec::new(),
                note: None,
                tasks: true,
            }))
        }
        fn write(dev: Vec<u8>, id: String, point: Vec<u8>, value: Vec<u8>) -> Answer {
            real::write::<TestDev>(&CELL, &dev, &id, &point, &value)
        }
        fn invoke(target: Vec<u8>, action: String, args: Vec<u8>) -> Answer {
            real::invoke::<TestDev>(&CELL, &target, &action, &args)
        }
        #[cfg(not(feature = "wild"))]
        fn idle(timeout_ms: u32) -> Answer {
            real::idle::<TestDev>(&CELL, timeout_ms)
        }
        /// Returns at once; the first time with devices that have bad names, then with nothing.
        #[cfg(feature = "wild")]
        fn idle(_timeout_ms: u32) -> Answer {
            use wyrm_core::Value;
            use wyrm_driver_api::wire::{encode, Came, Config, Done, Reply};
            thread_local!(static TOLD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
            let names: &[&str] = match TOLD.replace(true) {
                false => &["../../evil", "a/b", "**", "", "status"],
                true => &[],
            };
            Ok(encode(&Reply {
                result: Done(Ok(())),
                cut: false,
                outcomes: Vec::new(),
                came: names
                    .iter()
                    .map(|n| Came {
                        name: (*n).into(),
                        config: Config {
                            kind: String::new(),
                            params: Value::Map(Default::default()),
                        },
                        display: None,
                    })
                    .collect(),
                note: None,
                tasks: true,
            }))
        }
        fn close() {
            real::close::<TestDev>(&CELL)
        }
    }

    wyrm_link_guest::bindings::driver::export_framework_driver!(
        Raw with_types_in wyrm_link_guest::bindings::driver
    );
}
