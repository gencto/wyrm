import 'package:models/link_group.dart';

import '../../app_state.dart';
import '../../common/action.dart';

/// The group of the official list on screen (the direction chips of Add a
/// link, ADR 0056); null: all of them. A category picked that the group
/// holds no item of is let go in the same state; the same group again
/// changes nothing.
class SetLinkGroupAction extends Action {
  SetLinkGroupAction(this.group);

  final LinkGroup? group;

  @override
  AppState? reduce() {
    if (group == linkInstall.group) {
      return null;
    }
    final category = linkInstall.category;
    final kept =
        category != null &&
        linkInstall.catalog.any(
          (c) => c.category == category && (group?.holds(c.direction) ?? true),
        );
    return state.copyWith.linkInstall(
      group: group,
      category: kept ? category : null,
    );
  }
}
