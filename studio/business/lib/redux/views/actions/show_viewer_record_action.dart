import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/viewer_record.dart';

import '../../app_state.dart';
import '../../common/action.dart';

/// What this Studio is to the gateway in use (ADR 0078): whether that
/// gateway registers viewer servers, the record of this one, the names a
/// registration would propose.
class ShowViewerRecordAction extends Action {
  ShowViewerRecordAction({
    required this.offered,
    required this.proposed,
    this.record,
  });

  final bool offered;
  final IList<String> proposed;
  final ViewerRecord? record;

  @override
  AppState? reduce() {
    final was = state.views.share;
    final now = was.copyWith(
      offered: offered,
      proposed: proposed,
      record: record,
    );
    return now == was ? null : state.copyWith.views(share: now);
  }
}
