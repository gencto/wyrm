import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../buttons/button.dart';
import '../models/tone.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';
import 'way_card.dart';

/// An address of the broker that did not answer, and [why].
final class SilentAddressVm extends Equatable {
  const SilentAddressVm(this.host, {this.why});

  final String host;
  final String? why;

  @override
  List<Object?> get props => [host, why];
}

/// What the unreachable alert says (docs/design/specs/login.md §3.2).
final class UnreachableAlertVm extends Equatable {
  const UnreachableAlertVm({
    required this.title,
    required this.addresses,
    required this.advice,
  });

  /// `No answer from <site>`.
  final String title;

  /// Every address of the broker, as Studio asked them.
  final List<SilentAddressVm> addresses;

  /// One line of advice.
  final String advice;

  @override
  List<Object?> get props => [title, addresses, advice];
}

/// The coral card of a broker none of whose addresses answers: each with
/// why, the advice, `Try again` (ember) and `Another broker`.
class UnreachableAlert extends StatelessWidget {
  const UnreachableAlert({
    required this.vm,
    required this.onRetry,
    this.onAnother,
    super.key,
  });

  final UnreachableAlertVm vm;
  final VoidCallback onRetry;

  /// `Another broker`: back to the list; null where there is none.
  final VoidCallback? onAnother;

  @override
  Widget build(BuildContext context) {
    final s = S.current;
    final prose = WayCard.prose(context);
    return WayCard(
      title: vm.title,
      tone: Tone.bad,
      actions: [
        Button.primary(label: s.tryAgain, onPressed: onRetry, size: .field),
        if (onAnother != null)
          Button.secondary(
            label: s.brokerAnother,
            onPressed: onAnother,
            size: .field,
          ),
      ],
      children: [
        Column(
          crossAxisAlignment: .stretch,
          spacing: AppSpacing.cardLines,
          children: [
            for (final a in vm.addresses)
              Text.rich(
                TextSpan(
                  text: a.host,
                  style: const TextStyle(fontFamily: AppFonts.mono),
                  children: [
                    if (a.why case final why?)
                      TextSpan(
                        text: ' · $why',
                        style: const TextStyle(fontFamily: AppFonts.sans),
                      ),
                  ],
                ),
                style: prose.copyWith(height: LineHeights.title),
              ),
          ],
        ),
        Text(vm.advice, style: prose),
      ],
    );
  }
}
