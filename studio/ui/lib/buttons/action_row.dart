import 'package:equatable/equatable.dart';
import 'package:material_ui/material_ui.dart';

import '../indicators/app_icon.dart';
import '../indicators/app_icon_view.dart';
import '../indicators/key_text.dart';
import '../models/tone.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';

/// One action of an inspector: icon, title, one line of what it does, the
/// action's code name.
final class ActionRowVm<T> extends Equatable {
  const ActionRowVm({
    required this.id,
    required this.title,
    this.icon,
    this.description,
    this.code,
    this.tone = Tone.neutral,
    this.disabledReason,
  });

  /// What the composer gets back on a tap: one of a closed set (an enum)
  /// or the thing's own name.
  final T id;
  final String title;
  final AppIcon? icon;
  final String? description;

  /// `install_repo`, `deauthorize`, … in mono.
  final String? code;

  /// neutral, ember (primary) or bad (danger).
  final Tone tone;

  /// Set when the user cannot run it; the row is then disabled.
  final String? disabledReason;

  bool get enabled => disabledReason == null;

  @override
  List<Object?> get props => [
    id,
    title,
    icon,
    description,
    code,
    tone,
    disabledReason,
  ];
}

/// Board *Studio · Links* inspector actions: a card (ground/2, line/1,
/// radius 10) with the icon in a square, the title, one line, the code name;
/// a danger row is coral on the bad tint; a disabled row keeps its place,
/// dimmed, with the reason as its line.
class ActionRow<T> extends StatelessWidget {
  /// [onTap] gets the row's id; null leaves the row inert.
  ActionRow({required this.vm, ValueChanged<T>? onTap, super.key})
    : _onTap = onTap == null ? null : (() => onTap(vm.id));

  final ActionRowVm<T> vm;
  final VoidCallback? _onTap;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final enabled = vm.enabled && _onTap != null;
    final danger = vm.tone == .bad;
    final warn = vm.tone == .warn;
    final title = switch (vm.tone) {
      _ when !vm.enabled => c.text4,
      .bad => c.badText,
      .ember => c.emberSoft,
      _ => c.text1,
    };
    final (bg, line) = switch (vm.tone) {
      _ when !vm.enabled => (c.ground1, c.line1),
      .bad => (c.badTint, c.badLine),
      .warn => (c.warnTint, c.warnLine),
      _ => (c.ground2, c.line1),
    };
    return Material(
      color: bg,
      shape: RoundedRectangleBorder(
        borderRadius: Radii.card,
        side: BorderSide(color: line),
      ),
      child: InkWell(
        onTap: enabled ? _onTap : null,
        borderRadius: Radii.card,
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 56),
          child: Padding(
            padding: Insets.actionCard,
            child: LayoutBuilder(
              builder: (context, box) {
                final codeStyle = mono(size: FontSizes.xxs, color: c.text4);
                final below = switch (vm.code) {
                  final code? =>
                    _width(
                          code,
                          DefaultTextStyle.of(context).style.merge(codeStyle),
                        ) >
                        box.maxWidth -
                            (vm.icon == null
                                ? 0
                                : AppSizes.actionRowIcon +
                                      AppSizes.actionRowGap) -
                            AppSizes.actionRowGap -
                            AppSizes.actionRowTitleMin,
                  null => false,
                };
                return Row(
                  spacing: AppSizes.actionRowGap,
                  children: [
                    if (vm.icon case final i?)
                      Container(
                        width: AppSizes.actionRowIcon,
                        height: AppSizes.actionRowIcon,
                        alignment: .center,
                        decoration: BoxDecoration(
                          color: danger
                              ? c.badLine.withValues(alpha: 0.4)
                              : (warn ? c.warnLine : c.ground4),
                          borderRadius: Radii.segment,
                        ),
                        child: AppIconView(
                          i,
                          size: IconSizes.md,
                          color: !vm.enabled
                              ? c.muted
                              : (danger ? c.bad : (warn ? c.warn : c.text2)),
                        ),
                      ),
                    Expanded(
                      child: Column(
                        crossAxisAlignment: .start,
                        mainAxisSize: .min,
                        spacing: 2,
                        children: [
                          Text(
                            vm.title,
                            style: TextStyle(
                              fontSize: FontSizes.lg,
                              fontWeight: .w500,
                              color: title,
                            ),
                          ),
                          if (vm.disabledReason ?? vm.description case final d?)
                            Text(
                              d,
                              style: TextStyle(
                                fontSize: FontSizes.sm,
                                height: LineHeights.meta,
                                color: vm.enabled ? c.text3 : c.muted,
                              ),
                            ),
                          if (vm.code case final code? when below)
                            KeyText(
                              code,
                              size: FontSizes.xxs,
                              color: c.text4,
                              copyable: false,
                            ),
                        ],
                      ),
                    ),
                    if (vm.code case final code? when !below)
                      Text(code, style: codeStyle),
                  ],
                );
              },
            ),
          ),
        ),
      ),
    );
  }
}

/// How wide [text] is drawn in [style] on one line.
double _width(String text, TextStyle style) {
  final painter = TextPainter(
    text: TextSpan(text: text, style: style),
    textDirection: .ltr,
    maxLines: 1,
  )..layout();
  final width = painter.width;
  painter.dispose();
  return width;
}
