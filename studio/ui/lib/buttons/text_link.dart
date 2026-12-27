import 'package:material_ui/material_ui.dart';

import '../theme/extensions/colors.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';

/// An underlined text button of the log-in page (docs/design/specs/login.md
/// §3): 13 in `text2`, 44 high, 4 at its sides.
class TextLink extends StatelessWidget {
  const TextLink({required this.label, required this.onTap, super.key});

  final String label;

  /// Null disables it.
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) {
    final color = onTap == null ? context.colors.muted : context.colors.text2;
    return Semantics(
      button: true,
      enabled: onTap != null,
      child: InkWell(
        onTap: onTap,
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: AppSizes.textLink),
          child: Padding(
            padding: Insets.linkSides,
            child: Center(
              widthFactor: 1,
              heightFactor: 1,
              child: Text(
                label,
                style: TextStyle(
                  fontSize: FontSizes.md,
                  color: color,
                  decoration: .underline,
                  decorationColor: color,
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
