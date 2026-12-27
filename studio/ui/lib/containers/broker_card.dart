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
/// the person's own or of one found on the network, and the card of the one
/// picked.
final class BrokerVm extends Equatable {
  const BrokerVm({
    required this.id,
    required this.name,
    required this.detail,
    this.tone = Tone.neutral,
    this.note,
    this.noteTone = Tone.neutral,
    this.enabled = true,
  });

  /// What a tap hands back: the gateway and its standby as text, or the
  /// site of a found one.
  final String id;

  /// Its site or its short name (`plant`, `127.0.0.1:8446`).
  final String name;

  /// The way to it: `local network · 12 ms`.
  final String detail;

  /// The dot: it answered, does not, or something stands before it.
  final Tone tone;

  /// At the row's right: `Touch ID`, `needs a token`, `new`.
  final String? note;
  final Tone noteTone;

  /// It can be picked.
  final bool enabled;

  @override
  List<Object?> get props => [id, name, detail, tone, note, noteTone, enabled];
}

/// A broker of the list: a tap picks it. 62 high at least, radius 10.
class BrokerRow extends StatelessWidget {
  const BrokerRow({required this.vm, required this.onTap, super.key});

  final BrokerVm vm;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Semantics(
      button: true,
      enabled: vm.enabled,
      child: Material(
        color: c.ground2,
        shape: RoundedRectangleBorder(
          borderRadius: Radii.card,
          side: BorderSide(color: c.line2),
        ),
        child: InkWell(
          onTap: vm.enabled ? onTap : null,
          borderRadius: Radii.card,
          child: ConstrainedBox(
            constraints: const BoxConstraints(minHeight: AppSizes.brokerRow),
            child: Padding(
              padding: Insets.brokerRow,
              child: Row(
                spacing: AppSpacing.broker,
                children: [
                  Expanded(child: _Broker(vm)),
                  if (vm.note case final note?)
                    Text(
                      note,
                      style: TextStyle(
                        fontSize: FontSizes.sm,
                        color: switch (vm.noteTone) {
                          .ember => c.emberSoft,
                          .warn => c.warn,
                          _ => c.text4,
                        },
                      ),
                    ),
                ],
              ),
            ),
          ),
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
      constraints: const BoxConstraints(minHeight: AppSizes.brokerRow),
      padding: Insets.brokerCard,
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
              size: .commit,
              fontSize: FontSizes.md,
              fontWeight: .w400,
              inset: AppSpacing.broker,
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
    return Row(
      spacing: AppSpacing.broker,
      children: [
        StatusDot(color: toneColor(c, vm.tone)),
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
    );
  }
}
