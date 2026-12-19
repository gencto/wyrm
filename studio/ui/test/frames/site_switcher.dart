import 'package:material_ui/material_ui.dart';
import 'package:ui/shell/top_bar.dart';

/// A site name of 40 characters: the longest the switcher is drawn with.
const longSite = 'north-wing-floor-2-substation-broker-000a';

/// The sites of the switcher's scenes: one above, the one logged into,
/// sites below it that answer and that do not, one behind a site that is
/// away, and names that do not fit.
const switcherSites = [
  SiteItemVm(site: 'central', detail: 'upstream'),
  SiteItemVm(site: 'operion', detail: 'this broker'),
  SiteItemVm(site: 'edge-bpim2u-72f1b3', state: SiteMark.away),
  SiteItemVm(
    site: 'plant',
    detail: 'via edge-bpim2u-72f1b3',
    state: SiteMark.away,
  ),
  SiteItemVm(site: 'pi'),
  SiteItemVm(site: longSite, detail: 'via pi'),
  SiteItemVm(site: 'cell-7', detail: 'via $longSite', state: SiteMark.away),
];

/// The top bar on [site] of [switcherSites], in a window [width] wide.
Widget switcherBar({
  required String site,
  required double width,
  bool connected = true,
}) {
  final at = switcherSites.firstWhere((s) => s.site == site);
  return Align(
    alignment: .topCenter,
    child: TopBar(
      vm: TopBarVm(
        site: site,
        siteDetail: at.detail,
        sites: [
          for (final s in switcherSites)
            SiteItemVm(
              site: s.site,
              detail: s.detail,
              state: s.state,
              current: s.site == site,
            ),
        ],
        connected: connected,
        siteAway: at.away,
        changes: 2,
        user: 'olena',
        role: 'operator',
      ),
      compact: width < 800,
      onSite: (_) {},
      onSearch: () {},
      onReview: () {},
      onLogOut: () {},
    ),
  );
}
