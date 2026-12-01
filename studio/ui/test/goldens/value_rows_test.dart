import 'dart:io';

import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/forms/param_form.dart';
import 'package:ui/theme/common.dart';

import '../frames/harness.dart';

/// A map parameter with a list inside, as a form draws it (#181): rows of
/// typed fields, a key per field, the nested list indented under its row.
/// In the dark and the light theme.
void main() {
  if (!Platform.isMacOS) {
    test('goldens', () {}, skip: 'goldens are compared on macOS');
    return;
  }
  setUpAll(() => S.load(const Locale('en')));

  Widget form() => Padding(
    padding: const EdgeInsets.all(24),
    child: SizedBox(
      width: 560,
      child: ParamForm(
        fields: [
          ParamFieldVm(
            id: 'mapping',
            label: 'Mapping',
            kind: ParamKind.map,
            value: MapValue(
              [
                const MapField('host', TextValue('plc-7')),
                const MapField('port', NumberValue(502)),
                const MapField('enabled', FlagValue(on: true)),
                MapField(
                  'registers',
                  ListValue(
                    const [NumberValue(40001), NumberValue(40002)].lock,
                  ),
                ),
                const MapField('note', NoValue()),
              ].lock,
            ),
            onChanged: (_) {},
          ),
          ParamFieldVm(
            id: 'tags',
            label: 'Tags',
            kind: ParamKind.list,
            onChanged: (_) {},
          ),
        ],
      ),
    ),
  );

  Future<void> shoot(WidgetTester t, String name, {ThemeData? theme}) async {
    t.view.physicalSize = const Size(640, 640);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(frame(form(), theme: theme));
    await t.pump();
    await expectLater(find.byType(MaterialApp), matchesGoldenFile('$name.png'));
  }

  testWidgets('a map with a list inside', (t) => shoot(t, 'value_rows'));
  testWidgets(
    'a map with a list inside, light',
    (t) => shoot(t, 'value_rows_light', theme: lightTheme()),
  );
}
