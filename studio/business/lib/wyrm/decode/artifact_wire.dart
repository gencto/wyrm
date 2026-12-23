import 'dart:convert';
import 'dart:typed_data';

import 'package:models/views_density.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../mappers/values.dart';
import 'view_data.dart';

// `wyrm-bridge/1` (ADR 0058, docs/design/specs/artifacts.md): the JSON
// texts an artifact's page and its host exchange, read and written here and
// nowhere else. What the page sends is hostile until it is one of the
// requests below.

/// Why the host refuses a request of a page. The page sees [wire].
enum ArtifactError {
  /// The request does not read, or lacks what it needs.
  badRequest('bad_request'),

  /// Not a plain full key of a node.
  badKey('bad_key'),

  /// Outside what the project declares for the page.
  notAllowed('not_allowed'),

  /// Writes are off: for this artifact, this project or the whole site.
  writesOff('writes_off'),

  /// A write already waits for the person, or too many reads run.
  busy('busy'),

  /// The person said no.
  declined('declined'),

  /// More than the host serves.
  tooLarge('too_large'),
  tooMany('too_many'),

  /// The broker refused it: the viewer has no right.
  denied('denied'),

  /// No such node, or it does not have this.
  notFound('not_found'),

  /// The broker or the gateway did not answer, or refused for another
  /// reason.
  failed('failed');

  const ArtifactError(this.wire);

  final String wire;
}

/// The refusal of the broker [e] as a page is told it.
ArtifactError artifactErrorOf(Object e) => switch (e) {
  WyrmException(:final status) => switch (status.known) {
    Status.permissionDenied => ArtifactError.denied,
    Status.notFound || Status.notSupported => ArtifactError.notFound,
    Status.invalidParameter ||
    Status.invalidMessage ||
    Status.outOfRange => ArtifactError.badRequest,
    Status.busy ||
    Status.rateLimited ||
    Status.resourceExhausted => ArtifactError.busy,
    _ => ArtifactError.failed,
  },
  _ => ArtifactError.failed,
};

/// A message of a page, read.
sealed class ArtifactMessage {
  const ArtifactMessage();
}

/// What a page asks for. [id] names the answer.
sealed class ArtifactRequest extends ArtifactMessage {
  const ArtifactRequest(this.id);

  final int id;
}

/// The page's script runs: the host tells it its size.
final class ArtifactHello extends ArtifactRequest {
  const ArtifactHello(super.id);
}

/// Follow the values of [keys], or let them go when not [on].
final class ArtifactFollow extends ArtifactRequest {
  const ArtifactFollow(super.id, this.keys, {required this.on});

  final List<String> keys;
  final bool on;
}

/// Follow the children of [key], or let them go when not [on].
final class ArtifactList extends ArtifactRequest {
  const ArtifactList(super.id, this.key, {required this.on});

  final String key;
  final bool on;
}

/// The recorded values of [key] over the last [range].
final class ArtifactHistory extends ArtifactRequest {
  const ArtifactHistory(
    super.id,
    this.key, {
    required this.range,
    this.rollup,
    this.interval,
    this.limit,
  });

  final String key;
  final Duration range;
  final HistoryAgg? rollup;

  /// `<n>s|m|h|d|w`.
  final String? interval;
  final int? limit;
}

/// The table of the stored query [query] (`dql:<name>`).
final class ArtifactQuery extends ArtifactRequest {
  const ArtifactQuery(super.id, this.query, {this.from, this.limit});

  final String query;
  final int? from;
  final int? limit;
}

/// A write: the person is asked first.
sealed class ArtifactWrite extends ArtifactRequest {
  const ArtifactWrite(super.id, this.key);

  final String key;

  /// What is written, as JSON.
  Object? get payload;
}

final class ArtifactSet extends ArtifactWrite {
  const ArtifactSet(super.id, super.key, this.value);

  final Object value;

  @override
  Object get payload => value;
}

final class ArtifactInvoke extends ArtifactWrite {
  const ArtifactInvoke(super.id, super.key, this.action, this.args);

  final String action;
  final Map<String, Object?> args;

  @override
  Object? get payload => args;
}

/// A message the host answers with `bad_request`; [id] null: it has none,
/// so nothing can be answered.
final class ArtifactUnread extends ArtifactMessage {
  const ArtifactUnread(this.id);

  final int? id;
}

/// The names of the requests on the wire.
enum _Op {
  hello,
  subscribe,
  unsubscribe,
  list,
  unlist,
  history,
  query,
  set,
  invoke;

  static _Op? of(Object? name) =>
      values.where((o) => o.name == name).firstOrNull;
}

/// The largest number JavaScript counts exactly.
const _maxId = 9007199254740991;

/// How deep a message may nest: what reads and writes JSON here calls
/// itself once for each level.
const _depth = 32;

bool _tooDeep(String text) {
  var depth = 0;
  var quoted = false;
  for (var i = 0; i < text.length; i++) {
    switch (text[i]) {
      case r'\' when quoted:
        i++;
      case '"':
        quoted = !quoted;
      case '[' || '{' when !quoted:
        if (++depth > _depth) {
          return true;
        }
      case ']' || '}' when !quoted:
        depth--;
    }
  }
  return false;
}

/// [text], a message of a page, as a request, or as one that does not
/// read.
ArtifactMessage artifactMessageOf(String text) {
  if (_tooDeep(text)) {
    return const ArtifactUnread(null);
  }
  final Object? json;
  try {
    json = jsonDecode(text);
  } on FormatException {
    return const ArtifactUnread(null);
  }
  if (json is! Map<String, Object?>) {
    return const ArtifactUnread(null);
  }
  final id = switch (json['id']) {
    final int n when n >= 0 && n <= _maxId => n,
    _ => null,
  };
  if (id == null) {
    return const ArtifactUnread(null);
  }
  final key = switch (json['key']) {
    final String k => k,
    _ => null,
  };
  final read = switch (_Op.of(json['op'])) {
    null => null,
    _Op.hello => ArtifactHello(id),
    final op && (_Op.subscribe || _Op.unsubscribe) => switch (json['keys']) {
      final List<Object?> l when l.every((k) => k is String) => ArtifactFollow(
        id,
        l.whereType<String>().toList(),
        on: op == _Op.subscribe,
      ),
      _ => null,
    },
    final op && (_Op.list || _Op.unlist) =>
      key == null ? null : ArtifactList(id, key, on: op == _Op.list),
    _Op.history => key == null ? null : _historyOf(id, key, json),
    _Op.query => switch ((json['query'], json['from'], json['limit'])) {
      (final String q, final int? from, final int? limit)
          when (from ?? 0) >= 0 && (limit ?? 1) > 0 =>
        ArtifactQuery(id, q, from: from, limit: limit),
      _ => null,
    },
    _Op.set => switch (json['value']) {
      final Object v when key != null && _finite(v) => ArtifactSet(id, key, v),
      _ => null,
    },
    _Op.invoke => switch ((json['action'], json['args'])) {
      (final String a, null) when key != null => ArtifactInvoke(
        id,
        key,
        a,
        const {},
      ),
      (final String a, final Map<String, Object?> args)
          when key != null && _finite(args) =>
        ArtifactInvoke(id, key, a, args),
      _ => null,
    },
  };
  return read ?? ArtifactUnread(id);
}

/// Whether JSON has a form for [v], which was read from JSON: no number
/// in it is past the largest one (`1e999` reads as infinity). What is
/// written has to be written again: for the person, and for the broker.
bool _finite(Object? v) => switch (v) {
  final double d => d.isFinite,
  final List<Object?> l => l.every(_finite),
  final Map<Object?, Object?> m => m.values.every(_finite),
  _ => true,
};

final _span = RegExp(r'^([1-9][0-9]{0,4})([smhdw])$');

/// `<n>s|m|h|d|w` as a duration; null for anything else.
Duration? artifactSpanOf(String text) {
  final m = _span.firstMatch(text);
  final n = int.tryParse(m?[1] ?? '');
  if (m == null || n == null) {
    return null;
  }
  return switch (m[2]) {
    's' => Duration(seconds: n),
    'm' => Duration(minutes: n),
    'h' => Duration(hours: n),
    'd' => Duration(days: n),
    _ => Duration(days: 7 * n),
  };
}

ArtifactHistory? _historyOf(int id, String key, Map<String, Object?> json) {
  final range = switch (json['range']) {
    final String r => artifactSpanOf(r),
    _ => null,
  };
  final (rollup, interval, limit) = (
    json['rollup'],
    json['interval'],
    json['limit'],
  );
  final agg = rollup is String ? HistoryAgg.fromWire(rollup) : null;
  final window = interval is String && artifactSpanOf(interval) != null
      ? interval
      : null;
  if (range == null ||
      (rollup != null && agg == null) ||
      (interval != null && window == null) ||
      (agg == null) != (window == null) ||
      (limit != null && (limit is! int || limit < 1))) {
    return null;
  }
  return ArtifactHistory(
    id,
    key,
    range: range,
    rollup: agg,
    interval: window,
    limit: limit is int ? limit : null,
  );
}

/// What a page is told of the value of a key.
final class ArtifactValue {
  const ArtifactValue({
    this.value,
    this.quality,
    this.t,
    this.unit,
    this.decimals,
    this.error,
  });

  final Object? value;

  /// Null: there is no value.
  final Quality? quality;

  /// Microseconds since the Unix epoch.
  final int? t;
  final String? unit;
  final int? decimals;
  final ArtifactError? error;

  /// The same value with the unit and the decimals of its key.
  ArtifactValue withMeta(ViewMeta? meta) => ArtifactValue(
    value: value,
    quality: quality,
    t: t,
    unit: meta?.unit,
    decimals: meta?.decimals,
    error: error,
  );

  Map<String, Object?> get _wire => {
    'v': value,
    'q': quality?.name ?? 'none',
    't': _ms(t),
    'unit': ?unit,
    'decimals': ?decimals,
    'error': ?error?.wire,
  };
}

/// One child of a listed node, as a page is told it.
final class ArtifactChild {
  const ArtifactChild({
    required this.name,
    required this.key,
    required this.node,
    this.display,
    this.type,
    this.unit,
    this.writable = false,
  });

  /// [child] of [parent]; with [named] only that it is there, not what it
  /// is (the page may read something below it, not itself).
  factory ArtifactChild.of(String parent, Child child, {bool named = false}) {
    final m = child.meta;
    return ArtifactChild(
      name: child.name,
      key: '$parent/${child.name}',
      node: m.ty == null,
      display: named ? null : m.displayName,
      type: named ? null : m.ty?.wire,
      unit: named ? null : m.unit?.toString(),
      writable: !named && (m.writable ?? .never) != .never,
    );
  }

  final String name;
  final String key;

  /// A node with children of its own, not a value.
  final bool node;
  final String? display;
  final String? type;
  final String? unit;
  final bool writable;

  Map<String, Object?> get _wire => {
    'name': name,
    'key': key,
    'node': node,
    'display': ?display,
    'type': ?type,
    'unit': ?unit,
    if (writable) 'writable': true,
  };
}

num? _ms(int? us) => us == null ? null : us / 1000;

/// The answer to the request [id].
String artifactAnswer(int id, [Object? result]) =>
    jsonEncode({'id': id, 'ok': result});

/// The refusal of the request [id].
String artifactRefusal(int id, ArtifactError error) =>
    jsonEncode({'id': id, 'error': error.wire});

/// Values that changed, by key.
String artifactValues(Map<String, ArtifactValue> values) => jsonEncode({
  'ev': 'values',
  'values': {for (final e in values.entries) e.key: e.value._wire},
});

/// The children of [key] now, or why there are none.
String artifactChildren(
  String key,
  Iterable<ArtifactChild> children, {
  ArtifactError? error,
}) => jsonEncode({
  'ev': 'list',
  'key': key,
  'children': [for (final c in children) c._wire],
  'error': ?error?.wire,
});

/// The size of the page's frame and the density of the view around it.
final class ArtifactLayout {
  const ArtifactLayout({
    required this.width,
    required this.height,
    required this.density,
    required this.dark,
  });

  final double width;
  final double height;

  final ViewsDensity density;
  final bool dark;

  String get message => jsonEncode({
    'ev': 'layout',
    'width': width.round(),
    'height': height.round(),
    'density': density.name,
    'theme': dark ? 'dark' : 'light',
  });

  @override
  bool operator ==(Object other) =>
      other is ArtifactLayout && other.message == message;

  @override
  int get hashCode => message.hashCode;
}

/// The rows of a history as a page is told them.
Object artifactRows(Iterable<HistRow> rows) => [
  for (final r in rows)
    {'t': _ms(r.t), 'v': artifactJsonOf(r.v), 'q': ?r.q?.name},
];

/// [v] as JSON: bytes as base64 text, a number JSON has no form for as
/// null.
Object? artifactJsonOf(Value? v) => _plain(toDart(v));

Object? _plain(Object? v) => switch (v) {
  final Uint8List b => base64Encode(b),
  final double d when !d.isFinite => null,
  final List<Object?> l => [for (final e in l) _plain(e)],
  final Map<Object?, Object?> m => {
    for (final e in m.entries) '${e.key}': _plain(e.value),
  },
  _ => v,
};

/// The arguments of `get_table` of a stored query: [limit] rows, those
/// after the row [from].
VMap artifactTableArgs({required int limit, int? from}) =>
    VMap({if (from != null) 'from': VInt(from), 'limit': VInt(limit)});
