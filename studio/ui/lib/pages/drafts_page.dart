import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../buttons/button.dart';
import '../drafts/draft_change_view.dart';
import '../drafts/draft_effects.dart';
import '../drafts/draft_head.dart';
import '../drafts/draft_list.dart';
import '../shell/window_bar.dart';
import '../theme/extensions/colors.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';

/// The draft on screen, whole.
final class DraftOpenVm extends Equatable {
  const DraftOpenVm({
    required this.head,
    required this.changes,
    required this.picked,
    required this.side,
    required this.picture,
    required this.effects,
  });

  final DraftHeadVm head;
  final List<DraftChangeVm> changes;

  /// The change on screen, by its place.
  final int picked;
  final DraftSideTab side;
  final DraftPictureVm picture;
  final DraftEffectsVm effects;

  @override
  List<Object?> get props => [head, changes, picked, side, picture, effects];
}

/// What the inbox draws: the drafts, the one on screen, and the time "ago"
/// is counted from.
final class DraftsVm extends Equatable {
  const DraftsVm({
    required this.rows,
    required this.now,
    this.waiting = 0,
    this.open,
  });

  final List<DraftRowVm> rows;
  final DateTime now;
  final int waiting;
  final DraftOpenVm? open;

  @override
  List<Object?> get props => [rows, now, waiting, open];
}

/// The inbox of what assistants propose (ADR 0058, amendment 2): the
/// drafts, and the one picked with its picture, its access and its
/// difference. Nothing changes before *Accept*.
class DraftsPage extends StatelessWidget {
  const DraftsPage({
    required this.vm,
    required this.onBack,
    required this.onRow,
    required this.onChange,
    required this.onSide,
    required this.onAccept,
    required this.onReplace,
    required this.onDecline,
    required this.onUndo,
    this.window = const WindowBarVm(),
    super.key,
  });

  final DraftsVm vm;
  final WindowBarVm window;
  final VoidCallback onBack;
  final ValueChanged<String> onRow;
  final ValueChanged<int> onChange;
  final ValueChanged<DraftSideTab> onSide;

  // Each of the draft on screen, by its id.
  final ValueChanged<String> onAccept;
  final ValueChanged<String> onReplace;
  final ValueChanged<String> onDecline;
  final ValueChanged<String> onUndo;

  @override
  Widget build(BuildContext context) => Scaffold(
    backgroundColor: context.colors.ground0,
    body: Column(
      crossAxisAlignment: .stretch,
      children: [
        _bar(context),
        Expanded(
          child: LayoutBuilder(
            builder: (context, box) =>
                box.maxWidth < AppSizes.draftsWide ? _narrow() : _wide(context),
          ),
        ),
      ],
    ),
  );

  Widget _bar(BuildContext context) {
    final c = context.colors;
    final s = S.current;
    return Container(
      height: AppSizes.flowTopBar,
      decoration: BoxDecoration(
        color: c.ground1,
        border: Border(bottom: BorderSide(color: c.line1)),
      ),
      child: WindowBar(
        vm: window,
        padding: AppSpacing.md,
        child: Row(
          spacing: 12,
          children: [
            SizedBox(
              height: AppSizes.smallButton,
              child: Button.quiet(
                label: s.viewsTitle,
                onPressed: onBack,
                size: .small,
              ),
            ),
            Text(s.inboxTitle, style: Theme.of(context).textTheme.titleMedium),
            Expanded(
              child: Text(
                vm.waiting == 0 ? s.draftsNone : s.draftsWaiting(vm.waiting),
                maxLines: 1,
                overflow: .ellipsis,
                style: boardText(size: FontSizes.md, color: c.text3),
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _list() => DraftList(
    rows: vm.rows,
    now: vm.now,
    picked: vm.open?.head.row.id,
    onRow: onRow,
  );

  Widget _head(DraftOpenVm open) {
    final id = open.head.row.id;
    return DraftHead(
      vm: open.head,
      now: vm.now,
      onAccept: () => onAccept(id),
      onReplace: () => onReplace(id),
      onDecline: () => onDecline(id),
      onUndo: () => onUndo(id),
    );
  }

  Widget _change(DraftOpenVm open) => DraftChangeView(
    changes: open.changes,
    picked: open.picked,
    side: open.side,
    picture: open.picture,
    onChange: onChange,
    onSide: onSide,
  );

  /// A window of a computer: the list, the picture, the access.
  Widget _wide(BuildContext context) {
    final c = context.colors;
    final open = vm.open;
    return Row(
      crossAxisAlignment: .stretch,
      children: [
        Container(
          width: AppSizes.draftsList,
          decoration: BoxDecoration(
            color: c.ground1,
            border: Border(right: BorderSide(color: c.line1)),
          ),
          child: ListView(padding: Insets.md, children: [_list()]),
        ),
        Expanded(
          child: open == null
              ? Center(
                  child: Padding(
                    padding: Insets.lg,
                    child: Text(
                      S.current.draftsPickNote,
                      textAlign: .center,
                      style: boardText(size: FontSizes.md, color: c.text3),
                    ),
                  ),
                )
              : Padding(
                  padding: Insets.lg,
                  child: Column(
                    crossAxisAlignment: .stretch,
                    children: [
                      _head(open),
                      Gaps.md,
                      Expanded(child: _change(open)),
                    ],
                  ),
                ),
        ),
        if (open != null)
          Container(
            width: AppSizes.viewEditorSide,
            decoration: BoxDecoration(
              color: c.ground1,
              border: Border(left: BorderSide(color: c.line1)),
            ),
            child: ListView(
              key: ValueKey(open.head.row.id),
              padding: Insets.md,
              children: [DraftEffects(vm: open.effects)],
            ),
          ),
      ],
    );
  }

  /// A narrow window: one column, the access before the picture.
  Widget _narrow() => ListView(
    padding: Insets.md,
    children: [
      _list(),
      if (vm.open case final open?) ...[
        Gaps.lg,
        _head(open),
        Gaps.md,
        DraftEffects(vm: open.effects),
        Gaps.md,
        SizedBox(height: AppSizes.draftPicture, child: _change(open)),
      ],
    ],
  );
}
