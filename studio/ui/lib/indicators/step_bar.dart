import 'package:material_ui/material_ui.dart';

import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';

/// Where the person is among the few [steps] of a page
/// (docs/design/specs/login.md §3): a bar over each name, ember up to
/// [current], whose name is in `text1`. It is no control.
class StepBar extends StatelessWidget {
  const StepBar({required this.steps, required this.current, super.key});

  final List<String> steps;

  /// 0-based.
  final int current;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Row(
      spacing: AppSpacing.sm,
      children: [
        for (final (i, name) in steps.indexed)
          Expanded(
            child: Semantics(
              selected: i == current,
              child: Column(
                crossAxisAlignment: .stretch,
                spacing: AppSpacing.cardLines,
                children: [
                  Container(
                    height: AppSizes.stepBar,
                    decoration: BoxDecoration(
                      color: i <= current ? c.ember : c.line2,
                      borderRadius: Radii.pill,
                    ),
                  ),
                  Text(
                    name,
                    style: TextStyle(
                      fontSize: FontSizes.sm,
                      color: i == current ? c.text1 : c.text4,
                    ),
                  ),
                ],
              ),
            ),
          ),
      ],
    );
  }
}
