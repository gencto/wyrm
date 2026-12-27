import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../buttons/text_link.dart';
import '../indicators/arc_spinner.dart';
import '../indicators/status_dot.dart';
import '../inputs/range_probe.dart';
import '../models/tone.dart';
import '../models/value_changed.dart';
import '../theme/extensions/colors.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';
import 'broker_card.dart';

/// One reason of the empty panel, with its dot and, for the local-network
/// permission on macOS and iOS, `Open settings`.
final class DiscoverReasonVm extends Equatable {
  const DiscoverReasonVm(this.text, {this.tone = Tone.warn, this.settings});

  final String text;

  /// warn, neutral (grey) or good (teal).
  final Tone tone;

  /// The link after the text; null for none.
  final String? settings;

  @override
  List<Object?> get props => [text, tone, settings];
}

/// The empty panel: what was not found, why, and *Probe a range*.
final class DiscoverNoneVm extends Equatable {
  const DiscoverNoneVm({
    required this.title,
    required this.reasons,
    required this.range,
    required this.port,
  });

  /// `Nothing new found.`
  final String title;
  final List<DiscoverReasonVm> reasons;
  final FieldVm<String?> range;
  final FieldVm<String?> port;

  @override
  List<Object?> get props => [title, reasons, range, port];
}

/// What [DiscoverPanel] draws (docs/design/specs/unlock-discover.md §4).
final class DiscoverPanelVm extends Equatable {
  const DiscoverPanelVm({
    required this.status,
    this.scanning = false,
    this.rows = const [],
    this.none,
  });

  /// `Looking on …`, `2 found`, read out and never drawn: the spinner and
  /// the rows show it.
  final String status;

  /// The browse or the probe runs: the spinner beside the title.
  final bool scanning;

  /// The brokers that are none of the person's own; [BrokerVm.id] is the
  /// site.
  final List<BrokerVm> rows;

  /// Set when the search ended with no row.
  final DiscoverNoneVm? none;

  @override
  List<Object?> get props => [status, scanning, rows, none];
}

/// The brokers found on this network, in the list of the log-in page: the
/// title with `Look again`, then the same rows as the person's own, or one
/// quiet line whose link opens why and *Probe a range*.
class DiscoverPanel extends StatefulWidget {
  const DiscoverPanel({
    required this.vm,
    required this.onLookAgain,
    required this.onPick,
    required this.onProbe,
    this.onOpenSettings,
    super.key,
  });

  final DiscoverPanelVm vm;
  final VoidCallback onLookAgain;

  /// A row was picked: its [BrokerVm.id].
  final ValueChanged<String> onPick;
  final VoidCallback onProbe;
  final VoidCallback? onOpenSettings;

  @override
  State<DiscoverPanel> createState() => _DiscoverPanelState();
}

class _DiscoverPanelState extends State<DiscoverPanel> {
  var _why = false;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final s = S.current;
    final vm = widget.vm;
    return Semantics(
      container: true,
      liveRegion: true,
      label: s.onThisNetwork,
      value: vm.status,
      child: Column(
        crossAxisAlignment: .stretch,
        spacing: AppSpacing.sm,
        children: [
          Row(
            spacing: AppSpacing.sm,
            children: [
              Text(
                s.onThisNetwork,
                style: TextStyle(fontSize: FontSizes.md, color: c.text4),
              ),
              if (vm.scanning)
                ArcSpinner(
                  color: c.ember,
                  size: AppSizes.scanSpinner,
                  label: vm.status,
                ),
              const Spacer(),
              TextLink(label: s.lookAgain, onTap: widget.onLookAgain),
            ],
          ),
          for (final r in vm.rows)
            BrokerRow(
              key: ValueKey(r.id),
              vm: r,
              onTap: () => widget.onPick(r.id),
            ),
          if (vm.none case final none?) ...[
            Row(
              spacing: AppSpacing.sm,
              children: [
                Flexible(
                  child: Text(
                    none.title,
                    style: TextStyle(fontSize: FontSizes.md, color: c.text4),
                  ),
                ),
                TextLink(
                  label: s.discoverWhy,
                  onTap: () => setState(() => _why = !_why),
                ),
              ],
            ),
            if (_why) _none(context, none),
          ],
        ],
      ),
    );
  }

  Widget _none(BuildContext context, DiscoverNoneVm none) {
    final c = context.colors;
    return Column(
      crossAxisAlignment: .stretch,
      spacing: AppSpacing.signInMark,
      children: [
        for (final r in none.reasons)
          Row(
            crossAxisAlignment: .start,
            spacing: AppSpacing.signInWays,
            children: [
              Padding(
                padding: Insets.bulletDot,
                child: StatusDot(
                  size: AppSizes.bullet,
                  color: switch (r.tone) {
                    .good => c.good,
                    .warn => c.warn,
                    _ => c.muted,
                  },
                ),
              ),
              Expanded(
                child: Text.rich(
                  TextSpan(
                    text: r.text,
                    children: [
                      if (r.settings case final settings?
                          when widget.onOpenSettings != null) ...[
                        const TextSpan(text: ' '),
                        WidgetSpan(
                          alignment: .baseline,
                          baseline: .alphabetic,
                          child: Semantics(
                            button: true,
                            child: InkWell(
                              onTap: widget.onOpenSettings,
                              child: Text(
                                settings,
                                style: TextStyle(
                                  fontSize: FontSizes.md,
                                  color: c.emberSoft,
                                  decoration: .underline,
                                  decorationColor: c.emberSoft,
                                ),
                              ),
                            ),
                          ),
                        ),
                      ],
                    ],
                  ),
                  style: TextStyle(
                    fontSize: FontSizes.md,
                    height: LineHeights.row,
                    leadingDistribution: .even,
                    color: c.text2,
                  ),
                ),
              ),
            ],
          ),
        RangeProbe(
          range: none.range,
          port: none.port,
          onProbe: widget.onProbe,
        ),
      ],
    );
  }
}
