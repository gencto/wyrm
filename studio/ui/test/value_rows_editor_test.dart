import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/forms/action_form.dart';
import 'package:ui/forms/param_form.dart';
import 'package:ui/forms/value_rows_editor.dart';
import 'package:ui/inputs/switch_row.dart';

import 'frames/harness.dart';

/// A list or a map parameter is edited as rows of typed fields (#181):
/// each row its own kind, nested rows for a list or a map inside.
void main() {
  setUpAll(() => S.load(const Locale('en')));

  Future<List<ParamValue>> show(
    WidgetTester t,
    ParamValue value, {
    bool map = false,
    int depth = 0,
  }) async {
    final got = <ParamValue>[];
    await t.pumpWidget(
      frame(
        SingleChildScrollView(
          child: SizedBox(
            width: 600,
            child: ValueRowsEditor(
              value: value,
              map: map,
              depth: depth,
              onChanged: got.add,
            ),
          ),
        ),
      ),
    );
    return got;
  }

  testWidgets('a list: its items as fields of their kind', (t) async {
    final got = await show(
      t,
      ListValue(
        const [TextValue('a'), NumberValue(2), FlagValue(on: true)].lock,
      ),
    );
    expect(find.widgetWithText(TextFormField, 'a'), findsOneWidget);
    expect(find.widgetWithText(TextFormField, '2'), findsOneWidget);
    expect(find.byType(AppSwitch), findsOneWidget);

    await t.enterText(find.widgetWithText(TextFormField, '2'), '3.5');
    expect(
      got.last,
      ListValue(
        const [TextValue('a'), NumberValue(3.5), FlagValue(on: true)].lock,
      ),
    );

    await t.tap(find.text('Add item'));
    await t.pump();
    expect(got.last, isA<ListValue>());
    expect((got.last as ListValue).items.last, const TextValue(''));

    await t.tap(find.byTooltip('Remove').first);
    await t.pump();
    expect(
      got.last,
      ListValue(
        const [NumberValue(3.5), FlagValue(on: true), TextValue('')].lock,
      ),
    );
  });

  testWidgets('a map: a key per field, a nested list edited inside', (
    t,
  ) async {
    final got = await show(
      t,
      MapValue(
        [
          const MapField('host', TextValue('plc1')),
          MapField('ports', ListValue(const [NumberValue(502)].lock)),
        ].lock,
      ),
      map: true,
    );
    expect(find.widgetWithText(TextFormField, 'host'), findsOneWidget);
    expect(find.widgetWithText(TextFormField, '502'), findsOneWidget);
    expect(find.byType(ValueRowsEditor), findsNWidgets(2));

    await t.enterText(find.widgetWithText(TextFormField, '502'), '503');
    expect(
      got.last,
      MapValue(
        [
          const MapField('host', TextValue('plc1')),
          MapField('ports', ListValue(const [NumberValue(503)].lock)),
        ].lock,
      ),
    );

    await t.enterText(find.widgetWithText(TextFormField, 'host'), 'address');
    expect((got.last as MapValue).fields.first.key, 'address');
  });

  testWidgets('a row changes kind: its value becomes one of that kind', (
    t,
  ) async {
    final got = await show(t, ListValue(const [TextValue('7')].lock));
    await t.tap(find.text('text'));
    await t.pumpAndSettle();
    await t.tap(find.text('number').last);
    await t.pumpAndSettle();
    expect(got.last, ListValue(const [NumberValue(7)].lock));

    await t.tap(find.text('number'));
    await t.pumpAndSettle();
    await t.tap(find.text('map').last);
    await t.pumpAndSettle();
    expect(got.last, ListValue(const [MapValue(IListConst([]))].lock));
    expect(find.text('No fields'), findsOneWidget);
  });

  testWidgets('past the depth bound a nested value is kept, not edited', (
    t,
  ) async {
    final got = await show(
      t,
      ListValue(
        [
          ListValue(const [NumberValue(1)].lock),
        ].lock,
      ),
      depth: ValueRowsEditor.maxDepth,
    );
    expect(
      find.text('Nested too deep to edit here; kept as it is'),
      findsOneWidget,
    );
    expect(find.byType(ValueRowsEditor), findsOneWidget);
    expect(got, isEmpty);
  });

  group('a map row needs a key of its own (no row is ever dropped)', () {
    ActionForm form(ParamValue value, List<Map<String, ParamValue>> sent) =>
        ActionForm(
          fields: [
            ParamFieldVm(
              id: 'm',
              label: 'M',
              kind: ParamKind.map,
              value: value,
              required: true,
              onChanged: (_) {},
            ),
          ],
          submit: 'Send',
          onSubmit: (v) {
            sent.add(v);
            return null;
          },
        );

    Future<void> showForm(
      WidgetTester t,
      ParamValue value,
      List<Map<String, ParamValue>> sent,
    ) => t.pumpWidget(
      frame(
        SingleChildScrollView(
          child: SizedBox(width: 600, child: form(value, sent)),
        ),
      ),
    );

    Future<void> send(WidgetTester t) async {
      await t.tap(find.text('Send'));
      await t.pump();
    }

    testWidgets('an empty key: the row says so, the submit waits', (
      t,
    ) async {
      final sent = <Map<String, ParamValue>>[];
      await showForm(
        t,
        MapValue(const [MapField('a', TextValue('x'))].lock),
        sent,
      );
      await t.tap(find.text('Add field'));
      await t.pump();
      expect(find.text('Name this field: a field needs a key'), findsOneWidget);
      await send(t);
      expect(sent, isEmpty, reason: 'nothing is sent in part');

      await t.enterText(find.widgetWithText(TextFormField, 'Key').last, 'b');
      await t.pump();
      expect(find.text('Name this field: a field needs a key'), findsNothing);
      await send(t);
      expect(
        sent.single['m'],
        MapValue(
          const [
            MapField('a', TextValue('x')),
            MapField('b', TextValue('')),
          ].lock,
        ),
      );
    });

    testWidgets('a key twice: both rows say so, the submit waits', (t) async {
      final sent = <Map<String, ParamValue>>[];
      await showForm(
        t,
        MapValue(
          const [
            MapField('a', NumberValue(1)),
            MapField('b', NumberValue(2)),
          ].lock,
        ),
        sent,
      );
      await t.enterText(find.widgetWithText(TextFormField, 'b'), 'a');
      await t.pump();
      expect(
        find.text('The key “a” is used by another field'),
        findsNWidgets(2),
      );
      await send(t);
      expect(sent, isEmpty);

      await t.enterText(find.widgetWithText(TextFormField, 'a').last, 'c');
      await t.pump();
      await send(t);
      expect(
        sent.single['m'],
        MapValue(
          const [
            MapField('a', NumberValue(1)),
            MapField('c', NumberValue(2)),
          ].lock,
        ),
      );
    });

    testWidgets('a field keyed "" that came with the map is shown, not lost', (
      t,
    ) async {
      final got = await show(
        t,
        MapValue(
          const [
            MapField('', NumberValue(1)),
            MapField('a', TextValue('x')),
          ].lock,
        ),
        map: true,
      );
      expect(find.text('Name this field: a field needs a key'), findsOneWidget);
      await t.enterText(find.widgetWithText(TextFormField, 'x'), 'y');
      expect(
        got.last,
        MapValue(
          const [
            MapField('', NumberValue(1)),
            MapField('a', TextValue('y')),
          ].lock,
        ),
        reason: 'the row keyed "" stays',
      );
      expect(got.last.sendable, isFalse);
    });
  });
}
