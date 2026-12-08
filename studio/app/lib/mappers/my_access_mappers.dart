import 'package:business/redux/selectors.dart';
import 'package:business/wyrm/rights.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:ui/access/my_access.dart';
import 'package:wyrm_client/wyrm_client.dart' show SiteSection;

import 'rights_mappers.dart';
import 'shell_mappers.dart';

/// "My access" from what `/api/me` told (ADR 0062): the roles, `max`, the
/// reach per section, the grants, and the workspaces not in the rail with
/// what each needs. Nothing here is read from the broker.
MyAccessVm myAccessVmOf(Selectors r) {
  final reach = r.site.effectiveReach;
  return MyAccessVm(
    user: r.site.userName,
    site: r.site.name ?? '',
    roles:
        r.site.role?.split(', ').where((x) => x.isNotEmpty).toIList() ??
        const IListConst([]),
    max: r.site.max?.access,
    reach: [
      for (final s in SiteSection.values)
        ReachRowVm(
          section: s.wire,
          any: reach.of(s).any.access,
          all: reach.of(s).all.access,
        ),
    ].lock,
    grants: [
      for (final g in r.site.grants)
        MyGrantVm(key: g.key, level: g.level.access),
    ].lock,
    hidden: [
      for (final w in r.site.hiddenWorkspaces)
        if (needOf(w) case SectionNeed(:final section, :final level))
          HiddenWorkspaceVm(
            tab: w.tab,
            section: section.wire,
            level: level.access,
          ),
    ].lock,
  );
}
