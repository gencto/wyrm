import '../../../wyrm/artifacts/artifact_rules.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import 'syncs_draft.dart';

/// The children [names] of [node], which a parameter of the page on screen
/// stands for: the page is shown for the first of them.
class SetDraftParamAction extends Action with SyncsDraft {
  SetDraftParamAction(this.node, this.names);

  final String node;
  final List<String> names;

  @override
  AppState? reduce() {
    if (state.drafts.selected == null || state.drafts.params[node] != null) {
      return null;
    }
    final first = ([...names]..sort()).where(isPlainSegment).firstOrNull;
    return followed(
      first == null
          ? null
          : state.copyWith.drafts(
              params: state.drafts.params.add(node, '$node/$first'),
            ),
    );
  }
}
