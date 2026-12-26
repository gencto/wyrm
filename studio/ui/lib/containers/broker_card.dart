import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../buttons/button.dart';
import '../indicators/quality_mark.dart';
import '../indicators/status_dot.dart';
import '../models/tone.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';

/// A broker of the log-in page (docs/design/specs/login.md §3.1): a row of
/// the person's own, and the card of the one picked.
final class BrokerVm extends Equatable {
  const BrokerVm({
    required this.id,
    required this.name,
    required this.detail,
    this.tone = Tone.neutral,
    this.current = false,
  });

  /// What a tap hands back: the gateway and its standby as text.
  final String id;

  /// Its site or its short name (`plant`, `127.0.0.1:8446`).
  final String name;

  /// `plant.local:8446 + standby · answered in 12 ms`.
  final String detail;

  /// The dot: it answered, does not, or something stands before it.
  final Tone tone;

  /// The broker used now.
  final bool current;

  @override
  List<Object?> get props => [id, name, detail, tone, current];
}

/// One of the person's own brokers: a tap picks it. The one used now is
/// drawn in ember.
class BrokerRow extends StatelessWidget {
  const BrokerRow({required this.vm, required this.onTap, super.key});

  final BrokerVm vm;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Semantics(
      button: true,
      selected: vm.current,
      child: Material(
        color: vm.current ? c.emberFill : c.ground2,
        shape: RoundedRectangleBorder(
          borderRadius: Radii.card,
          side: BorderSide(color: vm.current ? c.emberLine : c.line2),
        ),
        child: InkWell(
          onTap: onTap,
          borderRadius: Radii.card,
          child: Padding(padding: Insets.broker, child: _Broker(vm)),
        ),
      ),
    );
  }
}

/// The broker picked, on top of the steps that follow, with `Change` back
/// to the list.
class BrokerCard extends StatelessWidget {
  const BrokerCard({required this.vm, this.onChange, super.key});

  final BrokerVm vm;

  /// Null where there is no other broker to pick (a Studio served by its
  /// own gateway) or a log-in is in flight.
  final VoidCallback? onChange;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Container(
      padding: Insets.broker,
      decoration: BoxDecoration(
        color: c.ground2,
        borderRadius: Radii.card,
        border: .all(
          color: switch (vm.tone) {
            .warn => c.noticeLine,
            .bad => c.badLine,
            _ => c.line2,
          },
        ),
      ),
      child: Row(
        spacing: AppSpacing.broker,
        children: [
          Expanded(child: _Broker(vm)),
          if (onChange != null)
            Button.secondary(
              label: S.current.brokerChange,
              onPressed: onChange,
              fontSize: FontSizes.md,
            ),
        ],
      ),
    );
  }
}

/// The dot, the name and the line under it. Which broker it is is never
/// cut: both wrap.
class _Broker extends StatelessWidget {
  const _Broker(this.vm);

  final BrokerVm vm;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return ConstrainedBox(
      constraints: const BoxConstraints(minHeight: AppSizes.broker),
      child: Row(
        spacing: AppSpacing.broker,
        children: [
          StatusDot(
            color: toneColor(c, vm.tone),
            halo: vm.tone == Tone.neutral ? 0 : 4,
          ),
          Expanded(
            child: Column(
              mainAxisSize: .min,
              crossAxisAlignment: .start,
              spacing: AppSpacing.accountLines,
              children: [
                Text(
                  vm.name,
                  style: TextStyle(
                    fontSize: FontSizes.lead,
                    fontWeight: .w600,
                    color: c.text1,
                  ),
                ),
                if (vm.detail.isNotEmpty)
                  Text(
                    vm.detail,
                    style: TextStyle(fontSize: FontSizes.sm, color: c.text4),
                  ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}
