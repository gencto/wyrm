import 'package:models/draft.dart';

import '../../../wyrm/drafts/apply_draft.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import 'draft_reads.dart';

/// Reads what [draft], a view's, would make of its project as that is now;
/// nothing is kept. [outcome] is there once the dispatch ended.
class ReadDraftOutcomeAction extends Action with ReadsDraftBase {
  ReadDraftOutcomeAction(this.draft) : super(quiet: true);

  final Draft draft;

  /// Null: it was not read.
  DraftResult? get outcome => _outcome;
  DraftResult? _outcome;

  /// The project it was applied to; null: there is none.
  DraftProject? now;

  @override
  Future<AppState?> reduce() async {
    final base = now = await projectNow(draft.project ?? '');
    _outcome = applyDraft(draft, base);
    return null;
  }
}
