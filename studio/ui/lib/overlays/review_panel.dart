import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../alerts/notice.dart';
import '../buttons/button.dart';
import '../indicators/app_icon.dart';
import '../indicators/app_icon_view.dart';
import '../indicators/quality_mark.dart';
import '../models/broker_said.dart';
import '../models/change_words.dart';
import '../models/tone.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/shades.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';

/// One staged change as the review card shows it.
final class ChangeCardVm extends Equatable {
  const ChangeCardVm({
    required this.id,
    required this.op,
    required this.key_,
    required this.field,
    required this.from,
    required this.to,
    required this.levelText,
    required this.allowed,
  });

  final String id;

  /// `Edit`, `Add`, `Remove`.
  final ChangeOpTag op;

  /// The key, shortened (`…/plc1/t2`).
  final String key_;
  final String field;
  final String from;
  final String to;

  /// `Needs write · you have it`.
  final String levelText;

  /// The user has the level it needs.
  final bool allowed;

  @override
  List<Object?> get props => [
    id,
    op,
    key_,
    field,
    from,
    to,
    levelText,
    allowed,
  ];
}

/// Board *Design system* §06 change card: the op tag, the key, the field
/// with the old value struck through and the new one in ember/new, the level
/// it needs.
class ChangeCard extends StatelessWidget {
  const ChangeCard({required this.vm, this.onRemove, super.key});

  final ChangeCardVm vm;
  final ValueChanged<String>? onRemove;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Container(
      padding: Insets.cardBody,
      decoration: BoxDecoration(
        color: c.ground2,
        border: .all(color: vm.allowed ? c.line1 : c.badLine),
        borderRadius: Radii.card,
      ),
      child: Column(
        crossAxisAlignment: .start,
        spacing: 10,
        children: [
          Row(
            spacing: 10,
            children: [
              Container(
                padding: Insets.monoTag,
                decoration: BoxDecoration(
                  color: c.ground4,
                  borderRadius: Radii.chip,
                ),
                child: Text(
                  vm.op.label.toUpperCase(),
                  style: TextStyle(
                    fontSize: FontSizes.xs,
                    fontWeight: .w600,
                    letterSpacing: Trackings.opTag,
                    color: c.text2,
                  ),
                ),
              ),
              Expanded(
                child: Text(
                  vm.key_,
                  overflow: .ellipsis,
                  style: mono(color: c.text1),
                ),
              ),
              if (onRemove != null)
                InkWell(
                  onTap: () => onRemove!(vm.id),
                  child: AppIconView(
                    AppIcon.uiClose,
                    size: IconSizes.md,
                    color: c.text4,
                  ),
                ),
            ],
          ),
          Wrap(
            spacing: 8,
            crossAxisAlignment: .center,
            children: [
              Text(vm.field, style: mono(color: c.text4)),
              Text(
                vm.from,
                style: mono(color: c.text3).copyWith(
                  decoration: TextDecoration.lineThrough,
                ),
              ),
              Text('→', style: mono(color: c.text4)),
              Text(vm.to, style: mono(color: c.emberNew)),
            ],
          ),
          QualityMark(
            size: FontSizes.sm,
            vm: QualityMarkVm(
              label: vm.levelText,
              tone: vm.allowed ? Tone.good : Tone.bad,
            ),
          ),
        ],
      ),
    );
  }
}

/// Why the last apply stopped, as the drawer says it: the broker refused a
/// call ([ReviewRefusalVm.broker], with its status), or an action answered
/// that it did not succeed ([ReviewRefusalVm.action]: its title and its own
/// words, no status).
final class ReviewRefusalVm extends Equatable {
  const ReviewRefusalVm.broker(this.said) : action = null;
  const ReviewRefusalVm.action(String this.action, this.said);

  /// The title of the action that said no; null for a refusal of the
  /// broker.
  final String? action;
  final BrokerSaidVm said;

  /// The notice's sentence.
  String get title => switch (action) {
    final a? => S.current.actionDeclined(a),
    null => S.current.brokerRefused,
  };

  /// The key and the words that came, in mono under it.
  String get detail => said.text;

  @override
  List<Object?> get props => [action, said];
}

/// An action the last apply ran that answered, as the drawer lists it.
final class AnsweredVm extends Equatable {
  const AnsweredVm({required this.id, required this.title, required this.key_});

  /// What `Show` gives back.
  final String id;

  /// The action's title (`Export`).
  final String title;

  /// Its node's key, shortened (`…/tcp-boiler/plc1`).
  final String key_;

  @override
  List<Object?> get props => [id, title, key_];
}

/// The words of the review drawer, localized by the connector.
final class ReviewLabels {
  const ReviewLabels({
    required this.title,
    required this.apply,
    required this.discard,
    required this.empty,
    required this.note,
    required this.refused,
    this.rights = '',
    this.ask,
    this.askReason,
    this.audit = '',
    this.close = 'Close',
  });

  /// `3 staged changes`.
  final String title;

  /// `Apply 2 changes`.
  final String apply;
  final String discard;
  final String empty;

  /// The footer sentence; [audit] in it is drawn as code.
  final String note;

  /// `sys/audit/modbus`, inside [note].
  final String audit;

  /// `Site plant · applied with your rights: olena, operator (write)`.
  final String rights;

  /// `Ask an admin for 1`, when some changes need a level the user lacks.
  final String? ask;

  /// Why Ask an admin is disabled.
  final String? askReason;

  /// The title of a refusal (`The broker refused a change`).
  final String refused;
  final String close;
}

/// The review drawer of Review and apply (docs/design/specs/explorer.md §7):
/// 500 wide on the right over a scrim, the title and whose rights apply,
/// one card per change, the note on audit and read-back, then Apply for the
/// changes the user may make and Ask an admin for the others.
class ReviewPanel extends StatelessWidget {
  const ReviewPanel({
    required this.cards,
    required this.labels,
    required this.onApply,
    required this.onDiscard,
    required this.onClose,
    required this.onRemove,
    this.onAsk,
    this.error,
    this.answered = const [],
    this.onShow,
    this.applying = false,
    super.key,
  });

  final List<ChangeCardVm> cards;
  final ReviewLabels labels;
  final VoidCallback onApply;
  final VoidCallback onDiscard;
  final VoidCallback onClose;
  final ValueChanged<String> onRemove;
  final VoidCallback? onAsk;

  /// The broker's refusal of the last apply.
  final String? error;

  /// The actions the last apply ran that answered, each with `Show`
  /// ([onShow], given its id): its answer in Explorer.
  final List<AnsweredVm> answered;
  final ValueChanged<String>? onShow;
  final bool applying;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final allowed = cards.where((x) => x.allowed).length;
    final cut = labels.audit.isEmpty ? -1 : labels.note.indexOf(labels.audit);
    return LayoutBuilder(
      builder: (context, box) => Container(
        width: box.maxWidth < 500 ? box.maxWidth : 500,
        decoration: BoxDecoration(
          color: c.ground1,
          border: Border(left: BorderSide(color: c.line2)),
          boxShadow: const [
            BoxShadow(
              color: Shades.drawerShadow,
              blurRadius: 48,
              offset: Offset(-24, 0),
            ),
          ],
        ),
        child: Column(
          crossAxisAlignment: .stretch,
          children: [
            Container(
              padding: Insets.reviewHead,
              decoration: BoxDecoration(
                border: Border(bottom: BorderSide(color: c.line1)),
              ),
              child: Row(
                crossAxisAlignment: .start,
                spacing: 8,
                children: [
                  Expanded(
                    child: Column(
                      crossAxisAlignment: .start,
                      spacing: 6,
                      children: [
                        Text(
                          labels.title,
                          style: TextStyle(
                            fontSize: FontSizes.panelTitle,
                            fontWeight: .w600,
                            color: c.text1,
                          ),
                        ),
                        if (labels.rights.isNotEmpty)
                          Text(
                            labels.rights,
                            style: TextStyle(
                              fontSize: FontSizes.md,
                              color: c.text3,
                            ),
                          ),
                      ],
                    ),
                  ),
                  if (cards.isNotEmpty)
                    Button.quiet(
                      label: labels.discard,
                      size: .small,
                      onPressed: onDiscard,
                    ),
                  Tooltip(
                    message: labels.close,
                    child: InkWell(
                      onTap: onClose,
                      borderRadius: Radii.button,
                      child: SizedBox.square(
                        dimension: AppSizes.reviewClose,
                        child: Center(
                          child: AppIconView(
                            AppIcon.uiClose,
                            size: IconSizes.lg,
                            color: c.text3,
                          ),
                        ),
                      ),
                    ),
                  ),
                ],
              ),
            ),
            Expanded(
              child: ListView(
                padding: Insets.reviewList,
                children: [
                  if (error case final e?) ...[
                    Notice(
                      vm: NoticeVm(
                        message: labels.refused,
                        detail: e,
                        tone: .bad,
                      ),
                    ),
                    Gaps.reviewCards,
                  ],
                  for (final a in answered) ...[
                    Notice(
                      vm: NoticeVm(
                        message: S.current.actionAnswered(a.title),
                        detail: a.key_,
                        tone: .good,
                      ),
                      trailing: Button.quiet(
                        label: S.current.showAnswer,
                        size: .small,
                        onPressed: switch (onShow) {
                          final show? => () => show(a.id),
                          null => null,
                        },
                      ),
                    ),
                    Gaps.reviewCards,
                  ],
                  if (cards.isEmpty)
                    Text(
                      labels.empty,
                      style: TextStyle(fontSize: FontSizes.md, color: c.text4),
                    ),
                  for (final card in cards) ...[
                    ChangeCard(vm: card, onRemove: onRemove),
                    Gaps.reviewCards,
                  ],
                ],
              ),
            ),
            Container(
              padding: Insets.reviewFoot,
              decoration: BoxDecoration(
                border: Border(top: BorderSide(color: c.line1)),
              ),
              child: Column(
                crossAxisAlignment: .stretch,
                spacing: 12,
                children: [
                  Text.rich(
                    cut < 0
                        ? TextSpan(text: labels.note)
                        : TextSpan(
                            children: [
                              TextSpan(text: labels.note.substring(0, cut)),
                              TextSpan(
                                text: labels.audit,
                                style: mono(color: c.text2),
                              ),
                              TextSpan(
                                text: labels.note.substring(
                                  cut + labels.audit.length,
                                ),
                              ),
                            ],
                          ),
                    style: TextStyle(fontSize: FontSizes.md, color: c.text3),
                  ),
                  Row(
                    spacing: 10,
                    children: [
                      Expanded(
                        child: Button.primary(
                          label: labels.apply,
                          size: .commit,
                          expand: true,
                          onPressed: allowed == 0 || applying ? null : onApply,
                        ),
                      ),
                      if (labels.ask case final ask?)
                        Expanded(
                          child: Button.secondary(
                            label: ask,
                            size: .commit,
                            expand: true,
                            disabledReason: labels.askReason,
                            onPressed: onAsk,
                          ),
                        ),
                    ],
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}
