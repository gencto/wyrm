# links/mbus

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## What it is

Wired M-Bus (EN 13757-2/-3) master on the driver framework (ADR 0059): in-crate frames, fixed header, DIF/DIFE/VIF/VIFE (FB/FD), BCD/int/real/date data, units; kinds `serial_connection`, `rs485_connection` (half duplex: `direction` `auto | rts | rts_inverted` timed by the link, `echo` dropped, `before_ms`/`after_ms`; no `TIOCSRS485`), `tcp_connection`; primary/secondary addressing, multi-telegram cycles; `scan_primary`/`scan_secondary` (collisions split; `add: true` adds meters through the dial-in path); points by DIB+VIB hex + occurrence/telegram or `hdr.*`, read only; register book → `create_from_book` (merge); sim `wyrm-mbus-sim`; guide `docs/mbus.md`
