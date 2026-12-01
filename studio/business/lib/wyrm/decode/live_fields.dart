import 'package:models/plain_value.dart';

import 'decoded.dart';

// One field of a live value (a [PlainValue], as `LiveValue.value` holds
// it), decoded to its type. A field that has not arrived (null) or holds
// nothing is a valid absence; a value of another shape is [Invalid] with
// its field.

/// A number.
Decoded<num?> liveNumber(PlainValue? v, String shape, String field) =>
    switch (v) {
      null || PlainValueNothing() => const Valid(null),
      PlainValueNumber(:final value) => Valid(value),
      _ => Invalid(shape, field, 'not a number'),
    };

/// A whole number (a whole float too).
Decoded<int?> liveInt(PlainValue? v, String shape, String field) => switch (v) {
  null || PlainValueNothing() => const Valid(null),
  PlainValueNumber(:final value) when value is int => Valid(value),
  PlainValueNumber(:final value)
      when value.isFinite && value == value.truncateToDouble() =>
    Valid(value.toInt()),
  _ => Invalid(shape, field, 'not a whole number'),
};

/// A text.
Decoded<String?> liveText(PlainValue? v, String shape, String field) =>
    switch (v) {
      null || PlainValueNothing() => const Valid(null),
      PlainValueText(:final text) => Valid(text),
      _ => Invalid(shape, field, 'not a text'),
    };

/// A bool.
Decoded<bool?> liveBool(PlainValue? v, String shape, String field) =>
    switch (v) {
      null || PlainValueNothing() => const Valid(null),
      PlainValueFlag(:final value) => Valid(value),
      _ => Invalid(shape, field, 'not a bool'),
    };

/// A moment written as ISO 8601 text (empty: none).
Decoded<DateTime?> liveTime(PlainValue? v, String shape, String field) =>
    switch (v) {
      null ||
      PlainValueNothing() ||
      PlainValueText(text: '') => const Valid(null),
      PlainValueText(:final text) => switch (DateTime.tryParse(text)) {
        final t? => Valid(t),
        null => Invalid(shape, field, 'not an ISO 8601 time'),
      },
      _ => Invalid(shape, field, 'not a text'),
    };

/// A wire name, read by [fromWire], or a missing value.
Decoded<E?> liveName<E>(
  PlainValue? v,
  E? Function(String wire) fromWire,
  String shape,
  String field,
) => switch (v) {
  null || PlainValueNothing() => const Valid(null),
  PlainValueText(:final text) => switch (fromWire(text)) {
    final e? => Valid(e),
    null => Invalid(shape, field, 'not a known name'),
  },
  _ => Invalid(shape, field, 'not a text'),
};

/// The fields of a map by key; null when [v] is no map.
Map<String, PlainValue>? liveFields(PlainValue? v) => switch (v) {
  PlainValueMap(:final entries) => {for (final e in entries) e.key: e.value},
  _ => null,
};
