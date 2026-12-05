import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../shell/window_bar.dart';
import '../theme/extensions/colors.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';
import 'view_project_shell.dart';
import 'view_stage.dart';
import 'view_style.dart';
import 'view_surface.dart';

/// A kept project in its own preview window (docs/studio.md §7.9): the
/// project's frame and menu around the page on screen, over the whole
/// window, at the density its width gives. The lab's stage without the
/// lab: no samples, no checks, no width to pick.
class ViewPreview extends StatelessWidget {
  const ViewPreview({
    required this.stage,
    required this.onAction,
    required this.onItem,
    required this.onCrumb,
    required this.onPageBack,
    this.window = const WindowBarVm(),
    super.key,
  });

  /// The page and the project around it (`shell`; null while the
  /// project is not read yet).
  final ViewStageVm stage;
  final ValueChanged<ViewActionVm> onAction;
  final ValueChanged<String> onItem;
  final ValueChanged<int> onCrumb;
  final VoidCallback? onPageBack;

  /// The window's bar: the window has no title bar of its own (macOS), so
  /// the project's header keeps the room for its buttons and moves it.
  final WindowBarVm window;

  @override
  Widget build(BuildContext context) => Scaffold(
    backgroundColor: context.colors.ground0,
    body: LayoutBuilder(
      builder: (context, box) {
        final density = ViewDensity.forWidth(box.maxWidth);
        final surface = ViewSurface(
          // Another surface, another state: its controller starts again.
          key: ValueKey(stage.surfaceId),
          surfaceId: stage.surfaceId,
          messages: stage.messages.unlockView,
          data: stage.data.unlockView,
          density: density,
          format: stage.format,
          onAction: onAction,
          busy: stage.busy,
        );
        return switch (stage.shell) {
          final vm? => ViewProjectShell(
            vm: vm,
            density: density,
            onItem: onItem,
            onCrumb: onCrumb,
            onBack: onPageBack,
            window: window,
            child: surface,
          ),
          // Not read yet: a bar of the window's height, to move it by.
          null => Column(
            crossAxisAlignment: .stretch,
            children: [
              WindowBar(
                vm: window,
                child: const SizedBox(height: AppSizes.windowBar),
              ),
              Expanded(child: surface),
            ],
          ),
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
