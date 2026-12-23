import 'package:fast_immutable_collections/fast_immutable_collections.dart';

import '../../app_state.dart';
import '../../common/action.dart';

/// The person does not open the project in the browser after all: what
/// would not have run there is forgotten.
class DropUnservedActionsAction extends Action {
  @override
  AppState? reduce() => state.views.unservedActions.isEmpty
      ? null
      : state.copyWith.views(unservedActions: const IListConst([]));
}
