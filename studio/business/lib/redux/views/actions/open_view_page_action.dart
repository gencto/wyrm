import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/view_place.dart';
import 'package:models/view_result.dart';

import '../../../wyrm/views/view_now.dart';
import '../../../wyrm/views/view_shell.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import 'sync_view_action.dart';

/// `wyrm.open {page, params}` and a tap in the menu: opens [page] of the
/// project with [params]: full keys, each under the node the page declares
/// for it, else nothing opens. From the menu ([root]) the back
/// stack starts again; from a page it grows by one.
class OpenViewPageAction extends Action with SyncsView {
  OpenViewPageAction(this.page, {this.params = const {}, this.root = false});

  /// A tap on the menu item that opens [link] ([viewPageLink]).
  factory OpenViewPageAction.menu(String link) {
    final place = viewPlaceOfLink(link);
    return OpenViewPageAction(
      place.page,
      params: place.params.unlock,
      root: true,
    );
  }

  final String page;
  final Map<String, String> params;
  final bool root;

  @override
  AppState? reduce() {
    final project = viewNow(state.views).project;
    final def = project?.page(page);
    if (project == null || def == null) {
      return state.copyWith.views(result: ViewResult.noPage(page: page));
    }
    if (def.safeParams(params).length != params.length) {
      return state.copyWith.views(result: ViewResult.badParam(page: page));
    }
    final place = ViewPlace(page: page, params: params.lock);
    final home = ViewPlace(page: project.home);
    final stack = root
        ? (place == home ? <ViewPlace>[home] : [home, place])
        : [
            ...views.stack.isEmpty ? [home] : views.stack,
            place,
          ];
    if (stack.lock == views.stack) {
      return null;
    }
    return synced(
      state.copyWith.views(stack: stack.lock, result: null),
      reset: true,
    );
  }
}
