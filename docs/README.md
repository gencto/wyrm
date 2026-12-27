# WYRM documentation

Start with the root [README](../README.md): what WYRM is, a quick start with one broker, and the demo of three sites (`examples/demo/run.sh`).

## Guides

| Guide | Read it when you want to |
|---|---|
| [broker.md](broker.md) | look up the broker's own trees: `sys/**` (links, packages, tokens, quarantine, logs, history, audit), profiles, storage, two or more brokers, the gateway, flows from the CLI |
| [links.md](links.md) | install a link while the broker runs, package one, give it network or grants; §12a: the official links (`links/official.json`, `packages.repository: "official"`, the release workflow) |
| [history.md](history.md) | record points, read their history, keep broker storage (`storage`) |
| [scheduler.md](scheduler.md) | switch equipment on a weekly schedule, with special days and overrides |
| [dql.md](dql.md) | collect values from many points into one table, or write them on to a target |
| [alarm.md](alarm.md) | raise alarms from points (range, boolean, staleness, quality), acknowledge them, send the records to a central database |
| [uplink.md](uplink.md) | the platform links: send live values to an MQTT broker (UNS), a Sparkplug B host, ThingsBoard, Azure IoT Hub, AWS IoT Core or Home Assistant |
| [messenger.md](messenger.md) | send alarms and reports to chat platforms from templates and recipients; [telegram.md](telegram.md): paired users read and set points; [slack.md](slack.md): mrkdwn and Block Kit; [email.md](email.md): SMTP; [webhook.md](webhook.md): JSON to any service; [teams.md](teams.md): Adaptive Cards |
| [../deploy/docker](../deploy/docker/README.md) | run the broker and links in minimal `scratch` containers; image sizes and memory |
| [filestores.md](filestores.md) | connect S3, Google Drive, WebDAV or a local directory and move files |
| [claude.md](claude.md) | connect Claude Desktop to the broker network as a gateway user (one-file extension, no API key) |
| [mcp.md](mcp.md) | let an AI assistant read the tree and propose changes for a person to approve |
| [agent.md](agent.md) | work on the broker network from the command line (`wyrm-agent`), or run the AI agent link |
| [flow-blocks.md](flow-blocks.md) | calculate in a dataflow with its 130 blocks; start from a ready-made flow in [`examples/flows`](../examples/flows/README.md) |
| [operations.md](operations.md) | run `wyrmd` under systemd or a container, know what a restart recovers and how fast, set up a standby, company sign-in, board images |
| [backups.md](backups.md) | back up and restore a broker or one link |
| [studio.md](studio.md) | build WYRM Studio, the Flutter app: layout, rules, the `frx` commands of each phase, every screen's broker calls |

## Protocol links

| Guide | Devices or services |
|---|---|
| [modbus.md](modbus.md) | Modbus TCP and RTU, as a master or as a slave |
| [bacnet.md](bacnet.md) | BACnet/IP devices |
| [knx.md](knx.md) | KNX installations over KNXnet/IP (tunnelling and routing) |
| [dnp3.md](dnp3.md) | DNP3 outstations as a master: TCP, serial, outstations that dial in, register book |
| [iec104.md](iec104.md) | IEC 60870-5-104 as a controlling or a controlled station, and IEC 60870-5-101 lines (serial or TCP) as a controlling station: interrogation, spontaneous data, commands, register book |
| [dlms.md](dlms.md) | DLMS/COSEM (IEC 62056) meters: wrapper, HDLC, optical probe, dial-in, object list as register book |
| [mbus.md](mbus.md) | Wired M-Bus meters (EN 13757): serial or TCP gateway, scans, register book |
| [can.md](can.md) | CAN / CAN FD over SocketCAN or a cannelloni bridge: DBC signals, J1939, DM1, CANopen |
| [opcua.md](opcua.md) | OPC UA servers, as a client; the tree served to OPC UA clients |
| [s7.md](s7.md) | Siemens S7 PLCs |
| [enip.md](enip.md) | EtherNet/IP controllers: Logix tags, SLC and PLC-5 data tables |
| [lorawan.md](lorawan.md) | LoRaWAN devices through ChirpStack, The Things Stack, Helium, ThingPark or Loriot |
| [wmbus.md](wmbus.md) | wireless M-Bus meters (EN 13757-4) through a USB receiver |
| [mqtt.md](mqtt.md) | MQTT brokers: plain and JSON topics, Sparkplug B edge nodes |
| [snmp.md](snmp.md) | SNMP v2c and v3 agents |
| [cloudflare.md](cloudflare.md) | the gateway on a public name through Cloudflare Tunnel, sites and people connected by Cloudflare Mesh, without an open port |
| [mikrotik.md](mikrotik.md) | MikroTik routers over the RouterOS API |
| [http.md](http.md) | HTTP/REST services that answer JSON |
| [prometheus.md](prometheus.md) | Prometheus and OpenMetrics endpoints |

The history sync links (`links/postgres`, `mysql`, `mongodb`, `influxdb`, `dynamodb`) send the historian's data to an external database. ADR 0026 describes them.

Protocol links are tested against simulators; their guides show how to run one. So far only the MikroTik link has also run against a real device (ADR 0029, decision 5).

## Rules and decisions

- [`spec/`](../spec/README.md) is the normative protocol: keys, metadata, values, tokens, methods, flows.
- [`adr/`](adr/) holds one file per decision. [ADR 0029](adr/0029-delegated-decisions.md) collects the decisions the owner delegated on 2026-10-31. [ADR 0031](adr/0031-security-review-2026-10-31.md) says what happens to each finding of the security review of 2026-10-31 (`security/review-2026-10-31.md`). `security/review-2026-11-15-typing.md` is the typing audit of 2026-11-15, with the status and order of work of each finding.
- [`security/threats.md`](security/threats.md) lists the threats and what answers each one.
- [`backlog.md`](backlog.md) lists the work that is known and not done.
