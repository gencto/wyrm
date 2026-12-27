import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../indicators/sweep_bar.dart';
import '../indicators/wyrm_loader.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/sizes.dart';
import '../theme/typography.dart';

/// The log-in page's main button (docs/design/specs/login.md §3.3): as high
/// as a field, radius 10, ember with the [label] 15/600 in `onEmber`. While
/// [busy]: filled `emberBusy`, disabled, the small crawl loader before
/// [busyLabel], and the bar along the bottom edge (3 high, `onEmber` at
/// 45 %).
class LogInButton extends StatelessWidget {
  const LogInButton({
    required this.onPressed,
    this.label,
    this.busyLabel,
    this.busy = false,
    this.outlined = false,
    super.key,
  });

  /// Null disables the button.
  final VoidCallback? onPressed;

  /// `Open with Touch ID`; `Log in` when null.
  final String? label;

  /// `Checking the key…`; `Signing in…` when null.
  final String? busyLabel;

  /// A log-in is in flight.
  final bool busy;

  /// Not the main way in (company-signin.md §1: a company sign-in button
  /// is): transparent, bordered `line3`, the label in `text1`. A busy
  /// button is drawn filled as ever.
  final bool outlined;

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
          height: AppSizes.fieldButton,
          child: Stack(
            children: [
              Center(
                child: Row(
                  mainAxisSize: .min,
                  spacing: 12,
                  children: [
                    if (busy) const WyrmLoader(),
                    Text(
                      busy
                          ? busyLabel ?? S.current.signingIn
                          : label ?? S.current.logIn,
                      style: TextStyle(
                        fontFamily: AppFonts.sans,
                        fontSize: FontSizes.xl,
                        fontWeight: quiet ? .w400 : .w600,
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
