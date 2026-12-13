import 'package:equatable/equatable.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:material_ui/material_ui.dart';

import '../buttons/button.dart';
import '../indicators/arc_spinner.dart';
import '../indicators/login_steps.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';

/// What [SsoWaitingCard] says, worded: the [title], the three [steps] with
/// the one running ([current], 0-based), the [note] that Studio never sees
/// the company password, and the labels of its two buttons.
final class SsoWaitingCardVm extends Equatable {
  const SsoWaitingCardVm({
    required this.title,
    required this.steps,
    required this.current,
    required this.note,
    required this.again,
    required this.cancel,
  });

  final String title;
  final IList<String> steps;
  final int current;
  final String note;
  final String again;
  final String cancel;

  @override
  List<Object?> get props => [title, steps, current, note, again, cancel];
}

/// The card of board `SignInWaiting` (company-signin.md §1): the sign-in
/// goes on in the system browser. An ember spinner beside the title
/// (18/600), the steps, the note (12, `text4`, 1.5), then `Open the browser
/// again` (wide) and `Cancel`. Padding 20, radius 14, `ground1` bordered
/// `line1`.
class SsoWaitingCard extends StatelessWidget {
  const SsoWaitingCard({
    required this.vm,
    required this.onCancel,
    this.onAgain,
    super.key,
  });

  final SsoWaitingCardVm vm;

  /// Null while there is no address to open yet.
  final VoidCallback? onAgain;
  final VoidCallback onCancel;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Semantics(
      container: true,
      liveRegion: true,
      child: Container(
        padding: Insets.signInCard,
        decoration: BoxDecoration(
          color: c.ground1,
          borderRadius: Radii.dialog,
          border: .all(color: c.line1),
        ),
        child: Column(
          crossAxisAlignment: .stretch,
          spacing: AppSpacing.md,
          children: [
            Row(
              spacing: AppSpacing.signInMark,
              children: [
                ArcSpinner(color: c.ember, size: AppSizes.waitingSpinner),
                Flexible(
                  child: Text(
                    vm.title,
                    style: TextStyle(
                      fontSize: FontSizes.sheetTitle,
                      fontWeight: .w600,
                      color: c.text1,
                    ),
                  ),
                ),
              ],
            ),
            LoginSteps(steps: vm.steps.unlock, current: vm.current),
            Text(
              vm.note,
              style: TextStyle(
                fontSize: FontSizes.sm,
                height: LineHeights.body,
                color: c.text4,
              ),
            ),
            Row(
              spacing: AppSpacing.signInWays,
              children: [
                Expanded(
                  child: Button.secondary(
                    label: vm.again,
                    onPressed: onAgain,
                    expand: true,
                  ),
                ),
                Button.quiet(label: vm.cancel, onPressed: onCancel),
              ],
            ),
          ],
        ),
      ),
    );
  }
}
