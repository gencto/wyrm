import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../alerts/notice.dart';
import '../buttons/button.dart';
import '../models/tone.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';
import 'draft_list.dart';

/// Why Accept of a draft waits.
enum DraftHoldNote {
  stale,
  flowBusy,
  otherSite;

  String get text => switch (this) {
    stale => S.current.draftStale,
    flowBusy => S.current.draftFlowBusy,
    otherSite => S.current.draftOtherSite,
  };
}

/// Whether an accepted draft can be undone.
enum DraftUndoNote {
  possible,
  changed,
  openInBuilder,
  none;

  /// Why it cannot; null when it can or there is nothing to undo.
  String? get why => switch (this) {
    changed => S.current.draftUndoChanged,
    openInBuilder => S.current.draftUndoOpen,
    possible || none => null,
  };
}

/// The draft on screen: whose it is, what it is about, what the person can
/// do with it.
final class DraftHeadVm extends Equatable {
  const DraftHeadVm({
    required this.row,
    this.why,
    this.project,
    this.flow,
    this.site = '',
    this.said,
    this.read = true,
    this.acceptable = false,
    this.replaceable = false,
    this.hold,
    this.undo = DraftUndoNote.none,
    this.busy = false,
  });

  final DraftRowVm row;

  /// The author's reason, in their words.
  final String? why;

  /// The name of the project it changes; null for a flow.
  final String? project;

  /// The id of the flow it changes, and the site it was checked on.
  final String? flow;
  final String site;

  /// What the person answered when they declined it.
  final String? said;

  /// What it changes was read.
  final bool read;
  final bool acceptable;
  final bool replaceable;
  final DraftHoldNote? hold;
  final DraftUndoNote undo;

  /// Accept, Decline or Undo runs.
  final bool busy;

  @override
  List<Object?> get props => [
    row,
    why,
    project,
    flow,
    site,
    said,
    read,
    acceptable,
    replaceable,
    hold,
    undo,
    busy,
  ];
}

/// The head of the draft on screen. Studio's words (who, when, what it is
/// about) stand outside the author's box; the author's title and reason
/// stand in it, under a line that says whose they are. Composed by
/// `DraftsPage`.
class DraftHead extends StatelessWidget {
  const DraftHead({
    required this.vm,
    required this.now,
    required this.onAccept,
    required this.onReplace,
    required this.onDecline,
    required this.onUndo,
    super.key,
  });

  final DraftHeadVm vm;
  final DateTime now;
  final VoidCallback onAccept;
  final VoidCallback onReplace;
  final VoidCallback onDecline;
  final VoidCallback onUndo;

  @override
  Widget build(BuildContext context) {
    final s = S.current;
    final c = context.colors;
    final flow = vm.flow;
    final waiting = vm.row.state == .waiting;
    return Column(
      crossAxisAlignment: .stretch,
      spacing: 12,
      children: [
        Wrap(
          spacing: AppSpacing.md,
          runSpacing: AppSpacing.sm,
          alignment: .spaceBetween,
          crossAxisAlignment: .center,
          children: [
            Column(
              crossAxisAlignment: .start,
              spacing: AppSpacing.xs,
              children: [
                Text(
                  flow == null
                      ? s.draftOfProject(vm.project ?? '')
                      : s.draftOfFlow(flow, vm.site),
                  style: Theme.of(context).textTheme.titleMedium,
                ),
                Text(
                  '${vm.row.from} · ${Formats.ago(vm.row.when, now: now)}',
                  style: boardText(size: FontSizes.md, color: c.text3),
                ),
              ],
            ),
            if (waiting || vm.undo == .possible)
              Row(mainAxisSize: .min, spacing: 10, children: _buttons()),
          ],
        ),
        Container(
          padding: Insets.card,
          decoration: BoxDecoration(
            color: c.ground2,
            borderRadius: Radii.control,
            border: Border.all(color: c.line2),
          ),
          child: Column(
            crossAxisAlignment: .start,
            spacing: AppSpacing.xs,
            children: [
              Text(
                s.draftAuthorSays,
                style: Theme.of(context).textTheme.labelMedium,
              ),
              Text(
                '“${vm.row.title}”',
                style: boardText(weight: .w600, color: c.text1),
              ),
              if (vm.why case final why?)
                Text(
                  '“$why”',
                  style: boardText(
                    size: FontSizes.md,
                    height: LineHeights.body,
                    color: c.text2,
                  ),
                ),
            ],
          ),
        ),
        if (!vm.read) _note(s.draftReading, Tone.neutral),
        if (vm.hold case final hold?) _note(hold.text, Tone.warn),
        if (vm.undo.why case final why?) _note(why, Tone.neutral),
        if (vm.said case final said? when said.isNotEmpty)
          _note(s.draftSaid(said), Tone.neutral),
        if (waiting && vm.read)
          Text(
            flow == null ? s.draftNotPublished : s.draftFlowNote,
            style: boardText(size: FontSizes.md, color: c.text3),
          ),
      ],
    );
  }

  Widget _note(String text, Tone tone) => Notice(
    vm: NoticeVm(message: text, tone: tone),
  );

  List<Widget> _buttons() {
    final s = S.current;
    if (vm.undo == .possible) {
      return [
        Button.secondary(
          label: s.draftUndo,
          onPressed: vm.busy ? null : onUndo,
        ),
      ];
    }
    return [
      Button.quiet(
        label: s.draftDecline,
        onPressed: vm.busy ? null : onDecline,
      ),
      if (vm.replaceable)
        Button.danger(
          label: s.draftReplace,
          onPressed: vm.busy ? null : onReplace,
        )
      else
        Button.primary(
          label: s.draftAccept,
          onPressed: vm.acceptable && !vm.busy ? onAccept : null,
        ),
    ];
  }
}
