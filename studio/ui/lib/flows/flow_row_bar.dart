import 'package:equatable/equatable.dart';
import 'package:flutter/services.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../indicators/app_icon.dart';
import '../indicators/app_icon_view.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';

/// How the instance of the row shown runs (spec 06 0.2.44).
enum RowRunStateVm {
  /// Nothing came yet from the deployed flow.
  waiting,

  /// Values of its nodes come.
  running,

  /// No instance runs at this row now (it stopped, or none started).
  stopped,

  /// The broker shows no live values of one row.
  unseen;

  String get label => switch (this) {
    waiting => S.current.rowBarWaiting,
    running => S.current.rowBarRunning,
    stopped => S.current.rowBarStopped,
    unseen => S.current.rowBarUnseen,
  };

  /// The same for a copy of an instance with a list (`each`): a number
  /// past the list names no copy.
  String get copyLabel => switch (this) {
    stopped => S.current.rowBarStoppedCopy,
    waiting || running || unseen => label,
  };

  Color dot(AppColors c) => switch (this) {
    running => c.good,
    stopped => c.text4,
    waiting => c.line3,
    unseen => c.warn,
  };
}

/// What [FlowRowBar] draws: the `repeat` [repeat], the row [row] shown
/// with its [label], how many rows run ([count], null: not known), how
/// its instance runs.
final class FlowRowBarVm extends Equatable {
  const FlowRowBarVm({
    required this.repeat,
    required this.row,
    required this.state,
    this.label,
    this.count,
    this.copy = false,
  });

  /// The bar of a copy of an instance with a list (`each`, flow-editor.md
  /// §31), not of a row of a `repeat`: [row] is the copy's number, [label]
  /// its item, [count] the length of the list.
  final bool copy;

  final String repeat;
  final int row;
  final RowRunStateVm state;
  final String? label;
  final int? count;

  /// The row's name: `Row 3 · edge-03`, `Row 3` without a label.
  String get name => switch (label) {
    final l? when copy => S.current.flowCopyLabelled(row, l),
    null when copy => S.current.flowCopy(row),
    final l? => S.current.flowRowLabelled(row, l),
    null => S.current.flowRow(row),
  };

  bool get hasPrevious => row > 0;
  bool get hasNext => switch (count) {
    final n? => row + 1 < n,
    null => true,
  };

  @override
  List<Object?> get props => [repeat, row, state, label, count, copy];
}

/// The bar under the flow editor's top bar while the block a `repeat`
/// runs is open at a row (flow-editor.md §20): the repeat and the row
/// with its label, the previous and the next row and a field for its
/// number, how many rows run, how this row's instance runs, and that an
/// edit changes the block for every row. [onRow] asks for another row.
class FlowRowBar extends StatefulWidget {
  const FlowRowBar({required this.vm, this.onRow, super.key});

  final FlowRowBarVm vm;
  final ValueChanged<int>? onRow;

  @override
  State<FlowRowBar> createState() => _FlowRowBarState();
}

class _FlowRowBarState extends State<FlowRowBar> {
  late final _number = TextEditingController(text: '${widget.vm.row}');

  @override
  void didUpdateWidget(FlowRowBar old) {
    super.didUpdateWidget(old);
    if (old.vm.row != widget.vm.row) {
      _number.text = '${widget.vm.row}';
    }
  }

  @override
  void dispose() {
    _number.dispose();
    super.dispose();
  }

  /// The number typed, when it names a row that may be shown; else the
  /// field shows the row again.
  void _go(String text) {
    final n = int.tryParse(text.trim());
    final count = widget.vm.count;
    if (n != null && n >= 0 && (count == null || n < count)) {
      widget.onRow?.call(n);
    } else {
      _number.text = '${widget.vm.row}';
    }
  }

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final vm = widget.vm;
    final on = widget.onRow;
    Widget step(int to, {required bool back, required bool enabled}) => Tooltip(
      message: switch ((back, vm.copy)) {
        (true, false) => S.current.rowBarPrevious,
        (false, false) => S.current.rowBarNext,
        (true, true) => S.current.rowBarPreviousCopy,
        (false, true) => S.current.rowBarNextCopy,
      },
      child: IconButton(
        key: ValueKey(back ? 'row-bar-previous' : 'row-bar-next'),
        visualDensity: VisualDensity.compact,
        onPressed: enabled && on != null ? () => on(to) : null,
        icon: RotatedBox(
          quarterTurns: back ? 2 : 0,
          child: AppIconView(
            AppIcon.uiChevronRight,
            size: AppSizes.flowRowBarChevron,
            color: enabled ? c.text2 : c.line3,
          ),
        ),
      ),
    );
    return Container(
      key: const ValueKey('row-bar'),
      height: AppSizes.flowRowBar,
      padding: Insets.flowRowBar,
      decoration: BoxDecoration(
        color: c.ground1,
        border: Border(bottom: BorderSide(color: c.line1)),
      ),
      child: Row(
        spacing: AppSpacing.sm,
        children: [
          Text(
            vm.repeat,
            style: mono(size: FontSizes.sm, color: c.text3),
          ),
          Text('›', style: TextStyle(color: c.muted)),
          ConstrainedBox(
            constraints: const BoxConstraints(
              maxWidth: AppSizes.flowStateText,
            ),
            child: Text(
              vm.name,
              maxLines: 1,
              overflow: .ellipsis,
              style: mono(size: FontSizes.sm, color: c.text1),
            ),
          ),
          step(vm.row - 1, back: true, enabled: vm.hasPrevious),
          Tooltip(
            message: vm.copy
                ? S.current.rowBarNumberCopy
                : S.current.rowBarNumber,
            child: Container(
              width: AppSizes.flowRowField,
              height: AppSizes.flowControl,
              padding: const EdgeInsets.symmetric(horizontal: AppSpacing.sm),
              alignment: .centerLeft,
              decoration: BoxDecoration(
                color: c.ground2,
                border: .all(color: c.line2),
                borderRadius: const BorderRadius.all(
                  Radius.circular(AppRadii.chip),
                ),
              ),
              child: TextField(
                key: const ValueKey('row-bar-number'),
                controller: _number,
                enabled: on != null,
                onSubmitted: _go,
                keyboardType: TextInputType.number,
                inputFormatters: [FilteringTextInputFormatter.digitsOnly],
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
          step(vm.row + 1, back: false, enabled: vm.hasNext),
          if (vm.count case final n?)
            Text(
              S.current.rowBarOf(n),
              style: TextStyle(fontSize: FontSizes.sm, color: c.text4),
            ),
          Gaps.hSm,
          Container(
            width: AppSizes.flowDot,
            height: AppSizes.flowDot,
            decoration: BoxDecoration(shape: .circle, color: vm.state.dot(c)),
          ),
          ConstrainedBox(
            constraints: const BoxConstraints(
              maxWidth: AppSizes.flowStateText,
            ),
            child: Text(
              vm.copy ? vm.state.copyLabel : vm.state.label,
              key: ValueKey('row-bar-${vm.state.name}'),
              maxLines: 1,
              overflow: .ellipsis,
              style: TextStyle(fontSize: FontSizes.sm, color: c.text3),
            ),
          ),
          Expanded(
            child: Text(
              vm.copy
                  ? S.current.rowBarEditsAllCopies
                  : S.current.rowBarEditsAll,
              maxLines: 1,
              overflow: .ellipsis,
              textAlign: .end,
              style: TextStyle(fontSize: FontSizes.sm, color: c.text4),
            ),
          ),
        ],
      ),
    );
  }
}
