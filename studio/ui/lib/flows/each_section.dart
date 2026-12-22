import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../buttons/button.dart';
import '../indicators/app_icon.dart';
import '../indicators/app_icon_view.dart';
import '../inputs/switch_row.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';

/// What is wrong with an item of the list, by the engine's rules.
enum EachItemProblemVm { long, empty, reserved, illegal, twice }

/// What is wrong with the input that takes the item.
enum EachInputProblemVm { missing, readOnly, inValues }

/// Why an instance here takes no list at all.
enum EachPlaceVm { nested, inRepeat }

/// One item of the list: copy `n` is the `n`-th of them.
final class EachItemVm extends Equatable {
  const EachItemVm(this.text, {this.problem, this.refusal});

  final String text;
  final EachItemProblemVm? problem;

  /// The engine's own words on this item, from its last check.
  final String? refusal;

  @override
  List<Object?> get props => [text, problem, refusal];
}

/// What [EachSection] draws: the list of an instance of a custom block
/// (flow-editor.md §31).
final class EachSectionVm extends Equatable {
  const EachSectionVm({
    required this.on,
    this.items = const [],
    this.input,
    this.inputs = const [],
    this.inputProblem,
    this.inputRefusal,
    this.place,
    this.maxItems = 0,
    this.maxItemBytes = 0,
    this.mark = '',
    this.dangling = 0,
    this.refusals = const [],
  });

  /// The instance is made once per item.
  final bool on;
  final List<EachItemVm> items;

  /// The block input that takes the item; null: none.
  final String? input;

  /// The inputs that may take it.
  final List<String> inputs;
  final EachInputProblemVm? inputProblem;

  /// The engine's words on the input.
  final String? inputRefusal;
  final EachPlaceVm? place;

  /// The engine's bounds, for the words of a problem.
  final int maxItems;
  final int maxItemBytes;

  /// The text a copy's item replaces in a path (`{item}`).
  final String mark;

  /// How many wires name a copy the list does not have.
  final int dangling;

  /// The engine's words on the list as a whole.
  final List<String> refusals;

  bool get tooMany => maxItems > 0 && items.length > maxItems;

  @override
  List<Object?> get props => [
    on,
    items,
    input,
    inputs,
    inputProblem,
    inputRefusal,
    place,
    maxItems,
    maxItemBytes,
    mark,
    dangling,
    refusals,
  ];
}

/// An edit of the list, as the section asks for it.
sealed class EachEditVm extends Equatable {
  const EachEditVm();
}

/// The switch of the section.
final class EachToggled extends EachEditVm {
  const EachToggled({required this.on});

  final bool on;

  @override
  List<Object?> get props => [on];
}

/// Items typed or pasted into the add box: one or many lines.
final class EachItemsAdded extends EachEditVm {
  const EachItemsAdded(this.text);

  final String text;

  @override
  List<Object?> get props => [text];
}

final class EachItemRemoved extends EachEditVm {
  const EachItemRemoved(this.at);

  final int at;

  @override
  List<Object?> get props => [at];
}

final class EachItemMoved extends EachEditVm {
  const EachItemMoved(this.from, this.to);

  final int from;
  final int to;

  @override
  List<Object?> get props => [from, to];
}

final class EachItemTyped extends EachEditVm {
  const EachItemTyped(this.at, this.text);

  final int at;
  final String text;

  @override
  List<Object?> get props => [at, text];
}

/// The input that takes the item; null: none.
final class EachInputChosen extends EachEditVm {
  const EachInputChosen(this.input);

  final String? input;

  @override
  List<Object?> get props => [input];
}

/// The copy picker on the block [block] asked for copy [copy].
final class EachCopyShown extends EachEditVm {
  const EachCopyShown(this.block, this.copy);

  final String block;
  final int copy;

  @override
  List<Object?> get props => [block, copy];
}

/// `Remove them`: the wires that name a copy the list does not have.
final class EachWiresRemoved extends EachEditVm {
  const EachWiresRemoved();

  @override
  List<Object?> get props => const [];
}

/// The `Each` section of the flow inspector (flow-editor.md §31), on an
/// instance of a custom block: a switch, the list of items (a copy per
/// item, numbered by its place), a box that adds one item or many lines,
/// and the block input that takes the item. What the engine would refuse
/// is said under the item or the input it is about.
class EachSection extends StatefulWidget {
  const EachSection({required this.vm, required this.onEdit, super.key});

  final EachSectionVm vm;
  final ValueChanged<EachEditVm> onEdit;

  @override
  State<EachSection> createState() => _EachSectionState();
}

class _EachSectionState extends State<EachSection> {
  final _items = <TextEditingController>[];
  final _add = TextEditingController();

  @override
  void initState() {
    super.initState();
    _follow();
  }

  @override
  void didUpdateWidget(EachSection old) {
    super.didUpdateWidget(old);
    _follow();
  }

  /// One controller per item, with the item's text: a typed item comes
  /// back as it was typed, a moved or removed one changes the texts.
  void _follow() {
    final items = widget.vm.items;
    while (_items.length > items.length) {
      _items.removeLast().dispose();
    }
    for (final (i, item) in items.indexed) {
      if (i == _items.length) {
        _items.add(TextEditingController(text: item.text));
      } else if (_items[i].text != item.text) {
        _items[i].text = item.text;
      }
    }
  }

  @override
  void dispose() {
    for (final c in _items) {
      c.dispose();
    }
    _add.dispose();
    super.dispose();
  }

  void _addTyped() {
    final text = _add.text;
    if (text.trim().isEmpty) {
      return;
    }
    _add.clear();
    widget.onEdit(EachItemsAdded(text));
  }

  String _problem(EachItemProblemVm p) => switch (p) {
    EachItemProblemVm.empty => S.current.eachItemEmpty,
    EachItemProblemVm.reserved => S.current.eachItemReserved,
    EachItemProblemVm.illegal => S.current.eachItemIllegal,
    EachItemProblemVm.long => S.current.eachItemLong(widget.vm.maxItemBytes),
    EachItemProblemVm.twice => S.current.eachItemTwice,
  };

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final vm = widget.vm;
    final box = BoxDecoration(
      color: c.ground3,
      border: .all(color: c.line2),
      borderRadius: const BorderRadius.all(Radius.circular(AppRadii.segment)),
    );
    final badBox = box.copyWith(border: .all(color: c.badLine));
    Widget note(String text, {Color? color, Key? key}) => Text(
      text,
      key: key,
      style: TextStyle(
        fontSize: FontSizes.sm,
        height: LineHeights.body,
        color: color ?? c.text4,
      ),
    );
    Widget icon(
      String name,
      AppIcon i,
      String tip,
      VoidCallback? onTap, {
      bool flipped = false,
    }) => SizedBox(
      width: AppSizes.flowRowsRemove,
      height: AppSizes.flowControl,
      child: Tooltip(
        message: tip,
        child: InkWell(
          key: ValueKey(name),
          borderRadius: const BorderRadius.all(Radius.circular(AppRadii.chip)),
          onTap: onTap,
          child: Center(
            child: RotatedBox(
              quarterTurns: flipped ? 2 : 0,
              child: AppIconView(
                i,
                size: AppSizes.flowRowsRemoveIcon,
                color: onTap == null ? c.line3 : c.text4,
              ),
            ),
          ),
        ),
      ),
    );
    final blocked = vm.place != null && !vm.on;
    return Column(
      crossAxisAlignment: .stretch,
      spacing: AppSpacing.flowLines,
      children: [
        Padding(
          padding: Insets.flowInspectorGroup,
          child: Row(
            children: [
              Expanded(
                child: Text(
                  S.current.eachTitle.toUpperCase(),
                  style: TextStyle(
                    fontSize: FontSizes.xs,
                    fontWeight: .w600,
                    letterSpacing: Trackings.smallLabel,
                    color: c.text4,
                  ),
                ),
              ),
              if (vm.on)
                Text(
                  S.current.eachCopies(vm.items.length),
                  style: mono(size: FontSizes.xs, color: c.text3),
                ),
              Gaps.hSm,
              AppSwitch(
                key: const ValueKey('each-on'),
                value: vm.on,
                onChanged: blocked
                    ? null
                    : (on) => widget.onEdit(EachToggled(on: on)),
              ),
            ],
          ),
        ),
        if (vm.place case final place?)
          note(switch (place) {
            EachPlaceVm.nested => S.current.eachNested,
            EachPlaceVm.inRepeat => S.current.eachInRepeat,
          }, color: vm.on ? c.bad : null),
        if (!vm.on && vm.place == null) note(S.current.eachOffNote),
        if (vm.on) ...[
          note(S.current.eachOnNote),
          for (final r in vm.refusals) note(r, color: c.bad),
          if (vm.tooMany)
            note(
              S.current.eachTooMany(vm.items.length, vm.maxItems),
              color: c.bad,
            ),
          if (vm.items.isEmpty) note(S.current.eachEmpty, color: c.text3),
          for (final (i, item) in vm.items.indexed) ...[
            Row(
              spacing: AppSpacing.flowRowParts,
              children: [
                SizedBox(
                  width: AppSizes.flowEachNumber,
                  child: Text(
                    '$i',
                    textAlign: .right,
                    style: mono(size: FontSizes.sm, color: c.text4),
                  ),
                ),
                Expanded(
                  child: Container(
                    height: AppSizes.flowControl,
                    decoration: item.problem != null || item.refusal != null
                        ? badBox
                        : box,
                    padding: Insets.control,
                    alignment: .centerLeft,
                    child: TextField(
                      key: ValueKey('each-item-$i'),
                      controller: _items[i],
                      onChanged: (x) => widget.onEdit(EachItemTyped(i, x)),
                      autocorrect: false,
                      enableSuggestions: false,
                      style: mono(size: FontSizes.sm, color: c.text1),
                      decoration: const InputDecoration.collapsed(hintText: '')
                          .copyWith(
                            enabledBorder: InputBorder.none,
                            focusedBorder: InputBorder.none,
                            filled: false,
                          ),
                    ),
                  ),
                ),
                icon(
                  'each-up-$i',
                  AppIcon.uiChevronDown,
                  S.current.eachMoveUp,
                  i == 0 ? null : () => widget.onEdit(EachItemMoved(i, i - 1)),
                  flipped: true,
                ),
                icon(
                  'each-down-$i',
                  AppIcon.uiChevronDown,
                  S.current.eachMoveDown,
                  i == vm.items.length - 1
                      ? null
                      : () => widget.onEdit(EachItemMoved(i, i + 1)),
                ),
                icon(
                  'each-remove-$i',
                  AppIcon.uiClose,
                  S.current.eachRemove,
                  () => widget.onEdit(EachItemRemoved(i)),
                ),
              ],
            ),
            if (item.problem case final p?)
              Padding(
                padding: Insets.flowEachProblem,
                child: note(
                  _problem(p),
                  color: c.bad,
                  key: ValueKey('each-problem-$i'),
                ),
              ),
            if (item.refusal case final r?)
              Padding(
                padding: Insets.flowEachProblem,
                child: note(r, color: c.bad),
              ),
          ],
          Row(
            crossAxisAlignment: .end,
            spacing: AppSpacing.flowRowParts,
            children: [
              Expanded(
                child: Container(
                  constraints: const BoxConstraints(
                    minHeight: AppSizes.flowControl,
                    maxHeight: AppSizes.flowEachAddMax,
                  ),
                  decoration: box,
                  padding: Insets.flowEachAdd,
                  child: TextField(
                    key: const ValueKey('each-add'),
                    controller: _add,
                    maxLines: null,
                    minLines: 1,
                    keyboardType: .multiline,
                    autocorrect: false,
                    enableSuggestions: false,
                    style: mono(size: FontSizes.sm, color: c.text1),
                    decoration:
                        InputDecoration.collapsed(
                          hintText: S.current.eachAddHint,
                          hintStyle: TextStyle(
                            fontSize: FontSizes.sm,
                            color: c.text4,
                          ),
                        ).copyWith(
                          enabledBorder: InputBorder.none,
                          focusedBorder: InputBorder.none,
                          filled: false,
                        ),
                  ),
                ),
              ),
              Button.secondary(
                key: const ValueKey('each-add-button'),
                label: S.current.eachAdd,
                size: ButtonSize.small,
                onPressed: _addTyped,
              ),
            ],
          ),
          if (vm.dangling > 0)
            Row(
              spacing: AppSpacing.flowRowParts,
              children: [
                Expanded(
                  child: note(
                    S.current.eachDangling(vm.dangling),
                    color: c.warn,
                  ),
                ),
                Button.quiet(
                  key: const ValueKey('each-drop-wires'),
                  label: S.current.eachDropWires,
                  size: ButtonSize.small,
                  onPressed: () => widget.onEdit(const EachWiresRemoved()),
                ),
              ],
            ),
          Gaps.flowInspectorLabel,
          Text(
            S.current.eachInput,
            style: TextStyle(fontSize: FontSizes.sm, color: c.text2),
          ),
          Container(
            height: AppSizes.flowControl,
            decoration: vm.inputProblem != null || vm.inputRefusal != null
                ? badBox
                : box,
            padding: Insets.control,
            child: DropdownButtonHideUnderline(
              child: DropdownButton<String>(
                key: const ValueKey('each-input'),
                // '' is the choice of no input: no input has that name.
                value: vm.input ?? '',
                isExpanded: true,
                isDense: true,
                dropdownColor: c.ground3,
                icon: AppIconView(
                  AppIcon.uiChevronDown,
                  size: AppSizes.flowChoiceChevron,
                  color: c.text4,
                ),
                style: mono(size: FontSizes.sm, color: c.text1),
                items: [
                  DropdownMenuItem(
                    value: '',
                    child: Text(
                      S.current.eachInputNone,
                      style: TextStyle(fontSize: FontSizes.sm, color: c.text3),
                    ),
                  ),
                  for (final name in {
                    ...vm.inputs,
                    if (vm.input case final now? when now.isNotEmpty) now,
                  })
                    DropdownMenuItem(
                      value: name,
                      child: Text(name, maxLines: 1, overflow: .ellipsis),
                    ),
                ],
                onChanged: (v) => widget.onEdit(
                  EachInputChosen(v == null || v.isEmpty ? null : v),
                ),
              ),
            ),
          ),
          if (vm.inputProblem case final p?)
            note(switch (p) {
              EachInputProblemVm.missing => S.current.eachInputMissing(
                vm.input ?? '',
              ),
              EachInputProblemVm.readOnly => S.current.eachInputReadOnly(
                vm.input ?? '',
              ),
              EachInputProblemVm.inValues => S.current.eachInputInValues(
                vm.input ?? '',
              ),
            }, color: c.bad)
          else if (vm.inputRefusal case final r?)
            note(r, color: c.bad)
          else
            note(S.current.eachInputNote),
          note(S.current.eachItemNote(vm.mark)),
        ],
      ],
    );
  }
}
