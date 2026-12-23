import 'package:models/json_value.dart';

import 'view_doc.dart';
import 'view_draft.dart';

/// One property of a part as the builder's form shows it: what the
/// document writes, as text; [bound] when it is the key a value is read
/// from.
final class ViewPropField {
  const ViewPropField(this.name, this.text, {this.bound = false});

  final String name;
  final String text;
  final bool bound;
}

/// The properties the builder's form edits, by part, in the form's order.
/// Lists and objects (children, cells, an action, a trend's series) have
/// their own editors.
const _formProps = <String, List<String>>{
  'Text': ['text', 'variant'],
  'Value': ['label', 'value', 'unit', 'decimals', 'size'],
  'Lamp': ['label', 'on', 'onText', 'offText'],
  'Trend': ['title', 'range'],
  'AlarmList': ['title'],
  'Symbol': ['kind', 'running', 'fault', 'value', 'unit', 'level'],
  'Switch': ['label', 'value'],
  'Slider': ['label', 'value', 'min', 'max', 'step', 'unit'],
  'Button': ['label', 'variant'],
  'Card': ['title', 'variant', 'emphasis'],
  'Canvas': ['width', 'height'],
  'Stack': ['ratio'],
  'Image': ['src', 'fit', 'refresh'],
  'Shape': ['kind'],
  'Pipe': ['route', 'flow'],
  'Artifact': ['file', 'height'],
};

/// The properties that are words: `42` typed there is the text "42".
const _words = {
  'text',
  'label',
  'title',
  'unit',
  'variant',
  'size',
  'kind',
  'emphasis',
  'range',
  'onText',
  'offText',
  'src',
  'fit',
  'route',
  'file',
};

/// The form of the part [id] of [d]: one field per property the builder
/// edits; none for a part it has no form for.
List<ViewPropField> propFieldsOf(ViewPageDraft d, String id) {
  final part = d.parts[id];
  if (part == null) {
    return const [];
  }
  return [
    for (final name in _formProps[partTypeOf(part)] ?? const <String>[])
      switch (part.fields[name]) {
        null || JsonNull() => ViewPropField(name, ''),
        JsonText(:final text) => ViewPropField(name, text),
        JsonNumber(:final value) => ViewPropField(name, '$value'),
        JsonBool(:final value) => ViewPropField(name, '$value'),
        final JsonMap m => switch (m.fields['path']) {
          JsonText(:final text) => ViewPropField(
            name,
            keyOfPath(text),
            bound: true,
          ),
          _ => ViewPropField(name, ''),
        },
        JsonList() => ViewPropField(name, ''),
      },
  ];
}

/// What [text], typed into the field of the property [name], writes: a key
/// (`wy/…`, or `{variable}/…` of the page) binds the property to it; nothing takes the property away; a
/// word stays a word; elsewhere `true`, `false` and a number are that.
JsonValue? propValueOf(String name, String text) {
  final t = text.trim();
  if (t.isEmpty) {
    return null;
  }
  final key = t.startsWith('/') ? t.substring(1) : t;
  if (key.startsWith('wy/')) {
    return JsonValue.of({'path': '/$key'});
  }
  // A key relative to a variable of the page: `{device}/temp`.
  if (RegExp(r'^\{[a-z0-9_]+\}(/|$)').hasMatch(key)) {
    return JsonValue.of({'path': key});
  }
  if (_words.contains(name)) {
    return JsonText(t);
  }
  return switch (t) {
    'true' => const JsonBool(true),
    'false' => const JsonBool(false),
    _ => switch (num.tryParse(t)) {
      final n? => JsonNumber(n),
      null => JsonText(t),
    },
  };
}

/// A literal as typed: `true`, `false`, a number, else the text.
Object literalOf(String text) {
  final t = text.trim();
  return switch (t) {
    'true' => true,
    'false' => false,
    _ => num.tryParse(t) ?? t,
  };
}

/// The data path of the key [key] as typed into a condition: a full key
/// (`wy/…`) is absolute; one relative to where the part is (`{device}/x`,
/// `x` in a template) stays as it is.
String bindPathOf(String key) {
  final t = key.trim();
  return t.startsWith('wy/') ? '/$t' : t;
}
