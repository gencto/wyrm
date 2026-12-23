import 'dart:convert';

import 'package:models/json_value.dart';

import '../mcp/studio_host.dart';

/// The contract of `contracts/studio` as Studio carries it: [draftSchema]
/// is the text of the draft's JSON schema, [parts] the schemas of the
/// catalog's parts.
StudioContract studioContractOf({
  required String rules,
  required String draftSchema,
  required Map<String, Object> parts,
  required Map<String, String> texts,
}) => StudioContract(
  rules: rules,
  draftSchema: _map(jsonDecode(draftSchema)),
  parts: {
    for (final MapEntry(:key, :value) in parts.entries) key: _map(value),
  },
  texts: texts,
);

JsonMap _map(Object? json) => switch (JsonValue.of(json)) {
  final JsonMap m => m,
  _ => throw const FormatException('a schema is a map'),
};
