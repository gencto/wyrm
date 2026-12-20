import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../buttons/button.dart';
import '../indicators/app_icon.dart';

/// The icon button beside Validate in the flow editor's top bar that
/// opens the pipeline popup (ADR 0076, spec flow-progress.md §3). It is
/// off while the flow has no step, and says so on hover.
class FlowPipelineButton extends StatelessWidget {
  const FlowPipelineButton({required this.onPressed, super.key});

  /// Null disables the button: the flow has no step.
  final VoidCallback? onPressed;

  @override
  Widget build(BuildContext context) {
    final button = Button.secondary(
      label: '',
      icon: AppIcon.uiPipeline,
      disabledReason: S.current.flowPipelineNone,
      onPressed: onPressed,
    );
    return Semantics(
      label: S.current.flowPipelineOpen,
      button: true,
      enabled: onPressed != null,
      child: onPressed == null
          ? button
          : Tooltip(message: S.current.flowPipelineOpen, child: button),
    );
  }
}
