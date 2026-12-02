import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/json_value.dart';

// The JSON schemas of the parts of a view's catalog (`wyrm:views/0.1`,
// built in `ui` with `json_schema_builder`) and the check of a component's
// properties against one (docs/design/specs/genui-views.md §3.2, §4). Both
// are JSON: they are read here and nowhere else.

/// [schemas] (part name → the JSON schema of its properties, as the
/// catalog in `ui` writes it) typed; an entry that is no JSON object is
/// no part.
IMap<String, JsonMap> viewCatalogOf(Map<String, Object> schemas) => {
  for (final MapEntry(:key, :value) in schemas.entries)
    if (JsonValue.isJson(value))
      if (JsonValue.of(value) case final JsonMap schema) key: schema,
}.lock;

/// What is wrong with the properties of the component [c] (everything but
/// its `id` and `component`) against [schema]; empty when they are valid.
List<String> partErrors(JsonMap c, JsonMap schema) => validateStrict(
  {...c.entries}
    ..remove('id')
    ..remove('component'),
  schema.entries,
);

/// What is wrong with [value] against [schema], a JSON schema of the
/// keywords the catalog uses (`type`, `enum`, `properties`, `required`,
/// `items`, `anyOf`, `oneOf`). An object may carry only the properties its
/// schema names.
List<String> validateStrict(
  Object? value,
  Map<String, Object?> schema, [
  String at = '',
]) {
  final where = at.isEmpty ? '' : '`$at` ';
  for (final any in const ['anyOf', 'oneOf']) {
    if (schema[any] case final List<Object?> options) {
      List<String>? best;
      for (final o in options) {
        final e = validateStrict(value, o! as Map<String, Object?>, at);
        if (e.isEmpty) {
          return const [];
        }
        if (best == null || e.length < best.length) {
          best = e;
        }
      }
      return best ?? const [];
    }
  }
  if (schema['enum'] case final List<Object?> allowed) {
    return allowed.contains(value)
        ? const []
        : ['${where}is `$value`; one of ${allowed.join(', ')} is read.'];
  }
  final type = schema['type'];
  final fits = switch (type) {
    'string' => value is String,
    'number' => value is num,
    'integer' => value is int,
    'boolean' => value is bool,
    'array' => value is List,
    'object' => value is Map,
    _ => true,
  };
  if (!fits) {
    return ['${where}is not a $type.'];
  }
  final out = <String>[];
  if (value is Map<String, Object?>) {
    final props = schema['properties'] as Map<String, Object?>? ?? const {};
    for (final r in schema['required'] as List<Object?>? ?? const []) {
      if (!value.containsKey(r)) {
        out.add('${where}has no `$r`.');
      }
    }
    for (final e in value.entries) {
      final s = props[e.key];
      if (s is Map<String, Object?>) {
        out.addAll(
          validateStrict(e.value, s, at.isEmpty ? e.key : '$at.${e.key}'),
        );
      } else if (schema['additionalProperties'] != true) {
        out.add(
          'the property `${at.isEmpty ? e.key : '$at.${e.key}'}` is not one '
          'a document may set.',
        );
      }
    }
  }
  if (value is List<Object?>) {
    if (schema['items'] case final Map<String, Object?> items) {
      for (var i = 0; i < value.length; i++) {
        out.addAll(validateStrict(value[i], items, '$at[$i]'));
      }
    }
  }
  return out;
}
