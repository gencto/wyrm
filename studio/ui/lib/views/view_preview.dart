import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../buttons/button.dart';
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
    this.bar,
    this.onBack,
    this.onFullScreen,
    this.onEdit,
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

  /// Studio's own bar over the project, when it runs inside Studio (board
  /// *Open in Studio*): back to Views, its name and state, Full screen,
  /// Edit. Then [window] is that bar's, and the project's header is plain.
  final ViewRunBarVm? bar;
  final VoidCallback? onBack;
  final VoidCallback? onFullScreen;
  final VoidCallback? onEdit;

  @override
  Widget build(BuildContext context) => Scaffold(
    backgroundColor: context.colors.ground0,
    body: switch (bar) {
      null => _body(context, window),
      final b => Column(
        crossAxisAlignment: .stretch,
        children: [
          _RunBar(
            vm: b,
            window: window,
            onBack: onBack,
            onFullScreen: onFullScreen,
            onEdit: onEdit,
          ),
          Expanded(child: _body(context, const WindowBarVm())),
        ],
      ),
    },
  );

  Widget _body(BuildContext context, WindowBarVm window) => Material(
    color: context.colors.ground0,
    child: LayoutBuilder(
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

/// What Studio's bar over a running project says.
final class ViewRunBarVm extends Equatable {
  const ViewRunBarVm({
    required this.name,
    required this.site,
    required this.user,
    required this.status,
  });

  final String name;
  final String site;
  final String user;

  /// `v4 published`, `v4 · draft changed`, …, resolved by the caller's
  /// tag (`ViewStatusTag.label`).
  final String status;

  @override
  List<Object?> get props => [name, site, user, status];
}

class _RunBar extends StatelessWidget {
  const _RunBar({
    required this.vm,
    required this.window,
    this.onBack,
    this.onFullScreen,
    this.onEdit,
  });

  final ViewRunBarVm vm;
  final WindowBarVm window;
  final VoidCallback? onBack;
  final VoidCallback? onFullScreen;
  final VoidCallback? onEdit;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final s = S.current;
    Widget small(String label, VoidCallback? onPressed, {bool main = false}) =>
        SizedBox(
          height: AppSizes.smallButton,
          child: main
              ? Button.primary(
                  label: label,
                  onPressed: onPressed,
                  size: .small,
                  fontSize: FontSizes.md,
                  inset: 12,
                )
              : Button.quiet(
                  label: label,
                  onPressed: onPressed,
                  size: .small,
                  fontSize: FontSizes.md,
                  inset: 12,
                ),
        );
    final meta = TextStyle(fontSize: FontSizes.md, color: c.text3);
    return Container(
      height: AppSizes.flowTopBar,
      decoration: BoxDecoration(
        color: c.ground1,
        border: Border(bottom: BorderSide(color: c.line1)),
      ),
      child: WindowBar(
        vm: window,
        padding: 16,
        child: Row(
          spacing: 12,
          children: [
            small(s.viewsTitle, onBack),
            Expanded(
              child: Text(
                vm.name,
                maxLines: 1,
                overflow: .ellipsis,
                style: Theme.of(context).textTheme.titleMedium,
              ),
            ),
            Text(s.viewRunLive(vm.site), style: meta),
            Text(vm.user, style: meta),
            Text(vm.status, style: meta),
            small(s.viewRunFullScreen, onFullScreen),
            small(s.viewsActEdit, onEdit, main: true),
          ],
        ),
      ),
    );
  }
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
