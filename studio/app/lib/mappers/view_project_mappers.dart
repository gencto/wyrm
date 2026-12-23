import 'package:business/redux/app_state.dart';
import 'package:models/view_project_entry.dart';
import 'package:models/view_project_status.dart';
import 'package:models/view_project_template.dart';
import 'package:models/view_projects_filter.dart';
import 'package:models/view_share.dart';
import 'package:models/view_share_fault.dart';
import 'package:models/workspace.dart';
import 'package:ui/overlays/new_view_dialog.dart';
import 'package:ui/pages/views_page.dart';
import 'package:ui/views/view_preview.dart';

import 'viewer_server_mappers.dart';

/// What Views draws: the projects by the filter and the one picked.
ViewsVm viewsVmOf(Selectors r) => ViewsVm(
  filter: r.views.projectsFilter.tab,
  projects: [
    for (final p in r.views.listedProjects)
      p.rowWith(link: p.served ? r.views.share.linkOf(p.id) : null),
  ],
  total: r.views.projects.length,
  picked: r.views.pickedProject?.id,
  now: r.clock.now,
  share: viewsShareOf(r.views.share),
  drafts: r.drafts.waitingAt[Workspace.views] ?? 0,
);

/// *Share views* as Views draws it.
ViewsShareVm viewsShareOf(ViewShare share) => ViewsShareVm(
  on: share.on,
  address: share.address,
  network: share.network,
  fingerprint: share.fingerprint,
  certified: share.certified,
  server: viewsServerOf(share),
  fault: switch (share.fault) {
    ViewShareFault.portBusy => .portBusy,
    ViewShareFault.noViewer => .noViewer,
    ViewShareFault.failed => .failed,
    null => null,
  },
  port: share.portSetting,
);

/// Studio's bar over the kept project on screen; null when none is.
ViewRunBarVm? viewRunBarOf(Selectors r) => switch (r.views.keptOnScreen) {
  null => null,
  final p => ViewRunBarVm(
    name: p.title,
    site: r.site.viewed ?? '',
    user: r.site.userName,
    status: p.row.status.label(p.published?.number),
  ),
};

/// A kept project as Views draws it.
extension ViewProjectRow on ViewProjectEntry {
  /// A viewer may be served it: published and not withdrawn.
  bool get served => published != null && !withdrawn;

  ViewProjectRowVm get row => rowWith();

  ViewProjectRowVm rowWith({String? link}) => ViewProjectRowVm(
    link: link,
    id: id,
    name: title,
    status: switch (status) {
      ViewProjectStatus.neverPublished => .neverPublished,
      ViewProjectStatus.published => .published,
      ViewProjectStatus.draftChanged => .draftChanged,
      ViewProjectStatus.withdrawn => .withdrawn,
    },
    version: published?.number,
    description: description,
    tags: tags.unlockView,
    pages: pages.unlockView,
    changed: changed ?? created,
    changedBy: changedBy,
    groups: groups.unlockView,
    legacyRoles: legacyRoles.unlockView,
    style: style,
    writes: writes,
    artifactsInBrowser: artifactsInBrowser,
    versions: [
      for (final v in versions.reversed)
        ViewVersionVm(number: v.number, who: v.who, when: v.published),
    ],
  );
}

extension ViewsFilterTabOf on ViewProjectsFilter {
  ViewsFilterTab get tab => switch (this) {
    ViewProjectsFilter.all => .all,
    ViewProjectsFilter.published => .published,
    ViewProjectsFilter.drafts => .drafts,
  };
}

extension ViewsFilterOfTab on ViewsFilterTab {
  ViewProjectsFilter get domain => switch (this) {
    ViewsFilterTab.all => .all,
    ViewsFilterTab.published => .published,
    ViewsFilterTab.drafts => .drafts,
  };
}

extension ViewTemplateOfChoice on ViewTemplateChoice {
  ViewProjectTemplate get domain => switch (this) {
    ViewTemplateChoice.empty => .empty,
    ViewTemplateChoice.demoPlant => .demoPlant,
  };
}
