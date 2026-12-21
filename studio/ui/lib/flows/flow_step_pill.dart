import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../indicators/app_icon.dart';
import '../indicators/app_icon_view.dart';
import '../theme/extensions/colors.dart';
import '../theme/motion.dart';
import '../theme/radii.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';
import 'flow_progress.dart';
import 'flow_step_mark.dart';

/// One step of the progress strip (ADR 0076, spec flow-progress.md §2): a
/// pill in the step's colour with its mark, title and time. A failed step
/// shows its message on a second line; a repeat step shows `7 of 12 ·
/// 1 failed` there and, [open], its instances under it, one line per row
/// (its number and label), in row order; [onRow] opens a row's block.
/// A hover shows the whole title, the state and the message.
class FlowStepPill extends StatelessWidget {
  const FlowStepPill({
    required this.vm,
    this.selected = false,
    this.open = false,
    this.onTap,
    this.onRow,
    super.key,
  });

  final FlowStepVm vm;

  /// Its block is the one selected on the canvas.
  final bool selected;

  /// A repeat step shows its instances.
  final bool open;

  /// Selects its block (and opens or closes a repeat step's instances).
  final VoidCallback? onTap;

  /// An instance's line picked, by its row: the block opens as that row
  /// runs it (flow-editor.md §20).
  final ValueChanged<int>? onRow;

  /// How tall the pill of [vm] is drawn: one line, two, and the rows of
  /// its instances when [open].
  static double heightOf(FlowStepVm vm, {required bool open}) =>
      headHeightOf(vm) +
      (open && vm.repeats
          ? AppSizes.flowStepRule +
                Insets.flowStepInstances.vertical +
                AppSizes.flowStepInstance * vm.instances.length
          : 0);

  /// The part of the pill with its mark and title: wires meet its middle.
  static double headHeightOf(FlowStepVm vm) =>
      vm.tall ? AppSizes.flowStepPillTall : AppSizes.flowStepPillHeight;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final state = vm.state;
    final opened = open && vm.repeats;
    return Tooltip(
      message: vm.hint,
      waitDuration: Motion.flowTipWait,
      child: Container(
        width: AppSizes.flowStepPill,
        height: heightOf(vm, open: open),
        // The border is drawn over the pill, so it takes none of the
        // height its rows are measured by.
        foregroundDecoration: BoxDecoration(
          borderRadius: Radii.control,
          border: .all(
            color: selected ? c.ember : state.line(c),
            width: selected ? AppSizes.flowStepWire : AppSizes.flowStepRule,
          ),
        ),
        decoration: BoxDecoration(
          color: state.tint(c),
          borderRadius: Radii.control,
          boxShadow: [
            if (selected)
              BoxShadow(
                color: c.ember.withValues(alpha: 0.18),
                spreadRadius: AppSpacing.xs,
              ),
          ],
        ),
        clipBehavior: .antiAlias,
        child: Material(
          type: .transparency,
          child: InkWell(
            onTap: onTap,
            child: Column(
              crossAxisAlignment: .stretch,
              children: [
                SizedBox(height: headHeightOf(vm), child: _head(c)),
                if (opened) ...[
                  Divider(
                    height: AppSizes.flowStepRule,
                    thickness: AppSizes.flowStepRule,
                    color: state.line(c),
                  ),
                  Padding(
                    padding: Insets.flowStepInstances,
                    child: Column(
                      children: [
                        for (final i in vm.instances) _instance(c, i),
                      ],
                    ),
                  ),
                ],
              ],
            ),
          ),
        ),
      ),
    );
  }

  Widget _head(AppColors c) {
    final state = vm.state;
    final time = vm.duration;
    final first = Row(
      spacing: AppSpacing.sm,
      children: [
        FlowStepMark(state: state),
        Expanded(
          child: Text(
            vm.title,
            maxLines: 1,
            overflow: .ellipsis,
            style: TextStyle(
              fontSize: FontSizes.md,
              fontWeight: .w500,
              color: state.text(c),
            ),
          ),
        ),
        if (time != null)
          Text(
            Formats.stepTime(time),
            maxLines: 1,
            style: mono(size: FontSizes.xs, color: c.text4),
          ),
      ],
    );
    final second = switch (vm) {
      FlowStepVm(repeats: true) || FlowStepVm(total: _?) => Row(
        spacing: AppSpacing.flowRowParts,
        children: [
          Flexible(
            child: Text.rich(
              TextSpan(
                children: [
                  TextSpan(
                    text: vm.counted
                        ? S.current.flowStepCount(vm.doneOf, vm.outOf)
                        : S.current.stateUnknown,
                    style: TextStyle(color: c.text3),
                  ),
                  if (vm.failedOf > 0 && vm.counted)
                    TextSpan(
                      text: ' · ${S.current.flowStepFailedCount(vm.failedOf)}',
                      style: TextStyle(color: c.badText),
                    ),
                ],
              ),
              maxLines: 1,
              overflow: .ellipsis,
              style: const TextStyle(fontSize: FontSizes.sm),
            ),
          ),
          if (vm.repeats)
            AppIconView(
              open ? AppIcon.uiChevronDown : AppIcon.uiChevronRight,
              size: AppSizes.flowStepIcon,
              color: c.text3,
            ),
        ],
      ),
      FlowStepVm(message: final m?) when vm.tall => Text(
        m,
        maxLines: 1,
        overflow: .ellipsis,
        style: TextStyle(fontSize: FontSizes.sm, color: c.badText),
      ),
      _ => null,
    };
    return Padding(
      padding: Insets.flowStepPill,
      child: Column(
        mainAxisAlignment: .center,
        crossAxisAlignment: .stretch,
        spacing: AppSpacing.siteLines,
        children: [
          first,
          if (second != null)
            Padding(
              padding: const EdgeInsets.only(
                left: AppSizes.flowStepMark + AppSpacing.sm,
              ),
              child: second,
            ),
        ],
      ),
    );
  }

  Widget _instance(AppColors c, FlowStepInstanceVm i) => Tooltip(
    message: [
      i.name,
      [
        i.state.label,
        if (i.duration case final d?) Formats.stepTime(d),
      ].join(' · '),
      ?i.message,
      if (onRow != null && i.copy) S.current.pipelineOpenCopy,
      if (onRow != null && !i.copy) S.current.pipelineOpenRow,
    ].join('\n'),
    waitDuration: Motion.flowTipWait,
    child: InkWell(
      key: ValueKey('step-row-${vm.id}-${i.row}'),
      onTap: switch (onRow) {
        final open? => () => open(i.row),
        null => null,
      },
      child: _instanceLine(c, i),
    ),
  );

  Widget _instanceLine(AppColors c, FlowStepInstanceVm i) => SizedBox(
    height: AppSizes.flowStepInstance,
    child: Row(
      spacing: AppSpacing.sm,
      children: [
        FlowStepMark(state: i.state),
        Expanded(
          child: Text(
            i.name,
            maxLines: 1,
            overflow: .ellipsis,
            style: mono(
              size: FontSizes.sm,
              color: i.state == FlowStepStateVm.failed
                  ? c.badText
                  : i.state.text(c),
            ),
          ),
        ),
        if (i.duration case final d?)
          Text(
            Formats.stepTime(d),
            style: mono(size: FontSizes.xs, color: c.text4),
          ),
      ],
    ),
  );
}
