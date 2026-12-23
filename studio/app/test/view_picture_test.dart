// The picture of a page that `studio_screenshot` gives (ADR 0079): drawn
// beside the window, with the values the session reads.
import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:app/common/view_picture.dart';
import 'package:business/wyrm/mcp/studio_host.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:models/view_project_content.dart';
import 'package:models/views_density.dart';
import 'package:storage/storage.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../../business/test/support/fake_wyrm.dart';

const _manifest =
    '{"wyrm_views":1,"id":"p","title":"P","home":"main",'
    '"pages":[{"id":"main","title":"Main","doc":"main.a2ui.jsonl"}],'
    '"nav":[{"page":"main"}]}';

void main() {
  setUpAll(() => S.load(const Locale('en')));

  testWidgets('a page off the screen, with its values', (tester) async {
    final settings = InMemoryKeyValueStorage();
    final session = FakeSession(
      who: identityOf(
        subject: 'user:olena',
        site: 'plant',
        roles: const ['admin'],
        max: 'config',
        grants: const [('wy/plant/**', 'config')],
      ),
    );
    final store = fakeStore(
      login: FakeLogin(session: session),
      settings: settings,
    );
    final example = File(
      '../../contracts/studio/example.a2ui.jsonl',
    ).readAsStringSync();
    // the value of the example, twenty times: higher than a window
    final doc = example.replaceFirst(
      '["head", "temp"]',
      '["head"${', "temp"' * 20}]',
    );
    ViewProjectContent texts(String id, Map<String, String> docs) =>
        ViewProjectContent(
          id: id,
          title: id,
          manifest: 'project.json',
          docs: docs.lock,
        );
    final kept = texts('p', {
      'project.json': _manifest,
      'main.a2ui.jsonl': doc,
    });
    Future<ui.Image> draw(ViewsDensity density) async {
      final png = await pictureOfPage(
        store.state,
        depsOf(store),
        kept,
        'main',
        density,
        network: true,
      );
      if (Platform.environment['WYRM_PICTURES'] case final dir?) {
        File('$dir/page-${density.name}.png').writeAsBytesSync(png!);
      }
      final codec = await ui.instantiateImageCodec(png!);
      return (await codec.getNextFrame()).image;
    }

    await tester.pumpWidget(const SizedBox());
    await tester.runAsync(() async {
      await depsOf(store).attach(session);
      final empty = await draw(.desktop);
      expect((empty.width, empty.height), (1280, 1600));
      final before = await _colours(empty);

      for (final key in {
        for (final m in RegExp('/(wy/[^"]+)"').allMatches(doc)) m.group(1)!,
      }) {
        session.api.metas[key] = NodeMeta();
        session.api.initial[key] = [
          ValSample(key, const Sample(VFloat(42.5), t: 1)),
        ];
      }
      for (final d in [ViewsDensity.desktop, ViewsDensity.phone]) {
        final image = await draw(d);
        expect(
          image.width > image.height ? image.width : image.height,
          lessThanOrEqualTo(maxPictureSide),
        );
        expect(await _colours(image), isNot(before));
      }
      expect(
        await pictureOfPage(
          store.state,
          depsOf(store),
          kept,
          'x',
          .auto,
          network: true,
        ),
        isNull,
      );

      // an HTML page is its name: nothing in it runs
      final html = await pictureOfPage(
        store.state,
        depsOf(store),
        texts('h', {
          'project.json':
              '{"wyrm_views":1,"id":"h","title":"H","home":"plan",'
              '"pages":[{"id":"plan","title":"Plan","kind":"html",'
              '"file":"plan.html"}]}',
          'plan.html': '<p>Plan</p>',
        }),
        'plan',
        .desktop,
        network: false,
      );
      if (Platform.environment['WYRM_PICTURES'] case final dir?) {
        File('$dir/page-html.png').writeAsBytesSync(html!);
      }
      final codec = await ui.instantiateImageCodec(html!);
      expect(await _colours((await codec.getNextFrame()).image), isNot(1));
    });
    expect(tester.takeException(), isNull);
  });

  testWidgets('the page of a draft sends no request; a kept one loads its '
      'picture', (tester) async {
    final store = fakeStore();
    await tester.pumpWidget(const SizedBox());
    await tester.runAsync(() async {
      // the tests' own block on sockets
      HttpOverrides.global = null;
      final server = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
      final asked = <String>[];
      server.listen((r) async {
        asked.add(r.uri.path);
        r.response.statusCode = HttpStatus.notFound;
        await r.response.close();
      });
      final at = 'http://127.0.0.1:${server.port}';
      final page = ViewProjectContent(
        id: 'p',
        title: 'P',
        manifest: 'project.json',
        docs: {
          'project.json': _manifest,
          'main.a2ui.jsonl': [
            {
              'version': 'v0.9.1',
              'createSurface': {
                'surfaceId': 's',
                'catalogId': 'wyrm:views/0.1',
              },
            },
            {
              'version': 'v0.9.1',
              'updateComponents': {
                'surfaceId': 's',
                'components': [
                  {
                    'id': 'root',
                    'component': 'Column',
                    'children': ['image', 'html'],
                  },
                  {'id': 'image', 'component': 'Image', 'src': '$at/leak.png'},
                  {'id': 'html', 'component': 'Artifact', 'file': 'a.html'},
                ],
              },
            },
          ].map(jsonEncode).join('\n'),
          'a.html': '<img src="$at/html.png"><script>fetch("$at/js")</script>',
        }.lock,
      );
      for (final network in [false, true]) {
        final png = await pictureOfPage(
          store.state,
          depsOf(store),
          page,
          'main',
          .desktop,
          network: network,
        );
        expect(png, isNotNull);
        await Future<void>.delayed(const Duration(milliseconds: 300));
        expect(asked.toSet(), network ? {'/leak.png'} : isEmpty);
      }
      await server.close(force: true);
    });
    tester.takeException();
  });
}

/// How many colours [image] has: an empty page has one.
Future<int> _colours(ui.Image image) async {
  final rgba = (await image.toByteData())!.buffer.asUint32List();
  return rgba.toSet().length;
}
