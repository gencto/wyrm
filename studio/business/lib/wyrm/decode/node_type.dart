import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/block_category.dart';
import 'package:models/block_cfg_key.dart';
import 'package:models/block_nature.dart';
import 'package:models/block_type.dart';
import 'package:models/dyn_inputs.dart';
import 'package:models/engine_port.dart';
import 'package:models/field_hint.dart';
import 'package:models/hint_editor.dart';
import 'package:models/item_spec.dart';
import 'package:models/json_value.dart';
import 'package:models/node_type.dart';
import 'package:models/param_spec.dart';
import 'package:models/port_role.dart';
import 'package:models/port_type.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../mappers/values.dart';
import 'decoded.dart';

const _shape = 'node type';

/// How the catalog starts a description that warns ([ParamSpec.warns]).
const _warning = 'WARNING:';

/// One entry of `dataflows` ▸ `node_types` (spec 06, "Каталог типів нод")
/// as a [NodeType].
///
/// An entry that is not a map, or one with no `type` text, is [Invalid]:
/// the catalog lists it under no name, so the editor cannot draw it.
///
/// Two things are read leniently, each with a warning in [decodeLog] that
/// names the field:
/// - `params[].type` that is no `TypeCode` name is [TypeCode.dynamic_]
///   (its value is typed as JSON, the engine's validation says what is
///   wrong). `int`, written by catalogs before ADR 0038, is
///   [TypeCode.number] without a warning. A parameter with no `type` is
///   [TypeCode.string].
/// - `port_types.<port>` that is no [PortType] name is [PortType.any]:
///   such a port takes any wire, as the engine's own unknown ports do.
///
/// An `editor` this Studio does not know is null: a UI ignores an editor
/// it does not know (spec 02).
///
/// The names the editor treats in its own way are typed here, once: the
/// category ([NodeType.knownCategory]), the ports
/// ([NodeType.knownInputs], [NodeType.knownOutputs]) and each parameter's
/// config key ([ParamSpec.key]); every other name stays the catalog's
/// text.
Decoded<NodeType> nodeTypeOf(Value m) {
  if (m is! VMap) {
    return const Invalid(_shape, '', 'not a map');
  }
  final type = switch (m['type']) {
    VStr(:final v) when v.isNotEmpty => v,
    _ => null,
  };
  if (type == null) {
    return const Invalid(_shape, 'type', 'missing');
  }
  List<String> texts(Value? v) => switch (v) {
    VArray(:final v) => [for (final x in v) ?str(x)],
    _ => const [],
  };
  final dynIn = m['dyn_inputs'];
  final dynOut = m['dyn_outputs'];
  final category = str(m['category']) ?? '';
  final inputs = texts(m['inputs']);
  final outputs = texts(m['outputs']);
  return Valid(
    NodeType(
      type: BlockType.fromWire(type),
      category: category,
      knownCategory: BlockCategory.fromWire(category),
      description: str(m['description']) ?? '',
      inputs: inputs.lock,
      outputs: outputs.lock,
      knownInputs: _known(inputs),
      knownOutputs: _known(outputs),
      dynInParam: str(dynIn?['param']),
      dynInPrefix: str(dynIn?['prefix']) ?? '',
      dynInDefaults: texts(dynIn?['default']).lock,
      dynOutParam: str(dynOut?['param']),
      dynOutPrefix: str(dynOut?['prefix']) ?? '',
      dynOutDefaults: texts(dynOut?['default']).lock,
      params: [
        if (m['params'] case VArray(:final v))
          for (final (i, p) in v.indexed)
            ParamSpec(
              name: str(p['name']) ?? '',
              key: BlockCfgKey.fromWire(str(p['name']) ?? ''),
              // The label the engine gives a field where the one derived
              // from its name would be wrong (spec 06 0.2.29: `atan.x`).
              display: str(p['display']),
              type: paramTypeOf(
                p['type'],
                where: type,
                field: 'params[$i].type',
              ),
              required: boolean(p['required']) ?? false,
              description: str(p['description']),
              warns: str(p['description'])?.startsWith(_warning) ?? false,
              choices: texts(p['choices']).lock,
              // A default JSON has no form for (bytes) is none, with a
              // warning: a config holds JSON only.
              defaultValue: switch (p['default']) {
                null || VNull() => null,
                final d => switch (JsonValue.tryOf(toDart(d))) {
                  final j? => j,
                  null => _lenient(
                    type,
                    'params[$i].default',
                    'not JSON',
                    null,
                  ),
                },
              },
              editor: switch (str(p['editor'])) {
                final e? => ParamEditor.fromWire(e),
                null => null,
              },
              port: str(p['port']),
              echo: boolean(p['echo']),
              scope: str(p['scope']),
              hint: _hintOf(p),
              items: _itemsOf(p['items'], where: type, field: 'params[$i]'),
              keysHint: _hintOf(p['keys']),
              valuesHint: _hintOf(p['values']),
              suggestions: texts(p['suggestions']).lock,
            ),
      ].lock,
      portTypes: {
        if (m['port_types'] case VMap(:final v))
          for (final e in v.entries)
            e.key: portTypeOf(
              e.value,
              where: type,
              field: 'port_types.${e.key}',
            ),
      }.lock,
      echoInputs: boolean(m['echo_inputs']),
      takesValues: boolean(m['values']) ?? false,
      dynInKeys: boolean(dynIn?['keys']) ?? false,
      trigger: boolean(m['trigger']) ?? false,
      nature: switch (str(m['kind'])) {
        final k? => BlockNature.fromWire(k),
        null => null,
      },
      roles: {
        if (m['roles'] case VMap(:final v))
          for (final e in v.entries)
            e.key: ?switch (str(e.value)) {
              final r? => PortRole.fromWire(r),
              null => null,
            },
      }.lock,
      dynInIndex: boolean(dynIn?['index']) ?? false,
      dynInMore: [
        if (m['dyn_inputs_more'] case VArray(:final v))
          for (final d in v)
            if (str(d['param']) case final param?)
              DynInputs(
                param: param,
                prefix: str(d['prefix']) ?? '',
                keys: boolean(d['keys']) ?? false,
                index: boolean(d['index']) ?? false,
              ),
      ].lock,
    ),
  );
}

/// The hint of a parameter, of an entry's key or of a map's keys or values
/// (spec 06 0.2.46 `editor`, `of`, `of_type`); null when [m] has no editor
/// of the flow catalog (an editor of spec 02, or one this Studio does not
/// know: a UI ignores those).
FieldHint? _hintOf(Value? m) {
  if (m is! VMap) {
    return null;
  }
  final editor = switch (str(m['editor'])) {
    final e? => HintEditor.fromWire(e),
    null => null,
  };
  return editor == null
      ? null
      : FieldHint(editor: editor, of: str(m['of']), ofType: str(m['of_type']));
}

/// `params[].items`: the keys of the entries of a list parameter.
IList<ItemSpec> _itemsOf(
  Value? v, {
  required String where,
  required String field,
}) => [
  if (v case VArray(:final v))
    for (final (j, it) in v.indexed)
      if (str(it['key']) case final key?)
        ItemSpec(
          key: key,
          type: paramTypeOf(
            it['type'],
            where: where,
            field: '$field.items[$j].type',
          ),
          required: boolean(it['required']) ?? false,
          description: str(it['description']) ?? '',
          hint: _hintOf(it),
          choices: _texts(it['choices']).lock,
          groups: {
            if (it['groups'] case VMap(:final v))
              for (final e in v.entries) e.key: _texts(e.value).lock,
          }.lock,
          noValue: _texts(it['no_value']).toISet(),
        ),
].lock;

List<String> _texts(Value? v) => switch (v) {
  VArray(:final v) => [for (final x in v) ?str(x)],
  _ => const [],
};

/// `params[].type`: a `TypeCode` name; `int` (before ADR 0038) is a
/// number; none is a string; anything else is `dynamic`, with a warning.
TypeCode paramTypeOf(
  Value? v, {
  required String where,
  required String field,
}) => switch (v) {
  null || VNull() => TypeCode.string,
  VStr(v: 'int') => TypeCode.number,
  VStr(:final v) when TypeCode.fromWire(v) != null => TypeCode.fromWire(v)!,
  _ => _lenient(where, field, 'not a type', TypeCode.dynamic_),
};

/// `port_types.<port>`: a [PortType] name; anything else is `any`, with a
/// warning.
PortType portTypeOf(
  Value? v, {
  required String where,
  required String field,
}) => switch (v) {
  VStr(:final v) when PortType.fromWire(v) != null => PortType.fromWire(v)!,
  _ => _lenient(where, field, 'not a port type', PortType.any),
};

/// The names of [ports] the editor treats in its own way, typed.
IMap<String, EnginePort> _known(List<String> ports) => {
  for (final p in ports) p: ?EnginePort.fromWire(p),
}.lock;

T _lenient<T>(String where, String field, String reason, T value) {
  decodeLog.warning('$where: $_shape.$field: $reason');
  return value;
}

/// The catalog `node_types` answers: an array of entries, each
/// [nodeTypeOf]; an entry that does not read is left out with a warning
/// naming [where]. Sorted by category, then type. Not an array: none.
List<NodeType> nodeTypesOf(Value catalog, {required String where}) {
  final entries = switch (catalog) {
    VArray(:final v) => v,
    _ => _lenient(where, '', 'not an array', const <Value>[]),
  };
  return [for (final t in entries) ?nodeTypeOf(t).orWarn(where)]..sort(
    (a, b) => a.category == b.category
        ? a.type.wire.compareTo(b.type.wire)
        : a.category.compareTo(b.category),
  );
}
