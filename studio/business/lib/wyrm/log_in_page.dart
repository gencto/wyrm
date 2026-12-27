import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/access_token_ask.dart';
import 'package:models/answer_fault.dart';
import 'package:models/found_gateway.dart';
import 'package:models/found_problem.dart';
import 'package:models/known_broker.dart';

import 'broker_addresses.dart';
import 'discovery.dart';
import 'gateway_label.dart';
import 'session.dart';

// What the log-in page shows, computed from the state (studio-rules §3):
// the gateway field and its probe, the recent gateways, the rows found on
// the network and the range to probe. Typed values; the page words them.

/// The gateway field: one URL, or a main and a standby separated by a
/// comma (ADR 0036). The page shows them as two fields.
final class GatewayField {
  const GatewayField._(this.main, this.standby);

  /// The field's text, the demo gateway while it was never written.
  factory GatewayField.of(String? text) {
    final parts = (text ?? defaultGateway)
        .split(',')
        .map((p) => p.trim())
        .toList();
    final standby = parts.length > 1 && parts[1].isNotEmpty ? parts[1] : null;
    return GatewayField._(parts.first, standby);
  }

  /// The main gateway as typed.
  final String main;

  /// The standby gateway as typed; null when none is set.
  final String? standby;

  /// The main gateway's address; null while what is typed is not one.
  GatewayAddress? get mainAddress => parseGateways(main).firstOrNull;

  /// The main gateway's URL; null while what is typed is not one.
  Uri? get mainUri => mainAddress?.uri;

  /// The standby's URL; null without one.
  Uri? get standbyUri =>
      standby == null ? null : parseGateways(standby!).firstOrNull?.uri;

  /// The field with [main] in place of the main gateway.
  String withMain(String? main) => _pair(main, standby);

  /// The field with [standby] in place of the standby gateway.
  String withStandby(String? standby) => _pair(main, standby);

  /// [main] and [standby] in their places: an empty main beside a standby
  /// keeps its slot (`, edge`), so the standby does not become the main
  /// while the user empties the main field to type another.
  static String _pair(String? main, String? standby) =>
      standby == null || standby.isEmpty
      ? main ?? ''
      : '${main ?? ''}, $standby';
}

/// `host:port` of [uri], as the page writes a gateway's address.
String hostPort(Uri uri) => '${uri.host}:${uri.port}';

/// What is known of a gateway before a log-in, as its dot shows it.
enum BrokerReach {
  /// Not probed yet.
  unknown,

  /// A picked row's CA waits for the person's check.
  trustPending,

  /// Cloudflare Access hides it: the page asks for a service token.
  accessAsked,

  /// It answered.
  answered,

  /// It did not answer.
  down,
}

/// The way to a broker, as its line names it.
enum BrokerRoute {
  /// An address of this computer or of a private network.
  local,

  /// Its address behind Cloudflare Tunnel (ADR 0080).
  cloudflare,

  /// Another address: the line shows it.
  other,
}

/// A broker as the log-in page shows it: a row of the person's own, and the
/// card of the one picked.
final class BrokerLine {
  const BrokerLine({
    required this.text,
    required this.label,
    required this.host,
    required this.addresses,
    required this.route,
    required this.reach,
    required this.ms,
    required this.seen,
    required this.keyed,
  });

  /// The field's text that names it: its gateway and its standby.
  final String text;

  /// Its site when Studio knows it, else its label among the others
  /// (`gatewayLabel`).
  final String label;

  /// The host of the address that speaks for it, with the port unless it is
  /// the scheme's own.
  final String host;

  /// How many addresses it has.
  final int addresses;
  final BrokerRoute route;
  final BrokerReach reach;

  /// How long its last answer took, in milliseconds; null without one.
  final int? ms;

  /// When a log-in last succeeded; null when none is known.
  final DateTime? seen;

  /// This computer holds a device key of the person for it.
  final bool keyed;
}

/// The broker [text] names as the page shows it: the address that speaks
/// for it is the one that would be used ([answeredOf]), or the one that
/// Cloudflare Access hides while none answers.
BrokerLine brokerLineOf(
  String text, {
  required IMap<String, KnownBroker> known,
  required IMap<String, String> labels,
  required IMap<String, int> probes,
  required IMap<String, AccessTokenAsk> asks,
  required ISet<String> keyed,
}) {
  final addresses = brokerAddresses(text, known);
  final main = addresses.firstOrNull;
  final broker = main == null ? null : known[main.origin];
  final best = answeredOf(addresses, probes);
  final asked = addresses.where((g) => asks.containsKey(g.origin)).firstOrNull;
  final ms = best == null ? null : probes[best.origin];
  final answered = ms != null && ms >= 0;
  final silent = addresses.every((g) => probes[g.origin] == -1);
  final speaks = answered ? best : asked ?? best;
  return BrokerLine(
    text: text,
    label: main == null ? text : labels[main.origin] ?? shortHost(main.uri),
    host: speaks == null ? text : _hostOf(speaks.uri),
    addresses: addresses.length,
    route: switch (speaks) {
      null => BrokerRoute.other,
      final g when g.origin == broker?.tunnel => BrokerRoute.cloudflare,
      final g when isLocalAddress(g.uri) => BrokerRoute.local,
      _ => BrokerRoute.other,
    },
    reach: answered
        ? BrokerReach.answered
        : !silent || main == null
        ? BrokerReach.unknown
        : asked != null
        ? BrokerReach.accessAsked
        : BrokerReach.down,
    ms: answered ? ms : null,
    seen: broker == null || broker.at <= 0
        ? null
        : DateTime.fromMillisecondsSinceEpoch(broker.at * 1000),
    keyed: keyed.contains(main?.origin),
  );
}

String _hostOf(Uri uri) => uri.hasPort ? hostPort(uri) : uri.host;

/// An address of a broker that did not answer, and why.
final class SilentAddress {
  const SilentAddress({required this.host, required this.why});

  final String host;
  final AnswerFault? why;
}

/// The addresses of the broker in the field [text], each with why it is
/// silent ([faults], by origin).
List<SilentAddress> silentAddressesOf(
  String text, {
  required IMap<String, KnownBroker> known,
  required IMap<String, AnswerFault> faults,
}) => [
  for (final g in brokerAddresses(text, known))
    SilentAddress(host: _hostOf(g.uri), why: faults[g.origin]),
];

/// A broker found on this network that is none of the person's own.
final class FoundRow {
  const FoundRow({
    required this.site,
    required this.host,
    required this.version,
    required this.fresh,
    required this.problem,
    required this.detail,
    required this.why,
    required this.enabled,
  });

  final String site;

  /// `host:port` of the host that answered (the site when none did).
  final String host;

  /// The wyrmd version, when it said.
  final String? version;

  /// A CA not known here: its code is checked first.
  final bool fresh;

  /// Why it cannot be picked, with its [detail]; null when it can.
  final FoundProblem? problem;
  final String detail;

  /// Why `/api/info` gave nothing, when that is the problem.
  final AnswerFault? why;

  /// It can be picked.
  final bool enabled;
}

String? _originOf(String? url) => parseGateways(url ?? '').firstOrNull?.origin;

/// The rows of [found] that are none of the person's own brokers
/// ([recent], with what is [known] of them), usable first, then by site.
List<FoundRow> foundRowsOf(
  Iterable<FoundGateway> found, {
  required IList<String> recent,
  IMap<String, KnownBroker> known = const IMapConst({}),
}) {
  final proven = known.where((_, b) => b.proven);
  final own = {
    for (final r in recent)
      for (final g in brokerAddresses(r, proven)) g.origin,
  };
  final rows = found.where((r) => !own.contains(_originOf(r.url))).toList()
    ..sort((a, b) {
      final ua = a.problem == null ? 0 : 1;
      final ub = b.problem == null ? 0 : 1;
      return ua != ub ? ua - ub : a.site.compareTo(b.site);
    });
  return [
    for (final r in rows)
      FoundRow(
        site: r.site,
        host: r.hosts.isEmpty ? r.site : r.hosts.first,
        version: r.version == null || r.version!.isEmpty ? null : r.version,
        fresh: r.tls && !r.known && r.knownAs == null && r.problem == null,
        problem: r.problem,
        detail: r.detail ?? '',
        why: r.why,
        enabled: r.problem == null && r.url != null,
      ),
  ];
}

/// The port *Probe a range* uses until one is typed: the port of the
/// gateway in the [field], else the gateway's default.
int defaultProbePortOf(String? field) =>
    parseGateways(field ?? '').firstOrNull?.uri.port ?? defaultGatewayPort;

/// The port a WYRM gateway listens on by default.
const defaultGatewayPort = 8446;

/// What is wrong with [range]; null when it can be probed.
RangeFault? rangeFaultOf(String range) {
  try {
    rangeAddresses(range);
    return null;
  } on RangeFormatException catch (e) {
    return e.fault;
  }
}

/// The port of *Probe a range*, or null when [port] is not one (1–65535).
int? probePortOf(String port) {
  final p = int.tryParse(port);
  return p == null || p < 1 || p > 65535 ? null : p;
}

/// `user:olena@plant` → `olena`.
String userNameOf(String subject) {
  final name = subject.startsWith('user:') ? subject.substring(5) : subject;
  final at = name.indexOf('@');
  return at < 0 ? name : name.substring(0, at);
}

/// A gateway that Cloudflare Access hides (ADR 0080), and what Access waits
/// for.
final class AccessAsked {
  const AccessAsked({
    required this.origin,
    required this.host,
    required this.ask,
  });

  final String origin;
  final String host;
  final AccessTokenAsk ask;
}
