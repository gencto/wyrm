import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/draft_change.dart';
import 'package:models/flow_draft.dart';

import '../../../wyrm/calls.dart';
import '../../../wyrm/decode/decoded.dart';
import '../../../wyrm/decode/draft_texts.dart';
import '../../../wyrm/decode/flow_def.dart';
import '../../../wyrm/decode/flow_proposal.dart';
import '../../../wyrm/drafts/draft_base.dart';
import '../../../wyrm/mappers/flow_blocks.dart';
import '../../../wyrm/mappers/flow_layout.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import '../../flows/actions/retrieve_block_types_action.dart';
import '../models/flow_editor_state.dart';

/// The flow [change] of an accepted draft (ADR 0058, amendment 2) in the
/// flow editor, as a change nobody deployed: the next open of its route
/// keeps it, Undo gives back the flow as it is on the broker, and the person
/// presses Deploy. [version] is the flow's version the person was shown.
///
/// It does not open ([opened] is false) while the editor holds another
/// change nobody deployed, or when the flow has another version by now.
class OpenFlowDraftAction extends Action {
  OpenFlowDraftAction(this.change, {required this.version});

  final FlowDraftChange change;
  final int version;

  /// The editor holds the draft.
  bool get opened => _opened;
  var _opened = false;

  /// The flow is not on the broker: it opens on the route of a new flow.
  bool get isNew => _isNew;
  var _isNew = false;

  /// The draft on screen is one of this flow.
  bool get _onScreen {
    final d = state.drafts;
    final shown = d.inbox.where((x) => x.id == d.selected).firstOrNull;
    return switch (shown?.draft.changes.firstOrNull) {
      FlowDraftChange(:final id) => id == change.id,
      _ => false,
    };
  }

  @override
  Future<AppState?> reduce() async {
    final root = site.root;
    if (root == null || flowEditor.dirty) {
      return null;
    }
    final api = deps.wyrm;
    final id = change.id;
    final cached = flows.blockTypes;
    final types = cached.isNotEmpty ? cached : await readBlockTypes(api, root);
    final history = await askOne(api, '$root/dataflows/$id', 'history');
    // Another site, or an edit of the person, came in between.
    if (site.root != root || flowEditor.dirty) {
      return null;
    }
    final def = newestDefOf(history);
    final base = DraftBaseFlow(version: flowVersionOf(def), def: def);
    if (base.version != version) {
      // The draft on screen learns of it, when it is still one of this
      // flow: another draft picked meanwhile keeps what it changes.
      return _onScreen ? state.copyWith.drafts(base: base) : null;
    }
    FlowDraft placed(FlowRead read) => placeFlow(read.draft, {
      for (final t in typesWithBlocks(types, read.draft)) t.type: t,
    }, placed: read.placed.unlock).copyWith(version: version);
    final proposal = flowProposalOf(change, base);
    if (proposal is! Valid<DraftFlowDef>) {
      return null; // refused when it came in
    }
    final deployed = switch (newestFlowOf(id, history)) {
      Valid(value: final read?) => placed(read),
      _ => null,
    };
    _opened = true;
    _isNew = def == null;
    final held = flowEditor;
    return state.copyWith(
      flows: state.flows.copyWith(blockTypes: types),
      flowEditor: FlowEditorState(
        flowId: id,
        draft: placed(proposal.value.read),
        dirty: true,
        deployed: deployed,
        version: version,
        types: types,
        palette: held.palette,
        undo: deployed == null ? const IListConst([]) : [deployed].lock,
        clipboard: held.clipboard,
        library: held.library,
        libraryOff: held.libraryOff,
        proposed: proposal.value.read.draft,
      ),
    );
  }
}
