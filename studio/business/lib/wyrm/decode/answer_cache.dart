import 'dart:convert';

import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/answer_book.dart';
import 'package:models/live_value.dart';
import 'package:models/node_glyph.dart';
import 'package:models/node_info.dart';
import 'package:models/plain_value.dart';
import 'package:models/quality.dart';
import 'package:models/site_answers.dart';
import 'package:models/site_choice.dart';
import 'package:models/site_relation.dart';
import 'package:wyrm_client/wyrm_client.dart'
    show
        Perm,
        TypeCode,
        VArray,
        VBool,
        VBytes,
        VFloat,
        VInt,
        VMap,
        VNull,
        VStr,
        Value;

import 'live_value.dart';

/// The answer cache on disk (docs/design/specs/offline.md §3): one JSON
/// text per user and gateway. Only what screens read is written, within
/// bounds; what does not read back is dropped, never half-used. A record
/// of another [answersVersion] is dropped whole (no migration).
const answersVersion = 1;

/// The bounds of one record (offline.md §3).
abstract final class AnswerBounds {
  /// Values per site, the newest kept.
  static const values = 2000;

  /// Tree rows per site.
  static const rows = 4000;

  /// The bytes of one value as CBOR; a larger one is not kept.
  static const valueBytes = 4096;

  /// Sites per record, the newest kept.
  static const sites = 16;

  /// Characters of one record; the oldest sites go until it fits.
  static const int record = 2 * 1024 * 1024;

  /// A site kept longer than this is dropped when the record is read.
  static const age = Duration(days: 7);
}

/// [book] as the text of its record, within [AnswerBounds]. Links are not
/// written: they are kept in memory only.
String answersText(AnswerBook book) {
  final sites = book.sites.values.toList()
    ..sort((a, b) => b.savedAt.compareTo(a.savedAt));
  var kept = sites.take(AnswerBounds.sites).toList();
  while (true) {
    final text = jsonEncode({
      'v': answersVersion,
      'choices': [for (final c in book.choices) _choice(c)],
      'sites': [for (final s in kept) _site(s)],
    });
    if (text.length <= AnswerBounds.record || kept.isEmpty) {
      return text;
    }
    kept = kept.sublist(0, kept.length - 1);
  }
}

/// The record [text] as a book; null when it does not read or is of
/// another version. Sites older than [AnswerBounds.age] at [now] are left
/// out, and any entry that does not read.
AnswerBook? answerBookOf(String text, {required DateTime now}) {
  final Object? doc;
  try {
    doc = jsonDecode(text);
  } on FormatException {
    return null;
  }
  if (doc case {
    'v': answersVersion,
    'choices': final List<Object?> choices,
    'sites': final List<Object?> sites,
  }) {
    final oldest = now.subtract(AnswerBounds.age);
    return AnswerBook(
      choices: [for (final c in choices) ?_choiceOf(c)].lock,
      sites: {
        for (final v in sites)
          if (_siteOf(v) case final s? when s.savedAt.isAfter(oldest))
            s.site: s,
      }.lock,
    );
  }
  return null;
}

Map<String, Object?> _choice(SiteChoice c) => {
  's': c.site,
  'r': c.relation.name,
  'via': ?c.via,
  'p': ?c.parent,
  'n': ?c.node,
};

SiteChoice? _choiceOf(Object? v) => switch (v) {
  {'s': final String site, 'r': final String r} => SiteChoice(
    site: site,
    relation: SiteRelation.values.asNameMap()[r] ?? SiteRelation.downstream,
    via: _text(v['via']),
    parent: _text(v['p']),
    node: _text(v['n']),
  ),
  _ => null,
};

Map<String, Object?> _site(SiteAnswers s) {
  final values = s.values.entries.toList()
    ..sort((a, b) => b.value.time.compareTo(a.value.time));
  final kept = <Map<String, Object?>>[];
  for (final e in values) {
    if (kept.length >= AnswerBounds.values) {
      break;
    }
    if (_value(e.key, e.value) case final v?) {
      kept.add(v);
    }
  }
  return {
    's': s.site,
    'at': s.savedAt.toUtc().microsecondsSinceEpoch,
    'vals': kept,
    'rows': [
      for (final k in s.order.take(AnswerBounds.rows))
        if (s.rows[k] case final r?) _row(r),
    ],
    'open': [for (final k in s.expanded) k],
  };
}

SiteAnswers? _siteOf(Object? v) {
  if (v case {
    's': final String site,
    'at': final int at,
    'vals': final List<Object?> vals,
    'rows': final List<Object?> rows,
    'open': final List<Object?> open,
  }) {
    final read = [for (final r in rows) ?_rowOf(r)];
    return SiteAnswers(
      site: site,
      savedAt: DateTime.fromMicrosecondsSinceEpoch(at, isUtc: true),
      values: IMap.fromEntries([for (final x in vals) ?_valueOf(x)]),
      rows: {for (final r in read) r.key: r}.lock,
      order: [for (final r in read) r.key].lock,
      expanded: {for (final k in open) ?_text(k)}.lock,
    );
  }
  return null;
}

/// A value as CBOR in base64; null when it has no wire form (a value
/// Studio made itself) or is larger than [AnswerBounds.valueBytes].
Map<String, Object?>? _value(String key, LiveValue v) {
  final bytes = _wireOf(v.value)?.toCbor();
  if (bytes == null) {
    return null;
  }
  if (bytes.length > AnswerBounds.valueBytes) {
    return null;
  }
  return {
    'k': key,
    't': v.time.toUtc().microsecondsSinceEpoch,
    'q': v.quality.name,
    'v': base64Encode(bytes),
  };
}

MapEntry<String, LiveValue>? _valueOf(Object? v) {
  if (v case {
    'k': final String key,
    't': final int t,
    'q': final String q,
    'v': final String b,
  }) {
    try {
      return MapEntry(
        key,
        LiveValue(
          time: DateTime.fromMicrosecondsSinceEpoch(t, isUtc: true),
          value: plainOfWire(Value.fromCbor(base64Decode(b))),
          quality: Quality.values.asNameMap()[q] ?? Quality.uncertain,
        ),
      );
    } on Object {
      return null;
    }
  }
  return null;
}

Map<String, Object?> _row(NodeInfo n) => {
  'k': n.key,
  'n': n.name,
  'd': ?n.display,
  'ty': ?n.type?.wire,
  'u': ?n.unit,
  'w': ?n.writable?.wire,
  'c': n.hasChildren,
  'h': n.hasHistory,
  'a': n.isAction,
  'is': ?n.profile,
  'g': n.glyph.name,
  if (n.choices.isNotEmpty) 'e': [...n.choices],
};

NodeInfo? _rowOf(Object? v) => switch (v) {
  {'k': final String key, 'n': final String name} => NodeInfo(
    key: key,
    name: name,
    display: _text(v['d']),
    type: switch (v['ty']) {
      final String t => TypeCode.fromWire(t),
      _ => null,
    },
    unit: _text(v['u']),
    writable: switch (v['w']) {
      final String w => Perm.fromWire(w),
      _ => null,
    },
    hasChildren: v['c'] == true,
    hasHistory: v['h'] == true,
    isAction: v['a'] == true,
    profile: _text(v['is']),
    glyph: switch (v['g']) {
      final String g => NodeGlyph.values.asNameMap()[g] ?? NodeGlyph.section,
      _ => NodeGlyph.section,
    },
    choices: switch (v['e']) {
      final List<Object?> e => [for (final c in e) ?_text(c)].lock,
      _ => const IListConst([]),
    },
  ),
  _ => null,
};

String? _text(Object? v) => v is String ? v : null;

/// [v] as a wire value; null for one that has none (a value Studio made,
/// a map with keys that are not texts).
Value? _wireOf(PlainValue v) {
  switch (v) {
    case PlainValueNothing():
      return const VNull();
    case PlainValueFlag(:final value):
      return VBool(value);
    case PlainValueNumber(:final value):
      return value is int ? VInt(value) : VFloat(value.toDouble());
    case PlainValueText(:final text):
      return VStr(text);
    case PlainValueBytes(:final bytes):
      return VBytes(bytes);
    case PlainValueList(:final items):
      final out = <Value>[];
      for (final x in items) {
        final w = _wireOf(x);
        if (w == null) {
          return null;
        }
        out.add(w);
      }
      return VArray(out);
    case PlainValueMap(:final entries):
      final out = <String, Value>{};
      for (final e in entries) {
        final w = e.textKey ? _wireOf(e.value) : null;
        if (w == null) {
          return null;
        }
        out[e.key] = w;
      }
      return VMap(out);
    case PlainValueOther():
      return null;
  }
}
