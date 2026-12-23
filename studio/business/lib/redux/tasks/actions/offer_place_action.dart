import 'package:fast_immutable_collections/fast_immutable_collections.dart';

import '../../../wyrm/mcp/studio_host.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// The assistant proposes to show [place] (`studio_open`): a button *Open …*
/// in the conversation of task [id]. It goes nowhere until it is pressed.
class OfferPlaceAction extends Action {
  OfferPlaceAction(this.id, this.place);

  final String id;
  final StudioPlace place;

  @override
  AppState? reduce() {
    final had = tasks.offers[id] ?? const IListConst<StudioPlace>([]);
    return had.contains(place)
        ? null
        : state.copyWith.tasks(offers: tasks.offers.add(id, had.add(place)));
  }
}
