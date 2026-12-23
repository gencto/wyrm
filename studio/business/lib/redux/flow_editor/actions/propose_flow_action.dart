import '../../../wyrm/mappers/flow_blocks.dart';
import '../../../wyrm/mappers/flow_layout.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import '../models/flow_editor_state.dart';

/// The flow that step [n] of task [task] proposes becomes the editor's
/// draft, not deployed: the editor opened next keeps it as it keeps the
/// draft of a flow that was closed (`LoadFlowAction`, which drops it when
/// the deployed version is no longer the one it was written on). Opened
/// again, the draft it became stays, with the person's changes. Nothing
/// happens while the editor keeps changes of another draft
/// (`openFlowHold`, which the card words).
class ProposeFlowAction extends Action {
  ProposeFlowAction(this.task, this.n);

  final String task;
  final int n;

  @override
  AppState? reduce() {
    final flow = tasks.table[task]?.plan
        .where((s) => s.n == n)
        .firstOrNull
        ?.flow;
    final draft = flow?.draft;
    if (flow == null || draft == null || openFlowHold(flow) != null) {
      return null;
    }
    final held = state.flowEditor;
    if (held.dirty && held.proposed == draft) {
      // no route: the next open keeps it, also as a new flow
      return state.copyWith.flowEditor(route: null);
    }
    final base = flow.base ?? 0;
    final types = {
      for (final t in typesWithBlocks(flows.blockTypes, draft)) t.type: t,
    };
    return state.copyWith(
      flowEditor: FlowEditorState(
        flowId: flow.id,
        draft: placeFlow(
          draft,
          types,
          placed: flow.placed.unlock,
        ).copyWith(version: base),
        dirty: true,
        proposed: draft,
        version: base,
        types: held.types,
        palette: held.palette,
        clipboard: held.clipboard,
        treeQuery: held.treeQuery,
        library: held.library,
        libraryOff: held.libraryOff,
      ),
    );
  }
}
