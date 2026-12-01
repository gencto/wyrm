# Support

## Where to look first

- The documentation: <https://wyrm.gencto.uk/docs/>. It has a guide for each task and each protocol, the specification and every decision.
- The same pages in the [wiki](https://github.com/gencto/wyrm/wiki).
- The demo (`examples/demo`) and the link simulators: most questions get an answer when you try them there.

## Where to ask

| You have | Go to |
|---|---|
| a bug: WYRM does not do what the documentation says | an issue with the form "Bug report" |
| a request for a feature | an issue with the form "Feature request" |
| a question the documentation does not answer | an issue with the form "Feature request" and the area "Documentation": a missing answer is a gap in the docs |
| a request for a new device or protocol | an issue with the form "New link" |
| a security weakness | the private form <https://github.com/gencto/wyrm/security/advisories/new>, never a public issue ([SECURITY.md](SECURITY.md)) |

## What to include

- The version: `wyrmd --version`, or the commit you built.
- The platform: operating system and CPU, container image, or board image.
- For a link: its id, version and form (built-in, WASM package, process package, container).
- The part of `wyrmd.json5` that matters.
- The log around the problem, with `RUST_LOG=debug` at start (or `sys/log_level` while the broker runs).
- The shortest steps that show the problem, on the demo or a simulator when you can.

Remove every secret before you paste: passwords, tokens, keys, `ptok` values, setup codes.

WYRM is before 1.0: there is no paid support and no promised answer time. Bugs with steps to reproduce get an answer first. Everyone who takes part follows the [Code of Conduct](CODE_OF_CONDUCT.md).
