import '../../../wyrm/drafts/draft_checked.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import 'checks_draft.dart';
import 'draft_reads.dart';

/// Checks the draft [text] as `TakeDraftAction` does and keeps nothing:
/// its author asks before it proposes. [checked] is there once the dispatch
/// ended.
class CheckDraftAction extends Action with ReadsDraftBase, ChecksDraft {
  CheckDraftAction(this.text) : super(quiet: true);

  final String text;

  DraftChecked get checked => _checked;
  var _checked = DraftChecked.bad(
    'Studio could not check the draft now.',
  );

  @override
  Future<AppState?> reduce() async {
    _checked = await check(text);
    return null;
  }
}
