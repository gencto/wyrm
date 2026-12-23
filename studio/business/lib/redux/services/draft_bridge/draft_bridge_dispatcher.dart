import 'package:async_redux/async_redux.dart';
import 'package:models/view_key_state.dart';

import '../../app_state.dart';
import '../../drafts/actions/set_draft_data_action.dart';
import '../../drafts/actions/set_draft_param_action.dart';
import '../view_bridge/view_bridge.dart';

/// What the page of a draft on screen reads (`AppDependencies.draftBridge`,
/// a second `ViewBridgeService`), as dispatches on the `drafts` slice.
class DraftBridgeDispatcher implements ViewBridgeServiceListener {
  DraftBridgeDispatcher({required this._store});

  final Store<AppState> _store;

  @override
  void onData(Map<String, Object?> changed) =>
      _store.dispatchSync(SetDraftDataAction(changed));

  /// The checks asked the broker about the keys when the draft came.
  @override
  void onKeys(Map<String, ViewKeyState> states) {}

  @override
  void onChildren(String key, List<String> names) =>
      _store.dispatchSync(SetDraftParamAction(key, names));
}
