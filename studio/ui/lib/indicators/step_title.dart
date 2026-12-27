import 'package:material_ui/material_ui.dart';

import '../theme/extensions/colors.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';

/// The title of a step of the log-in page (26/600) and its [lead] (14 at
/// 1.5 in `text4`), 6 apart (docs/design/specs/login.md §3).
class StepTitle extends StatelessWidget {
  const StepTitle({required this.title, this.lead, super.key});

  final String title;
  final String? lead;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Column(
      crossAxisAlignment: .start,
      spacing: AppSpacing.cardLines,
      children: [
        Semantics(
          header: true,
          child: Text(
            title,
            style: TextStyle(
              fontSize: FontSizes.pageTitle,
              fontWeight: .w600,
              letterSpacing: Trackings.pageTitle,
              color: c.text1,
            ),
          ),
        ),
        if (lead case final lead?)
          Text(
            lead,
            style: TextStyle(
              fontSize: FontSizes.lg,
              height: LineHeights.body,
              color: c.text4,
            ),
          ),
      ],
    );
  }
}
