import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../charts/trend.dart';
import '../theme/extensions/colors.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';
import 'view_project_shell.dart';
import 'view_style.dart';
import 'view_surface.dart';

/// A kept project in its own preview window (docs/studio.md §7.9): the
/// project's frame and menu around the page on screen, over the whole
/// window, at the density its width gives. The lab's stage without the
/// lab: no samples, no checks, no width to pick.
class ViewPreview extends StatelessWidget {
  const ViewPreview({
    required this.surfaceId,
    required this.messages,
    required this.data,
    required this.format,
    required this.onAction,
    required this.shell,
    required this.onItem,
    required this.onCrumb,
    required this.onPageBack,
    super.key,
  });

  final String surfaceId;
  final List<String> messages;
  final Map<String, Object?> data;
  final TrendFormat format;
  final ValueChanged<ViewActionVm> onAction;

  /// The project around the page; null while it is not read yet.
  final ViewProjectVm? shell;
  final ValueChanged<String> onItem;
  final ValueChanged<int> onCrumb;
  final VoidCallback? onPageBack;

  @override
  Widget build(BuildContext context) => Scaffold(
    backgroundColor: context.colors.ground0,
    body: LayoutBuilder(
      builder: (context, box) {
        final density = ViewDensity.forWidth(box.maxWidth);
        final surface = ViewSurface(
          // Another surface, another state: its controller starts again.
          key: ValueKey(surfaceId),
          surfaceId: surfaceId,
          messages: messages,
          data: data,
          density: density,
          format: format,
          onAction: onAction,
        );
        return switch (shell) {
          final vm? => ViewProjectShell(
            vm: vm,
            density: density,
            onItem: onItem,
            onCrumb: onCrumb,
            onBack: onPageBack,
            child: surface,
          ),
          null => surface,
        };
      },
    ),
  );
}

/// A preview window with nothing to show (docs/studio.md §7.9): the
/// session ended, or the project is no longer kept.
class PreviewGone extends StatelessWidget {
  const PreviewGone({super.key});

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Scaffold(
      backgroundColor: c.ground0,
      body: Center(
        child: Padding(
          padding: Insets.lg,
          child: Text(
            S.current.previewGone,
            textAlign: .center,
            style: boardText(size: FontSizes.md, color: c.text2),
          ),
        ),
      ),
    );
  }
}
