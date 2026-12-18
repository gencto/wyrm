import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/indicators/quality_mark.dart';
import 'package:ui/models/tone.dart';
import 'package:ui/shell/top_bar.dart';
import 'package:ui/theme/extensions/colors.dart';

import 'frames/harness.dart';

/// The site switcher says when the broker of a site does not answer
/// (owner report 2026-12-18): the mark of the site on screen was the
/// gateway's connection alone, so a broker that was away stayed green.
void main() {
  Widget bar({required bool connected, required bool siteAway}) => frame(
    TopBar(
      vm: TopBarVm(
        site: 'plant',
        siteDetail: 'via edge',
        sites: const [
          SiteItemVm(site: 'edge', detail: 'this broker'),
          SiteItemVm(
            site: 'plant',
            detail: 'via edge',
            current: true,
            away: true,
          ),
        ],
        connected: connected,
        siteAway: siteAway,
        changes: 0,
        user: 'olena',
        role: 'operator',
      ),
      onSite: (_) {},
      onSearch: () {},
      onReview: () {},
      onLogOut: () {},
    ),
  );

  StateMark first(WidgetTester t) =>
      t.widget<StateMark>(find.byType(StateMark).first);

  testWidgets('a site whose broker answers has the good dot', (t) async {
    await t.pumpWidget(bar(connected: true, siteAway: false));
    final c = t.element(find.byType(TopBar)).colors;
    expect(first(t).mark, Mark.dot);
    expect(first(t).color, c.good);
  });

  testWidgets('a site whose broker is away has the bad ring', (t) async {
    await t.pumpWidget(bar(connected: true, siteAway: true));
    final c = t.element(find.byType(TopBar)).colors;
    expect(first(t).mark, Mark.ring);
    expect(first(t).color, c.bad);
  });

  testWidgets('a lost gateway is told first: nothing is known of the site', (
    t,
  ) async {
    await t.pumpWidget(bar(connected: false, siteAway: true));
    final c = t.element(find.byType(TopBar)).colors;
    expect(first(t).mark, Mark.ring);
    expect(first(t).color, c.warn);
  });

  testWidgets('the list marks each site', (t) async {
    await t.pumpWidget(bar(connected: true, siteAway: true));
    await t.tap(find.text('plant'));
    await t.pumpAndSettle();
    final c = t.element(find.byType(TopBar)).colors;
    final marks = t.widgetList<StateMark>(find.byType(StateMark)).toList();
    // the bar's own, then one a row
    expect([for (final m in marks.skip(1)) m.color], [c.good, c.bad]);
  });
}
