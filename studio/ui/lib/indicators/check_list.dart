import 'package:equatable/equatable.dart';
import 'package:material_ui/material_ui.dart';

import '../models/tone.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';
import 'quality_mark.dart';

/// The result of one check.
enum CheckResult {
  ok,
  failed,
  skipped,

  /// Passed, but what it found needs a look.
  warning,
}

/// One check of a package: a title, its result, a mono detail.
final class CheckRowVm extends Equatable {
  const CheckRowVm({
    required this.title,
    required this.result,
    this.detail = '',
  });

  final String title;
  final CheckResult result;
  final String detail;

  @override
  List<Object?> get props => [title, result, detail];
}

/// The archive checks of a custom package (Add a link › Check).
class CheckList extends StatelessWidget {
  const CheckList({required this.rows, super.key});

  final List<CheckRowVm> rows;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return DecoratedBox(
      decoration: BoxDecoration(
        border: Border.all(color: c.line1),
        borderRadius: BorderRadius.circular(AppRadii.card),
        color: c.ground2,
      ),
      child: Column(
        children: [
          for (var i = 0; i < rows.length; i++)
            Container(
              padding: Insets.checkRow,
              decoration: BoxDecoration(
                border: i == 0 ? null : Border(top: BorderSide(color: c.line1)),
              ),
              child: Row(
                crossAxisAlignment: .start,
                spacing: 10,
                children: [
                  Padding(
                    padding: const EdgeInsets.only(top: AppSpacing.xs),
                    child: StateMark(
                      mark: switch (rows[i].result) {
                        .ok => Mark.check,
                        .failed => Mark.cross,
                        .skipped => Mark.dashed,
                        .warning => Mark.ring,
                      },
                      color: switch (rows[i].result) {
                        .ok => c.good,
                        .failed => c.bad,
                        .skipped => c.muted,
                        .warning => c.warn,
                      },
                    ),
                  ),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: .start,
                      spacing: 2,
                      children: [
                        Text(
                          rows[i].title,
                          style: TextStyle(
                            fontSize: FontSizes.md,
                            color: c.text1,
                          ),
                        ),
                        if (rows[i].detail.isNotEmpty)
                          Text(
                            rows[i].detail,
                            style: mono(
                              size: FontSizes.sm,
                              color: switch (rows[i].result) {
                                .failed => c.badText,
                                .warning => c.warn,
                                _ => c.text3,
                              },
                            ),
                          ),
                      ],
                    ),
                  ),
                ],
              ),
            ),
        ],
      ),
    );
  }
}
