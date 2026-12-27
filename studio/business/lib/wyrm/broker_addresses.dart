import 'dart:async';
import 'dart:io';

import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/known_broker.dart';

import 'session.dart';

// One broker, several addresses (docs/design/specs/login.md §3.1): the main
// gateway and the standby as typed, and the address behind Cloudflare
// Tunnel that a session of it named (ADR 0080). A person picks the broker;
// which address is used is decided here.

/// The addresses of the broker the gateway field [text] names, in the order
/// of preference: the main, the standby, and through Cloudflare last.
List<GatewayAddress> brokerAddresses(
  String text,
  IMap<String, KnownBroker> known,
) {
  final typed = parseGateways(text);
  final tunnel = typed.isEmpty ? null : known[typed.first.origin]?.tunnel;
  return [
    ...typed,
    for (final g in parseGateways(tunnel ?? ''))
      if (typed.every((t) => t.origin != g.origin)) g,
  ];
}

/// The entry of [recent] that [text] is another address of: a broker's
/// tunnel address typed or found names the broker already in the list, once
/// it is proven to be that broker (`KnownBroker.proven`).
/// [text] itself for every other one.
String brokerTextOf(
  String text,
  IList<String> recent,
  IMap<String, KnownBroker> known,
) {
  if (parseGateways(text) case [final only]) {
    for (final r in recent) {
      final main = parseGateways(r).firstOrNull;
      final broker = main == null ? null : known[main.origin];
      if (broker != null &&
          broker.proven &&
          main?.origin != only.origin &&
          broker.tunnel == only.origin) {
        return r;
      }
    }
  }
  return text;
}

/// The address of [addresses] to use by what the probes found
/// (`login.probes`): the first that answered, else the first.
GatewayAddress? answeredOf(
  List<GatewayAddress> addresses,
  IMap<String, int> probes,
) =>
    addresses.where((g) => (probes[g.origin] ?? -1) >= 0).firstOrNull ??
    addresses.firstOrNull;

/// [uri] is on this computer or in a private network, by its host alone: a
/// loopback or private address, a name without dots, or one of the names
/// that are never on the internet.
bool isLocalAddress(Uri uri) {
  final host = uri.host.toLowerCase();
  final ip = InternetAddress.tryParse(host);
  if (ip == null) {
    return !host.contains('.') ||
        const [
          '.local',
          '.localhost',
          '.lan',
          '.internal',
          '.home.arpa',
        ].any(host.endsWith);
  }
  final b = ip.rawAddress;
  return ip.isLoopback ||
      ip.isLinkLocal ||
      (b.length == 4
          ? b[0] == 10 ||
                (b[0] == 172 && b[1] >= 16 && b[1] < 32) ||
                (b[0] == 192 && b[1] == 168)
          : b[0] & 0xfe == 0xfc);
}

/// The addresses of a broker asked side by side. [first] ends once the best
/// one is known: every address before it is silent, or [grace] went by
/// since the first answer, so a home address that never answers from
/// elsewhere does not hold up the one that did. [all] ends with the last.
final class BrokerProbe {
  BrokerProbe(
    WyrmLogin login,
    this.addresses, {
    this.grace = const Duration(seconds: 1),
  }) {
    all = Future.wait([for (final g in addresses) _ask(login, g)]);
  }

  final List<GatewayAddress> addresses;
  final Duration grace;

  /// What is known by now, by origin.
  final found = <String, GatewayProbe>{};

  late final Future<void> all;
  final _first = Completer<void>();
  Timer? _grace;

  Future<void> get first => _first.future;

  /// The address to use: the most preferred of those that answered; null
  /// for none.
  GatewayAddress? get best =>
      addresses.where((g) => found[g.origin]?.answered ?? false).firstOrNull;

  /// [addresses] with [best] in front.
  List<GatewayAddress> get order => switch (best) {
    final b? => [
      b,
      for (final g in addresses)
        if (g != b) g,
    ],
    null => addresses,
  };

  Future<void> _ask(WyrmLogin login, GatewayAddress g) async {
    found[g.origin] = await login.probe(g);
    if (_first.isCompleted) {
      return;
    }
    final b = best;
    final settled = b == null
        ? addresses.every((a) => found.containsKey(a.origin))
        : addresses
              .takeWhile((a) => a != b)
              .every((a) => found.containsKey(a.origin));
    if (settled) {
      _end();
    } else if (b != null) {
      _grace ??= Timer(grace, _end);
    }
  }

  void _end() {
    _grace?.cancel();
    if (!_first.isCompleted) {
      _first.complete();
    }
  }
}
