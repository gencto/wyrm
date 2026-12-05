import 'package:models/json_value.dart';
import 'package:models/view_action_kind.dart';

import 'view_doc.dart';
import 'view_draft.dart';

/// The fields of the builder's *On press* form
/// (docs/design/specs/views-builder.md, phase 7).
enum ViewActionField {
  key,
  value,
  action,
  page,
  confirm,
  enabledPath,
  enabledEquals,
}

/// What a part does when it is pressed, as the builder's form shows it:
/// every field is text, as the person types it.
final class ViewActionForm {
  const ViewActionForm({
    this.kind,
    this.key = '',
    this.value = '',
    this.action = '',
    this.page = '',
    this.confirm = '',
    this.enabledPath = '',
    this.enabledEquals = '',
    this.asks = true,
  });

  /// Null: it does nothing.
  final ViewActionKind? kind;

  /// The key written or the node acted on: a full key (`wy/…`), or one
  /// relative to where the part is (`{device}/sp`, `sp` in a template).
  final String key;

  /// The value written: a literal, or `$value`, the control's own new
  /// value.
  final String value;

  /// The action's name (`start`).
  final String action;

  /// The id of the page opened.
  final String page;

  /// *Ask first*: the question; empty: none.
  final String confirm;

  /// *Enabled when*: this key's value equals [enabledEquals].
  final String enabledPath;
  final String enabledEquals;

  /// The part takes `confirm` and `enabledWhen` (a card does not).
  final bool asks;

  String at(ViewActionField f) => switch (f) {
    .key => key,
    .value => value,
    .action => action,
    .page => page,
    .confirm => confirm,
    .enabledPath => enabledPath,
    .enabledEquals => enabledEquals,
  };

  ViewActionForm withField(ViewActionField f, String text) => ViewActionForm(
    kind: kind,
    key: f == .key ? text : key,
    value: f == .value ? text : value,
    action: f == .action ? text : action,
    page: f == .page ? text : page,
    confirm: f == .confirm ? text : confirm,
    enabledPath: f == .enabledPath ? text : enabledPath,
    enabledEquals: f == .enabledEquals ? text : enabledEquals,
    asks: asks,
  );

  /// The same form doing [next] (null: nothing); a control that writes
  /// starts with its own new value.
  ViewActionForm withKind(ViewActionKind? next) => ViewActionForm(
    kind: next,
    key: key,
    value: next == .set && value.isEmpty ? r'$value' : value,
    action: action,
    page: page,
    confirm: confirm,
    enabledPath: enabledPath,
    enabledEquals: enabledEquals,
    asks: asks,
  );
}

/// The parts that act when pressed; a card only acts (no question, no
/// *Enabled when*).
const _acting = {'Button', 'Switch', 'Slider', 'Card'};

/// The *On press* form of the part [id] of [d]; null for a part that does
/// not act.
ViewActionForm? actionFormOf(ViewPageDraft d, String id) {
  final part = d.parts[id];
  final type = part == null ? null : partTypeOf(part);
  if (part == null || !_acting.contains(type)) {
    return null;
  }
  final event = switch (part.fields['action']) {
    final JsonMap a => switch (a.fields['event']) {
      final JsonMap e => e,
      _ => null,
    },
    _ => null,
  };
  final context = switch (event?.fields['context']) {
    final JsonMap c => c,
    _ => null,
  };
  final name = switch (event?.fields['name']) {
    JsonText(:final text) => text,
    _ => null,
  };
  final enabled = switch (part.fields['enabledWhen']) {
    final JsonMap e => e,
    _ => null,
  };
  return ViewActionForm(
    kind: ViewActionKind.values.where((k) => k.wire == name).firstOrNull,
    key: _keyText(context?.fields['key']),
    value: _valueText(context?.fields['value']),
    action: _valueText(context?.fields['action']),
    page: _valueText(context?.fields['page']),
    confirm: _valueText(part.fields['confirm']),
    enabledPath: _valueText(enabled?.fields['path']),
    enabledEquals: _valueText(enabled?.fields['equals']),
    asks: type != 'Card',
  );
}

/// A key of an action's context as the form shows it: a full key as it
/// is; a relative one (`{"path": "sp/$key"}`) without the `$key` that
/// makes it a key.
String _keyText(JsonValue? v) => switch (v) {
  JsonText(:final text) => text,
  final JsonMap m => switch (m.fields['path']) {
    JsonText(:final text) =>
      text == r'$key'
          ? '.'
          : text.endsWith(r'/$key')
          ? text.substring(0, text.length - 5)
          : text,
    _ => '',
  },
  _ => '',
};

String _valueText(JsonValue? v) => switch (v) {
  JsonText(:final text) => text,
  JsonNumber(:final value) => '$value',
  JsonBool(:final value) => '$value',
  final JsonMap m => switch (m.fields['path']) {
    JsonText(:final text) => text,
    _ => '',
  },
  _ => '',
};

/// A literal as typed: `true`, `false`, a number, else the text.
Object _literal(String text) {
  final t = text.trim();
  return switch (t) {
    'true' => true,
    'false' => false,
    _ => num.tryParse(t) ?? t,
  };
}

/// [d] with the part [id] doing what [form] says: its `action`, and its
/// `confirm` and `enabledWhen` when it takes them. [params] are the
/// parameters of the page a `wyrm.open` names: each is filled with the key
/// of where the part is (`$key`).
ViewPageDraft withActionForm(
  ViewPageDraft d,
  String id,
  ViewActionForm form, {
  List<String> params = const [],
}) {
  final key = form.key.trim();
  final keyJson = key.isEmpty
      ? null
      : key.startsWith('wy/') || key.startsWith('/wy/')
      ? (key.startsWith('/') ? key.substring(1) : key)
      : {'path': key == '.' ? r'$key' : '$key/\$key'};
  final value = form.value.trim();
  final context = switch (form.kind) {
    null => null,
    .set => {
      'key': ?keyJson,
      if (value.isNotEmpty)
        'value': value.startsWith(r'$') ? {'path': value} : _literal(value),
    },
    .invoke => {
      'key': ?keyJson,
      if (form.action.trim().isNotEmpty) 'action': form.action.trim(),
    },
    .open => {
      if (form.page.trim().isNotEmpty) 'page': form.page.trim(),
      if (params.isNotEmpty)
        'params': {
          for (final p in params) p: {'path': r'$key'},
        },
    },
  };
  var next = setProp(
    d,
    id,
    'action',
    context == null
        ? null
        : JsonValue.of({
            'event': {'name': form.kind?.wire, 'context': context},
          }),
  );
  if (!form.asks) {
    return next;
  }
  final confirm = form.confirm.trim();
  next = setProp(
    next,
    id,
    'confirm',
    confirm.isEmpty ? null : JsonText(confirm),
  );
  final path = form.enabledPath.trim();
  return setProp(
    next,
    id,
    'enabledWhen',
    path.isEmpty
        ? null
        : JsonValue.of({'path': path, 'equals': _literal(form.enabledEquals)}),
  );
}
