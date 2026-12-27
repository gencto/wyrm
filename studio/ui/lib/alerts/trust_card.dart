import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../buttons/button.dart';
import '../theme/extensions/colors.dart';
import '../theme/typography.dart';
import 'way_card.dart';

/// What [TrustCard] says (docs/design/specs/unlock-discover.md §4, *Trust*).
final class TrustCardVm extends Equatable {
  const TrustCardVm({
    required this.code,
    required this.where,
    required this.command,
    this.refused,
    this.busy = false,
  });

  /// The CA code in 8 groups of 4.
  final List<String> code;

  /// Where the broker shows the code; [command] in it is set in mono.
  final String where;
  final String command;

  /// Why the last trust was refused; nothing was pinned.
  final String? refused;

  /// The trust is being checked.
  final bool busy;

  @override
  List<Object?> get props => [code, where, command, refused, busy];
}

/// The amber card for a broker whose CA this computer does not know: the
/// code in two lines of four groups, where the broker shows it, `It matches`
/// (ember) and `It does not match`.
class TrustCard extends StatelessWidget {
  const TrustCard({
    required this.vm,
    required this.onTrust,
    required this.onCancel,
    super.key,
  });

  final TrustCardVm vm;
  final VoidCallback onTrust;

  /// `It does not match`: back to the list, nothing is pinned.
  final VoidCallback onCancel;

  static const _groups = 4;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final s = S.current;
    final mono = TextStyle(fontFamily: AppFonts.mono, color: c.text1);
    final at = vm.where.indexOf(vm.command);
    return WayCard(
      title: s.trustTitle,
      actions: [
        Button.primary(
          label: s.trustMatches,
          onPressed: vm.busy ? null : onTrust,
          size: .field,
        ),
        Button.secondary(
          label: s.trustDiffers,
          onPressed: onCancel,
          size: .field,
        ),
      ],
      children: [
        Semantics(
          label: s.trustCode,
          value: vm.code.join(' '),
          child: ExcludeSemantics(
            child: Text(
              [
                for (var row = 0; row < vm.code.length; row += _groups)
                  vm.code.skip(row).take(_groups).join(' '),
              ].join('\n'),
              style: mono.copyWith(
                fontSize: FontSizes.wordmark,
                height: LineHeights.listing,
                letterSpacing: Trackings.none,
              ),
            ),
          ),
        ),
        Text.rich(
          TextSpan(
            children: at < 0
                ? [TextSpan(text: vm.where)]
                : [
                    TextSpan(text: vm.where.substring(0, at)),
                    TextSpan(text: vm.command, style: mono),
                    TextSpan(text: vm.where.substring(at + vm.command.length)),
                  ],
          ),
          style: WayCard.prose(context),
        ),
        if (vm.refused case final r?)
          Text(r, style: WayCard.prose(context).copyWith(color: c.badText)),
      ],
    );
  }
}
