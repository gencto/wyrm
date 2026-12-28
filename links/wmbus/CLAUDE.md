# links/wmbus

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## What it is

Wireless M-Bus receiver (EN 13757-4, OMS) on the driver framework (ADR 0071): kinds `im871a_connection`/`amb8465_connection` (`serial_port` or `tcp://host:port` of a bridge; set up in RAM: iM871A ping, device info, link mode `t1|c1|c1_t1|s1` with RSSI (C1+T1 from firmware 1.4); AMB8465 parameters read for the RSSI flag, receive mode) and `hex_tcp_connection` (lines of hex, `rtl_wmbus`); sends nothing to a meter; the receiver's task keeps the last 8 telegrams of each meter heard (≤ 5000 meters, CRCs of formats A/B cut); a poll decrypts the device's new telegrams with its `key` (secret) and answers from the last telegram of each kind (≤ 4), `STALE_WHILE_WAITING = false`, `stale_s`; security: TPL modes 0/5/7 (mode 7: CMAC KDF + AFL MAC), ELL I–IV with AES-CTR (payload CRC); refused with a reason: compact frames, mode 10, fragmented AFL; `heard_meters`, `take_heard {select, key}` (dial-in path; `add_*` names are the framework's), `auto_add`; device `read_register_book`/`create_from_book` (the `mbus` book over the kept telegrams), `last_telegram`; records, units and books from `wyrm-link-mbus`; vectors of wmbusmeters (mode 5 short/long, ELL CTR) + sim `wyrm-wmbus-sim` (all three receivers); no real stick yet; guide `docs/wmbus.md`
