import 'package:material_ui/material_ui.dart';

import '../models/tone.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';

/// What stands between Studio and a broker, as the second step of the log-in
/// page draws it (docs/design/specs/login.md §3.2): amber for something to
/// do, coral for no answer; the [title] 15/600, the [children] and the
/// [actions], 14 apart.
class WayCard extends StatelessWidget {
  const WayCard({
    required this.title,
    required this.children,
    required this.actions,
    this.tone = Tone.warn,
    super.key,
  });

  final String title;
  final List<Widget> children;
  final List<Widget> actions;

  /// `warn` or `bad`.
  final Tone tone;

  /// The card's own prose: 13 at 1.5 in `text2`.
  static TextStyle prose(BuildContext context) => TextStyle(
    fontSize: FontSizes.md,
    height: LineHeights.body,
    leadingDistribution: .even,
    color: context.colors.text2,
  );

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final (line, fill, ink) = tone == Tone.bad
        ? (c.badLine, c.refusalFill, c.badText)
        : (c.noticeLine, c.noticeFill, c.warn);
    return Semantics(
      container: true,
      liveRegion: true,
      child: Container(
        padding: Insets.md,
        decoration: BoxDecoration(
          color: fill,
          borderRadius: Radii.card,
          border: .all(color: line),
        ),
        child: Column(
          crossAxisAlignment: .stretch,
          spacing: AppSpacing.logInFields,
          children: [
            Text(
              title,
              style: TextStyle(
                fontSize: FontSizes.lead,
                fontWeight: .w600,
                color: ink,
              ),
            ),
            ...children,
            Wrap(
              spacing: AppSpacing.sm,
              runSpacing: AppSpacing.sm,
              children: actions,
            ),
          ],
        ),
      ),
    );
  }
}
