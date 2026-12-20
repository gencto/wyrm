import 'package:material_ui/material_ui.dart';

import '../indicators/app_icon.dart';
import '../indicators/app_icon_view.dart';
import '../indicators/arc_spinner.dart';
import '../indicators/quality_mark.dart';
import '../models/tone.dart';
import '../theme/extensions/colors.dart';
import '../theme/sizes.dart';
import 'flow_progress.dart';

/// The mark of a step's state (ADR 0076): ○ pending, a spinner while it
/// runs, ✓ done, ✗ failed, ⊘ cancelled; in the step's colour, in a box of
/// [AppSizes.flowStepMark].
class FlowStepMark extends StatelessWidget {
  const FlowStepMark({required this.state, super.key});

  final FlowStepStateVm state;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final ink = state.ink(c);
    return SizedBox.square(
      dimension: AppSizes.flowStepMark,
      child: Center(
        child: switch (state.mark) {
          Mark.check => AppIconView(
            AppIcon.uiCheck,
            size: AppSizes.flowStepIcon,
            color: ink,
          ),
          Mark.cross => AppIconView(
            AppIcon.uiClose,
            size: AppSizes.flowStepIcon,
            color: ink,
          ),
          Mark.none => ArcSpinner(
            color: ink,
            size: AppSizes.flowStepMark,
            label: state.label,
          ),
          final m => StateMark(mark: m, color: ink, size: MarkSize.large),
        },
      ),
    );
  }
}
