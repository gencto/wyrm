import 'dart:convert';
import 'dart:typed_data';

import 'package:wyrm_client/wyrm_client.dart';

/// [v] (a wire value as plain Dart) as indented JSON, for showing and for
/// a file; bytes as [jsonOfBytes].
String prettyJson(Object? v) =>
    JsonEncoder.withIndent('  ', (o) => '$o').convert(_jsonOf(v));

/// Bytes in JSON: `{"$hex": "<hex>"}`, the one form a reader of the broker
/// turns back into bytes (the storage's `import`, `crates/wyrm-storage`
/// json.rs). A driver branch has no form for bytes.
Map<String, String> jsonOfBytes(Uint8List b) => {r'$hex': hexOf(b)};

/// [v] with its bytes as JSON. They are replaced before the encoder runs:
/// to it a [Uint8List] is a list of numbers.
Object? _jsonOf(Object? v) => switch (v) {
  Uint8List() => jsonOfBytes(v),
  List() => [for (final e in v) _jsonOf(e)],
  Map() => {for (final e in v.entries) e.key: _jsonOf(e.value)},
  _ => v,
};
