import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../buttons/button.dart';
import '../containers/section_label.dart';
import '../drafts/draft_change_view.dart';
import '../drafts/draft_list.dart';
import '../indicators/quality_mark.dart';
import '../indicators/status_pill.dart';
import '../models/tone.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';
import '../views/view_checks.dart';

/// What [TaskDraftCard] draws: a draft the assistant made in the task on
/// screen.
final class TaskDraftCardVm extends Equatable {
  /// A draft of the inbox, by its [id].
  const TaskDraftCardVm({
    required String this.id,
    required String this.title,
    required DraftStateTag this.state,
    required this.changes,
    this.faults = const [],
  });

  /// A draft that was not taken; no [title]: it did not read.
  const TaskDraftCardVm.refused({required this.faults, this.title})
    : id = null,
      state = null,
      changes = const [];

  /// Null: it is not in the inbox.
  final String? id;

  /// The model's title: words of somebody else, shown in quotes.
  final String? title;

  /// Null: it was refused.
  final DraftStateTag? state;
  final List<DraftChangeVm> changes;

  /// What the checks found, the worst first.
  final List<ViewCheckVm> faults;

  /// The most faults and changes one card lists.
  static const _most = 4;

  String get heading => switch (title) {
    final t? => '“$t”',
    null => S.current.chatDraftUnread,
  };

  StatusPillVm? get pill => state == null
      ? StatusPillVm(label: S.current.chatDraftRefused, tone: Tone.bad)
      : state?.pill;

  List<DraftChangeVm> get shownChanges => changes.take(_most).toList();
  List<ViewCheckVm> get shownFaults => faults.take(_most).toList();

  String? get moreChanges => _more(changes.length);
  String? get moreFaults => _more(faults.length);

  static String? _more(int n) =>
      n > _most ? S.current.chatDraftMore(n - _most) : null;

  String get note => switch (state) {
    null => S.current.chatDraftRefusedNote,
    DraftStateTag.waiting => S.current.chatDraftNote,
    DraftStateTag.accepted ||
    DraftStateTag.declined => S.current.chatDraftToldNote,
  };

  /// The button that opens the Draft screen; null: there is nothing to see.
  String? get button => switch (state) {
    null => null,
    DraftStateTag.waiting => S.current.chatDraftReview,
    DraftStateTag.accepted || DraftStateTag.declined => S.current.chatDraftSee,
  };

  @override
  List<Object?> get props => [id, title, state, changes, faults];
}

/// A draft in the conversation (ADR 0058, amendment 2): what the assistant
/// proposes to change, what the checks found, and how it ended. *Review*
/// opens the Draft screen: nothing is accepted here.
class TaskDraftCard extends StatelessWidget {
  const TaskDraftCard({required this.vm, this.onReview, super.key});

  final TaskDraftCardVm vm;

  /// The draft opens on the Draft screen, by its id.
  final ValueChanged<String>? onReview;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final small = TextStyle(
      fontSize: FontSizes.sm,
      height: LineHeights.row,
      color: c.text3,
    );
    final pill = vm.pill;
    return Container(
      margin: Insets.assistantCard,
      padding: Insets.card,
      decoration: BoxDecoration(
        color: c.ground1,
        border: Border.all(color: c.line2),
        borderRadius: Radii.card,
      ),
      child: Column(
        crossAxisAlignment: .stretch,
        spacing: AppSpacing.sm,
        children: [
          Row(
            spacing: AppSpacing.sm,
            children: [
              Expanded(child: SectionLabel(S.current.chatDraft)),
              if (pill != null) StatusPill(vm: pill, dense: true),
            ],
          ),
          Text(
            vm.heading,
            maxLines: 3,
            overflow: .ellipsis,
            style: TextStyle(fontSize: FontSizes.lg, color: c.text1),
          ),
          for (final change in vm.shownChanges)
            Text(
              change.label,
              maxLines: 1,
              overflow: .ellipsis,
              style: small.copyWith(color: c.text2),
            ),
          if (vm.moreChanges case final more?) Text(more, style: small),
          for (final fault in vm.shownFaults) _Fault(fault),
          if (vm.moreFaults case final more?) Text(more, style: small),
          Row(
            spacing: AppSpacing.md,
            children: [
              Expanded(child: Text(vm.note, style: small)),
              if ((vm.id, vm.button) case (final id?, final label?))
                if (vm.state == .waiting)
                  Button.primary(
                    label: label,
                    onPressed: () => onReview?.call(id),
                  )
                else
                  Button.secondary(
                    label: label,
                    onPressed: () => onReview?.call(id),
                  ),
            ],
          ),
        ],
      ),
    );
  }
}

/// One thing the checks found, with a mark that differs in shape too.
class _Fault extends StatelessWidget {
  const _Fault(this.fault);

  final ViewCheckVm fault;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Row(
      crossAxisAlignment: .start,
      spacing: AppSpacing.sm,
      children: [
        Padding(
          padding: Insets.viewCheckMark,
          child: StateMark(
            mark: fault.tone == .bad ? .cross : .ring,
            color: toneColor(c, fault.tone),
          ),
        ),
        Expanded(
          child: Text(
            fault.text,
            maxLines: 3,
            overflow: .ellipsis,
            style: TextStyle(
              fontSize: FontSizes.sm,
              height: LineHeights.row,
              color: c.text1,
            ),
          ),
        ),
      ],
    );
  }
}
