import 'package:async_redux/async_redux.dart';
import 'package:business/wyrm/calls.dart' show clearedArg;
import 'package:business/wyrm/failures.dart';
import 'package:business/wyrm/labels.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter/foundation.dart' show VoidCallback;
import 'package:models/error_kind.dart';
import 'package:models/json_value.dart';
import 'package:models/param_spec.dart';
import 'package:models/plain_value.dart';
import 'package:ui/forms/action_form.dart';
import 'package:ui/forms/param_form.dart';
import 'package:wyrm_client/wyrm_client.dart' show ParamEditor, TypeCode;

/// The fields of a form built from an action's parameters (docs/studio.md
/// §6.6). Values are kept by the form; `onChanged` here does nothing. In
/// the form of an [edit] (`clearsFields`) an optional field can be cleared.
List<ParamFieldVm> paramFields(IList<ParamSpec> specs, {bool edit = false}) => [
  for (final p in specs) paramField(p, edit: edit),
];

/// One parameter as a field. In the form of an [edit] an optional field
/// that is no secret and no switch can be cleared (sent as `null`, spec 05
/// 0.2.38): an empty secret already keeps the stored one, and a switch
/// always holds a value.
ParamFieldVm paramField(ParamSpec p, {bool edit = false}) {
  final kind = switch (p) {
    ParamSpec(secret: true) => ParamKind.secret,
    ParamSpec(editor: ParamEditor.file) => ParamKind.file,
    ParamSpec(editor: ParamEditor.textarea) => ParamKind.textarea,
    ParamSpec(type: TypeCode.array) => ParamKind.list,
    ParamSpec(type: TypeCode.map) => ParamKind.map,
    ParamSpec(choices: final c) when c.isNotEmpty => ParamKind.choice,
    ParamSpec(type: TypeCode.bool_) => ParamKind.toggle,
    ParamSpec(type: TypeCode.number) => ParamKind.number,
    _ => ParamKind.text,
  };
  final bounds = [
    if (p.min case final m?) '$m',
    if (p.max case final m?) '$m',
  ];
  return ParamFieldVm(
    id: p.name,
    label: labelOf(p.name, display: p.display),
    kind: kind,
    value: defaultValueOf(p.defaultValue, kind, p.choices),
    choices: p.choices.unlock,
    choiceLabels: choiceLabels(p.choices),
    required: p.required,
    clearable:
        edit &&
        !p.required &&
        kind != ParamKind.secret &&
        kind != ParamKind.toggle,
    hint: bounds.length == 2 ? bounds.join('…') : p.description,
    description: bounds.length == 2 ? p.description : null,
    onChanged: (_) {},
  );
}

/// A parameter's default as its field holds it. This is where the default
/// of the wire gets its type, by the editor ([kind]) that will show it: a
/// text for the text kinds and a secret, one of [choices] for a choice, a
/// number, a flag, a file's name, a list or a map of these. A default that
/// does not fit its editor (a map for a file, a number for a text, a choice
/// that is not offered) is none: the field is empty, and the form sends
/// nothing for it.
ParamValue defaultValueOf(
  JsonValue? value,
  ParamKind kind,
  IList<String> choices,
) => switch ((kind, value)) {
  (
    ParamKind.text || ParamKind.textarea || ParamKind.secret,
    JsonText(:final text),
  ) =>
    TextValue(text),
  (ParamKind.choice, JsonText(:final text)) when choices.contains(text) =>
    TextValue(text),
  (ParamKind.number, JsonNumber(:final value)) => NumberValue(value),
  (ParamKind.toggle, JsonBool(:final value)) => FlagValue(on: value),
  (ParamKind.file, JsonText(:final text)) => FileValue(text),
  (ParamKind.list, final JsonList l) => itemOfJson(l),
  (ParamKind.map, final JsonMap m) => itemOfJson(m),
  _ => const NoValue(),
};

/// A JSON value as an item of a list or a map field: each JSON case the
/// field case that edits it.
ParamValue itemOfJson(JsonValue v) => switch (v) {
  JsonNull() => const NoValue(),
  JsonBool(:final value) => FlagValue(on: value),
  JsonNumber(:final value) => NumberValue(value),
  JsonText(:final text) => TextValue(text),
  JsonList(:final items) => ListValue(
    [for (final x in items) itemOfJson(x)].lock,
  ),
  JsonMap(:final fields) => MapValue(
    [
      for (final MapEntry(:key, :value) in fields.entries)
        MapField(key, itemOfJson(value)),
    ].lock,
  ),
};

/// A live or staged value as an item of a list or a map field; bytes and
/// anything else that no field edits are none.
ParamValue itemOfPlain(PlainValue v) => switch (v) {
  PlainValueFlag(:final value) => FlagValue(on: value),
  PlainValueNumber(:final value) => NumberValue(value),
  PlainValueText(:final text) => TextValue(text),
  PlainValueList(:final items) => ListValue(
    [for (final x in items) itemOfPlain(x)].lock,
  ),
  PlainValueMap(:final entries) => MapValue(
    [for (final e in entries) MapField(e.key, itemOfPlain(e.value))].lock,
  ),
  PlainValueNothing() ||
  PlainValueBytes() ||
  PlainValueOther() => const NoValue(),
};

/// A value the Explorer holds for a field of an `edit` (a staged change, a
/// point's value to set: a text, a number or a flag) as its field holds
/// it; none for anything else.
ParamValue heldValueOf(PlainValue? value, ParamKind kind) => switch (value) {
  PlainValueText(:final text) =>
    kind == ParamKind.file ? FileValue(text) : TextValue(text),
  PlainValueNumber(:final value) => NumberValue(value),
  PlainValueFlag(:final value) => FlagValue(on: value),
  PlainValueList() when kind == ParamKind.list => itemOfPlain(value),
  PlainValueMap() when kind == ParamKind.map => itemOfPlain(value),
  _ => const NoValue(),
};

/// The values of an [ActionForm] as action arguments ([argOf]).
Map<String, Object?> plainArgs(Map<String, ParamValue> values) => {
  for (final MapEntry(:key, :value) in values.entries) key: argOf(value),
};

/// A field's value as an action's argument: a text, a number, a flag, a
/// picked file's bytes (a file that is only named: its name), a list or
/// a map as plain Dart of its items; null for none; [clearedArg] (sent as
/// `null`) for a field cleared in an `edit`. A map typed as JSON text in a
/// textarea stays text (the broker parses it).
Object? argOf(ParamValue v) => switch (v) {
  NoValue() => null,
  ClearedValue() => clearedArg,
  TextValue(:final text) => text,
  NumberValue(:final value) => value,
  FlagValue(:final on) => on,
  FileValue(:final bytes?) => bytes,
  FileValue(:final name) => name,
  ListValue(:final items) => [for (final x in items) argOf(x)],
  MapValue(:final fields) => {for (final f in fields) f.key: argOf(f.value)},
};

/// What a failed dispatch says to the form that sent it
/// (docs/design/specs/errors.md §3, *Back to the form*): the broker's words
/// and the field they name, when it refused the input. Null when [status]
/// is no refusal of the input (the error dialog alone says the rest).
///
/// [fields] maps a parameter of the call to the id of the form's field
/// that holds it, where the two differ.
FieldRefusal? formRefusal(
  ActionStatus status, {
  Map<String, String> fields = const {},
}) {
  final e = switch (status.originalError) {
    final StudioException x => x.error,
    _ => switch (status.wrappedError) {
      final StudioException x => x.error,
      _ => null,
    },
  };
  if (e == null || e.kind != ErrorKind.input || e.message.isEmpty) {
    return null;
  }
  return switch (e.field) {
    final f? => FieldRefusal(saidOf(e.message, f), field: fields[f] ?? f),
    null => FieldRefusal(e.message),
  };
}

/// The submit of every form that sends something: waits for [sent], runs
/// [onOk] when it went through (close the dialog), and answers the form
/// what the broker refused, so it marks the field ([formRefusal]). One
/// mechanism for all forms; a form only says what it dispatches.
Future<FieldRefusal?> sendForm(
  Future<ActionStatus> sent, {
  VoidCallback? onOk,
  Map<String, String> fields = const {},
}) async {
  final status = await sent;
  if (status.isCompletedOk) {
    onOk?.call();
    return null;
  }
  return formRefusal(status, fields: fields);
}
