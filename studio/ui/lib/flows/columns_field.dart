import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../indicators/app_icon.dart';
import '../indicators/app_icon_view.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';

/// What [ColumnsField] draws: the columns picked, in their order, and the
/// columns of the live table ([choices]; empty: none is known, a name is
/// typed).
final class ColumnsFieldVm extends Equatable {
  const ColumnsFieldVm({
    required this.id,
    required this.selected,
    this.choices = const [],
  });

  final String id;
  final List<String> selected;
  final List<String> choices;

  @override
  List<Object?> get props => [id, selected, choices];
}

/// The column picker of the flow inspector for several columns
/// (flow-editor.md §30): one line per picked column, in the order the
/// block uses them, with move up, move down and remove; then a menu of the
/// table's other columns, or a field to type a name when no table is
/// known. Every change hands the whole list to [onChanged].
class ColumnsField extends StatefulWidget {
  const ColumnsField({
    required this.vm,
    required this.decoration,
    required this.onChanged,
    super.key,
  });

  final ColumnsFieldVm vm;
  final BoxDecoration decoration;
  final ValueChanged<List<String>> onChanged;

  @override
  State<ColumnsField> createState() => _ColumnsFieldState();
}

class _ColumnsFieldState extends State<ColumnsField> {
  final _typed = TextEditingController();

  @override
  void dispose() {
    _typed.dispose();
    super.dispose();
  }

  void _add(String name) {
    final x = name.trim();
    if (x.isEmpty || widget.vm.selected.contains(x)) {
      return;
    }
    widget.onChanged([...widget.vm.selected, x]);
  }

  void _move(int from, int to) {
    final next = [...widget.vm.selected];
    next.insert(to, next.removeAt(from));
    widget.onChanged(next);
  }

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final vm = widget.vm;
    final rest = [
      for (final x in vm.choices)
        if (!vm.selected.contains(x)) x,
    ];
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
          key: ValueKey('columns-${vm.id}-$keyName'),
          borderRadius: const BorderRadius.all(
            Radius.circular(AppRadii.chip),
          ),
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
    return Column(
      crossAxisAlignment: .stretch,
      spacing: AppSpacing.xs,
      children: [
        if (vm.selected.isEmpty)
          Text(
            S.current.columnsEmpty,
            style: TextStyle(fontSize: FontSizes.sm, color: c.text4),
          ),
        for (final (i, name) in vm.selected.indexed)
          Container(
            key: ValueKey('columns-${vm.id}-$i'),
            height: AppSizes.flowControl,
            decoration: widget.decoration,
            padding: const EdgeInsets.only(left: AppSpacing.sm),
            child: Row(
              children: [
                Padding(
                  padding: const EdgeInsets.only(right: AppSpacing.sm),
                  child: Text(
                    '${i + 1}',
                    style: mono(size: FontSizes.xs, color: c.text4),
                  ),
                ),
                Expanded(
                  child: Tooltip(
                    message: name,
                    child: Text(
                      name,
                      maxLines: 1,
                      overflow: .ellipsis,
                      style: mono(
                        size: FontSizes.sm,
                        // A column the live table does not have.
                        color: vm.choices.isEmpty || vm.choices.contains(name)
                            ? c.text1
                            : c.warn,
                      ),
                    ),
                  ),
                ),
                tool(
                  '$i-up',
                  AppIcon.uiChevronDown,
                  S.current.columnsUp,
                  i == 0 ? null : () => _move(i, i - 1),
                  turns: 2,
                ),
                tool(
                  '$i-down',
                  AppIcon.uiChevronDown,
                  S.current.columnsDown,
                  i == vm.selected.length - 1 ? null : () => _move(i, i + 1),
                ),
                tool(
                  '$i-remove',
                  AppIcon.uiClose,
                  S.current.rowsRemove,
                  () => widget.onChanged([...vm.selected]..removeAt(i)),
                ),
              ],
            ),
          ),
        if (vm.choices.isEmpty)
          Container(
            height: AppSizes.flowControl,
            decoration: widget.decoration,
            padding: const EdgeInsets.symmetric(horizontal: AppSpacing.sm),
            alignment: .centerLeft,
            child: TextField(
              key: ValueKey('columns-${vm.id}-typed'),
              controller: _typed,
              autocorrect: false,
              enableSuggestions: false,
              onSubmitted: (x) {
                _add(x);
                _typed.clear();
              },
              style: mono(size: FontSizes.sm, color: c.text1),
              decoration:
                  InputDecoration.collapsed(
                    hintText: S.current.columnsName,
                    hintStyle: mono(size: FontSizes.sm, color: c.text4),
                  ).copyWith(
                    enabledBorder: InputBorder.none,
                    focusedBorder: InputBorder.none,
                    filled: false,
                  ),
            ),
          )
        else if (rest.isNotEmpty)
          Container(
            height: AppSizes.flowControl,
            decoration: widget.decoration,
            padding: const EdgeInsets.symmetric(horizontal: AppSpacing.sm),
            child: DropdownButtonHideUnderline(
              child: DropdownButton<String>(
                key: ValueKey('columns-${vm.id}-add'),
                hint: Text(
                  '+ ${S.current.columnsAdd}',
                  style: TextStyle(fontSize: FontSizes.sm, color: c.ember),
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
                  for (final x in rest)
                    DropdownMenuItem(
                      value: x,
                      child: Tooltip(
                        message: x,
                        child: Text(x, maxLines: 1, overflow: .ellipsis),
                      ),
                    ),
                ],
                onChanged: (x) => x == null ? null : _add(x),
              ),
            ),
          ),
      ],
    );
  }
}
