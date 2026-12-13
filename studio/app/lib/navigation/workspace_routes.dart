import 'package:auto_route/auto_route.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:material_ui/material_ui.dart';
import 'package:models/workspace.dart';
import 'package:ui/shell/studio_frame.dart';

import '../mappers/shell_mappers.dart';

import 'app_router.dart';

/// The route of each workspace.
PageRouteInfo routeOf(Workspace w) => switch (w) {
  Workspace.explorer => const ExplorerRoute(),
  Workspace.links => const LinksRoute(),
  Workspace.flows => const FlowsRoute(),
  Workspace.views => const ViewsRoute(),
  Workspace.history => const HistoryRoute(),
  Workspace.access => const AccessRoute(),
  Workspace.sites => const SitesRoute(),
  Workspace.assistant => const AssistantRoute(),
  Workspace.system => const SystemRoute(),
};

/// Leaves a workspace that is no longer in the rail ([shown]: the rights
/// changed, ADR 0062) for Explorer, where every session may be.
void leaveHidden(BuildContext? context, IList<WorkspaceTab> shown) {
  if (context == null) {
    return;
  }
  final tabs = AutoTabsRouter.of(context);
  if (!shown.contains(Workspace.values[tabs.activeIndex].tab)) {
    tabs.setActiveIndex(Workspace.explorer.index);
  }
}

/// The workspaces' routes in rail order (docs/studio.md §7.1): made
/// from [Workspace], so a tab's index is its workspace's, as
/// `GoAction.workspace` reads it.
final List<PageRouteInfo> workspaceRoutes = [
  for (final w in Workspace.values) routeOf(w),
];
