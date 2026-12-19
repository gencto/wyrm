import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/buttons/button.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'link_install_page_words.dart';
import 'support/link_install_app.dart';
import 'support/words_dump.dart';

/// Add a link as the store makes it (studio-rules, step 1): every word of
/// each step on the official, custom (zip, URL, Git, WASM) and backup
/// paths, in English and Ukrainian, and what each control does — read from
/// the fake broker's calls, the file dialog and the screen, not from which
/// actions ran, so it holds before and after the rewrite.
void main() {
  setUp(() => S.load(const Locale('en')));

  Future<LinkInstallApp> shown(
    WidgetTester t, {
    Locale locale = const Locale('en'),
  }) async {
    await S.load(locale);
    final app = LinkInstallApp();
    await app.pump(t, locale: locale);
    return app;
  }

  void words(LinkInstallApp app, WidgetTester t, String name) =>
      expectWordsOf(name, app.words(t), installWords[name] ?? const []);

  group('the official list', () {
    testWidgets('Choose, filter, pick, Where, name, Install', (t) async {
      final app = await shown(t);
      words(app, t, 'official choose');
      await app.type(t, 'post', field: 0);
      words(app, t, 'official search');
      await app.type(t, '', field: 0);
      await app.tap(t, 'History sync');
      words(app, t, 'official category');
      await app.tap(t, 'All');
      await app.tap(t, 'Modbus');
      words(app, t, 'official picked');
      await app.press(t, S.current.continueLabel);
      words(app, t, 'official where');
      await app.type(t, 'a b');
      words(app, t, 'official name rule');
      await app.type(t, 'modbus');
      words(app, t, 'official name taken');
      await app.type(t, 'modbus-2');
      await app.press(t, S.current.install);
      words(app, t, 'official done');
      expect(
        [for (final c in app.calls('install')) c.args],
        [
          Value.from({
            'id': 'modbus-2',
            'driver': 'modbus',
            'mode': 'embedded',
          }),
        ],
      );
      await app.leave(t);
    });

    testWidgets('a mode and a broker that may not take it', (t) async {
      final app = await shown(t);
      await app.tap(t, 'Modbus');
      await app.press(t, S.current.continueLabel);
      await app.tap(t, S.current.modeProcess);
      // `line2` is read only here: its card says why and takes no tap
      await app.tap(t, 'line2');
      words(app, t, 'official where process');
      await app.press(t, S.current.install);
      expect(
        [for (final c in app.calls('install')) c.args],
        [
          Value.from({'id': 'modbus-2', 'driver': 'modbus', 'mode': 'process'}),
        ],
      );
      await app.leave(t);
    });

    testWidgets('a package: its rights are accepted before Install', (
      t,
    ) async {
      final app = await shown(t);
      await app.tap(t, 'PostgreSQL / TimescaleDB');
      await app.press(t, S.current.continueLabel);
      words(app, t, 'package where');
      await app.tap(t, S.current.acceptRequestedRights);
      words(app, t, 'package accepted');
      await app.press(t, S.current.install);
      expect(
        [for (final c in app.calls('install_repo')) c.args],
        [
          Value.from({
            'name': 'postgres',
            'package': 'postgres',
            'accept': true,
          }),
        ],
      );
      words(app, t, 'package done');
      await app.leave(t);
    });

    testWidgets('Back, the step rail and Add another', (t) async {
      final app = await shown(t);
      await app.tap(t, 'Modbus');
      await app.press(t, S.current.continueLabel);
      await app.press(t, S.current.back);
      words(app, t, 'official back');
      await app.press(t, S.current.continueLabel);
      // the rail's first step goes back to Choose
      await app.tap(t, S.current.stepChoose);
      words(app, t, 'official rail');
      await app.press(t, S.current.continueLabel);
      await app.press(t, S.current.install);
      await app.press(t, S.current.addAnother);
      words(app, t, 'official again');
      await app.leave(t);
    });

    testWidgets('uk: Choose, Where, done', (t) async {
      final app = await shown(t, locale: const Locale('uk'));
      words(app, t, 'uk official choose');
      await app.tap(t, 'Modbus');
      await app.press(t, S.current.continueLabel);
      words(app, t, 'uk official where');
      await app.press(t, S.current.install);
      words(app, t, 'uk official done');
      await app.leave(t);
    });
  });

  group('directions (ADR 0056)', () {
    Future<LinkInstallApp> placed(WidgetTester t, {bool output = false}) async {
      final app = LinkInstallApp(directions: true);
      await app.pump(t, output: output);
      return app;
    }

    List<String> cards(WidgetTester t) => [
      for (final w in t.widgetList(
        find.byWidgetPredicate(
          (w) => switch (w.key) {
            ValueKey<String>(:final value) => value.startsWith('card:'),
            _ => false,
          },
        ),
      ))
        if (w.key case ValueKey<String>(:final value)) value,
    ];

    Finder chip(String key) => find.byKey(ValueKey('group:$key'));

    testWidgets('a broker before it: no direction chips', (t) async {
      final app = await shown(t);
      expect(chip('*'), findsNothing);
      await app.leave(t);
    });

    testWidgets('the direction chips above the categories filter the list; '
        'a two-way item is in Devices and in Outputs', (t) async {
      final app = await placed(t);
      expect(chip('*'), findsOneWidget);
      expect(chip('devices'), findsOneWidget);
      expect(chip('outputs'), findsOneWidget);
      expect(chip('siteServices'), findsNothing, reason: 'none holds an item');
      expect(
        t.getTopLeft(chip('*')).dy,
        lessThan(t.getTopLeft(find.byKey(const ValueKey('category:*'))).dy),
        reason: 'the direction row is above the category chips',
      );
      final all = cards(t);
      await t.tap(chip('outputs'));
      await app.settle(t);
      expect(find.byKey(const ValueKey('card:driver:s3')), findsOneWidget);
      expect(
        find.byKey(const ValueKey('card:package:postgres')),
        findsOneWidget,
      );
      expect(find.byKey(const ValueKey('card:driver:modbus')), findsNothing);
      // the categories follow the group: no Equipment among the outputs
      expect(find.byKey(const ValueKey('category:equipment')), findsNothing);
      await t.tap(chip('devices'));
      await app.settle(t);
      expect(find.byKey(const ValueKey('card:driver:s3')), findsOneWidget);
      expect(find.byKey(const ValueKey('card:driver:modbus')), findsOneWidget);
      expect(find.byKey(const ValueKey('card:package:postgres')), findsNothing);
      await t.tap(chip('*'));
      await app.settle(t);
      expect(cards(t), all);
      await app.leave(t);
    });

    testWidgets('a category the new group does not hold is let go', (
      t,
    ) async {
      final app = await placed(t);
      await t.tap(find.byKey(const ValueKey('category:equipment')));
      await app.settle(t);
      await t.tap(chip('outputs'));
      await app.settle(t);
      expect(app.store.state.linkInstall.category, isNull);
      await app.leave(t);
    });

    testWidgets('Add output: the outputs of add_output alone, no other '
        'source, installed through sys/upstream', (t) async {
      final app = await placed(t, output: true);
      expect(find.text(S.current.addOutput), findsOneWidget);
      expect(chip('*'), findsNothing, reason: 'the list is the outputs');
      expect(find.text(S.current.customPackage), findsNothing);
      expect(find.text(S.current.fromBackup), findsNothing);
      expect(find.byKey(const ValueKey('card:driver:s3')), findsOneWidget);
      expect(
        find.byKey(const ValueKey('card:package:postgres')),
        findsOneWidget,
      );
      expect(find.byKey(const ValueKey('card:driver:modbus')), findsNothing);
      await app.tap(t, 'PostgreSQL / TimescaleDB');
      await app.press(t, S.current.continueLabel);
      await app.tap(t, S.current.acceptRequestedRights);
      await app.press(t, S.current.install);
      expect(app.calls('install_repo'), isEmpty);
      expect(
        [
          for (final c in app.calls('add_output')) (c.key, c.args),
        ],
        [
          (
            '$sys/upstream',
            Value.from({
              'name': 'postgres',
              'package': 'postgres',
              'accept': true,
            }),
          ),
        ],
      );
      expect(
        {for (final c in app.api.calls) c.key},
        contains('$sys/upstream'),
      );
      expect(app.store.state.linkInstall.output, isTrue);
      await app.leave(t);
    });

    testWidgets('a two-way link installed through Add a link reaches the '
        'Sites map too: the outputs are read again', (t) async {
      final app = await placed(t);
      expect(app.store.state.peers.outputs, isNull, reason: 'not read yet');
      app.api.metas['$sys/upstream'] = NodeMeta(
        attr: {
          'outputs': Value.from([
            {'link': 's3', 'driver': 's3', 'direction': 'both'},
          ]),
        },
      );
      await app.tap(t, 'S3');
      await app.press(t, S.current.continueLabel);
      await app.press(t, S.current.install);
      expect(
        [for (final c in app.calls('install')) c.key],
        ['$sys/links'],
        reason: 'Add a link installs through sys/links',
      );
      expect(
        [for (final o in app.store.state.peers.outputs!) o.path],
        ['s3'],
      );
      await app.leave(t);
    });

    testWidgets('Add output of a driver sends its name, driver and mode', (
      t,
    ) async {
      final app = await placed(t, output: true);
      await app.tap(t, 'S3');
      await app.press(t, S.current.continueLabel);
      await app.press(t, S.current.install);
      expect(
        [for (final c in app.calls('add_output')) c.args],
        [
          Value.from({'name': 's3', 'driver': 's3', 'mode': 'embedded'}),
        ],
      );
      await app.leave(t);
    });
  });

  group('a platform link leads to its grant (ADR 0074)', () {
    final inDialog = find.byType(Dialog);

    Finder dialogButton(String label) => find.descendant(
      of: inDialog,
      matching: find.widgetWithText(Button, label),
    );

    // Installed through [via]: the result says the link reads nothing
    // and that Home Assistant commands need write; Grant access opens
    // the grant form with the site's downstream filled; nothing is given
    // before the form is sent.
    Future<void> leadsToGrant(
      WidgetTester t, {
      required bool output,
      required String via,
    }) async {
      final app = LinkInstallApp(platforms: true);
      await app.pump(t, output: output);
      await app.tap(t, 'Home Assistant');
      await app.press(t, S.current.continueLabel);
      await app.press(t, S.current.install);
      expect(app.calls(via), hasLength(1));
      final said = S.current.installReadsNothing('uplink-homeassistant');
      expect(find.textContaining(said), findsOneWidget);
      expect(
        find.textContaining(S.current.outputCommandsNeedWrite),
        findsOneWidget,
      );
      expect(app.calls('grant'), isEmpty, reason: 'no right given silently');

      await app.press(t, S.current.actGrant);
      expect(inDialog, findsOneWidget);
      expect(
        find.descendant(
          of: inDialog,
          matching: find.text(S.current.grantFor('uplink-homeassistant')),
        ),
        findsOneWidget,
      );
      expect(
        find.descendant(
          of: inDialog,
          matching: find.textContaining(S.current.outputCommandsNeedWrite),
        ),
        findsOneWidget,
      );
      final path = t.widget<EditableText>(
        find.descendant(of: inDialog, matching: find.byType(EditableText)),
      );
      expect(path.controller.text, 'wy/{site}/downstream');
      expect(app.calls('grant'), isEmpty, reason: 'the form is not sent yet');

      await t.tap(dialogButton(S.current.actGrant));
      await app.settle(t);
      expect(
        [for (final c in app.calls('grant')) (c.key, c.args)],
        [
          (
            '$sys/links/uplink-homeassistant',
            Value.from({'path': 'wy/{site}/downstream', 'level': 'read'}),
          ),
        ],
      );
      expect(inDialog, findsNothing);
      await app.leave(t);
    }

    testWidgets('through Links › Add a link', (t) async {
      await leadsToGrant(t, output: false, via: 'install');
    });

    testWidgets('through Sites › Add output', (t) async {
      await leadsToGrant(t, output: true, via: 'add_output');
    });

    testWidgets('another link installed offers no grant', (t) async {
      final app = LinkInstallApp(platforms: true);
      await app.pump(t);
      await app.tap(t, 'S3');
      await app.press(t, S.current.continueLabel);
      await app.press(t, S.current.install);
      expect(
        find.descendant(
          of: find.byType(Button),
          matching: find.text(S.current.actGrant),
        ),
        findsNothing,
      );
      await app.leave(t);
    });
  });

  group('a custom package', () {
    testWidgets('a zip: picked, checked, installed', (t) async {
      final app = await shown(t);
      await app.tap(t, S.current.customPackage);
      words(app, t, 'custom zip');
      await app.tap(t, S.current.chooseZip);
      expect(app.picker.asked, [
        ['zip'],
      ]);
      words(app, t, 'custom zip picked');
      await app.press(t, S.current.continueLabel);
      words(app, t, 'custom zip check');
      await app.press(t, S.current.continueLabel);
      words(app, t, 'custom zip where');
      await app.press(t, S.current.install);
      words(app, t, 'custom zip done');
      final args = app.calls('install_zip').single.args!;
      expect(args['name'], const VStr('acme-meter'));
      expect(args['zip'], VBytes(packageZip));
      expect(args['accept'], isNull);
      await app.leave(t);
    });

    testWidgets('a URL the broker refuses goes back to its field', (
      t,
    ) async {
      final app = await shown(t);
      await app.tap(t, S.current.customPackage);
      await app.tap(t, 'URL');
      words(app, t, 'custom url');
      await app.type(t, 'https://example.com/acme.zip');
      await app.press(t, S.current.continueLabel);
      words(app, t, 'custom url check');
      await app.press(t, S.current.continueLabel);
      await app.type(t, 'acme');
      words(app, t, 'custom url where');
      await app.press(t, S.current.install);
      expect(
        [for (final c in app.calls('install_url')) c.args],
        [
          Value.from({'name': 'acme', 'url': 'https://example.com/acme.zip'}),
        ],
      );
      words(app, t, 'custom url failed');
      await app.press(t, S.current.changeAnswers);
      words(app, t, 'custom url refused');
      // a new URL is said no longer refused
      await app.type(t, 'https://example.com/acme-2.zip');
      words(app, t, 'custom url changed');
      await app.leave(t);
    });

    testWidgets('a Git repository with a ref', (t) async {
      final app = await shown(t);
      await app.tap(t, S.current.customPackage);
      await app.tap(t, 'Git');
      words(app, t, 'custom git');
      await app.type(t, 'https://git.example.com/acme.git', field: 0);
      await app.type(t, 'v1.2.0', field: 1);
      await app.press(t, S.current.continueLabel);
      await app.press(t, S.current.continueLabel);
      await app.type(t, 'acme');
      await app.press(t, S.current.install);
      expect(
        [for (final c in app.calls('install_git')) c.args],
        [
          Value.from({
            'name': 'acme',
            'url': 'https://git.example.com/acme.git',
            'ref': 'v1.2.0',
          }),
        ],
      );
      words(app, t, 'custom git done');
      await app.leave(t);
    });

    testWidgets('a WASM component the broker does not install', (t) async {
      final app = await shown(t);
      await app.tap(t, S.current.customPackage);
      await app.tap(t, '.wasm');
      words(app, t, 'custom wasm');
      await app.tap(t, S.current.chooseWasm);
      expect(app.picker.asked, [
        ['wasm'],
      ]);
      await app.press(t, S.current.continueLabel);
      words(app, t, 'custom wasm check');
      await app.press(t, S.current.continueLabel);
      words(app, t, 'custom wasm where');
      await app.press(t, S.current.install);
      final args = app.calls('install_wasm').single.args!;
      expect(args['name'], const VStr('echo'));
      expect(args['wasm'], VBytes(component));
      words(app, t, 'custom wasm failed');
      await app.leave(t);
    });

    testWidgets('a refusal without words says the broker gave none', (
      t,
    ) async {
      final app = await shown(t);
      app.api.invokes['$sys/links ▸ install_wasm'] = [
        Value.from({'success': false}),
      ];
      await app.tap(t, S.current.customPackage);
      await app.tap(t, '.wasm');
      await app.tap(t, S.current.chooseWasm);
      await app.press(t, S.current.continueLabel);
      await app.press(t, S.current.continueLabel);
      await app.press(t, S.current.install);
      expect(find.text(S.current.notInstalled), findsOneWidget);
      expect(find.text(S.current.installNoWords), findsOneWidget);
      await app.leave(t);
    });

    testWidgets('a method change drops what was brought', (t) async {
      final app = await shown(t);
      await app.tap(t, S.current.customPackage);
      await app.tap(t, S.current.chooseZip);
      await app.tap(t, 'URL');
      await app.tap(t, S.current.zipFile);
      words(app, t, 'custom zip again');
      await app.leave(t);
    });

    testWidgets('uk: a zip checked', (t) async {
      final app = await shown(t, locale: const Locale('uk'));
      await app.tap(t, S.current.customPackage);
      words(app, t, 'uk custom zip');
      await app.tap(t, S.current.chooseZip);
      await app.press(t, S.current.continueLabel);
      words(app, t, 'uk custom zip check');
      await app.press(t, S.current.continueLabel);
      words(app, t, 'uk custom zip where');
      await app.leave(t);
    });
  });

  group('a link backup', () {
    testWidgets('picked, checked, installed with its passphrase', (t) async {
      final app = await shown(t);
      await app.tap(t, S.current.fromBackup);
      words(app, t, 'backup bring');
      await app.tap(t, S.current.chooseBackupFile);
      expect(app.picker.asked, [
        ['wyrm-link'],
      ]);
      words(app, t, 'backup picked');
      await app.press(t, S.current.continueLabel);
      words(app, t, 'backup check');
      await app.press(t, S.current.continueLabel);
      words(app, t, 'backup where');
      // the passphrase: the last field, under the name
      await app.type(t, 'correct horse');
      await app.tap(t, S.current.acceptRequestedRights);
      await app.press(t, S.current.install);
      expect(
        app.calls('restore_begin').single.args,
        Value.from({
          'size': linkBackup.length,
        }),
      );
      final part = app.calls('restore_part').single.args!;
      expect(part['upload'], const VStr('u1'));
      expect(part['offset'], const VInt(0));
      expect(part['data'], VBytes(Uint8List.fromList(linkBackup)));
      expect(
        [for (final c in app.calls('install_backup')) c.args],
        [
          Value.from({
            'upload': 'u1',
            'id': 'meter',
            'accept': true,
            'passphrase': 'correct horse',
          }),
        ],
      );
      words(app, t, 'backup done');
      await app.leave(t);
    });

    testWidgets('the passphrase and the consent go to one install only', (
      t,
    ) async {
      final app = await shown(t);
      Future<void> toWhere() async {
        await app.tap(t, S.current.fromBackup);
        await app.tap(t, S.current.chooseBackupFile);
        await app.press(t, S.current.continueLabel);
        await app.press(t, S.current.continueLabel);
      }

      Value? lastArgs() => app.calls('install_backup').last.args;

      await toWhere();
      await app.type(t, 'first secret');
      await app.tap(t, S.current.acceptRequestedRights);
      await app.press(t, S.current.install);
      expect(lastArgs()?['passphrase'], const VStr('first secret'));
      expect(lastArgs()?['accept'], const VBool(true));

      // Add another: nothing of the first install is sent with the next
      await app.press(t, S.current.addAnother);
      await toWhere();
      await app.press(t, S.current.install);
      expect(app.calls('install_backup'), hasLength(2));
      expect(lastArgs()?['passphrase'], isNull);
      expect(lastArgs()?['accept'], isNull);

      // Back from the step forgets what was typed on it; a new file takes
      // back the consent given for the one before
      await app.press(t, S.current.addAnother);
      await toWhere();
      await app.type(t, 'typed then left');
      await app.tap(t, S.current.acceptRequestedRights);
      await app.press(t, S.current.back);
      await app.press(t, S.current.back);
      // the file box shows the file held; a tap picks one again
      await app.tap(t, 'meter.wyrm-link');
      await app.press(t, S.current.continueLabel);
      await app.press(t, S.current.continueLabel);
      await app.press(t, S.current.install);
      expect(app.calls('install_backup'), hasLength(3));
      expect(lastArgs()?['passphrase'], isNull);
      expect(lastArgs()?['accept'], isNull);
      await app.leave(t);
    });

    testWidgets('uk: a backup checked', (t) async {
      final app = await shown(t, locale: const Locale('uk'));
      await app.tap(t, S.current.fromBackup);
      await app.tap(t, S.current.chooseBackupFile);
      await app.press(t, S.current.continueLabel);
      words(app, t, 'uk backup check');
      await app.press(t, S.current.continueLabel);
      words(app, t, 'uk backup where');
      await app.leave(t);
    });
  });
}
