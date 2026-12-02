import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/live_value.dart';
import 'package:models/plain_entry.dart';
import 'package:models/plain_value.dart';
import 'package:models/quality.dart' as m;
import 'package:wyrm_client/wyrm_client.dart';

/// A sample of `subscribe` as a [LiveValue]: its value typed once, here
/// ([plainOfWire]); every reader switches over the cases of [PlainValue].
LiveValue liveValueOf(Sample s) => LiveValue(
  value: plainOfWire(s.v),
  quality: switch (s.q) {
    Quality.good => m.Quality.good,
    Quality.uncertain => m.Quality.uncertain,
    Quality.bad => m.Quality.bad,
  },
  time: DateTime.fromMicrosecondsSinceEpoch(s.t, isUtc: true),
);

/// A wire value typed: each CBOR kind its case. A map's keys are texts on
/// the wire; a list's and a map's [PlainValue.raw] is made of its items'
/// own, once.
PlainValue plainOfWire(Value? v) => switch (v) {
  null || VNull() => const PlainValue.nothing(),
  VBool(:final v) => PlainValue.flag(v),
  VInt(:final v) => PlainValue.number(v),
  VFloat(:final v) => PlainValue.number(v),
  VStr(:final v) => PlainValue.text(v),
  VBytes(:final v) => PlainValue.bytes(v),
  VArray(:final v) => _list([for (final x in v) plainOfWire(x)]),
  VMap(:final v) => _map([
    for (final MapEntry(:key, :value) in v.entries)
      PlainEntry(key: key, textKey: true, value: plainOfWire(value)),
  ]),
};

PlainValue _list(List<PlainValue> items) => PlainValue.list(
  items: items.lock,
  raw: [for (final x in items) x.raw],
);

PlainValue _map(List<PlainEntry> entries) => PlainValue.map(
  entries: entries.lock,
  raw: <String, Object?>{for (final e in entries) e.key: e.value.raw},
);
