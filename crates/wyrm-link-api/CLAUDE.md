# crates/wyrm-link-api

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## What it is

Portable links (ADR 0023): `App`/`Host` traits, `BufferHost` command buffer with bounds, `NetPolicy`, `Who`; builds for wasm32;

ADR 0025: `Host::list(key, full)`/`App::on_list`, `subscribe` of `<prefix>/**`, other sites read under a grant, `Who` capped at the effective level

ADR 0086: `Host::udp_*`/`serial_*`/`watch`, `App::on_ready`/`on_values`; `App::UDP`/`App::SERIAL` say what the app uses (a component imports nothing else, the native host refuses the rest). `net::NetPolicy` holds the `udp:` entries, `serial::SerialPorts` the granted ports and `serial_path_ok` the one rule for a device path (modbus takes it from here); whoever opens a port takes `serial::device_of`, which asks the rule before and after symbolic links. `net::entries` and `serial::pairs` split a list for the runtime and for what a person is shown: never split it elsewhere. `BufferHost` bounds every text of the app before an error or the log repeats it.
