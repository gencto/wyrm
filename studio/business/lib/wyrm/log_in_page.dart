import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/access_token_ask.dart';
import 'package:models/answer_fault.dart';
import 'package:models/ca_pin.dart';
import 'package:models/found_gateway.dart';
import 'package:models/found_problem.dart';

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

  /// `host:port` of the main gateway; what is typed while it is not a URL.
  String get mainHost => switch (mainUri) {
    final u? => hostPort(u),
    null => main,
  };

  /// `host:port` of the standby; null without one.
  String? get standbyHost => switch (standbyUri) {
    final u? => hostPort(u),
    null => null,
  };

  /// The main gateway speaks TLS.
  bool get https => mainUri?.isScheme('https') ?? false;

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

  /// The standby first: *Use the standby*.
  String get swapped => _join(standby, main);

  static String _join(String? a, String? b) => [
    if (a != null && a.isNotEmpty) a,
    if (b != null && b.isNotEmpty) b,
  ].join(', ');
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

/// The reach of a probe kept in `login.probes` (milliseconds, -1 for no
/// answer); [BrokerReach.unknown] for none. Cloudflare Access that
/// answered in its place ([asked]) is no silence.
BrokerReach reachOf(int? ms, {bool asked = false}) => switch (ms) {
  null => BrokerReach.unknown,
  _ when asked => BrokerReach.accessAsked,
  -1 => BrokerReach.down,
  _ => BrokerReach.answered,
};

/// The probe that speaks for a broker of [gateways]: of the first that
/// answered, since that one is logged in to; without one, the main's.
int? probeOf(List<GatewayAddress> gateways, IMap<String, int> probes) {
  final found = [for (final g in gateways) probes[g.origin]];
  return found.where((ms) => ms != null && ms >= 0).firstOrNull ??
      found.firstOrNull;
}

/// A broker as the log-in page shows it: a row of the person's own, and the
/// card of the one picked.
final class BrokerLine {
  const BrokerLine({
    required this.text,
    required this.label,
    required this.host,
    required this.withStandby,
    required this.reach,
    required this.ms,
    required this.current,
  });

  /// The field's text that names it: its gateway and its standby.
  final String text;

  /// Its site when it was found on the network, else its label among the
  /// others (`gatewayLabel`).
  final String label;

  /// `host:port` of its main gateway.
  final String host;
  final bool withStandby;
  final BrokerReach reach;

  /// How long its last answer took, in milliseconds; null without one.
  final int? ms;

  /// The field holds it.
  final bool current;
}

/// The brokers of [recent] as rows: [labels], [probes] and [asks] (of
/// Cloudflare Access) by origin, and the [field]'s text to mark the
/// current one.
List<BrokerLine> brokersOf(
  IList<String> recent, {
  required IMap<String, String> labels,
  required IMap<String, int> probes,
  required IMap<String, AccessTokenAsk> asks,
  required String? field,
}) => [
  for (final r in recent)
    if (parseGateways(r) case [final u, ...final others])
      BrokerLine(
        text: r,
        label: labels[u.origin] ?? shortHost(u.uri),
        host: hostPort(u.uri),
        withStandby: others.isNotEmpty,
        reach: switch (probeOf([u, ...others], probes)) {
          final ms? when ms >= 0 => BrokerReach.answered,
          final ms => reachOf(ms, asked: asks.containsKey(u.origin)),
        },
        ms: switch (probeOf([u, ...others], probes)) {
          final ms? when ms >= 0 => ms,
          _ => null,
        },
        current: r == field?.trim(),
      ),
];

/// What the footer's TLS line says of the field's gateway.
sealed class TlsLine {
  const TlsLine();
}

/// The CA of the picked row [site] is not trusted yet.
final class TlsNotTrusted extends TlsLine {
  const TlsNotTrusted(this.site);
  final String site;
}

/// Its CA is pinned, for [site].
final class TlsPinned extends TlsLine {
  const TlsPinned(this.site);
  final String site;
}

/// An `https` gateway: the certificate of [site]'s CA.
final class TlsCertificate extends TlsLine {
  const TlsCertificate(this.site);
  final String site;
}

/// What is known of a found row's CA (its note after the version).
sealed class FoundKnown {
  const FoundKnown();
}

/// Plain HTTP on this computer: no CA at all.
final class FoundPlain extends FoundKnown {
  const FoundPlain();
}

/// Its CA is pinned, for [site].
final class FoundPinned extends FoundKnown {
  const FoundPinned(this.site);
  final String site;
}

/// This computer trusts its certificate.
final class FoundTrusted extends FoundKnown {
  const FoundTrusted();
}

/// Signed by the CA pinned for [site].
final class FoundKnownAs extends FoundKnown {
  const FoundKnownAs(this.site);
  final String site;
}

/// Its own CA, not known here: check the code first.
final class FoundFresh extends FoundKnown {
  const FoundFresh();
}

/// A found gateway as its row in *Find on this network* shows it.
final class FoundRow {
  const FoundRow({
    required this.site,
    required this.tags,
    required this.host,
    required this.standbyHost,
    required this.version,
    required this.known,
    required this.problem,
    required this.detail,
    required this.why,
    required this.up,
    required this.seen,
    required this.selected,
    required this.enabled,
  });

  final String site;
  final List<FoundTag> tags;

  /// `host:port` of the host that answered (the site when none did).
  final String host;

  /// `host:port` of its standby, when it has one.
  final String? standbyHost;

  /// The wyrmd version, when it said.
  final String? version;
  final FoundKnown known;

  /// Why it cannot be picked, with its [detail]; null when it can.
  final FoundProblem? problem;
  final String detail;

  /// Why `/api/info` gave nothing, when that is the problem.
  final AnswerFault? why;

  /// The sites it is a downstream of.
  final List<String> up;

  /// How long ago it was last seen, in whole seconds.
  final Duration seen;

  /// It is the row picked.
  final bool selected;

  /// It can be picked.
  final bool enabled;

  /// A CA not known here: the row is marked new.
  bool get fresh => tags.contains(FoundTag.fresh);
}

/// The rows of [found] at [now], usable first, then by site.
List<FoundRow> foundRowsAt(
  Iterable<FoundGateway> found, {
  required IList<String> recent,
  required IMap<String, CaPin> pins,
  required String? picked,
  required DateTime now,
}) {
  final rows = found.toList()
    ..sort((a, b) {
      final ua = a.problem == null ? 0 : 1;
      final ub = b.problem == null ? 0 : 1;
      return ua != ub ? ua - ub : a.site.compareTo(b.site);
    });
  return [
    for (final r in rows)
      _rowOf(r, recent: recent, pins: pins, picked: picked, now: now),
  ];
}

FoundRow _rowOf(
  FoundGateway r, {
  required IList<String> recent,
  required IMap<String, CaPin> pins,
  required String? picked,
  required DateTime now,
}) {
  final standby = r.standby == null ? null : Uri.tryParse(r.standby!);
  final url = r.url == null ? null : Uri.tryParse(r.url!);
  final pinned = url == null ? null : pins[url.origin];
  final seen = now.millisecondsSinceEpoch - r.seen;
  return FoundRow(
    site: r.site,
    tags: tagsOf(r, recent),
    host: r.hosts.isEmpty ? r.site : r.hosts.first,
    standbyHost: standby == null ? null : hostPort(standby),
    version: r.version == null || r.version!.isEmpty ? null : r.version,
    known: switch (r) {
      _ when !r.tls => const FoundPlain(),
      _ when pinned != null => FoundPinned(
        pinned.site.isEmpty ? r.site : pinned.site,
      ),
      _ when r.known => const FoundTrusted(),
      FoundGateway(:final knownAs?) => FoundKnownAs(knownAs),
      _ => const FoundFresh(),
    },
    problem: r.problem,
    detail: r.detail ?? '',
    why: r.why,
    up: r.up.toList(),
    seen: Duration(seconds: seen < 0 ? 0 : seen ~/ 1000),
    selected: picked == r.site,
    enabled: r.problem == null && r.url != null,
  );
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
