import 'package:equatable/equatable.dart';
import 'package:material_ui/material_ui.dart';

import '../indicators/app_icon.dart';
import '../indicators/app_icon_view.dart';
import '../indicators/arc_spinner.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';

/// One company sign-in of the log-in form (company-signin.md §1): the
/// method's [id] (what a press reports), the worded [label] (`Continue
/// with Microsoft Entra ID`) and the provider's [icon].
final class SsoButtonVm extends Equatable {
  const SsoButtonVm({
    required this.id,
    required this.label,
    required this.icon,
    this.down = false,
    this.busy = false,
    this.tall = false,
    this.note,
  });

  final String id;
  final String label;
  final AppIcon icon;

  /// The gateway cannot reach this provider: the button is drawn off.
  final bool down;

  /// The sign-in is starting.
  final bool busy;

  /// 56 high: the only way in (board `SignInSsoOnly`).
  final bool tall;

  /// The coral line under the button (`plant cannot reach …`).
  final String? note;

  @override
  List<Object?> get props => [id, label, icon, down, busy, tall, note];
}

/// The company sign-in button of boards `SignIn`, `SignInSsoOnly` and
/// `SignInIdpDown`: a light surface (`text1`) with the provider's mark and
/// the label 15/600 in `ground0`, 50 high (56 when [SsoButtonVm.tall]),
/// radius 10. Off ([SsoButtonVm.down], or no [onPressed]): transparent,
/// bordered `line1`, the ink `text4`. The note sits under it in `badText`.
class SsoButton extends StatelessWidget {
  const SsoButton({required this.vm, required this.onPressed, super.key});

  final SsoButtonVm vm;

  /// Null disables the button.
  final VoidCallback? onPressed;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final off = vm.down || onPressed == null;
    final ink = off ? c.text4 : c.ground0;
    final button = Semantics(
      button: true,
      enabled: !off,
      child: Material(
        color: off ? Colors.transparent : c.text1,
        clipBehavior: .antiAlias,
        shape: RoundedRectangleBorder(
          borderRadius: Radii.card,
          side: BorderSide(color: off ? c.line1 : c.line3),
        ),
        child: InkWell(
          onTap: off || vm.busy ? null : onPressed,
          child: SizedBox(
            height: vm.tall ? AppSizes.ssoButtonTall : AppSizes.tallButton,
            child: Padding(
              padding: Insets.button,
              child: Row(
                mainAxisAlignment: .center,
                spacing: AppSpacing.signInMark,
                children: [
                  if (vm.busy)
                    ArcSpinner(color: ink)
                  else
                    AppIconView(vm.icon, size: IconSizes.lg, color: ink),
                  Flexible(
                    child: Text(
                      vm.label,
                      maxLines: 1,
                      overflow: .ellipsis,
                      style: TextStyle(
                        fontFamily: AppFonts.sans,
                        fontSize: FontSizes.xl,
                        fontWeight: .w600,
                        color: ink,
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
    final note = vm.note;
    if (note == null) {
      return button;
    }
    return Column(
      crossAxisAlignment: .stretch,
      spacing: AppSpacing.signInWays,
      children: [
        button,
        Semantics(
          liveRegion: true,
          child: Text(
            note,
            style: TextStyle(
              fontSize: FontSizes.sm,
              height: LineHeights.body,
              color: c.badText,
            ),
          ),
        ),
      ],
    );
  }
}
