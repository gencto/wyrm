import 'dart:convert';

import 'package:a2ui_core/a2ui_core.dart' as a2ui;
import 'package:equatable/equatable.dart';
import 'package:genui/genui.dart';

import '../view_style.dart';

// What genui hands the catalog is JSON, by its contract: a component's
// properties (`CatalogItemContext.data`), a value of the surface's data
// model (`DataContext.subscribe<Object?>`), an action's context
// (`UserActionEvent.context`), and an A2UI message as text. This file is
// the one place the catalog reads that JSON (studio-rules §8): everything
// below it is a [ViewDatum], a [ViewProp] or a typed property of
// [PartData]. `ui` does not depend on `business`, whose decoders read the
// same document for the checks.

/// The last segment of a template path: `/wy/…/<node>/~children`.
const childrenSegment = '~children';

/// The WYRM key a data path stands for: the path without its leading `/`
/// and without the `~children` segment of a template instance.
String keyOfDataPath(String path) => path
    .split('/')
    .where((s) => s.isNotEmpty && s != childrenSegment)
    .join('/');

/// [v] as a JSON object (genui's data model and a document keep their
/// objects with text keys), or null when it is none.
Map<String, Object?>? _objectOf(Object? v) => switch (v) {
  final Map<String, Object?> m => m,
  _ => null,
};

/// [v] as a JSON array, or null when it is none.
List<Object?>? _arrayOf(Object? v) => switch (v) {
  final List<Object?> l => l,
  _ => null,
};

/// A value of a surface's data model, typed.
sealed class ViewDatum extends Equatable {
  const ViewDatum();

  /// [v] as the data model holds it (a live value, `$name`, a unit, a
  /// quality mark, or the map of a template's instances).
  static ViewDatum of(Object? v) => switch (v) {
    null => const DatumNone(),
    final bool b => DatumFlag(b),
    final num n => DatumNumber(n),
    final String s => DatumText(s),
    _ => switch (_objectOf(v)) {
      final m? => DatumNodes(m.keys.toList(), text: '$m'),
      null => DatumOther('$v'),
    },
  };

  /// The value as text, as Dart writes it; null for none.
  String? get shown;
}

/// No value.
final class DatumNone extends ViewDatum {
  const DatumNone();

  @override
  String? get shown => null;

  @override
  List<Object?> get props => const [];
}

/// A bool.
final class DatumFlag extends ViewDatum {
  const DatumFlag(this.value);

  final bool value;

  @override
  String? get shown => '$value';

  @override
  List<Object?> get props => [value];
}

/// A number.
final class DatumNumber extends ViewDatum {
  const DatumNumber(this.value);

  final num value;

  @override
  String? get shown => '$value';

  @override
  List<Object?> get props => [value];
}

/// A text.
final class DatumText extends ViewDatum {
  const DatumText(this.text);

  final String text;

  @override
  String? get shown => text;

  @override
  List<Object?> get props => [text];
}

/// A map: the instances of a template (`/<node>/~children`), by name.
final class DatumNodes extends ViewDatum {
  const DatumNodes(this.names, {required this.text});

  final List<String> names;
  final String text;

  @override
  String? get shown => text;

  @override
  List<Object?> get props => [names, text];
}

/// Anything else (a list, bytes).
final class DatumOther extends ViewDatum {
  const DatumOther(this.text);

  final String text;

  @override
  String? get shown => text;

  @override
  List<Object?> get props => [text];
}

/// A property of a component: a literal, or the path of a value in the
/// data model (`{"path": …}`).
sealed class ViewProp extends Equatable {
  const ViewProp();

  /// [prop] as a document writes it.
  static ViewProp of(Object? prop) => switch (prop) {
    {'path': final String p} => ViewPath(p),
    _ => ViewLiteral(ViewDatum.of(prop)),
  };
}

/// `{"path": …}`: read from the data model.
final class ViewPath extends ViewProp {
  const ViewPath(this.path);

  final String path;

  @override
  List<Object?> get props => [path];
}

/// A value written in the document itself.
final class ViewLiteral extends ViewProp {
  const ViewLiteral(this.value);

  /// No value.
  static const none = ViewLiteral(DatumNone());

  final ViewDatum value;

  @override
  List<Object?> get props => [value];
}

/// The children of a container.
sealed class ViewChildren {
  const ViewChildren();
}

/// Its children by id.
final class ViewChildIds extends ViewChildren {
  const ViewChildIds(this.ids);

  final List<String> ids;
}

/// One instance of [component] per entry of the map at [path]
/// (`/<node key>/~children`).
final class ViewChildTemplate extends ViewChildren {
  const ViewChildTemplate({required this.path, required this.component});

  final String path;
  final String component;
}

/// `{event: {name, context}}`: the action of a part, its context as the
/// document writes it (resolved by Studio's rules when it fires).
final class ViewActionDef {
  const ViewActionDef({required this.name, required this.context});

  final String name;
  final Object? context;
}

/// `enabledWhen {path, equals}`.
final class ViewEnabledWhen {
  const ViewEnabledWhen({required this.path, required this.equals});

  final String path;
  final ViewDatum equals;
}

/// How a condition compares the value at its path with its own: the
/// property that carries the value names the comparison.
enum ViewCompare {
  equals('equals'),
  not('not'),
  above('above'),
  below('below');

  const ViewCompare(this.wire);

  /// The property's name in a document.
  final String wire;
}

/// A condition (docs/design/specs/genui-views.md §3.4):
/// `{path, equals | not | above | below}`.
final class ViewCondition {
  const ViewCondition({
    required this.path,
    required this.compare,
    required this.value,
  });

  final String path;
  final ViewCompare compare;
  final ViewDatum value;

  /// [json] as a document writes it; null when it names no path or no
  /// comparison (the first of [ViewCompare] it carries is the one).
  static ViewCondition? of(Object? json) {
    if (json case {'path': final String path} && final m when path.isNotEmpty) {
      for (final c in ViewCompare.values) {
        if (m.containsKey(c.wire)) {
          return ViewCondition(
            path: path,
            compare: c,
            value: ViewDatum.of(m[c.wire]),
          );
        }
      }
    }
    return null;
  }
}

/// One rule of a part: the state it shows while [when] holds.
final class ViewRule {
  const ViewRule({required this.when, required this.state});

  final ViewCondition when;
  final ViewState state;
}

/// The properties of one component, as genui hands them to its catalog
/// item, read by name.
extension type PartData._(Map<String, Object?> _props) {
  /// The properties of [item].
  factory PartData.of(CatalogItemContext item) =>
      PartData._(_objectOf(item.data) ?? const {});

  /// The properties of [component], read by the part that holds it.
  factory PartData.ofComponent(Component component) =>
      PartData._(component.properties);

  /// The text [name]; null when it is none or no text.
  String? textAt(String name) => switch (ViewDatum.of(_props[name])) {
    DatumText(:final text) => text,
    _ => null,
  };

  /// The value [name] as the document writes it (a literal: a variant's
  /// or a size's name is matched against its enum).
  ViewDatum datumAt(String name) => ViewDatum.of(_props[name]);

  /// The property [name], a literal or a path.
  ViewProp propAt(String name) => ViewProp.of(_props[name]);

  /// Whether the document sets [name].
  bool has(String name) => _props[name] != null;

  /// The props of the list [name] (a trend's `series`).
  List<ViewProp> propsAt(String name) => [
    for (final p in _arrayOf(_props[name]) ?? const []) ViewProp.of(p),
  ];

  /// The values of the list [name] (a row's `weights`).
  List<ViewDatum> datumsAt(String name) => [
    for (final p in propsAt(name))
      if (p case ViewLiteral(:final value)) value else const DatumNone(),
  ];

  /// The children [name] names: ids, or a template; none when it is
  /// neither.
  /// The cells of a `Grid` at [name]: how wide and how high each child is,
  /// in the order of its children. What is no cell is a full-width one.
  List<ViewCell> cellsAt(String name) => [
    for (final c in _arrayOf(_props[name]) ?? const <Object?>[])
      ViewCell.of(_objectOf(c)),
  ];

  /// The boxes of a `Canvas` at [name]: where each child is and how large,
  /// in the order of its children.
  List<ViewBox> boxesAt(String name) => [
    for (final b in _arrayOf(_props[name]) ?? const <Object?>[])
      ViewBox.of(_objectOf(b)),
  ];

  ViewChildren childrenAt(String name) {
    final v = _props[name];
    if (v case {
      'path': final String path,
      'componentId': final String component,
    }) {
      return ViewChildTemplate(path: path, component: component);
    }
    if (_arrayOf(v) case final ids?) {
      return ViewChildIds([
        for (final id in ids)
          if (ViewDatum.of(id) case DatumText(:final text)) text,
      ]);
    }
    return switch (ViewDatum.of(v)) {
      DatumText(:final text) => ViewChildIds([text]),
      _ => const ViewChildIds([]),
    };
  }

  /// The action [name] (`{event: {name, context}}`); null when there is
  /// none.
  ViewActionDef? actionAt(String name) => switch (_props[name]) {
    {'event': {'name': final String event} && final e} => ViewActionDef(
      name: event,
      context: e['context'],
    ),
    _ => null,
  };

  /// The condition [name] (`showWhen`); null when the part has none.
  ViewCondition? conditionAt(String name) => ViewCondition.of(_props[name]);

  /// The rules [name] (`[{when, state}]`) in the document's order; what is
  /// no rule (no condition, a state that is none) is left out.
  List<ViewRule> rulesAt(String name) => [
    for (final r in _arrayOf(_props[name]) ?? const <Object?>[])
      if (_objectOf(r) case final m?)
        if ((
              ViewCondition.of(m['when']),
              ViewState.fromWire(switch (ViewDatum.of(m['state'])) {
                DatumText(:final text) => text,
                _ => null,
              }),
            )
            case (final condition?, final state?))
          ViewRule(when: condition, state: state),
  ];

  /// `enabledWhen` [name]; null when the part has none.
  ViewEnabledWhen? enabledAt(String name) => switch (_props[name]) {
    {'path': final String path} && final m => ViewEnabledWhen(
      path: path,
      equals: ViewDatum.of(m['equals']),
    ),
    _ => null,
  };
}

/// The context of an action with its paths resolved by Studio's rules
/// (docs/design/specs/genui-views.md §3.1): `$value` is [value], `$key`
/// the key of the data context, `<rel>/$key` the key of `<rel>`, anything
/// else the value at the path.
Object? resolveAction(DataContext context, Object? v, Object? value) {
  if (v case {'path': final String p}) {
    if (p == r'$value') {
      return value;
    }
    if (p == r'$key') {
      return keyOfDataPath(context.path.toString());
    }
    if (p.endsWith(r'/$key')) {
      return keyOfDataPath(
        context.resolvePath(DataPath(p.substring(0, p.length - 5))).toString(),
      );
    }
    return context.getValue<Object?>(DataPath(p));
  }
  if (_objectOf(v) case final m?) {
    return {
      for (final e in m.entries) e.key: resolveAction(context, e.value, value),
    };
  }
  if (_arrayOf(v) case final l?) {
    return [for (final e in l) resolveAction(context, e, value)];
  }
  return v;
}

/// The resolved context of an action as the event's context takes it: its
/// fields when it is an object, none else.
Map<String, Object?> eventContextOf(Object? resolved) =>
    _objectOf(resolved) ?? const {};

/// One line of a stored document as genui takes it.
a2ui.A2uiMessage a2uiMessageOf(String line) =>
    switch (_objectOf(jsonDecode(line))) {
      final m? => a2ui.A2uiMessage.fromJson(m),
      null => throw const FormatException('An A2UI message is an object.'),
    };

/// What the question before an action says, read from the action's
/// context: the component's own [confirm] text, whether its button was a
/// [danger] one, and the [action], [key] and [value] it names.
final class ViewAsk {
  const ViewAsk({
    required this.confirm,
    required this.danger,
    required this.action,
    required this.key,
    required this.value,
  });

  /// [context] read; [confirmEntry] and [dangerEntry] are where the part
  /// put its own question and its button's role.
  factory ViewAsk.of(
    Map<String, Object?> context, {
    required String confirmEntry,
    required String dangerEntry,
  }) => ViewAsk(
    confirm: switch (ViewDatum.of(context[confirmEntry])) {
      DatumText(:final text) => text,
      _ => null,
    },
    danger: ViewDatum.of(context[dangerEntry]) == const DatumFlag(true),
    action: '${context['action']}',
    key: '${context['key']}',
    value: '${context['value']}',
  );

  final String? confirm;
  final bool danger;
  final String action;
  final String key;
  final String value;
}

/// One cell of a `Grid` (`wyrm:views`, docs/design/specs/views-builder.md):
/// its width in columns of 12 at each width of the screen, and its height
/// in rows (null: as high as its content).
final class ViewCell {
  const ViewCell({this.w = columns, this.h, this.tablet, this.phone});

  /// A cell as a document writes it: `{w, h?, tablet?, phone?}`; numbers
  /// out of 1…12 are brought into it.
  factory ViewCell.of(Map<String, Object?>? json) {
    int? at(String name) => switch (json?[name]) {
      final num n => n.round().clamp(1, columns),
      _ => null,
    };
    return ViewCell(
      w: at('w') ?? columns,
      h: switch (json?['h']) {
        final num n when n >= 1 => n.round().clamp(1, maxRows),
        _ => null,
      },
      tablet: at('tablet'),
      phone: at('phone'),
    );
  }

  /// The columns of a grid.
  static const columns = 12;

  /// The most rows one cell takes.
  static const maxRows = 24;

  final int w;
  final int? h;

  /// The width on a panel; [w] when null.
  final int? tablet;

  /// The width on a phone; the whole row when null.
  final int? phone;
}

/// One box of a `Canvas` (`wyrm:views`, docs/design/specs/views-builder.md,
/// phase 9): where a child is on the sheet and how large, in the sheet's
/// own units.
final class ViewBox {
  const ViewBox({
    required this.x,
    required this.y,
    required this.w,
    required this.h,
  });

  /// A box as a document writes it: `{x, y, w, h}`; what is no number, or
  /// below zero, is zero.
  factory ViewBox.of(Map<String, Object?>? json) {
    double at(String name) => switch (json?[name]) {
      final num n when n > 0 => n.toDouble(),
      _ => 0,
    };
    return ViewBox(x: at('x'), y: at('y'), w: at('w'), h: at('h'));
  }

  final double x;
  final double y;
  final double w;
  final double h;
}
