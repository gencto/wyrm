import 'package:equatable/equatable.dart';
import 'package:flutter/foundation.dart' show listEquals;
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
import 'condition_words.dart';
import 'flow_intents.dart';
import 'row_value.dart';
import 'suggest_field.dart';

/// One operator a condition may pick: what it is ([ref]), the form of
/// its value ([takes]), and whether it suits the column ([suits] false:
/// the live table says the column holds another kind of value; a
/// condition's own operator is offered all the same, with this said).
final class OperatorVm extends Equatable {
  const OperatorVm(
    this.ref, {
    this.takes = ConditionTakes.value,
    this.suits = true,
  });

  final OperatorRef ref;
  final ConditionTakes takes;
  final bool suits;

  /// What the menu reads.
  String get label => suits ? ref.label : S.current.condOpUnsuited(ref.label);

  @override
  List<Object?> get props => [ref, takes, suits];
}

/// One condition: a column, an operator, a value.
final class ConditionVm extends Equatable {
  const ConditionVm({
    this.column = '',
    this.op,
    this.value = '',
    this.items = const [],
    this.low = '',
    this.high = '',
    this.problem,
    this.operators = const [],
    this.portRow,
    this.port = '',
    this.portOn = false,
    this.bound = false,
    this.live = '',
  });

  final String column;

  /// Null: none picked.
  final OperatorRef? op;

  /// Its constant, as each form of its field reads it: one value's text,
  /// the items of a list, the two ends of a pair.
  final String value;
  final List<String> items;
  final String low;
  final String high;

  /// What is wrong with the constant; null: nothing.
  final ConditionProblem? problem;

  /// The operators it may pick; empty: every operator.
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
    items,
    low,
    high,
    problem,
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

  final ConditionMatch match;
  final List<ConditionVm> conditions;

  @override
  List<Object?> get props => [match, conditions];
}

/// A choice the builder writes into another row of the inspector (how the
/// conditions join, what happens to the rows that pass).
final class CompanionVm<T extends Enum> extends Equatable {
  const CompanionVm({
    required this.row,
    required this.value,
    required this.choices,
  });

  final int row;
  final T value;
  final List<T> choices;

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

  /// How a group's conditions may join.
  final List<ConditionMatch> matchChoices;
  final CompanionVm<ConditionMatch>? match;
  final CompanionVm<PassMode>? mode;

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
  _Cond({
    this.from,
    this.column = '',
    this.op,
    String value = '',
    List<String> items = const [],
    String low = '',
    String high = '',
  }) : items = [...items],
       value = TextEditingController(text: value),
       low = TextEditingController(text: low),
       high = TextEditingController(text: high);

  factory _Cond.of(ConditionVm c, int from) => _Cond(
    from: from,
    column: c.column,
    op: c.op,
    value: c.value,
    items: c.items,
    low: c.low,
    high: c.high,
  );

  /// Its number in the list the app holds; null: not there yet.
  int? from;
  String column;
  OperatorRef? op;
  List<String> items;

  /// What is typed for its value, each form in its own field.
  final TextEditingController value;
  final TextEditingController low;
  final TextEditingController high;
  final columnText = TextEditingController();
  final item = TextEditingController();

  /// Whether it goes into the flow: a condition that is there stays there
  /// while it is edited; a new one enters once it names a column and an
  /// operator (the engine refuses a condition without them).
  bool get written => from != null || (column.trim().isNotEmpty && op != null);

  void dispose() {
    value.dispose();
    low.dispose();
    high.dispose();
    columnText.dispose();
    item.dispose();
  }
}

/// An item as it is typed: a condition, or a group ([group] not null).
final class _Item {
  _Item.one(_Cond this.cond) : group = null, match = ConditionMatch.all;
  _Item.group(this.match, List<_Cond> this.group) : cond = null;

  final _Cond? cond;
  final List<_Cond>? group;
  ConditionMatch match;

  List<_Cond> get all => group ?? [cond!];

  /// A group is written once one of its conditions is.
  bool get written => all.any((c) => c.written);
}

/// The condition builder of the flow inspector (flow-editor.md §29): the
/// conditions of a filter or of a table editor, a line per condition with
/// its column, operator and value; one level of groups; how they join; the
/// rows that pass counted; `Advanced` for the expression instead.
///
/// Every change hands the whole list to [onChanged], typed: each
/// condition with the number it had, its operator, and its value in the
/// form the operator takes. A new condition is handed on once it names a
/// column and an operator. The other rows it writes (match, mode, the
/// expression) go to [onTyped]; a value's port is put on the block by
/// [onPin].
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
  final ValueChanged<List<ConditionItemEdit>> onChanged;
  final ValueChanged<RowTyped>? onTyped;
  final ValueChanged<RowPinned>? onPin;

  @override
  State<ConditionBuilder> createState() => _ConditionBuilderState();
}

class _ConditionBuilderState extends State<ConditionBuilder> {
  late List<_Item> _items = _read(widget.vm.items);
  late bool _advanced = (widget.vm.expr ?? '').isNotEmpty;
  late final _expr = TextEditingController(text: widget.vm.expr ?? '');
  final _focus = FocusScopeNode();

  /// The list the app holds, as this builder would hand it on: a change
  /// that leaves it the same (a line that is not in the flow yet) is not
  /// handed on.
  List<ConditionItemEdit> _handed = const [];

  @override
  void initState() {
    super.initState();
    _handed = _edits();
  }

  /// The condition whose list is full; null: none.
  _Cond? _tooLong;

  static List<_Item> _read(List<ConditionItemVm> items) {
    var n = 0;
    return [
      for (final i in items)
        switch (i) {
          ConditionOneVm(:final condition) => _Item.one(
            _Cond.of(condition, n++),
          ),
          ConditionGroupVm(:final match, :final conditions) => _Item.group(
            match,
            [for (final c in conditions) _Cond.of(c, n++)],
          ),
        },
    ];
  }

  /// The list the app holds now, with the lines of this builder that are
  /// not in the flow yet put back where they stood.
  List<_Item> _merged(List<ConditionItemVm> items) {
    final next = _read(items);
    var at = 0;
    for (final old in _items) {
      if (!old.written) {
        // A new condition, or a new group: after the items before it.
        next.insert(at.clamp(0, next.length), old);
        at++;
        continue;
      }
      final now = at < next.length ? next[at] : null;
      if (old.group case final was?) {
        if (now?.group case final g?) {
          var k = 0;
          for (final c in was) {
            if (c.written) {
              k++;
            } else {
              g.insert(k.clamp(0, g.length), c);
              k++;
            }
          }
        }
      }
      at++;
    }
    return next;
  }

  void _drop(Iterable<_Item> items, {required Set<_Cond> keep}) {
    for (final i in items) {
      for (final c in i.all) {
        if (!keep.contains(c)) {
          c.dispose();
        }
      }
    }
  }

  @override
  void didUpdateWidget(ConditionBuilder old) {
    super.didUpdateWidget(old);
    // It keeps what is typed while one of its fields has the focus, else
    // follows the value.
    if (!_focus.hasFocus) {
      if (old.vm.items != widget.vm.items) {
        final before = _items;
        _items = _merged(widget.vm.items);
        _drop(before, keep: {for (final i in _items) ...i.all});
        _tooLong = null;
        _handed = _edits();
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
    _drop(_items, keep: const {});
    _expr.dispose();
    _focus.dispose();
    super.dispose();
  }

  int get _count => _items.fold(0, (n, i) => n + i.all.length);

  /// Every operator the builder knows by its reference.
  OperatorVm? _operator(_Cond c, List<OperatorVm> ops) =>
      ops.where((o) => o.ref == c.op).firstOrNull ??
      widget.vm.operators.where((o) => o.ref == c.op).firstOrNull;

  ConditionTakes _takes(_Cond c) =>
      _operator(c, const [])?.takes ?? ConditionTakes.value;

  ConditionEdit _edited(_Cond c) => ConditionEdit(
    from: c.from,
    column: c.column,
    op: c.op,
    value: switch (_takes(c)) {
      ConditionTakes.list => ConditionItemsEdit([...c.items]),
      ConditionTakes.pair => ConditionPairEdit(c.low.text, c.high.text),
      ConditionTakes.value ||
      ConditionTakes.nothing => ConditionTextEdit(c.value.text),
    },
  );

  /// Hands the list on, then numbers its conditions as the app now does:
  /// what was handed on is the list the next change is made from.
  List<ConditionItemEdit> _edits() => [
    for (final i in _items)
      if (i.written)
        if (i.group case final g?)
          ConditionGroupEdit(i.match, [
            for (final c in g)
              if (c.written) _edited(c),
          ])
        else
          ConditionOneEdit(_edited(i.cond!)),
  ];

  void _emit() {
    final edits = _edits();
    // A change to a line that is not in the flow yet changes nothing there.
    if (!listEquals(edits, _handed)) {
      _handed = edits;
      widget.onChanged(edits);
    }
    var n = 0;
    for (final i in _items) {
      for (final c in i.all) {
        if (c.written) {
          c.from = n++;
        }
      }
    }
  }

  void _edit(VoidCallback change) {
    setState(change);
    _emit();
  }

  void _remove(List<_Cond> from, int at) => _edit(() {
    final c = from.removeAt(at);
    WidgetsBinding.instance.addPostFrameCallback((_) => c.dispose());
  });

  /// Removes the item at [at] (a condition, or a group with its own).
  void _take(int at) => _edit(() {
    final gone = _items.removeAt(at);
    WidgetsBinding.instance.addPostFrameCallback(
      (_) => _drop([gone], keep: const {}),
    );
  });

  /// The conditions the app knows, in the order of their numbers.
  List<ConditionVm> get _known => [
    for (final i in widget.vm.items)
      ...switch (i) {
        ConditionOneVm(:final condition) => [condition],
        ConditionGroupVm(:final conditions) => conditions,
      },
  ];

  /// A new line: the first operator, and no column yet.
  _Cond _blank() => _Cond(op: widget.vm.operators.firstOrNull?.ref);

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

    Widget drop<T>({
      required String keyName,
      required T? value,
      required List<T> items,
      required String Function(T item) label,
      required ValueChanged<T> onPicked,
      bool Function(T item)? warns,
      String? hint,
    }) => Tooltip(
      // What is picked, whole: the field may cut it short.
      message: value != null && items.contains(value) ? label(value) : '',
      child: Container(
        height: AppSizes.flowControl,
        decoration: widget.decoration,
        padding: const EdgeInsets.symmetric(horizontal: AppSpacing.sm),
        child: DropdownButtonHideUnderline(
          child: DropdownButton<T>(
            key: ValueKey('cond-${vm.id}-$keyName'),
            value: items.contains(value) ? value : null,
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
                  value: i,
                  child: Tooltip(
                    message: label(i),
                    child: Text(
                      label(i),
                      maxLines: 1,
                      overflow: .ellipsis,
                      style: warns?.call(i) ?? false
                          ? mono(size: FontSizes.sm, color: c.warn)
                          : null,
                    ),
                  ),
                ),
            ],
            onChanged: (x) => x == null ? null : onPicked(x),
          ),
        ),
      ),
    );

    Widget text({
      required String at,
      required TextEditingController controller,
      required String hint,
      ValueChanged<String>? onTyped,
      ValueChanged<String>? onSubmitted,
    }) => Container(
      height: AppSizes.flowControl,
      decoration: widget.decoration,
      padding: const EdgeInsets.symmetric(horizontal: AppSpacing.sm),
      alignment: .centerLeft,
      child: TextField(
        key: ValueKey('cond-${vm.id}-$at'),
        controller: controller,
        onChanged: onTyped,
        onSubmitted: onSubmitted,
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

    Widget tool(
      String keyName,
      AppIcon icon,
      String tip,
      VoidCallback? onTap, {
      int turns = 0,
    }) => SizedBox(
      width: AppSizes.flowRowsRemove,
      height: AppSizes.flowControl,
      child: Tooltip(
        message: tip,
        child: InkWell(
          key: ValueKey('cond-${vm.id}-$keyName'),
          borderRadius: const BorderRadius.all(Radius.circular(AppRadii.chip)),
          onTap: onTap,
          child: Center(
            child: RotatedBox(
              quarterTurns: turns,
              child: AppIconView(
                icon,
                size: AppSizes.flowRowsRemoveIcon,
                color: onTap == null ? c.muted : c.text4,
              ),
            ),
          ),
        ),
      ),
    );

    // Up and down of the line at [at] of [list]; none for the only line.
    List<Widget> moves<T>(String at, List<T> list, int i) => [
      if (list.length > 1) ...[
        tool(
          '$at.up',
          AppIcon.uiChevronDown,
          S.current.columnsUp,
          i == 0
              ? null
              : () => _edit(() => list.insert(i - 1, list.removeAt(i))),
          turns: 2,
        ),
        tool(
          '$at.down',
          AppIcon.uiChevronDown,
          S.current.columnsDown,
          i == list.length - 1
              ? null
              : () => _edit(() => list.insert(i + 1, list.removeAt(i))),
        ),
      ],
    ];

    Widget remover(String at, String tip, VoidCallback onRemove) =>
        tool('$at.remove', AppIcon.uiClose, tip, onRemove);

    // The items of a list operator: a chip each, then a field that adds
    // one with Enter (so an item may hold a comma).
    Widget chips(String at, _Cond cond) {
      void add(String x) {
        final item = x.trim();
        if (item.isEmpty) {
          return;
        }
        if (cond.items.length >= vm.maxInItems) {
          // Refused: the engine takes no longer list.
          setState(() => _tooLong = cond);
          return;
        }
        cond.item.clear();
        if (!cond.items.contains(item)) {
          _edit(() => cond.items.add(item));
        }
      }

      return Column(
        crossAxisAlignment: .stretch,
        spacing: AppSpacing.xs,
        children: [
          if (cond.items.isNotEmpty)
            Wrap(
              spacing: AppSpacing.xs,
              runSpacing: AppSpacing.xs,
              children: [
                for (final (k, item) in cond.items.indexed)
                  Container(
                    key: ValueKey('cond-${vm.id}-$at.item-$k'),
                    padding: const EdgeInsets.only(left: AppSpacing.sm),
                    decoration: widget.decoration,
                    child: Row(
                      mainAxisSize: .min,
                      children: [
                        Flexible(
                          child: Text(
                            item,
                            maxLines: 1,
                            overflow: .ellipsis,
                            style: mono(size: FontSizes.sm, color: c.text1),
                          ),
                        ),
                        tool(
                          '$at.item-$k.remove',
                          AppIcon.uiClose,
                          S.current.condItemRemove,
                          () => _edit(() {
                            cond.items.removeAt(k);
                            if (_tooLong == cond) {
                              _tooLong = null;
                            }
                          }),
                        ),
                      ],
                    ),
                  ),
              ],
            ),
          text(
            at: '$at.item',
            controller: cond.item,
            hint: S.current.condItemAdd,
            onSubmitted: add,
          ),
        ],
      );
    }

    // One condition: its column and operator on a line, its value under
    // them.
    Widget condition(
      String at,
      _Cond cond, {
      required List<Widget> moves,
      required Widget remove,
    }) {
      final from = cond.from;
      final app = from != null && from < known.length ? known[from] : null;
      final same = app != null && app.column == cond.column;
      final offered = same && app.operators.isNotEmpty
          ? app.operators
          : vm.operators;
      // Its own operator is always in the menu: one the builder has no
      // words for (a newer engine's) under its name, taking one value.
      final own =
          _operator(cond, offered) ??
          switch (cond.op) {
            final ref? => OperatorVm(ref),
            null => null,
          };
      final ops = [
        ...offered,
        if (own != null && !offered.any((o) => o.ref == own.ref)) own,
      ];
      // The column's field, named by its line.
      final columnField = 'cond-${vm.id}-$at.column';
      final takes = own?.takes ?? ConditionTakes.value;
      final bound = same && app.bound;
      if (cond.columnText.text != cond.column) {
        cond.columnText.text = cond.column;
      }
      final value = switch (takes) {
        ConditionTakes.nothing => null,
        ConditionTakes.value => text(
          at: '$at.value',
          controller: cond.value,
          hint: S.current.condValue,
          onTyped: (_) => _edit(() {}),
        ),
        ConditionTakes.list => chips(at, cond),
        ConditionTakes.pair => Row(
          spacing: AppSpacing.flowRowParts,
          children: [
            Expanded(
              child: text(
                at: '$at.low',
                controller: cond.low,
                hint: S.current.condLow,
                onTyped: (_) => _edit(() {}),
              ),
            ),
            Expanded(
              child: text(
                at: '$at.high',
                controller: cond.high,
                hint: S.current.condHigh,
                onTyped: (_) => _edit(() {}),
              ),
            ),
          ],
        ),
      };

      return Column(
        crossAxisAlignment: .stretch,
        spacing: AppSpacing.xs,
        children: [
          Row(
            spacing: AppSpacing.flowRowParts,
            children: [
              Expanded(
                child: vm.columns.isEmpty
                    ? text(
                        at: '$at.column',
                        controller: cond.columnText,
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
                child: drop<OperatorVm>(
                  keyName: '$at.op',
                  value: own == null
                      ? null
                      : ops.where((o) => o.ref == own.ref).firstOrNull,
                  hint: S.current.condOperator,
                  items: ops,
                  label: (o) => o.label,
                  warns: (o) => !o.suits,
                  onPicked: (x) => _edit(() => cond.op = x.ref),
                ),
              ),
              remove,
            ],
          ),
          // Its value, and the tools that move the line.
          if (value != null || moves.isNotEmpty)
            Row(
              crossAxisAlignment: .start,
              spacing: AppSpacing.flowRowParts,
              children: [
                Expanded(
                  child: value == null
                      ? const SizedBox.shrink()
                      : bound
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
                      : value,
                ),
                ...moves,
                if (value == null)
                  const SizedBox.shrink()
                else if (same && app.portRow != null && widget.onPin != null)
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
          if (same && !bound && value != null)
            if (app.problem case final p?)
              Text(
                p.label,
                key: ValueKey('cond-${vm.id}-$at.problem'),
                style: TextStyle(fontSize: FontSizes.xs, color: c.warn),
              ),
          if (_tooLong == cond)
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

    final head = Row(
      spacing: AppSpacing.flowRowParts,
      children: [
        if (vm.match case final m? when !_advanced)
          Expanded(
            child: drop<ConditionMatch>(
              keyName: 'match',
              value: m.value,
              items: m.choices,
              label: (x) => x.label,
              onPicked: (x) =>
                  widget.onTyped?.call(RowTyped.value(m.row, RowMatch(x))),
            ),
          ),
        if (vm.mode case final m?)
          Expanded(
            child: Tooltip(
              message: S.current.condMode,
              child: drop<PassMode>(
                keyName: 'mode',
                value: m.value,
                items: m.choices,
                label: (x) => x.label,
                onPicked: (x) =>
                    widget.onTyped?.call(RowTyped.value(m.row, RowMode(x))),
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

    return FocusScope(
      node: _focus,
      child: Column(
        crossAxisAlignment: .stretch,
        spacing: AppSpacing.flowLines,
        children: [
          if (vm.match != null || vm.mode != null) head,
          if (_items.isEmpty)
            Text(
              S.current.condEmpty,
              key: ValueKey('cond-${vm.id}-empty'),
              style: small,
            ),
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
                          child: drop<ConditionMatch>(
                            keyName: '$i.match',
                            value: item.match,
                            items: vm.matchChoices,
                            label: (x) => x.label,
                            onPicked: (x) => _edit(() => item.match = x),
                          ),
                        ),
                        ...moves('$i', _items, i),
                        remover(
                          '$i',
                          S.current.condRemoveGroup,
                          () => _take(i),
                        ),
                      ],
                    ),
                    for (final (j, cond) in g.indexed)
                      condition(
                        '$i.$j',
                        cond,
                        moves: moves('$i.$j', g, j),
                        remove: remover(
                          '$i.$j',
                          S.current.condRemove,
                          () => _remove(g, j),
                        ),
                      ),
                    Align(
                      alignment: .centerLeft,
                      child: link(
                        '$i.add',
                        '+ ${S.current.condAdd}',
                        full ? null : () => _edit(() => g.add(_blank())),
                      ),
                    ),
                  ],
                ),
              )
            else
              condition(
                '$i',
                item.cond!,
                moves: moves('$i', _items, i),
                remove: remover('$i', S.current.condRemove, () => _take(i)),
              ),
          Wrap(
            crossAxisAlignment: .center,
            children: [
              link(
                'add',
                '+ ${S.current.condAdd}',
                full
                    ? null
                    : () => _edit(() => _items.add(_Item.one(_blank()))),
              ),
              link(
                'add-group',
                '+ ${S.current.condAddGroup}',
                full
                    ? null
                    : () => _edit(
                        () => _items.add(
                          _Item.group(
                            vm.matchChoices.lastOrNull ?? ConditionMatch.any,
                            [_blank()],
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
