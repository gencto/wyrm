import 'package:material_ui/material_ui.dart';

import '../artifacts/artifact_pane.dart';
import 'view_stage.dart';
import 'view_style.dart';
import 'view_surface.dart';

/// The page of a [stage] at a [density]: the surface of its document, or
/// the HTML file that is the page (ADR 0058), which fills the place and
/// scrolls by itself.
class ViewStagePage extends StatelessWidget {
  const ViewStagePage({
    required this.stage,
    required this.density,
    required this.onAction,
    super.key,
  });

  final ViewStageVm stage;
  final ViewDensity density;
  final ValueChanged<ViewActionVm> onAction;

  @override
  Widget build(BuildContext context) => switch (stage.artifact) {
    final artifact? => ViewScope(
      density: density,
      format: stage.format,
      child: ArtifactPane(
        key: ValueKey('page-${artifact.file}'),
        vm: artifact,
      ),
    ),
    null => ViewSurface(
      // Another surface, another state: its controller starts again.
      key: ValueKey(stage.surfaceId),
      surfaceId: stage.surfaceId,
      messages: stage.messages.unlockView,
      data: stage.data.unlockView,
      density: density,
      format: stage.format,
      onAction: onAction,
      busy: stage.busy,
    ),
  };
}
