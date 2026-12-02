import 'dart:convert';
import 'dart:typed_data';

import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/json_value.dart';
import 'package:models/plain_entry.dart';
import 'package:models/plain_value.dart';

// A value as a viewer shows it, typed: a plain Dart value (a table's cell,
// a text read as JSON) or a JSON value of the flow engine, read here once
// into a [PlainValue] the viewer and the table grid switch over; and a
// [PlainValue] as JSON, for the readers that take only JSON.

/// [v] typed. Bytes are bytes (a list of numbers in JSON stays a list), a
/// map keeps its keys in order as texts (a key that is not one is marked),
/// anything else is [PlainValueOther]. A map or a list is read once: the
/// same instance gives the same [PlainValue].
PlainValue plainValueOf(Object? v) => switch (v) {
  null => const PlainValue.nothing(),
  final bool b => PlainValue.flag(b),
  final num n => PlainValue.number(n),
  final String s => PlainValue.text(s),
  // before the list: bytes are a list of numbers to Dart
  final Uint8List b => PlainValue.bytes(b),
  final Map<Object?, Object?> m => _plains[m] ??= PlainValue.map(
    entries: [
      for (final MapEntry(:key, :value) in m.entries)
        PlainEntry(
          key: '$key',
          textKey: key is String,
          value: plainValueOf(value),
        ),
    ].lock,
    raw: m,
  ),
  final List<Object?> l => _plains[l] ??= PlainValue.list(
    items: [for (final x in l) plainValueOf(x)].lock,
    raw: l,
  ),
  final Object o => PlainValue.other(
    text: '$o',
    type: o.runtimeType.toString(),
    raw: o,
  ),
};

final _plains = Expando<PlainValue>('plain values');

/// [text] read as JSON, typed; null when it is no JSON.
PlainValue? plainJsonOf(String text) {
  try {
    return plainValueOf(jsonDecode(text));
  } on FormatException {
    return null;
  }
}

/// A JSON value (a port's value of the flow engine) typed as a sample's
/// value: each JSON case its own; its [PlainValue.raw] is the JSON's. A
/// list or a map is typed once: the same JSON gives the same instance.
PlainValue plainOfJson(JsonValue v) => switch (v) {
  JsonList() || JsonMap() => _ofJson[v] ??= _plainOfJson(v),
  _ => _plainOfJson(v),
};

final _ofJson = Expando<PlainValue>('plain of json');

PlainValue _plainOfJson(JsonValue v) => switch (v) {
  JsonNull() => const PlainValue.nothing(),
  JsonBool(:final value) => PlainValue.flag(value),
  JsonNumber(:final value) => PlainValue.number(value),
  JsonText(:final text) => PlainValue.text(text),
  JsonList(:final items, :final raw) => PlainValue.list(
    items: [for (final x in items) plainOfJson(x)].lock,
    raw: raw,
  ),
  JsonMap(:final fields, :final raw) => PlainValue.map(
    entries: [
      for (final MapEntry(:key, :value) in fields.entries)
        PlainEntry(key: key, textKey: true, value: plainOfJson(value)),
    ].lock,
    raw: raw,
  ),
};

/// [v] as JSON; null when it holds bytes or a value that is no JSON, or
/// nests deeper than [JsonValue.maxDepth]. A key that was no text is
/// written as its text, as JSON writes one.
JsonValue? jsonOfPlain(PlainValue v) => _jsonAt(v, 0);

JsonValue? _jsonAt(PlainValue v, int depth) {
  if (depth > JsonValue.maxDepth) {
    return null;
  }
  switch (v) {
    case PlainValueNothing():
      return const JsonNull();
    case PlainValueFlag(:final value):
      return JsonBool(value);
    case PlainValueNumber(:final value):
      return JsonNumber(value);
    case PlainValueText(:final text):
      return JsonText(text);
    case PlainValueBytes() || PlainValueOther():
      return null;
    case PlainValueList(:final items):
      final out = <JsonValue>[];
      for (final x in items) {
        final j = _jsonAt(x, depth + 1);
        if (j == null) {
          return null;
        }
        out.add(j);
      }
      return JsonList.items(out.lock);
    case PlainValueMap(:final entries):
      final out = <String, JsonValue>{};
      for (final e in entries) {
        final j = _jsonAt(e.value, depth + 1);
        if (j == null) {
          return null;
        }
        out[e.key] = j;
      }
      return JsonMap.fields(out.lock);
  }
}
