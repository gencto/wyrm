import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../indicators/sweep_bar.dart';
import '../indicators/wyrm_loader.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/sizes.dart';
import '../theme/typography.dart';

/// The log-in's button (docs/design/specs/login.md §3.6): 50 high, radius 10,
/// ember with `onEmber` 16/600 `Log in`. While [busy]: filled `#C9772F`,
/// disabled, the small crawl loader before `Signing in…`, and the bar along
/// the bottom edge (3 high, `onEmber` at 45 %).
class LogInButton extends StatelessWidget {
  const LogInButton({
    required this.onPressed,
    this.busy = false,
    this.outlined = false,
    super.key,
  });

  /// Null disables the button.
  final VoidCallback? onPressed;

  /// A log-in is in flight.
  final bool busy;

  /// Not the main way in (company-signin.md §1: a company sign-in button
  /// is): transparent, bordered `line3`, the label in `text1`. A busy
  /// button is drawn filled as ever.
  final bool outlined;

  /// The ember of a pressed, busy button (the board's `#C9772F`).

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final quiet = outlined && !busy;
    return Material(
      color: busy
          ? c.emberBusy
          : quiet
          ? Colors.transparent
          : c.ember,
      clipBehavior: .antiAlias,
      shape: RoundedRectangleBorder(
        borderRadius: Radii.card,
        side: quiet ? BorderSide(color: c.line3) : BorderSide.none,
      ),
      child: InkWell(
        onTap: busy ? null : onPressed,
        child: SizedBox(
          height: AppSizes.tallButton,
          child: Stack(
            children: [
              Center(
                child: Row(
                  mainAxisSize: .min,
                  spacing: 12,
                  children: [
                    if (busy) const WyrmLoader(),
                    Text(
                      busy ? S.current.signingIn : S.current.logIn,
                      style: TextStyle(
                        fontFamily: AppFonts.sans,
                        fontSize: FontSizes.tallButton,
                        fontWeight: .w600,
                        color: quiet ? c.text1 : c.onEmber,
                      ),
                    ),
                  ],
                ),
              ),
              if (busy)
                Positioned(
                  left: 0,
                  right: 0,
                  bottom: 0,
                  child: SweepBar.strip(
                    color: c.onEmber.withValues(alpha: .45),
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }
}
