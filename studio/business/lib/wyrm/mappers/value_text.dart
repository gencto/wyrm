import 'dart:convert';

import 'package:models/plain_entry.dart';
import 'package:models/plain_value.dart';

/// A live value (as `LiveValue.value` holds it) as the user reads it.
///
/// - An enum (spec 02 key 3: `~val.v` is the index into [choices]) shows its
///   name; an index out of range shows the number.
/// - A number is rounded for reading (3 decimals, 1 from 100 up, no trailing
///   zeros) and followed by [unit]. A unit is written after a number only,
///   never after an enum, a bool or a text (spec 02 key 2).
/// - A map or a list is JSON; null is `null`.
String valueText(
  PlainValue value, {
  List<String> choices = const [],
  String? unit,
}) => switch (value) {
  PlainValueNumber(value: final n) when choices.isNotEmpty => switch (_whole(
    n,
  )) {
    final i? when i >= 0 && i < choices.length => choices[i],
    _ => _number(n),
  },
  PlainValueNumber(value: final n) when unit != null && unit.isNotEmpty =>
    '${_number(n)} $unit',
  PlainValueNumber(value: final n) => _number(n),
  PlainValueNothing() => 'null',
  PlainValueFlag(:final value) => '$value',
  PlainValueText(:final text) => text,
  PlainValueBytes(:final bytes) => '$bytes',
  PlainValueOther(:final text) => text,
  PlainValueList() || PlainValueMap() => jsonText(value),
};

/// [v] as one line of JSON (bytes as a list of numbers, a key that is no
/// text as its text).
String jsonText(PlainValue v) => switch (v) {
  PlainValueNothing() => 'null',
  PlainValueFlag(:final value) => '$value',
  PlainValueNumber(:final value) => '$value',
  PlainValueText(:final text) => jsonEncode(text),
  PlainValueBytes(:final bytes) => jsonEncode(bytes),
  PlainValueOther(:final text) => jsonEncode(text),
  PlainValueList(:final items) => '[${items.map(jsonText).join(',')}]',
  PlainValueMap(:final entries) => '{${entries.map(_jsonEntry).join(',')}}',
};

String _jsonEntry(PlainEntry e) => '${jsonEncode(e.key)}:${jsonText(e.value)}';

/// A sample's value as a plain text: a text as it is, a number or a flag
/// as Dart writes it, nothing as empty, a map or a list as JSON.
String plainText(PlainValue v) => switch (v) {
  PlainValueNothing() => '',
  PlainValueText(:final text) => text,
  PlainValueNumber(:final value) => '$value',
  PlainValueFlag(:final value) => '$value',
  _ => valueText(v),
};

/// [n] when it is a whole number (a whole float too).
int? _whole(num n) => n is int
    ? n
    : n.isFinite && n == n.truncateToDouble()
    ? n.toInt()
    : null;

String _number(num n) => n is int || !n.isFinite
    ? '$n'
    : n
          .toStringAsFixed(n.abs() >= 100 ? 1 : 3)
          .replaceFirst(RegExp(r'\.?0+$'), '');

/// A date value of the flow engine (microseconds since the Unix epoch, ADR
/// 0044 §3) as the user reads it: the local wall time of this computer,
/// [micros] as whole microseconds of a date, or null: a whole number
/// within 10 000 years either way (a larger number is no date).
int? _dateMicros(PlainValue micros) {
  final us = switch (micros) {
    PlainValueNumber(:final value) => _whole(value),
    _ => null,
  };
  return us == null || us.abs() > 315537897600000000 ? null : us;
}

/// `2026-11-11 12:29:03`, with the milliseconds when it has them. Null for
/// a value that is no whole number or no date.
String? dateText(PlainValue micros) {
  final us = _dateMicros(micros);
  if (us == null) {
    return null;
  }
  final t = DateTime.fromMicrosecondsSinceEpoch(us, isUtc: true).toLocal();
  String two(int n) => n.toString().padLeft(2, '0');
  final ms = t.millisecond == 0
      ? ''
      : '.${t.millisecond.toString().padLeft(3, '0')}';
  return '${t.year}-${two(t.month)}-${two(t.day)} '
      '${two(t.hour)}:${two(t.minute)}:${two(t.second)}$ms';
}

/// The same instant in UTC, ISO 8601 (`2026-11-11T10:29:03Z`), for the
/// value viewer beside [dateText].
String? dateTextUtc(PlainValue micros) {
  final us = _dateMicros(micros);
  if (us == null) {
    return null;
  }
  final t = DateTime.fromMicrosecondsSinceEpoch(us, isUtc: true);
  return '${t.toIso8601String().split('.').first}Z';
}
