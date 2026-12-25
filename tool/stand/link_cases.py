#!/usr/bin/env python3
"""Writes scenarios/link-<id>.json and the `link-*` rows of cases.json from the table below.

One case per link of broker `pi` that has a peer on the stand: the link is there, every listed
connection and device is connected, a point has a value, and each writable point takes a value
and reads it back. Run it after a change of the table: `python3 tool/stand/link_cases.py`.

A numeric or boolean write is two sets, the first a value the point does not keep, then 6 s for
the link to read it, so the second always changes the point and its sample is new. A text write
carries `{run}` (new at every run) and is put back at the end.
"""

import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
D = "wy/{site}/downstream/"
CONNECTED = 2  # the driver framework's `status` enum

# link: (what, statuses, their value, a point with a value, writes [(point, first, then, read back at)])
LINKS = {
    "modbus": ("Modbus master and slave", ["line1", "served", "served_back", "served_back/unit1"], CONNECTED,
               "line1/ahu1/counter",
               [("line1/ahu1/setpoint", 20.5, 22.5, None), ("line1/ahu1/fan", False, True, None),
                ("served_back/unit1/remote_sp", 50, 55, "served/unit1/remote_sp")]),
    "s7": ("Siemens S7", ["plc1", "plc1/cpu"], CONNECTED, "plc1/cpu/counter", [("plc1/cpu/setpoint", 700, 777, None)]),
    "opcua": ("OPC UA client, server and mirror", ["sim/line1", "served", "served/plant", "served_back/mirror"],
              CONNECTED, "sim/line1/speed", [("sim/line1/setpoint", 10.5, 12.5, None)]),
    "knx": ("KNX", ["house", "house/room"], CONNECTED, "house/room/temp", [("house/room/blind", 30, 40, None)]),
    "bacnet": ("BACnet/IP", ["building", "building/ahu"], CONNECTED, "building/ahu/temp",
               [("building/ahu/fan", False, True, None)]),
    "dnp3": ("DNP3 master and outstation", ["substation", "substation/rtu", "served", "served_back/station"],
             CONNECTED, "substation/rtu/feeder_load",
             [("substation/rtu/setpoint", 30, 33, None),
              ("served_back/station/remote_sp", 5.5, 7.5, "served/station/remote_sp")]),
    "iec104": ("IEC 60870-5-104 controlling and controlled station",
               ["substation", "served", "served_back", "served/station"], CONNECTED, "substation/bay1/current",
               [("served_back/station/remote_sp", 8.5, 9.5, "served/station/remote_sp"),
                ("substation/bay1/breaker", False, True, "substation/bay1/breaker_closed")]),
    "dlms": ("DLMS/COSEM", ["meters", "meters/house_meter"], CONNECTED, "meters/house_meter/voltage",
             [("meters/house_meter/tariff", 1, 2, None)]),
    "can": ("CAN: frames, J1939 and transmit", ["truck", "truck/eec1", "truck/io8", "vcan_tx/command"], CONNECTED,
            "truck/engine/speed",
            [("truck/io8/setting", 10, 11, None), ("vcan_tx/command/speed_ref", 100, 120, "vcan_rx/command/speed_ref")]),
    "enip": ("EtherNet/IP: Logix tags and PCCC", ["plc", "plc/logix", "plc/slc"], CONNECTED, "plc/logix/counter",
             [("plc/logix/motor_speed", 1400, 1450, None), ("plc/slc/f8_0", 2.5, 3.5, None)]),
    "snmp": ("SNMP", ["net", "net/switch1"], CONNECTED, "net/switch1/eth0_in",
             [("net/switch1/contact", None, "ops@stand", None)]),
    "mikrotik": ("MikroTik RouterOS", ["router", "router/system", "router/identity", "router/if_ether1"], CONNECTED,
                 "router/if_ether1/rx_bps", [("router/identity/name", None, "stand-router", None)]),
    "mqtt": ("MQTT client", ["broker", "broker/line1", "broker/sparkplug_pi"], CONNECTED, "broker/line1/count",
             [("broker/line1/setpoint", 23, 24, None)]),
    "http": ("HTTP/REST poller", ["api", "api/energy", "api/resource"], CONNECTED, "api/energy/power",
             [("api/resource/setpoint", 41, 42, None)]),
    "mockdev": ("mock devices on the driver framework", ["bench", "bench/rig1", "bench/rig2"], CONNECTED,
                "bench/rig1/wave", [("bench/rig1/knob", 50, 60, None)]),
    "prometheus": ("Prometheus scrape", ["exporter", "exporter/a", "exporter/all"], CONNECTED, "exporter/a/temp", []),
    "mbus": ("wired M-Bus", ["cellar", "cellar/water_meter", "cellar/power_meter", "cellar/cold_water"], CONNECTED,
             "cellar/heat_meter/energy", []),
    "wmbus": ("wireless M-Bus receiver", ["stick", "stick/electricity", "stick/heat", "stick/water"], CONNECTED,
              "stick/water/volume", []),
    "lorawan": ("LoRaWAN through a network server", ["chirpstack", "chirpstack/climate", "chirpstack/counter"],
                CONNECTED, "chirpstack/counter/count", []),
    "gdrive": ("Google Drive file store", ["drive"], CONNECTED, "drive/entries", []),
    "s3": ("S3 file store", ["archive"], CONNECTED, "archive/entries", []),
    "webdav": ("WebDAV file store", ["cloud"], CONNECTED, "cloud/entries", []),
    "localfs": ("local directory file store", ["reports"], CONNECTED, "reports/entries", []),
    "uplink-mqtt": ("uplink to an MQTT broker", ["", "uns"], "connected", "uns/published", []),
    "uplink-sparkplug": ("uplink as a Sparkplug B node", ["", "host"], "connected", "stats/published", []),
    "uplink-homeassistant": ("uplink to Home Assistant discovery", ["", "ha"], "connected", "stats/published", []),
    "email": ("email messenger against the SMTP sink", ["mail"], "ready", "mail/sent", []),
    "webhook": ("webhook messenger against the receiver", ["hook"], "ready", "hook/queued", []),
}


def scenario(link, what, statuses, state, point, writes):
    base = D + link + "/"
    # one subscription for the whole link: a `value` step looks through the subscriptions one
    # after another and waits its whole time on each that does not hold the key
    steps = [{"require": "wy/{site}/sys/links/" + link}, {"sub": base + "**"}]
    for s in statuses:
        steps.append({"value": base + (s + "/" if s else "") + "status", "equals": state, "within_ms": 20000})
    steps.append({"value": base + point, "within_ms": 30000})
    for at, first, then, back in writes:
        back = base + (back or at)
        if first is None:  # text: a value new at every run, then the usual one again
            steps += [{"set": base + at, "value": "stand-{run}"},
                      {"value": back, "equals": "stand-{run}", "within_ms": 35000},
                      {"set": base + at, "value": then, "cleanup": True}]
        else:
            steps += [{"set": base + at, "value": first}, {"sleep_ms": 6000},
                      {"set": base + at, "value": then},
                      {"value": back, "equals": then, "within_ms": 35000}]
    n = len(writes)
    desc = (f"Link {link} ({what}) against its peer on the stand: connected, a point has a value"
            + (f", {n} write{'s' if n > 1 else ''} read back." if n else "."))
    return {"name": "link-" + link, "description": desc, "steps": steps}


def main():
    path = os.path.join(HERE, "cases.json")
    with open(path, encoding="utf-8") as f:
        cat = json.load(f)
    cat["cases"] = [c for c in cat["cases"] if not c["id"].startswith("link-")]
    for link, (what, statuses, state, point, writes) in LINKS.items():
        sc = scenario(link, what, statuses, state, point, writes)
        with open(os.path.join(HERE, "scenarios", f"link-{link}.json"), "w", encoding="utf-8") as f:
            json.dump(sc, f, indent=1, ensure_ascii=False)
            f.write("\n")
        cat["cases"].append({"id": "link-" + link, "kind": "probe", "site": "pi",
                             "file": f"scenarios/link-{link}.json", "needs": ["core"],
                             "writes": bool(writes), "timeout_s": 240, "what": sc["description"]})
    with open(path, "w", encoding="utf-8") as f:
        json.dump(cat, f, indent=1, ensure_ascii=False)
        f.write("\n")
    print(len(LINKS), "link cases,", len(cat["cases"]), "cases in all")


if __name__ == "__main__":
    main()
