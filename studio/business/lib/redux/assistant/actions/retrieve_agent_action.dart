import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/agent_config.dart';
import 'package:models/ask_field.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../../../wyrm/decode/agent_config.dart';
import '../../../wyrm/decode/decoded.dart';
import '../../../wyrm/failures.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// Finds the agent link of the site on screen (a link of driver `agent`),
/// reads what it may do (its root `cfg`, decoded by [agentConfigOf]) and
/// follows its tasks' states.
class RetrieveAgentAction extends Action with WaitingAction {
  @override
  Future<AppState?> reduce() async {
    final root = site.root;
    if (root == null) {
      return null;
    }
    final id = links.table.values
        .where((l) => l.driver == 'agent')
        .map((l) => l.id)
        .firstOrNull;
    if (id == null) {
      deps.agentTasks.follow(null);
      return state.copyWith.assistant(
        agent: null,
        config: null,
        configInvalid: false,
        secrets: null,
        asks: const ISetConst({}),
      );
    }
    final key = '$root/downstream/$id';
    final NodeMeta? meta;
    try {
      meta = await _meta(key);
    } on WyrmException {
      // a broker lost keeps the agent held (offline.md §4)
      return null;
    }
    final read = switch (meta) {
      final NodeMeta m => agentConfigOf(m.cfg ?? const {}),
      null => null,
    };
    deps.agentTasks.follow(key);
    return state.copyWith.assistant(
      agent: key,
      // a cfg Studio cannot read is logged with its field, and said: who
      // approves is then not known (never taken as `write`)
      config: read?.orWarn(key),
      configInvalid: read is Invalid<AgentConfig>,
      // the names were of the agent read before (maybe another site's):
      // not known until they are read for this one
      secrets: key == assistant.agent ? assistant.secrets : null,
      asks: {
        for (final f in AskField.values)
          if (meta?.actions?['ask']?.params.containsKey(f.wire) ?? false) f,
      }.lock,
    );
  }

  /// The agent's meta; null when it cannot be read (it needs list rights).
  Future<NodeMeta?> _meta(String key) async {
    try {
      return await deps.wyrm.meta(key);
    } on WyrmException catch (e) {
      if (lostReach(e)) {
        rethrow;
      }
      return null;
    }
  }
}
