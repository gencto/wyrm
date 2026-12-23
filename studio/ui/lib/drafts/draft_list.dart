import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../indicators/status_pill.dart';
import '../models/tone.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';

/// Where a draft stands, as its pill says it.
enum DraftStateTag {
  waiting(Tone.ember),
  accepted(Tone.good),
  declined(Tone.neutral);

  const DraftStateTag(this.tone);

  final Tone tone;

  /// `1 draft waits` is the header's; a row that waits has no pill.
  StatusPillVm? get pill => switch (this) {
    waiting => null,
    accepted => StatusPillVm(label: S.current.draftAccepted, tone: tone),
    declined => StatusPillVm(label: S.current.draftDeclined, tone: tone),
  };
}

/// One draft of the inbox.
final class DraftRowVm extends Equatable {
  const DraftRowVm({
    required this.id,
    required this.title,
    required this.when,
    required this.state,
    this.client,
  });

  final String id;

  /// The author's title: words of somebody else, shown in quotes.
  final String title;
  final DateTime when;
  final DraftStateTag state;

  /// The client of Studio's MCP server that sent it; null: the chat did.
  final String? client;

  /// Who proposed it, in Studio's words.
  String get from => switch (client) {
    final name? => S.current.draftFromClient(name),
    null => S.current.draftFromChat,
  };

  @override
  List<Object?> get props => [id, title, when, state, client];
}

/// The drafts of the inbox, the newest first: who proposed each and when,
/// in Studio's words, and the author's title in quotes. Composed by
/// `DraftsPage`.
class DraftList extends StatelessWidget {
  const DraftList({
    required this.rows,
    required this.now,
    required this.onRow,
    this.picked,
    super.key,
  });

  final List<DraftRowVm> rows;
  final DateTime now;
  final String? picked;

  /// A draft picked, by its id.
  final ValueChanged<String> onRow;

  @override
  Widget build(BuildContext context) {
    if (rows.isEmpty) {
      return Padding(
        padding: Insets.emptyNote,
        child: Text(
          S.current.draftsNone,
          style: boardText(size: FontSizes.md, color: context.colors.text3),
        ),
      );
    }
    return Column(
      crossAxisAlignment: .stretch,
      spacing: AppSpacing.sm,
      children: [
        for (final row in rows)
          _DraftRow(
            key: ValueKey(row.id),
            row: row,
            now: now,
            picked: row.id == picked,
            onTap: () => onRow(row.id),
          ),
      ],
    );
  }
}

class _DraftRow extends StatelessWidget {
  const _DraftRow({
    required this.row,
    required this.now,
    required this.picked,
    required this.onTap,
    super.key,
  });

  final DraftRowVm row;
  final DateTime now;
  final bool picked;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final pill = row.state.pill;
    return Material(
      color: picked ? c.emberTint : c.ground2,
      shape: RoundedRectangleBorder(
        borderRadius: Radii.card,
        side: BorderSide(color: picked ? c.emberLine : c.line1),
      ),
      clipBehavior: .antiAlias,
      child: InkWell(
        onTap: onTap,
        child: Padding(
          padding: Insets.card,
          child: Column(
            crossAxisAlignment: .start,
            spacing: AppSpacing.xs,
            children: [
              Text(
                '“${row.title}”',
                maxLines: 2,
                overflow: .ellipsis,
                style: boardText(
                  weight: .w600,
                  color: row.state == .waiting ? c.text1 : c.text3,
                ),
              ),
              Text(
                '${row.from} · ${Formats.ago(row.when, now: now)}',
                maxLines: 1,
                overflow: .ellipsis,
                style: boardText(size: FontSizes.sm, color: c.text3),
              ),
              if (pill != null) StatusPill(vm: pill, dense: true),
            ],
          ),
        ),
      ),
    );
  }
}
