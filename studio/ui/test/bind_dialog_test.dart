// *Bind* (docs/design/specs/views-builder.md, phase 6): the tree opens as
// it is read, a value is picked, and the key is the one the page writes.
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/inputs/switch_row.dart';
import 'package:ui/overlays/bind_dialog.dart';
import 'package:ui/theme/common.dart';

const _sim = 'wy/plant/downstream/bacnet/sim';

Future<List<BindNodeVm>> _load(String key) async => switch (key) {
  'wy/plant' => const [BindNodeVm(key: _sim, name: 'sim', opens: true)],
  _sim => const [
    BindNodeVm(key: '$_sim/d1', name: 'd1', opens: true),
  ],
  '$_sim/d1' => const [
    BindNodeVm(key: '$_sim/d1/temp', name: 'temp', type: 'number'),
    BindNodeVm(
      key: '$_sim/d1/sp',
      name: 'sp',
      type: 'number',
      writable: true,
    ),
  ],
  _ => throw StateError('no answer'),
};

void main() {
  setUpAll(() => S.load(const Locale('en')));

  Future<BindAnswer?> Function() open(
    WidgetTester tester, {
    String? bound,
  }) {
    BindAnswer? answer;
    var done = false;
    return () async {
      tester.view
        ..devicePixelRatio = 1
        ..physicalSize = const Size(1200, 900);
      addTearDown(tester.view.reset);
      await tester.pumpWidget(
        MaterialApp(
          theme: darkTheme(),
          home: Builder(
            builder: (context) => TextButton(
              onPressed: () async {
                answer = await BindDialog.ask(
                  context,
                  title: 'Bind value of value1',
                  root: 'wy/plant',
                  load: _load,
                  relative: (key) => key.startsWith('$_sim/d1/')
                      ? '{device}/${key.split('/').last}'
                      : null,
                  bound: bound,
                );
                done = true;
              },
              child: const Text('open'),
            ),
          ),
        ),
      );
      if (!done) {
        await tester.tap(find.text('open'));
        await tester.pumpAndSettle();
      }
      return answer;
    };
  }

  testWidgets('a value picked under a variable binds relative to it', (
    tester,
  ) async {
    final dialog = open(tester);
    await dialog();
    expect(find.text('Bind'), findsOneWidget);
    await tester.tap(find.text('sim'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('d1'));
    await tester.pumpAndSettle();
    expect(find.text('number · writable'), findsOneWidget);

    await tester.tap(find.text('temp'));
    await tester.pump();
    expect(find.text('Key: {device}/temp'), findsOneWidget);
    await tester.tap(find.byType(AppSwitch));
    await tester.pump();
    expect(find.text('Key: $_sim/d1/temp'), findsOneWidget);
    await tester.tap(find.byType(AppSwitch));
    await tester.pump();

    await tester.tap(find.text('Bind'));
    await tester.pumpAndSettle();
    final answer = await dialog();
    expect((answer?.key, answer?.remove), ('{device}/temp', false));
  });

  testWidgets('a bound property can be let go', (
    tester,
  ) async {
    final dialog = open(tester, bound: '$_sim/d1/temp');
    await dialog();
    await tester.tap(find.text('Remove the binding'));
    await tester.pumpAndSettle();
    expect((await dialog())?.remove, isTrue);
  });
}
