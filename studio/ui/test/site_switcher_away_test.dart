import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/indicators/quality_mark.dart';
import 'package:ui/models/tone.dart';
import 'package:ui/shell/top_bar.dart';
import 'package:ui/theme/extensions/colors.dart';

import 'frames/harness.dart';
import 'frames/site_switcher.dart';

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
            state: SiteMark.away,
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

  // Site names and routes are user text: no width of the window and no
  // name may overflow the bar or a row of the list (owner review
  // 2026-12-19). A RenderFlex overflow fails these.
  for (final width in [1440.0, 1180.0, 900.0, 820.0, 760.0, 520.0]) {
    for (final site in switcherSites) {
      testWidgets('the bar on ${site.site} at $width', (t) async {
        t.view.physicalSize = Size(width, 600);
        t.view.devicePixelRatio = 1;
        addTearDown(t.view.reset);
        await t.pumpWidget(frame(switcherBar(site: site.site, width: width)));
        expect(t.takeException(), isNull);
        expect(
          t.getSize(find.byType(PopupMenuButton<String>)).width,
          lessThanOrEqualTo(320),
        );
        await t.tap(find.byType(PopupMenuButton<String>));
        await t.pumpAndSettle();
        expect(t.takeException(), isNull);
      });
    }
  }

  Finder inBar(Finder f) =>
      find.descendant(of: find.byType(PopupMenuButton<String>), matching: f);

  testWidgets('the state word is whole beside a name that is cut', (t) async {
    t.view.physicalSize = const Size(1180, 600);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(frame(switcherBar(site: 'cell-7', width: 1180)));
    // in the bar: the route is cut, the word is not
    final word = t.renderObject<RenderParagraph>(inBar(find.text('offline')));
    expect(word.didExceedMaxLines, isFalse);
    final route = t.renderObject<RenderParagraph>(
      inBar(find.text('via $longSite')),
    );
    expect(route.didExceedMaxLines, isTrue);
    expect(
      t
          .widget<PopupMenuButton<String>>(find.byType(PopupMenuButton<String>))
          .tooltip,
      'cell-7 · via $longSite · offline',
    );
    // in the list: every word whole, the long rows with a tooltip
    await t.tap(find.byType(PopupMenuButton<String>));
    await t.pumpAndSettle();
    for (final e in find.text('offline').evaluate()) {
      expect((e.renderObject! as RenderParagraph).didExceedMaxLines, isFalse);
    }
    expect(find.byTooltip('$longSite · via pi'), findsOneWidget);
    // the bar's own and the row's
    expect(
      find.byTooltip('cell-7 · via $longSite · offline'),
      findsNWidgets(2),
    );
    expect(
      find.byTooltip('plant · via edge-bpim2u-72f1b3 · offline'),
      findsNothing,
    );
  });

  testWidgets('a site that fits has no tooltip', (t) async {
    t.view.physicalSize = const Size(1180, 600);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(frame(switcherBar(site: 'plant', width: 1180)));
    expect(
      t
          .widget<PopupMenuButton<String>>(find.byType(PopupMenuButton<String>))
          .tooltip,
      isEmpty,
    );
  });

  testWidgets('a compact bar leaves the route to the tooltip', (t) async {
    t.view.physicalSize = const Size(640, 600);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(frame(switcherBar(site: 'plant', width: 640)));
    expect(inBar(find.text('via edge-bpim2u-72f1b3')), findsNothing);
    expect(inBar(find.text('offline')), findsOneWidget);
    expect(
      t
          .widget<PopupMenuButton<String>>(find.byType(PopupMenuButton<String>))
          .tooltip,
      'plant · via edge-bpim2u-72f1b3 · offline',
    );
  });

  testWidgets('a lost gateway has no word of the site', (t) async {
    await t.pumpWidget(
      frame(switcherBar(site: 'plant', width: 1180, connected: false)),
    );
    expect(inBar(find.text('offline')), findsNothing);
  });
}
