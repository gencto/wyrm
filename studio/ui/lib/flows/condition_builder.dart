import 'dart:convert';

import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../indicators/app_icon.dart';
import '../indicators/app_icon_view.dart';
import '../overlays/confirm_dialog.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';
import 'flow_intents.dart';
import 'suggest_field.dart';

/// One operator of a condition: the name the config holds, what the menu
/// reads (data: `=`, `starts with`), whether it compares with a value, and
/// whether that value is a list (`a,b,c`).
final class OperatorVm extends Equatable {
  const OperatorVm(
    this.op,
    this.label, {
    this.takesValue = true,
    this.list = false,
  });

  final String op;
  final String label;
  final bool takesValue;
  final bool list;

  @override
  List<Object?> get props => [op, label, takesValue, list];
}

/// One condition: a column, an operator, a value.
final class ConditionVm extends Equatable {
  const ConditionVm({
    this.column = '',
    this.op = '',
    this.value = '',
    this.operators = const [],
    this.portRow,
    this.port = '',
    this.portOn = false,
    this.bound = false,
    this.live = '',
  });

  final String column;
  final String op;

  /// Its constant, as its field reads it.
  final String value;

  /// The operators that suit its column; empty: every operator.
  final List<OperatorVm> operators;

  /// The inspector's row of its value port, which the port button pins to
  /// the block; null: it has no port.
  final int? portRow;

  /// The engine's name of that port (`value.0`), said in the button's
  /// tooltip.
  final String port;

  /// The port is a row of the block.
  final bool portOn;

  /// A wire feeds the port: [live] replaces the constant.
  final bool bound;
  final String live;

  @override
  List<Object?> get props => [
    column,
    op,
    value,
    operators,
    portRow,
    port,
    portOn,
    bound,
    live,
  ];
}

/// An item of the builder: a condition, or a group of conditions.
sealed class ConditionItemVm extends Equatable {
  const ConditionItemVm();
}

final class ConditionOneVm extends ConditionItemVm {
  const ConditionOneVm(this.condition);

  final ConditionVm condition;

  @override
  List<Object?> get props => [condition];
}

final class ConditionGroupVm extends ConditionItemVm {
  const ConditionGroupVm(this.match, this.conditions);

  final String match;
  final List<ConditionVm> conditions;

  @override
  List<Object?> get props => [match, conditions];
}

/// A choice the builder writes into another row of the inspector (how the
/// conditions join, what happens to the rows that pass).
final class CompanionVm extends Equatable {
  const CompanionVm({
    required this.row,
    required this.value,
    required this.choices,
  });

  final int row;
  final String value;
  final List<String> choices;

  @override
  List<Object?> get props => [row, value, choices];
}

/// What [ConditionBuilder] draws.
final class ConditionBuilderVm extends Equatable {
  const ConditionBuilderVm({
    required this.id,
    required this.maxConditions,
    required this.maxInItems,
    this.items = const [],
    this.columns = const [],
    this.operators = const [],
    this.matchChoices = const [],
    this.match,
    this.mode,
    this.expr,
    this.exprRow,
    this.count,
    this.total,
  });

  final String id;
  final List<ConditionItemVm> items;

  /// The columns of the live table; empty: a column is typed.
  final List<String> columns;

  /// Every operator: what a condition whose column is not known offers.
  final List<OperatorVm> operators;

  /// How a group's conditions join (data: `all`, `any`).
  final List<String> matchChoices;
  final CompanionVm? match;
  final CompanionVm? mode;

  /// The advanced expression; null: the block has none.
  final String? expr;
  final int? exprRow;

  /// The rows that pass and the rows that came, when both are known.
  final int? count;
  final int? total;

  /// The engine's bounds: more is refused here, with a text.
  final int maxConditions;
  final int maxInItems;

  @override
  List<Object?> get props => [
    id,
    items,
    columns,
    operators,
    matchChoices,
    match,
    mode,
    expr,
    exprRow,
    count,
    total,
    maxConditions,
    maxInItems,
  ];
}

/// A condition as it is typed.
final class _Cond {
  _Cond({this.column = '', this.op = '', this.value = ''});

  String column;
  String op;
  String value;

  Map<String, Object?> get json => {'column': column, 'op': op, 'value': value};
}

/// One entry of a menu of the builder: the value it writes and what it
/// reads.
final class _Choice {
  const _Choice(this.value, this.label);

  final String value;
  final String label;
}

/// An item as it is typed: a condition, or a group ([group] not null).
final class _Item {
  _Item.one(_Cond this.cond) : group = null, match = '';
  _Item.group(this.match, List<_Cond> this.group) : cond = null;

  final _Cond? cond;
  final List<_Cond>? group;
  String match;

  List<_Cond> get all => group ?? [cond!];
}

/// The condition builder of the flow inspector (flow-editor.md §29): the
/// conditions of a filter or of a table editor, a line per condition with
/// its column, operator and value; one level of groups; how they join; the
/// rows that pass counted; `Advanced` for the expression instead.
///
/// Every change hands the whole list to [onChanged] as JSON (each value a
/// text; the app types it by its operator). The other rows it writes
/// (match, mode, the expression) go to [onTyped]; a value's port is put on
/// the block by [onPin].
class ConditionBuilder extends StatefulWidget {
  const ConditionBuilder({
    required this.vm,
    required this.decoration,
    required this.onChanged,
    this.onTyped,
    this.onPin,
    super.key,
  });

  final ConditionBuilderVm vm;
  final BoxDecoration decoration;
  final ValueChanged<String> onChanged;
  final ValueChanged<RowTyped>? onTyped;
  final ValueChanged<RowPinned>? onPin;

  @override
  State<ConditionBuilder> createState() => _ConditionBuilderState();
}

class _ConditionBuilderState extends State<ConditionBuilder> {
  late List<_Item> _items = _read(widget.vm.items);
  late bool _advanced = (widget.vm.expr ?? '').isNotEmpty;
  late final _expr = TextEditingController(text: widget.vm.expr ?? '');

  /// One controller per typed field, by the condition's place and key.
  final _cells = <String, TextEditingController>{};
  final _focus = FocusScopeNode();

  /// The place of the condition whose list is too long; null: none.
  String? _tooLong;

  static List<_Item> _read(List<ConditionItemVm> items) => [
    for (final i in items)
      switch (i) {
        ConditionOneVm(:final condition) => _Item.one(_cond(condition)),
        ConditionGroupVm(:final match, :final conditions) => _Item.group(
          match,
          [for (final c in conditions) _cond(c)],
        ),
      },
  ];

  static _Cond _cond(ConditionVm c) =>
      _Cond(column: c.column, op: c.op, value: c.value);

  @override
  void didUpdateWidget(ConditionBuilder old) {
    super.didUpdateWidget(old);
    // It keeps what is typed while one of its fields has the focus, else
    // follows the value.
    if (!_focus.hasFocus) {
      if (old.vm.items != widget.vm.items) {
        _items = _read(widget.vm.items);
        _tooLong = null;
        _sync();
      }
      final expr = widget.vm.expr ?? '';
      if (_expr.text != expr) {
        _expr.text = expr;
        _advanced = _advanced || expr.isNotEmpty;
      }
    }
  }

  @override
  void dispose() {
    for (final c in _cells.values) {
      c.dispose();
    }
    _expr.dispose();
    _focus.dispose();
    super.dispose();
  }

  /// The typed fields take the texts of the conditions that stand at their
  /// places now (a line was removed above them).
  void _sync() {
    final texts = <String, String>{};
    for (final (i, item) in _items.indexed) {
      for (final (j, c) in item.all.indexed) {
        final at = item.group == null ? '$i' : '$i.$j';
        texts['$at.column'] = c.column;
        texts['$at.value'] = c.value;
      }
    }
    for (final MapEntry(:key, value: ctl) in _cells.entries) {
      final v = texts[key] ?? '';
      if (ctl.text != v) {
        ctl.text = v;
      }
    }
  }

  int get _count => _items.fold(0, (n, i) => n + i.all.length);

  void _emit() => widget.onChanged(
    jsonEncode([
      for (final i in _items)
        if (i.group case final g?)
          {
            'match': i.match,
            'conditions': [for (final c in g) c.json],
          }
        else
          i.cond!.json,
    ]),
  );

  void _edit(VoidCallback change, {bool sync = false}) {
    setState(() {
      change();
      if (sync) {
        _sync();
      }
    });
    _emit();
  }

  /// The conditions the app knows, in the order of their numbers.
  List<ConditionVm> get _known => [
    for (final i in widget.vm.items)
      ...switch (i) {
        ConditionOneVm(:final condition) => [condition],
        ConditionGroupVm(:final conditions) => conditions,
      },
  ];

  Future<void> _back() async {
    final row = widget.vm.exprRow;
    if (_expr.text.trim().isNotEmpty) {
      final ok = await ConfirmDialog.ask(
        context,
        title: S.current.condExprLostTitle,
        message: S.current.condExprLostBody,
        confirm: S.current.condExprLostOk,
        cancel: S.current.cancel,
      );
      if (!ok || !mounted) {
        return;
      }
      _expr.clear();
      if (row != null) {
        widget.onTyped?.call(RowTyped(row, ''));
      }
    }
    setState(() => _advanced = false);
  }

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final vm = widget.vm;
    final known = _known;
    final full = _count >= vm.maxConditions;
    final small = TextStyle(fontSize: FontSizes.xs, color: c.text4);

    Widget drop({
      required String keyName,
      required String? value,
      required List<_Choice> items,
      required ValueChanged<String> onPicked,
      String? hint,
    }) => Container(
      height: AppSizes.flowControl,
      decoration: widget.decoration,
      padding: const EdgeInsets.symmetric(horizontal: AppSpacing.sm),
      child: DropdownButtonHideUnderline(
        child: DropdownButton<String>(
          key: ValueKey('cond-${vm.id}-$keyName'),
          value: items.any((i) => i.value == value) ? value : null,
          hint: hint == null
              ? null
              : Text(
                  hint,
                  maxLines: 1,
                  overflow: .ellipsis,
                  style: mono(size: FontSizes.sm, color: c.text4),
                ),
          isExpanded: true,
          isDense: true,
          dropdownColor: c.ground3,
          icon: AppIconView(
            AppIcon.uiChevronDown,
            size: AppSizes.flowDropChevron,
            color: c.text4,
          ),
          style: mono(size: FontSizes.sm, color: c.text1),
          items: [
            for (final i in items)
              DropdownMenuItem(
                value: i.value,
                child: Tooltip(
                  message: i.label,
                  child: Text(i.label, maxLines: 1, overflow: .ellipsis),
                ),
              ),
          ],
          onChanged: (x) => x == null ? null : onPicked(x),
        ),
      ),
    );

    Widget text({
      required String at,
      required String value,
      required String hint,
      required ValueChanged<String> onTyped,
    }) {
      final ctl = _cells.putIfAbsent(
        at,
        () => TextEditingController(text: value),
      );
      return Container(
        height: AppSizes.flowControl,
        decoration: widget.decoration,
        padding: const EdgeInsets.symmetric(horizontal: AppSpacing.sm),
        alignment: .centerLeft,
        child: TextField(
          key: ValueKey('cond-${vm.id}-$at'),
          controller: ctl,
          onChanged: onTyped,
          autocorrect: false,
          enableSuggestions: false,
          style: mono(size: FontSizes.sm, color: c.text1),
          decoration:
              InputDecoration.collapsed(
                hintText: hint,
                hintStyle: mono(size: FontSizes.sm, color: c.text4),
              ).copyWith(
                enabledBorder: InputBorder.none,
                focusedBorder: InputBorder.none,
                filled: false,
              ),
        ),
      );
    }

    Widget remove(String keyName, String tip, VoidCallback onTap) => SizedBox(
      width: AppSizes.flowRowsRemove,
      height: AppSizes.flowControl,
      child: Tooltip(
        message: tip,
        child: InkWell(
          key: ValueKey('cond-${vm.id}-$keyName'),
          borderRadius: const BorderRadius.all(Radius.circular(AppRadii.chip)),
          onTap: onTap,
          child: Center(
            child: AppIconView(
              AppIcon.uiClose,
              size: AppSizes.flowRowsRemoveIcon,
              color: c.text4,
            ),
          ),
        ),
      ),
    );

    // One condition: its column and operator on a line, its value under
    // them. [n] is its number through the whole list.
    Widget condition(String at, _Cond cond, int n, VoidCallback onRemove) {
      final app = n < known.length ? known[n] : null;
      final same = app != null && app.column == cond.column;
      final ops = same && app.operators.isNotEmpty
          ? app.operators
          : vm.operators;
      final op = ops.where((o) => o.op == cond.op).firstOrNull;
      final all = vm.operators.where((o) => o.op == cond.op).firstOrNull;
      final takes = (op ?? all)?.takesValue ?? true;
      final list = (op ?? all)?.list ?? false;
      final bound = same && app.bound;
      // The column's field, named by the condition's place.
      final columnField = 'cond-${vm.id}-$at.column';
      void value(String x) {
        final long = list && x.split(',').length > vm.maxInItems;
        if (long) {
          // Refused: the engine takes no longer list.
          setState(() {
            cond.value = x;
            _tooLong = at;
          });
          return;
        }
        if (_tooLong == at) {
          _tooLong = null;
        }
        _edit(() => cond.value = x);
      }

      return Column(
        crossAxisAlignment: .stretch,
        spacing: AppSpacing.xs,
        children: [
          Row(
            spacing: AppSpacing.flowRowParts,
            children: [
              Expanded(
                flex: 3,
                child: vm.columns.isEmpty
                    ? text(
                        at: '$at.column',
                        value: cond.column,
                        hint: S.current.condColumn,
                        onTyped: (x) => _edit(() => cond.column = x),
                      )
                    : SuggestField(
                        key: ValueKey('cond-col-${vm.id}-$at'),
                        vm: SuggestFieldVm(
                          id: columnField,
                          value: cond.column,
                          choices: vm.columns,
                          menuLabel: S.current.condColumn,
                        ),
                        decoration: widget.decoration,
                        onChanged: (x) => _edit(() => cond.column = x),
                      ),
              ),
              Expanded(
                flex: 2,
                child: drop(
                  keyName: '$at.op',
                  value: cond.op,
                  hint: S.current.condOperator,
                  items: [for (final o in ops) _Choice(o.op, o.label)],
                  onPicked: (x) => _edit(() => cond.op = x),
                ),
              ),
              remove('$at.remove', S.current.condRemove, onRemove),
            ],
          ),
          if (takes)
            Row(
              spacing: AppSpacing.flowRowParts,
              children: [
                Expanded(
                  child: bound
                      ? Container(
                          height: AppSizes.flowControl,
                          padding: Insets.control,
                          alignment: .centerLeft,
                          decoration: BoxDecoration(
                            border: .all(color: c.goodLine),
                            borderRadius: const BorderRadius.all(
                              Radius.circular(AppRadii.segment),
                            ),
                          ),
                          child: Row(
                            spacing: AppSpacing.sm,
                            children: [
                              Expanded(
                                child: Tooltip(
                                  message: app.live,
                                  child: Text(
                                    app.live.isEmpty ? '—' : app.live,
                                    maxLines: 1,
                                    overflow: .ellipsis,
                                    style: mono(
                                      size: FontSizes.sm,
                                      color: c.emberNew,
                                    ),
                                  ),
                                ),
                              ),
                              Text(S.current.boundMark, style: small),
                            ],
                          ),
                        )
                      : text(
                          at: '$at.value',
                          value: cond.value,
                          hint: S.current.condValue,
                          onTyped: value,
                        ),
                ),
                if (same && app.portRow != null && widget.onPin != null)
                  SizedBox(
                    width: AppSizes.flowRowsRemove,
                    height: AppSizes.flowControl,
                    child: Tooltip(
                      message: S.current.condPort(app.port),
                      child: InkWell(
                        key: ValueKey('cond-${vm.id}-$at.port'),
                        borderRadius: const BorderRadius.all(
                          Radius.circular(AppRadii.chip),
                        ),
                        onTap: bound
                            ? null
                            : () => widget.onPin!(
                                RowPinned(app.portRow!, on: !app.portOn),
                              ),
                        child: Center(
                          child: AppIconView(
                            AppIcon.uiBind,
                            size: AppSizes.flowInspectorIcon,
                            color: bound
                                ? c.good
                                : (app.portOn ? c.emberSoft : c.text4),
                          ),
                        ),
                      ),
                    ),
                  )
                else
                  const SizedBox(width: AppSizes.flowRowsRemove),
              ],
            ),
          if (_tooLong == at)
            Text(
              S.current.condInMax(vm.maxInItems),
              key: ValueKey('cond-${vm.id}-$at.long'),
              style: TextStyle(fontSize: FontSizes.xs, color: c.bad),
            ),
        ],
      );
    }

    Widget link(String keyName, String label, VoidCallback? onTap) =>
        TextButton(
          key: ValueKey('cond-${vm.id}-$keyName'),
          onPressed: onTap,
          child: Text(
            label,
            style: TextStyle(
              fontSize: FontSizes.sm,
              color: onTap == null ? c.muted : c.ember,
            ),
          ),
        );

    List<_Choice> matches() => [
      for (final m in vm.matchChoices) _Choice(m, S.current.condMatch(m)),
    ];

    final head = Row(
      spacing: AppSpacing.flowRowParts,
      children: [
        if (vm.match case final m? when !_advanced)
          Expanded(
            child: drop(
              keyName: 'match',
              value: m.value,
              items: [
                for (final x in m.choices) _Choice(x, S.current.condMatch(x)),
              ],
              onPicked: (x) => widget.onTyped?.call(RowTyped(m.row, x)),
            ),
          ),
        if (vm.mode case final m?)
          Expanded(
            child: Tooltip(
              message: S.current.condMode,
              child: drop(
                keyName: 'mode',
                value: m.value,
                items: [for (final x in m.choices) _Choice(x, x)],
                onPicked: (x) => widget.onTyped?.call(RowTyped(m.row, x)),
              ),
            ),
          ),
      ],
    );
    final counted = switch ((vm.count, vm.total)) {
      (final n?, final of?) => Text(
        S.current.condCount(n, of),
        key: ValueKey('cond-${vm.id}-count'),
        style: mono(size: FontSizes.xs, color: c.text3),
      ),
      _ => null,
    };

    if (_advanced) {
      return FocusScope(
        node: _focus,
        child: Column(
          crossAxisAlignment: .stretch,
          spacing: AppSpacing.flowLines,
          children: [
            if (vm.mode != null) head,
            Text(S.current.condExprNote, style: small),
            Container(
              decoration: widget.decoration,
              padding: Insets.control,
              child: TextField(
                key: ValueKey('cond-${vm.id}-expr'),
                controller: _expr,
                minLines: 2,
                maxLines: 6,
                autocorrect: false,
                enableSuggestions: false,
                onChanged: (x) => switch (vm.exprRow) {
                  final row? => widget.onTyped?.call(RowTyped(row, x)),
                  null => null,
                },
                style: mono(size: FontSizes.sm, color: c.text1),
                decoration: const InputDecoration.collapsed(hintText: '')
                    .copyWith(
                      enabledBorder: InputBorder.none,
                      focusedBorder: InputBorder.none,
                      filled: false,
                    ),
              ),
            ),
            Row(
              children: [
                link('back', S.current.condBack, _back),
                const Spacer(),
                ?counted,
              ],
            ),
          ],
        ),
      );
    }

    var n = 0;
    return FocusScope(
      node: _focus,
      child: Column(
        crossAxisAlignment: .stretch,
        spacing: AppSpacing.flowLines,
        children: [
          if (vm.match != null || vm.mode != null) head,
          if (_items.isEmpty) Text(S.current.condEmpty, style: small),
          for (final (i, item) in _items.indexed)
            if (item.group case final g?)
              Container(
                key: ValueKey('cond-${vm.id}-group-$i'),
                padding: Insets.control,
                decoration: BoxDecoration(
                  border: Border(
                    left: BorderSide(
                      color: c.emberLine,
                      width: AppSizes.viewShapeLine,
                    ),
                  ),
                ),
                child: Column(
                  crossAxisAlignment: .stretch,
                  spacing: AppSpacing.flowLines,
                  children: [
                    Row(
                      spacing: AppSpacing.flowRowParts,
                      children: [
                        Text(S.current.condGroup.toUpperCase(), style: small),
                        Expanded(
                          child: drop(
                            keyName: '$i.match',
                            value: item.match,
                            items: matches(),
                            onPicked: (x) => _edit(() => item.match = x),
                          ),
                        ),
                        remove(
                          '$i.remove',
                          S.current.condRemoveGroup,
                          () => _edit(() => _items.removeAt(i), sync: true),
                        ),
                      ],
                    ),
                    for (final (j, cond) in g.indexed)
                      condition(
                        '$i.$j',
                        cond,
                        n++,
                        () => _edit(() => g.removeAt(j), sync: true),
                      ),
                    Align(
                      alignment: .centerLeft,
                      child: link(
                        '$i.add',
                        '+ ${S.current.condAdd}',
                        full ? null : () => _edit(() => g.add(_Cond())),
                      ),
                    ),
                  ],
                ),
              )
            else
              condition(
                '$i',
                item.cond!,
                n++,
                () => _edit(() => _items.removeAt(i), sync: true),
              ),
          Wrap(
            crossAxisAlignment: .center,
            children: [
              link(
                'add',
                '+ ${S.current.condAdd}',
                full ? null : () => _edit(() => _items.add(_Item.one(_Cond()))),
              ),
              link(
                'add-group',
                '+ ${S.current.condAddGroup}',
                full
                    ? null
                    : () => _edit(
                        () => _items.add(
                          _Item.group(
                            vm.matchChoices.lastOrNull ?? '',
                            [_Cond()],
                          ),
                        ),
                      ),
              ),
              if (vm.exprRow != null)
                link(
                  'advanced',
                  S.current.condAdvanced,
                  () => setState(() => _advanced = true),
                ),
            ],
          ),
          if (full)
            Text(
              S.current.condMax(vm.maxConditions),
              key: ValueKey('cond-${vm.id}-max'),
              style: TextStyle(fontSize: FontSizes.xs, color: c.warn),
            ),
          ?counted,
        ],
      ),
    );
  }
}
