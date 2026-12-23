import 'package:collection/collection.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:genui/genui.dart';

import '../../models/view_callbacks.dart';
import '../view_edit_scope.dart';
import '../view_placeholder.dart';
import '../view_style.dart';
import '../view_withheld.dart';
import 'part_data.dart';

export 'part_data.dart'
    show
        DatumFlag,
        DatumNodes,
        DatumNone,
        DatumNumber,
        DatumOther,
        DatumText,
        PartData,
        ViewActionDef,
        ViewChildIds,
        ViewChildTemplate,
        ViewChildren,
        ViewCompare,
        ViewCondition,
        ViewDatum,
        ViewEnabledWhen,
        ViewLiteral,
        ViewPath,
        ViewProp,
        ViewRule,
        childrenSegment,
        keyOfDataPath;

/// The root of the data model where the bridge writes the unit and the
/// decimals of a key's `~meta`: `/~meta/<escaped key>/{unit,decimals}`.
const metaRoot = '~meta';

/// The root where the bridge writes a quality other than good:
/// `/~q/<escaped key>` ([ViewQuality]).
const qualityRoot = '~q';

/// The name of an action's `confirm` text inside the event Studio
/// intercepts (never sent anywhere).
const confirmEntry = r'$confirm';

/// Whether the action's button was a `danger` one.
const dangerEntry = r'$danger';

/// The quality the bridge writes at `/~q/<escaped key>`: nothing for a
/// good value, else one of these names (`ViewQualityMark` in `business`
/// writes the same ones).
enum ViewQuality {
  good(''),
  uncertain('uncertain'),
  bad('bad'),

  /// The key cannot be read: no value, an error.
  none('none');

  const ViewQuality(this.wire);

  /// The name in the data model; empty for [good], which is not written.
  final String wire;

  /// The quality [mark] names; [good] for none.
  static ViewQuality of(ViewDatum mark) => switch (mark) {
    DatumText(:final text) when text.isNotEmpty =>
      values.where((q) => q.wire == text).firstOrNull ?? good,
    _ => good,
  };

  /// No value to show: none, or a bad one.
  bool get unreadable => this == none || this == bad;
}

/// How many times a [ViewBind] opened its subscriptions since the app
/// started: what a refine turn costs is read from here in tests.
@visibleForTesting
var viewBindSubscriptions = 0;

/// How many times any [ViewBind] built: what one write to the data model
/// costs is read from here in tests.
@visibleForTesting
var viewBindBuilds = 0;

/// The key [prop] reads in [context], or null for a literal and for `$…`
/// names.
String? keyOfProp(DataContext context, ViewProp prop) {
  if (prop case ViewPath(:final path)
      when !path.split('/').last.startsWith(r'$')) {
    return keyOfDataPath(context.resolvePath(DataPath(path)).toString());
  }
  return null;
}

String _escape(String key) => key.replaceAll('~', '~0').replaceAll('/', '~1');

/// `[unit, decimals, quality]` of the key [prop] reads, as bound
/// properties; three empty literals for a literal.
List<ViewProp> metaOf(DataContext context, ViewProp prop) {
  final key = keyOfProp(context, prop);
  if (key == null) {
    return const [ViewLiteral.none, ViewLiteral.none, ViewLiteral.none];
  }
  final e = _escape(key);
  return [
    ViewPath('/$metaRoot/$e/unit'),
    ViewPath('/$metaRoot/$e/decimals'),
    ViewPath('/$qualityRoot/$e'),
  ];
}

/// Rebuilds with the values of [props] (each a literal or a path read in
/// [dataContext]). Only this widget rebuilds when one of its paths is
/// written; its subscriptions stay open across a rebuild of the surface
/// while the properties and the context's path are the same.
class ViewBind extends StatefulWidget {
  const ViewBind({
    required this.dataContext,
    required this.props,
    required this.builder,
    this.distinct,
    super.key,
  });

  final DataContext dataContext;
  final List<ViewProp> props;
  final ViewBound builder;

  /// When given, a write rebuilds only if this value of the new values
  /// differs from the last one (a container cares for the set of its
  /// children, not for what is written below them).
  final ViewBoundKey? distinct;

  @override
  State<ViewBind> createState() => _ViewBindState();
}

class _ViewBindState extends State<ViewBind> {
  static const _same = DeepCollectionEquality();
  final _subs = <ValueNotifier<Object?>?>[];
  Object? _last;

  @override
  void initState() {
    super.initState();
    _open();
  }

  @override
  void didUpdateWidget(ViewBind old) {
    super.didUpdateWidget(old);
    if (old.dataContext.path != widget.dataContext.path ||
        !identical(old.dataContext.dataModel, widget.dataContext.dataModel) ||
        !listEquals(old.props, widget.props)) {
      _close();
      _open();
    }
  }

  void _open() {
    viewBindSubscriptions++;
    for (final p in widget.props) {
      _subs.add(switch (p) {
        // The data model's notifier: this widget owns it and disposes it.
        ViewPath(:final path) => (widget.dataContext.subscribe<Object?>(
          DataPath(path),
        ) as ValueNotifier<Object?>)..addListener(_changed),
        ViewLiteral() => null,
      });
    }
    _last = widget.distinct?.call(_values);
  }

  void _close() {
    for (final s in _subs) {
      s
        ?..removeListener(_changed)
        ..dispose();
    }
    _subs.clear();
  }

  void _changed() {
    if (!mounted) {
      return;
    }
    if (widget.distinct case final pick?) {
      final now = pick(_values);
      if (_same.equals(now, _last)) {
        return;
      }
      _last = now;
    }
    setState(() {});
  }

  List<ViewDatum> get _values => [
    for (final (i, p) in widget.props.indexed)
      switch ((_subs[i], p)) {
        (final sub?, _) => ViewDatum.of(sub.value),
        (null, ViewLiteral(:final value)) => value,
        (null, ViewPath()) => const DatumNone(),
      },
  ];

  @override
  void dispose() {
    _close();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    viewBindBuilds++;
    return widget.builder(context, _values);
  }
}

/// The child [id] of [item], or a placeholder that names its part when the
/// catalog has none (genui itself throws and draws its own Material error
/// box, which would break the style contract).
Widget partOf(CatalogItemContext item, String id, [DataContext? context]) {
  final component = item.getComponent(id);
  if (component == null) {
    return ViewPlaceholder(part: '?', id: id);
  }
  if (item.getCatalogItem(component.type) == null) {
    return ViewPlaceholder(part: component.type, id: id);
  }
  final child = ViewPickable(
    id: id,
    child: ViewWithheld(id: id, child: item.buildChild(id, context)),
  );
  final show = PartData.ofComponent(component).conditionAt('showWhen');
  if (show == null) {
    return child;
  }
  // Rebuilt only when the answer changes. In the builder a part is always
  // there, or it could not be picked; so is one whose values are withheld.
  return ViewBind(
    dataContext: context ?? item.dataContext,
    props: [ViewPath(show.path)],
    distinct: (v) => conditionHolds(show, v.first),
    builder: (context, v) =>
        ViewEditScope.maybeOf(context) != null ||
            ViewWithheldScope.holds(context, id) ||
            conditionHolds(show, v.first)
        ? child
        : const SizedBox.shrink(),
  );
}

/// Whether [condition] holds for the value [now] at its path. Two values
/// that are numbers (a bool counts as 0 or 1) are compared as numbers;
/// `equals` and `not` compare anything else as it is; no value holds
/// nothing but `not`.
bool conditionHolds(ViewCondition condition, ViewDatum now) {
  final a = now is DatumText ? null : numberOf(now);
  final b = condition.value is DatumText ? null : numberOf(condition.value);
  final same = a != null && b != null ? a == b : now == condition.value;
  return switch (condition.compare) {
    .equals => same,
    .not => !same,
    .above => a != null && b != null && a > b,
    .below => a != null && b != null && a < b,
  };
}

/// The values [rules] read, as bound properties: one per rule, in order.
List<ViewProp> ruleProps(List<ViewRule> rules) => [
  for (final r in rules) ViewPath(r.when.path),
];

/// The state of the first of [rules] that holds for [values] (the values
/// of [ruleProps]); null when none does.
ViewState? ruleState(List<ViewRule> rules, List<ViewDatum> values) {
  for (final (i, r) in rules.indexed) {
    if (conditionHolds(r.when, values[i])) {
      return r.state;
    }
  }
  return null;
}

/// The children of a container: a list of ids, or a template
/// (`{path: "/…/~children", componentId}`) with one instance per entry of
/// the map the bridge keeps at the path, each in its own data context.
Widget childrenOf(
  CatalogItemContext item,
  ViewChildren children,
  ViewLayout layout,
) => switch (children) {
  ViewChildIds(:final ids) => layout([for (final id in ids) partOf(item, id)]),
  ViewChildTemplate(:final path, :final component) => ViewBind(
    dataContext: item.dataContext,
    props: [ViewPath(path)],
    distinct: (v) => switch (v.first) {
      DatumNodes(:final names) => names,
      _ => null,
    },
    builder: (context, values) => layout([
      if (values.first case DatumNodes(:final names))
        for (final name in names)
          KeyedSubtree(
            key: ValueKey(name),
            child: partOf(
              item,
              component,
              item.dataContext.nested(DataPath('$path/$name')),
            ),
          ),
    ]),
  ),
};

/// Sends [action] of [item] to the surface's action delegate, where Studio
/// takes it. [value] is the control's new value; [confirm] the
/// component's own question, `{name}` replaced by the instance's name.
void fireAction(
  CatalogItemContext item,
  ViewActionDef? action, {
  Object? value,
  String? confirm,
  bool danger = false,
}) {
  if (action == null) {
    return;
  }
  final context = item.dataContext;
  final resolved = resolveAction(context, action.context, value);
  final instance =
      context.getValue<Object?>(DataPath(r'$name'))?.toString() ??
      keyOfDataPath(context.path.toString()).split('/').last;
  item.dispatchEvent(
    UserActionEvent(
      name: action.name,
      sourceComponentId: item.id,
      context: {
        ...eventContextOf(resolved),
        confirmEntry: ?confirm?.replaceAll('{name}', instance),
        if (danger) dangerEntry: true,
      },
    ),
  );
}

/// `enabledWhen {path, equals}` as bound properties: `[value, equals]`.
List<ViewProp> enabledProps(ViewEnabledWhen? enabledWhen) =>
    switch (enabledWhen) {
      ViewEnabledWhen(:final path, :final equals) => [
        ViewPath(path),
        ViewLiteral(equals),
      ],
      null => const [ViewLiteral.none, ViewLiteral.none],
    };

/// Whether a part with `enabledWhen` may be used, from [enabledProps]'
/// values: true when the part has none, else when the value is the one
/// named.
bool isEnabled(
  ViewEnabledWhen? enabledWhen,
  ViewDatum value,
  ViewDatum equals,
) => enabledWhen == null || value == equals;

/// A bound value as a number: a bool counts as 0 or 1.
double? numberOf(ViewDatum v) => switch (v) {
  DatumNumber(:final value) => value.toDouble(),
  DatumFlag(:final value) => value ? 1 : 0,
  DatumText(:final text) => double.tryParse(text),
  DatumNone() || DatumNodes() || DatumOther() => null,
};

/// A bound value as a whole number.
int? integerOf(ViewDatum v) => switch (v) {
  DatumNumber(:final value) => value.toInt(),
  _ => null,
};

/// A bound value as a bool: a number is true when it is not zero.
bool? boolOf(ViewDatum v) => switch (v) {
  DatumFlag(:final value) => value,
  DatumNumber(:final value) => value != 0,
  _ => null,
};
