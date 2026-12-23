import 'package:async_redux/async_redux.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/view_share_fault.dart';
import 'package:models/viewer_record.dart';

import '../../app_state.dart';
import '../../views/actions/show_view_share_action.dart';
import '../../views/actions/show_viewer_record_action.dart';
import 'viewer_share.dart';

/// Each change of the server's state goes to the views state.
class ViewerShareDispatcher implements ViewerShareServiceListener {
  ViewerShareDispatcher({required this._store});

  final Store<AppState> _store;

  /// A service's listener does not wait (studio-rules §1).
  @override
  void onShare({
    int? port,
    ViewShareFault? fault,
    String? host,
    String? fingerprint,
    bool certified = false,
  }) => _store.dispatch(
    ShowViewShareAction(
      port: port,
      fault: fault,
      host: host,
      fingerprint: fingerprint,
      certified: certified,
    ),
  );

  @override
  void onRecord({
    required bool offered,
    required List<String> proposed,
    ViewerRecord? record,
  }) => _store.dispatch(
    ShowViewerRecordAction(
      offered: offered,
      proposed: proposed.lock,
      record: record,
    ),
  );
}
