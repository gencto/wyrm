import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/charts/site_map.dart';
import 'package:ui/containers/catalog_words.dart';
import 'package:ui/pages/links_data.dart';
import 'package:ui/pages/sites_page.dart';

import 'frames/harness.dart';

/// An output of Sites (ADR 0056): an `out` link says when it last sent and
/// what waits; a two-way one (a file store, a chat) says neither, on its
/// card and in its inspector.
void main() {
  setUpAll(() => S.load(const Locale('en')));

  Widget page(SiteOutputData output) => frame(
    SitesPage(
      vm: SitesVm(
        site: 'plant',
        outputs: true,
        nodes: [
          SiteNodeData(
            ref: const SiteRef(SiteNodeKind.output, 'files'),
            name: 'files',
            parent: const SiteRef(SiteNodeKind.self, 'plant'),
            output: output,
          ),
          const SiteNodeData(
            ref: SiteRef(SiteNodeKind.self, 'plant'),
            name: 'plant',
          ),
        ],
        detail: OutputSiteVm(
          'files',
          'wy/plant/downstream/files',
          output: output,
        ),
      ),
      onNode: (_) {},
      onConnect: () {},
      onToken: () {},
      onGo: (_) {},
      onDeauthorize: () {},
      onApprove: (_) => null,
      onReject: () {},
      onOutput: (_) {},
    ),
  );

  Future<void> show(WidgetTester t, SiteOutputData output) async {
    t.view.physicalSize = const Size(1364, 940);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(page(output));
    await t.pump();
  }

  testWidgets('a two-way output says nothing of sends', (t) async {
    await show(
      t,
      const SiteOutputData(
        title: 'S3',
        link: 'files',
        category: CatalogCategoryKnownVm(LinkCategoryTag.fileStores),
        linkState: LinkStateWord.connected,
        reportsSends: false,
      ),
    );
    expect(find.textContaining(S.current.outputNothingSent), findsNothing);
    expect(find.text(S.current.factLastSent), findsNothing);
    expect(find.text('File stores · Connected'), findsOneWidget);
  });

  testWidgets('an out link says it has sent nothing yet, and what waits', (
    t,
  ) async {
    await show(
      t,
      const SiteOutputData(
        title: 'PostgreSQL',
        link: 'files',
        linkState: LinkStateWord.connected,
        backlog: 7,
      ),
    );
    expect(
      find.text(
        '${S.current.outputNothingSent} · ${S.current.outputWaiting(7)}',
      ),
      findsOneWidget,
    );
    expect(find.text(S.current.factLastSent), findsOneWidget);
  });
}
