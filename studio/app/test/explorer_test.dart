import 'dart:convert';
import 'dart:io';

import 'package:app/common/files.dart';
import 'package:app/connectors/assistant_page_connector.dart';
import 'package:app/mappers/notice_mappers.dart';
import 'package:app/mappers/shell_mappers.dart';
import 'package:app/navigation/go_action.dart';
import 'package:business/redux/nodes/actions/invoke_node_action.dart';
import 'package:business/redux/nodes/actions/pick_node_action_action.dart';
import 'package:business/redux/nodes/actions/select_node_action.dart';
import 'package:flutter/gestures.dart' show kSecondaryButton;
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:models/explorer_tab.dart';
import 'package:models/file_write_fault.dart';
import 'package:models/notice_kind.dart';
import 'package:models/studio_notice.dart';
import 'package:ui/buttons/segmented_tabs.dart';
import 'package:ui/charts/trend.dart';
import 'package:ui/containers/action_card.dart';
import 'package:ui/forms/action_form.dart';
import 'package:ui/indicators/arc_spinner.dart';
import 'package:ui/models/tone.dart';
import 'package:ui/trees/node_tree.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'support/explorer_app.dart';

/// Explorer as the store makes it: every word on the screen (text and
/// tooltips) in its main states, and what each control does to the broker,
/// to the staged changes, the clipboard and the toasts. Written before the
/// connector moved its words into `ui` (studio-rules §5): it holds the
/// words the connector gave then.
///
/// `EXPLORER_DUMP=1 flutter test test/explorer_test.dart` writes the words
/// it sees to `<tmp>/explorer_words.json` instead of comparing them.
void main() {
  setUpAll(() => S.load(const Locale('en')));

  // The words of each state, written once by EXPLORER_DUMP=1 on the
  // connector as it was before studio-rules (2026-11-15) and not
  // regenerated: a change there is a change of what the screen says.
  final expected = {
    for (final MapEntry(:key, :value) in (jsonDecode(
      File('test/support/explorer_words.json').readAsStringSync(),
    ) as Map<String, Object?>).entries)
      key: [for (final w in value! as List<Object?>) '$w'],
  };

  final dump = Platform.environment['EXPLORER_DUMP'] == '1';
  final dumped = <String, List<String>>{};
  tearDownAll(() {
    if (dump) {
      File(
        '${Directory.systemTemp.path}/explorer_words.json',
      ).writeAsStringSync(const JsonEncoder.withIndent('  ').convert(dumped));
    }
  });

  /// The words on screen; with [noTrend], not the trend's (its range ends
  /// now when there are no rows).
  List<String> words(WidgetTester t, {bool noTrend = false}) => [
    for (final e in find.byType(RichText).evaluate())
      if (!noTrend || e.findAncestorWidgetOfExactType<Trend>() == null)
        (e.widget as RichText).text.toPlainText(),
    for (final w in t.widgetList<SelectableText>(find.byType(SelectableText)))
      'selectable: ${w.data}',
    for (final w in t.widgetList<Tooltip>(find.byType(Tooltip)))
      'tip: ${w.message ?? w.richMessage?.toPlainText()}',
  ];

  void check(WidgetTester t, String name, {bool noTrend = false}) {
    final got = words(t, noTrend: noTrend);
    if (dump) {
      dumped[name] = got;
      return;
    }
    expect(got, expected[name], reason: name);
  }

  Finder text(String s) => find.byWidgetPredicate(
    (w) =>
        w is RichText &&
        (w.text.toPlainText() == s || w.text.toPlainText().startsWith('$s  ')),
  );

  Future<void> tap(WidgetTester t, ExplorerApp app, String s) async {
    await t.tap(text(s).first);
    await app.settle(t);
  }

  /// *Save as…*, to its end: Studio says how it went after the file.
  Future<void> saveAs(WidgetTester t, ExplorerApp app) async {
    int said() => app.store.state.problems.notices.length;
    final had = said();
    await t.tap(text('Save as…').first);
    await app.settle(
      t,
      until: Until('how the save went', () => said() > had),
    );
  }

  /// A tab of the node on screen (the header has an `Actions` too).
  Future<void> tab(WidgetTester t, ExplorerApp app, String s) async {
    // the tab bar, whatever its id type
    final bar = find.byWidgetPredicate((w) => w is SegmentedTabs);
    await t.tap(find.descendant(of: bar, matching: text(s)).first);
    await app.settle(t);
  }

  Future<void> tapTip(WidgetTester t, ExplorerApp app, String tip) async {
    await t.tap(find.byTooltip(tip).first);
    await app.settle(t);
  }

  /// The checkboxes of the points table: the header's first.
  Finder boxes() =>
      find.byWidgetPredicate((w) => w.runtimeType.toString() == '_Box');

  Future<void> keys(
    WidgetTester t,
    ExplorerApp app,
    LogicalKeyboardKey key, {
    bool meta = false,
    bool shift = false,
  }) async {
    if (meta) {
      await t.sendKeyDownEvent(LogicalKeyboardKey.metaLeft);
    }
    if (shift) {
      await t.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
    }
    await t.sendKeyEvent(key);
    if (shift) {
      await t.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
    }
    if (meta) {
      await t.sendKeyUpEvent(LogicalKeyboardKey.metaLeft);
    }
    await app.settle(t);
  }

  List<String> staged(ExplorerApp app) => [
    for (final id in app.store.state.changes.view)
      switch (app.store.state.changes.table[id]) {
        final c? =>
          '${c.op.name} ${c.key} ${c.field}: ${c.from.vm.text} → '
              '${c.to.vm.text}',
        null => id,
      },
  ];

  group('words', () {
    testWidgets('nothing selected', (t) async {
      final app = ExplorerApp();
      await app.pump(t);
      check(t, 'empty');
    });

    testWidgets('a device, its points and the inspector of each', (t) async {
      final app = ExplorerApp();
      await app.pump(t);
      await tap(t, app, 'plc1');
      check(t, 'device');
      await tap(t, app, 'temp');
      check(t, 'point');
      await tap(t, app, 'mode');
      check(t, 'point enum');
      await tap(t, app, 'alarm');
      check(t, 'point failed');
    });

    testWidgets('two points checked: the selection bar', (t) async {
      final app = ExplorerApp();
      await app.pump(t);
      await tap(t, app, 'plc1');
      await t.tap(boxes().at(1));
      await t.tap(boxes().at(2));
      await app.settle(t);
      check(t, 'selection');
    });

    testWidgets('the points filtered', (t) async {
      final app = ExplorerApp();
      await app.pump(t);
      await tap(t, app, 'plc1');
      await t.enterText(find.byType(TextFormField).last, 'mo');
      await app.settle(t);
      check(t, 'points filtered');
    });

    testWidgets('the tree filtered', (t) async {
      final app = ExplorerApp();
      await app.pump(t);
      await t.enterText(find.byType(TextField).first, 'plc');
      await app.settle(t);
      check(t, 'tree filtered');
    });

    testWidgets('a device: parameters, actions, a form, a result', (t) async {
      final app = ExplorerApp();
      await app.pump(t);
      await tap(t, app, 'plc1');
      await tab(t, app, 'Parameters');
      check(t, 'params');
      await tab(t, app, 'Actions');
      check(t, 'actions');
      await tap(t, app, 'Add point');
      check(t, 'action config');
      await tap(t, app, 'Read registers');
      check(t, 'action write');
      await t.enterText(find.byType(TextFormField).last, '10');
      await tap(t, app, 'Run now');
      check(t, 'action result');
    });

    testWidgets('history of a point, and history that failed', (t) async {
      final app = ExplorerApp();
      await app.pump(t);
      await tap(t, app, 'plc1');
      await tab(t, app, 'History');
      check(t, 'history no point');
      await tab(t, app, 'Points');
      await tap(t, app, 'temp');
      await tab(t, app, 'History');
      check(t, 'history');
      app.api.errors['${ExplorerApp.mode} ▸ history'] = WyrmException.of(
        Status.timeout,
        'no answer',
      );
      await tab(t, app, 'Points');
      await tap(t, app, 'mode');
      await tab(t, app, 'History');
      check(t, 'history failed', noTrend: true);
    });

    testWidgets('audit, with the rights and without', (t) async {
      final app = ExplorerApp();
      await app.pump(t);
      await tap(t, app, 'plc1');
      await tab(t, app, 'Audit');
      check(t, 'audit');

      final low = ExplorerApp(level: 'write');
      await low.pump(t);
      await tap(t, low, 'plc1');
      await tab(t, low, 'Audit');
      check(t, 'audit no rights');
    });

    testWidgets('a connection, a link, a flow, a folder', (t) async {
      final app = ExplorerApp();
      await app.pump(t);
      await tap(t, app, 'tcp');
      check(t, 'connection');
      await tap(t, app, 'modbus');
      check(t, 'link');
      await tap(t, app, 'tank');
      check(t, 'flow');
      await tap(t, app, 'storage');
      check(t, 'section');
    });

    testWidgets('offline', (t) async {
      final app = ExplorerApp(connected: false);
      await app.pump(t);
      await tap(t, app, 'plc1');
      await tap(t, app, 'temp');
      check(t, 'offline');
    });

    testWidgets('the value viewer of a point', (t) async {
      final app = ExplorerApp();
      await app.pump(t);
      await tap(t, app, 'plc1');
      await tap(t, app, 'temp');
      await tapTip(t, app, 'View value');
      check(t, 'viewer');
      await tapTip(t, app, 'Close');
      expect(find.byKey(const ValueKey('value-viewer')), findsNothing);
    });

    testWidgets('the node menu and the poll menu', (t) async {
      final app = ExplorerApp();
      await app.pump(t);
      await tap(t, app, 'plc1');
      await tap(t, app, 'Actions');
      check(t, 'node menu');
      await t.tapAt(const Offset(5, 5));
      await app.settle(t);
      await tab(t, app, 'Points');
      await t.tap(boxes().at(1));
      await t.tap(boxes().at(2));
      await app.settle(t);
      await tap(t, app, 'Set poll…');
      check(t, 'poll menu');
    });
  });

  group('controls', () {
    testWidgets('a tree row selects its node and reads its meta', (t) async {
      final app = ExplorerApp();
      await app.pump(t);
      await tap(t, app, 'plc1');
      expect(app.calls('meta').map((c) => c.key), contains(ExplorerApp.dev));
      expect(
        app.calls('subscribe').map((c) => c.key),
        contains('${ExplorerApp.dev}/*'),
      );
      // the triangle closes the connection
      await t.tap(
        find
            .descendant(
              of: find.ancestor(
                of: text('tcp').first,
                matching: find.byType(Row),
              ),
              matching: find.byType(GestureDetector),
            )
            .first,
      );
      await app.settle(t);
      expect(
        find.descendant(of: find.byType(NodeTree), matching: text('plc1')),
        findsNothing,
      );
    });

    testWidgets('Ping, Run now and Stage', (t) async {
      final app = ExplorerApp();
      await app.pump(t);
      await tap(t, app, 'plc1');
      await tap(t, app, 'Ping');
      expect([
        for (final c in app.calls('invoke')) '${c.key} ▸ ${c.action}',
      ], contains('${ExplorerApp.dev} ▸ ping'));
      await tab(t, app, 'Actions');
      await tap(t, app, 'Add point');
      await t.enterText(
        find
            .descendant(
              of: find.byType(ActionForm),
              matching: find.byType(TextFormField),
            )
            .first,
        'flow',
      );
      await tap(t, app, 'Stage');
      expect(staged(app), ['add ${ExplorerApp.dev} Add point: — → name: flow']);
      await tap(t, app, 'Read registers');
      await t.enterText(find.byType(TextFormField).last, '10');
      await tap(t, app, 'Run now');
      expect(
        [
          for (final c in app.calls('invoke'))
            if (c.action == 'read_registers') '${c.args}',
        ],
        [
          '${Value.from({'start': 10})}',
        ],
      );
    });

    testWidgets('Save as… writes the answer as JSON into the folder picked, '
        'never over a file, and says where', (t) async {
      final dir = Directory.systemTemp.createTempSync('wyrm-answer');
      addTearDown(() {
        directoryPicker = null;
        dir.deleteSync(recursive: true);
      });
      String? asked;
      directoryPicker = (title) async {
        asked = title;
        return dir.path;
      };
      final app = ExplorerApp();
      await app.pump(t);
      await tap(t, app, 'plc1');
      await tab(t, app, 'Actions');
      await tap(t, app, 'Read registers');
      await t.enterText(find.byType(TextFormField).last, '10');
      await tap(t, app, 'Run now');

      await saveAs(t, app);
      expect(asked, 'Save the answer of Read registers');
      final file = File('${dir.path}/plc1-read_registers.json');
      expect(file.readAsStringSync(), endsWith(']\n'));
      expect(jsonDecode(file.readAsStringSync()), [
        {'addr': 10, 'value': 215},
        {'addr': 11, 'value': 0},
      ]);
      expect(Directory(dir.path).listSync(), hasLength(1), reason: 'no .part');
      StudioNotice last() => app.store.state.problems.notices.last;
      expect((last().kind, last().path), (NoticeKind.answerSaved, file.path));
      expect(last().toast.title, 'Saved ${file.path}');

      // a second save never replaces the first
      file.writeAsStringSync('mine');
      await saveAs(t, app);
      expect(file.readAsStringSync(), 'mine');
      expect(
        File('${dir.path}/plc1-read_registers (2).json').existsSync(),
        isTrue,
      );
    });

    testWidgets("a point's action runs from the Actions tab and shows its "
        'answer there; the node keeps its own', (t) async {
      final app = ExplorerApp();
      final temp = app.api.metas[ExplorerApp.temp]!;
      temp.actions!['read'] = ActionMeta(level: Perm.read);
      temp.actions!['ping'] = ActionMeta(level: Perm.write);
      app.api
        ..invokes['${ExplorerApp.temp} ▸ read'] = [
          Value.from({'raw': 215}),
        ]
        ..invokes['${ExplorerApp.temp} ▸ ping'] = [
          Value.from({'from': 'the point'}),
        ];
      await app.pump(t);
      await tap(t, app, 'plc1');
      await tap(t, app, 'temp');
      await tab(t, app, 'Actions');
      expect(text('Actions of temp'), findsOneWidget);
      expect(text('Actions of plc1'), findsOneWidget);

      await tap(t, app, 'Read');
      expect(text('…/temp/~act/read'), findsOneWidget);
      await tap(t, app, 'Run now');
      expect(
        [
          for (final c in app.calls('invoke'))
            if (c.action == 'read') c.key,
        ],
        [ExplorerApp.temp],
      );
      expect(text('Result · Read'), findsOneWidget);
      expect(text('215'), findsOneWidget);

      // The node has a `ping` of its own: each runs and answers for itself.
      final cards = find.byWidgetPredicate((w) => w is ActionCard);
      await t.tap(find.descendant(of: cards, matching: text('Ping')).first);
      await app.settle(t);
      await tap(t, app, 'Run now');
      expect(text('the point'), findsOneWidget);
      app.store.dispatchSync(PickNodeActionAction('ping'));
      await app.settle(t);
      expect(text('…/plc1/~act/ping'), findsOneWidget);
      expect(text('the point'), findsNothing);
    });

    // The text the broker's own `export` answers (`crates/wyrm-link-sdk`
    // driver/branch.rs, `crates/wyrm-storage` json.rs), and the shape its
    // `import` reads: the same text, a string argument or a file.
    testWidgets('an export saved by Save as… is what import takes', (t) async {
      final dir = Directory.systemTemp.createTempSync('wyrm-answer');
      addTearDown(() {
        directoryPicker = null;
        dir.deleteSync(recursive: true);
      });
      directoryPicker = (_) async => dir.path;
      const branch =
          '{"children":[{"kind":"point","name":"temp","params":'
          '{"addr":10,"poll_s":1.0}}],"driver":"modbus","enabled":true,'
          '"format":"wyrm-driver-branch/1","kind":"device","name":"plc1",'
          '"params":{"unit":1}}';
      const stored = r'{"key":{"$type":"binary","?value":{"$hex":"0102ff"}}}';
      ActionMeta act([Map<String, ParamMeta> params = const {}]) =>
          ActionMeta(level: Perm.config, params: params);
      final app = ExplorerApp();
      app.api
        ..metas[ExplorerApp.conn] = NodeMeta(
          is_: const TText('modbus:conn'),
          actions: {
            'export': act(),
            'import': act({
              'json': ParamMeta(ty: TypeCode.string, editor: 'textarea'),
            }),
          },
        )
        ..metas[ExplorerApp.folder] = NodeMeta(
          actions: {
            'export': act(),
            'import': act({
              'data': ParamMeta(ty: TypeCode.string, editor: 'textarea'),
              'file': ParamMeta(ty: TypeCode.binary, editor: 'file'),
            }),
          },
        )
        ..invokes['${ExplorerApp.conn} ▸ export'] = [
          Value.from({'json': branch}),
        ]
        ..invokes['${ExplorerApp.folder} ▸ export'] = [Value.from(stored)];
      await app.pump(t);

      Future<File> saved(String key, String name) async {
        await t.runAsync(() async {
          await app.store.dispatchAndWait(SelectNodeAction(key));
          await app.store.dispatchAndWait(InvokeNodeAction(key, 'export'));
        });
        await app.settle(t);
        await tab(t, app, 'Actions');
        await tap(t, app, 'Export');
        await saveAs(t, app);
        return File('${dir.path}/$name');
      }

      Map<String, Object?> args() =>
          app.store.state.changes.table.values.last.args.unlock;

      final device = await saved(ExplorerApp.conn, 'tcp-export.json');
      expect(device.readAsStringSync(), branch);
      await tap(t, app, 'Import');
      await t.enterText(
        find.byType(TextFormField).last,
        device.readAsStringSync(),
      );
      await tap(t, app, 'Stage');
      expect(args(), {'json': branch}, reason: 'pasted: it has no file field');

      final folder = await saved(ExplorerApp.folder, 'notes-export.json');
      expect(folder.readAsStringSync(), stored);
      await tap(t, app, 'Import');
      await t.enterText(
        find.byType(TextFormField).last,
        folder.readAsStringSync(),
      );
      await tap(t, app, 'Stage');
      expect(args(), {'data': stored});
    });

    testWidgets('Save as… that cannot write says so, and leaves the picker '
        'without a word', (t) async {
      final dir = Directory.systemTemp.createTempSync('wyrm-answer');
      addTearDown(() {
        directoryPicker = null;
        dir.deleteSync(recursive: true);
      });
      final app = ExplorerApp();
      await app.pump(t);
      await tap(t, app, 'plc1');
      await tab(t, app, 'Actions');
      await tap(t, app, 'Read registers');
      await t.enterText(find.byType(TextFormField).last, '10');
      await tap(t, app, 'Run now');

      directoryPicker = (_) async => null;
      await tap(t, app, 'Save as…');
      expect(app.store.state.problems.notices, isEmpty);

      // a folder that is gone when the file is written
      directoryPicker = (_) async => '${dir.path}/gone';
      await saveAs(t, app);
      final n = app.store.state.problems.notices.last;
      expect(
        (n.kind, n.fault),
        (NoticeKind.answerNotSaved, FileWriteFault.failed),
      );
      expect(n.toast.title, 'Cannot save the answer');
      expect(n.toast.tone, Tone.bad);
      expect(n.toast.line, S.current.sysWriteFailed);
      expect(dir.listSync(), isEmpty);
      expect(app.errors, isEmpty);
    });

    testWidgets('a point: edit in place, poll, new value', (t) async {
      final app = ExplorerApp();
      await app.pump(t);
      await tap(t, app, 'plc1');
      await tap(t, app, 'temp');
      await tap(t, app, '500 ms');
      await t.enterText(find.byType(TextFormField).last, '22');
      await tap(t, app, 'Stage');
      expect(staged(app), [
        'edit ${ExplorerApp.temp} poll: 1 s → 500 ms',
        'edit ${ExplorerApp.temp} value: 21.5 → 22',
      ]);
      // the same row again shows the device itself
      await tap(t, app, 'temp');
      expect(find.text('DEVICE'), findsOneWidget);
    });

    testWidgets('the selection: set poll, remove, Esc', (t) async {
      final app = ExplorerApp();
      await app.pump(t);
      await tap(t, app, 'plc1');
      await t.tap(boxes().at(1));
      await t.tap(boxes().at(2));
      await app.settle(t);
      await tap(t, app, 'Set poll…');
      await tap(t, app, '500 ms');
      expect(staged(app), [
        'edit ${ExplorerApp.temp} poll: 1 s → 500 ms',
        'edit ${ExplorerApp.mode} poll: 5 s → 500 ms',
      ]);
      await tap(t, app, 'Remove…');
      expect(staged(app).skip(2), [
        'remove ${ExplorerApp.temp} remove: — → remove',
        'remove ${ExplorerApp.mode} remove: — → remove',
      ]);
      expect(find.text('Clear'), findsNothing);
      // header: every row; Esc clears
      await t.tap(boxes().first);
      await app.settle(t);
      expect(find.text('3 selected'), findsOneWidget);
      await keys(t, app, LogicalKeyboardKey.escape);
      expect(find.text('3 selected'), findsNothing);
    });

    testWidgets('copy: the keys, a key, the value', (t) async {
      final app = ExplorerApp();
      final copied = ExplorerApp.watchClipboard(t);
      await app.pump(t, toasts: true);
      await tap(t, app, 'plc1');

      /// Runs [copy], then finds [said] in a toast before it hides.
      Future<void> says(Future<void> Function() copy, String said) async {
        await copy();
        await t.runAsync(
          () => Future<void>.delayed(const Duration(milliseconds: 10)),
        );
        await t.pump();
        expect(find.text(said), findsOneWidget, reason: said);
        await app.settle(t);
      }

      await says(() => t.tap(find.byTooltip('Copy key').first), 'Key copied');
      await t.tap(boxes().at(1));
      await t.tap(boxes().at(2));
      await app.settle(t);
      await says(() => t.tap(text('Copy keys').first), '2 keys copied');
      await tap(t, app, 'temp');
      Future<void> press(LogicalKeyboardKey key, {bool shift = false}) async {
        await t.sendKeyDownEvent(LogicalKeyboardKey.metaLeft);
        if (shift) {
          await t.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
        }
        await t.sendKeyEvent(key);
        if (shift) {
          await t.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
        }
        await t.sendKeyUpEvent(LogicalKeyboardKey.metaLeft);
      }

      await says(() => press(LogicalKeyboardKey.keyC), 'Value copied');
      await says(
        () => press(LogicalKeyboardKey.keyC, shift: true),
        '2 keys copied',
      );
      expect(copied, [
        ExplorerApp.dev,
        '${ExplorerApp.temp}\n${ExplorerApp.mode}',
        '21.5',
        '${ExplorerApp.temp}\n${ExplorerApp.mode}',
      ]);
    });

    testWidgets('⌘-click marks tree rows, Shift-click checks a range', (
      t,
    ) async {
      final app = ExplorerApp();
      final copied = ExplorerApp.watchClipboard(t);
      await app.pump(t);
      await tap(t, app, 'plc1');
      await t.sendKeyDownEvent(LogicalKeyboardKey.metaLeft);
      await t.tap(text('tcp').first);
      await t.sendKeyUpEvent(LogicalKeyboardKey.metaLeft);
      await app.settle(t);
      await keys(t, app, LogicalKeyboardKey.keyC, meta: true, shift: true);
      expect(copied, ['${ExplorerApp.dev}\n${ExplorerApp.conn}']);
      // Shift-click from the first row to the third: three checked
      await t.tap(boxes().at(1));
      await t.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
      await t.tap(text('alarm').first);
      await t.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
      await app.settle(t);
      expect(find.text('3 selected'), findsOneWidget);
    });

    testWidgets('the node menu picks an action; Copy key', (t) async {
      final app = ExplorerApp();
      final copied = ExplorerApp.watchClipboard(t);
      await app.pump(t);
      await tap(t, app, 'plc1');
      await tap(t, app, 'Actions');
      await tap(t, app, 'Read registers…');
      expect(find.text('Run now'), findsOneWidget);
      await tap(t, app, 'Actions');
      await tap(t, app, 'Copy key');
      expect(copied, [ExplorerApp.dev]);
      // a right click on another row selects it and opens its menu
      final at = t.getCenter(text('tcp').first);
      await t.tapAt(at, buttons: kSecondaryButton);
      await app.settle(t);
      expect(find.text('Add device…'), findsOneWidget);
    });

    testWidgets('a menu waits for its meta; an answer asked over is dropped', (
      t,
    ) async {
      final app = ExplorerApp();
      await app.pump(t);
      app.api.metaDelay = const Duration(seconds: 2);
      // plc1's menu waits for plc1's meta: Actions ▾ spins
      await t.tapAt(t.getCenter(text('plc1').first), buttons: kSecondaryButton);
      await t.pump();
      expect(find.byType(ArcSpinner), findsOneWidget);
      // tcp's menu is asked before plc1's meta answers
      await t.tapAt(t.getCenter(text('tcp').first), buttons: kSecondaryButton);
      await app.settle(t);
      expect(find.byType(ArcSpinner), findsNothing);
      expect(find.text('Add device…'), findsOneWidget);
      expect(find.text('Read registers…'), findsNothing);
    });

    testWidgets('history ranges, audit on a node change', (t) async {
      final app = ExplorerApp();
      await app.pump(t);
      await tap(t, app, 'plc1');
      await tap(t, app, 'temp');
      await tab(t, app, 'History');
      final first = app.calls('history').length;
      expect(first, greaterThan(0));
      await tap(t, app, '24 h');
      final h = app.calls('history');
      expect(h.length, first + 1);
      final from = DateTime.parse(
        '${(h.last.args! as VMap).v['from']}'.replaceAll('"', ''),
      );
      expect(
        ExplorerApp.now.toUtc().difference(from).inMinutes,
        inInclusiveRange(24 * 60 - 1, 24 * 60 + 1),
      );
      await tab(t, app, 'Audit');
      List<Call> tails() => [
        for (final c in app.calls('invoke'))
          if (c.action == 'tail') c,
      ];
      expect(tails(), hasLength(1));
      await tap(t, app, 'tcp');
      expect(tails(), hasLength(2));
    });

    testWidgets('Read again, ⌘J, Edit dataflow', (t) async {
      final app = ExplorerApp();
      await app.pump(t);
      await tap(t, app, 'plc1');
      // the link opc's meta does not answer: `read failed`, Read again
      await tap(t, app, 'opc');
      const opc = '${ExplorerApp.root}/downstream/opc';
      int metas() => [
        for (final c in app.calls('meta'))
          if (c.key == opc) c,
      ].length;
      final before = metas();
      await tap(t, app, 'Read again');
      expect(metas(), before + 1);
      await keys(t, app, LogicalKeyboardKey.keyJ, meta: true);
      expect(find.byType(AssistantDrawerConnector), findsOneWidget);
      await keys(t, app, LogicalKeyboardKey.keyJ, meta: true);
      expect(find.byType(AssistantDrawerConnector), findsNothing);
      await tap(t, app, 'tank');
      await tap(t, app, 'Edit dataflow');
      expect(app.started.whereType<GoAction>(), hasLength(1));
    });
  });

  // Owner request 2026-12-19: the History tab lists the recorded points;
  // the Points tab has a trend icon by a recorded point's name.
  group('recorded points', () {
    Finder trendOf(String key) => find.byKey(ValueKey('trend:$key'));
    final list = find.byKey(const ValueKey('recorded-points'));

    testWidgets('the trend icon shows only by a recorded point', (t) async {
      final semantics = t.ensureSemantics();
      final app = ExplorerApp();
      await app.pump(t);
      await tap(t, app, 'plc1');

      expect(trendOf(ExplorerApp.temp), findsOneWidget);
      expect(trendOf(ExplorerApp.mode), findsNothing);
      expect(trendOf(ExplorerApp.alarm), findsNothing);
      expect(find.bySemanticsLabel('Open the history of temp'), findsOneWidget);
      // its own label above: the tooltip adds none to the semantics, so it
      // is found as the widget it is (`byTooltip` reads the semantics)
      expect(
        find.byWidgetPredicate(
          (w) => w is Tooltip && w.message == 'Open the history of temp',
        ),
        findsOneWidget,
      );
      semantics.dispose();
    });

    testWidgets('the icon opens History with its point picked', (t) async {
      final app = ExplorerApp();
      await app.pump(t);
      await tap(t, app, 'plc1');
      final before = app.calls('history').length;

      await t.tap(trendOf(ExplorerApp.temp));
      await app.settle(t);

      final nodes = app.store.state.nodes;
      expect(nodes.tab, ExplorerTab.history);
      expect(nodes.point, ExplorerApp.temp);
      expect(nodes.selectedNode, ExplorerApp.dev);
      expect(
        [for (final c in app.calls('history').skip(before)) c.key],
        [ExplorerApp.temp],
      );
      expect(find.byType(Trend), findsOneWidget);
      expect(list, findsNothing);
      expect(text('All recorded points'), findsOneWidget);
    });

    testWidgets('a row of the list picks its point; back shows the list', (
      t,
    ) async {
      final app = ExplorerApp();
      await app.pump(t);
      await tap(t, app, 'plc1');
      await tab(t, app, 'History');
      expect(list, findsOneWidget);
      expect(find.byType(Trend), findsNothing);
      // only the recorded point is a row
      expect(find.descendant(of: list, matching: text('mode')), findsNothing);

      await t.tap(find.descendant(of: list, matching: text('temp')));
      await app.settle(t);
      expect(app.store.state.nodes.point, ExplorerApp.temp);
      expect(find.byType(Trend), findsOneWidget);

      await tap(t, app, 'All recorded points');
      expect(app.store.state.nodes.point, isNull);
      expect(list, findsOneWidget);
    });

    testWidgets('a node with no recorded value says how to record one', (
      t,
    ) async {
      final app = ExplorerApp();
      await app.pump(t);
      await tap(t, app, 'tcp');
      await tab(t, app, 'History');
      expect(find.byKey(const ValueKey('no-recorded-points')), findsOneWidget);
      expect(
        text('The historian records no value of this node.'),
        findsOneWidget,
      );
      expect(
        text(
          'To record a value, add it to a watch group on the History '
          'screen.',
        ),
        findsOneWidget,
      );
    });

    testWidgets('without config on sys, ask an administrator', (t) async {
      final app = ExplorerApp(level: 'write');
      await app.pump(t);
      await tap(t, app, 'tcp');
      await tab(t, app, 'History');
      expect(
        text(
          'To record a value, ask an administrator to add it to a watch '
          'group on the History screen.',
        ),
        findsOneWidget,
      );
    });
  });
}
