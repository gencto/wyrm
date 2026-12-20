import 'package:material_ui/material_ui.dart';

import '../indicators/quality_mark.dart';
import '../theme/extensions/colors.dart';
import '../theme/motion.dart';
import '../theme/radii.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';
import 'flow_progress.dart';
import 'flow_step_mark.dart';

/// The run of a flow as one thin bar (ADR 0076, spec flow-progress.md §1):
/// one segment per step in the order of its stages, coloured by its state
/// (a pending step is an empty outline, a cancelled one solid grey); a
/// repeat step's segment fills with its done and failed instances. A hover
/// on a segment names its step, its state and its message. With [line],
/// the run's state, number and time follow under it.
class FlowStepBar extends StatelessWidget {
  const FlowStepBar({required this.run, this.line = true, super.key});

  final FlowRunVm run;
  final bool line;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final bar = Row(
      spacing: AppSpacing.flowSegment,
      children: [
        for (final s in run.ordered)
          Expanded(
            child: Tooltip(
              message: s.hint,
              waitDuration: Motion.flowPinTipWait,
              child: _segment(c, s),
            ),
          ),
      ],
    );
    if (!line) {
      return bar;
    }
    final look = run.state.look;
    return Column(
      mainAxisSize: .min,
      crossAxisAlignment: .stretch,
      spacing: AppSpacing.flowLines,
      children: [
        bar,
        Row(
          spacing: AppSpacing.flowRowParts,
          children: [
            FlowStepMark(state: look),
            Flexible(
              child: Text.rich(
                TextSpan(
                  children: [
                    TextSpan(
                      text: run.state.label,
                      style: TextStyle(color: toneColor(c, look.tone)),
                    ),
                    TextSpan(
                      text: ' · ${run.details}',
                      style: TextStyle(color: c.text4),
                    ),
                  ],
                ),
                maxLines: 1,
                overflow: .ellipsis,
                style: const TextStyle(fontSize: FontSizes.sm),
              ),
            ),
          ],
        ),
      ],
    );
  }

  Widget _segment(AppColors c, FlowStepVm s) {
    final state = s.state;
    // a step that waits, or whose state is not known, is an outline
    final pending =
        state == FlowStepStateVm.pending || state == FlowStepStateVm.unknown;
    final parts = s.repeats
        ? [
            (s.doneOf, FlowStepStateVm.done.ink(c)),
            (s.failedOf, FlowStepStateVm.failed.ink(c)),
            (
              s.outOf - s.doneOf - s.failedOf,
              // what still runs or waits, dim; a step that ended keeps
              // its own colour there
              state == FlowStepStateVm.running
                  ? state.ink(c).withValues(alpha: 0.4)
                  : state.ink(c),
            ),
          ]
        : [(1, state.ink(c))];
    return Container(
      height: AppSizes.flowStepBar,
      constraints: const BoxConstraints(minWidth: AppSizes.flowStepSegment),
      decoration: BoxDecoration(
        borderRadius: Radii.mark,
        border: pending ? .all(color: c.line3) : null,
      ),
      clipBehavior: .antiAlias,
      child: pending
          ? null
          : Row(
              crossAxisAlignment: .stretch,
              children: [
                for (final (n, color) in parts)
                  if (n > 0)
                    Expanded(
                      flex: n,
                      child: ColoredBox(color: color),
                    ),
              ],
            ),
    );
  }
}
