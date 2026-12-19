import 'package:equatable/equatable.dart';
import 'package:material_ui/material_ui.dart';

import '../buttons/button.dart';
import '../indicators/key_text.dart';
import '../indicators/quality_mark.dart';
import '../models/disabled.dart';
import '../models/tone.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';

/// An action a node offers, as a button says it: the broker's name of it
/// ([name], what the composer gets back), the broker's words for it, and
/// why the user may not run it.
final class NodeActionVm extends Equatable {
  const NodeActionVm({required this.name, required this.label, this.disabled});

  final String name;
  final String label;
  final Disabled? disabled;

  /// Why it is off, as its tooltip says it.
  String? get disabledReason => disabled?.text;

  @override
  List<Object?> get props => [name, label, disabled];
}

/// What [UpstreamCard] draws: one upstream of a platform link, by its
/// node's [name], with its own word of its state ([status], toned by
/// [tone]), its last [error] and what its node offers.
final class UpstreamCardVm extends Equatable {
  const UpstreamCardVm({
    required this.name,
    this.status,
    this.tone = Tone.neutral,
    this.error,
    this.actions = const [],
  });

  final String name;
  final String? status;
  final Tone tone;
  final String? error;
  final List<NodeActionVm> actions;

  @override
  List<Object?> get props => [name, status, tone, error, actions];
}

/// One upstream in the inspector of Sites: its name (cut in the middle
/// when long) beside its state, its error under them, then a button per
/// action of its node, wrapping to the card's width.
class UpstreamCard extends StatelessWidget {
  const UpstreamCard({required this.vm, this.onAction, super.key});

  final UpstreamCardVm vm;

  /// The action picked, by its [NodeActionVm.name]; null leaves the
  /// buttons inert.
  final ValueChanged<String>? onAction;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Container(
      padding: Insets.card,
      decoration: BoxDecoration(
        color: c.ground2,
        border: .all(color: c.line1),
        borderRadius: Radii.card,
      ),
      child: Column(
        crossAxisAlignment: .stretch,
        spacing: AppSpacing.sm,
        children: [
          Row(
            spacing: AppSpacing.sm,
            children: [
              Expanded(
                flex: 3,
                child: KeyText(vm.name, weight: .w500, copyable: false),
              ),
              // A word of the link's own set is short; one it does not
              // know keeps to a quarter of the row and is cut.
              if (vm.status case final st?)
                Expanded(
                  child: Text(
                    st,
                    textAlign: .end,
                    maxLines: 1,
                    overflow: .ellipsis,
                    style: TextStyle(
                      fontSize: FontSizes.sm,
                      fontWeight: .w500,
                      color: vm.tone == .neutral
                          ? c.text3
                          : toneColor(c, vm.tone),
                    ),
                  ),
                ),
            ],
          ),
          if (vm.error case final e?)
            Text(
              e,
              maxLines: 3,
              overflow: .ellipsis,
              style: TextStyle(
                fontSize: FontSizes.sm,
                height: LineHeights.meta,
                color: c.badText,
              ),
            ),
          if (vm.actions.isNotEmpty)
            Wrap(
              spacing: AppSpacing.xs,
              runSpacing: AppSpacing.xs,
              children: [
                for (final a in vm.actions)
                  Button.quiet(
                    label: a.label,
                    size: .small,
                    fontSize: FontSizes.md,
                    inset: AppSpacing.sm,
                    disabledReason: a.disabledReason,
                    onPressed: onAction == null || a.disabledReason != null
                        ? null
                        : () => onAction!(a.name),
                  ),
              ],
            ),
        ],
      ),
    );
  }
}
