import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/forms/action_form.dart';
import 'package:ui/forms/param_form.dart';
import 'package:ui/inputs/switch_row.dart';

import 'frames/harness.dart';

/// Each editor of a [ParamForm] reads its own case of [ParamValue] and
/// reports one; a value of another case shows an empty field.
void main() {
  setUpAll(() => S.load(const Locale('en')));

  Future<void> show(WidgetTester t, ParamFieldVm vm) => t.pumpWidget(
    frame(
      Padding(
        padding: const EdgeInsets.all(20),
        child: ParamField(vm: vm),
      ),
    ),
  );

  ParamFieldVm field(
    ParamKind kind,
    ParamValue value, {
    List<String> choices = const [],
    ValueChanged<ParamValue>? onChanged,
  }) => ParamFieldVm(
    id: 'p',
    label: 'P',
    kind: kind,
    value: value,
    hint: 'none yet',
    choices: choices,
    onChanged: onChanged ?? (_) {},
  );

  testWidgets('a file field shows a file name and nothing else', (t) async {
    await show(t, field(.file, const FileValue('points.csv')));
    expect(find.text('points.csv'), findsOneWidget);

    for (final v in [
      const NoValue(),
      const TextValue('{a: 1}'),
      const NumberValue(1),
      const FlagValue(on: true),
    ]) {
      await show(t, field(.file, v));
      expect(find.text('none yet'), findsOneWidget, reason: '$v');
    }
  });

  testWidgets('a choice shows one of its choices and nothing else', (t) async {
    await show(t, field(.choice, const TextValue('b'), choices: ['a', 'b']));
    expect(find.text('b'), findsOneWidget);

    for (final v in [
      const TextValue('c'),
      const NumberValue(0),
      const NoValue(),
    ]) {
      await show(t, field(.choice, v, choices: ['a', 'b']));
      expect(
        t
            .widget<DropdownButtonFormField<String>>(
              find.byType(DropdownButtonFormField<String>),
            )
            .initialValue,
        isNull,
        reason: '$v',
      );
    }
  });

  testWidgets('a typed field reports a typed value', (t) async {
    final got = <ParamValue>[];
    await show(t, field(.number, const NumberValue(5), onChanged: got.add));
    expect(find.text('5'), findsOneWidget);
    await t.enterText(find.byType(TextFormField), '12.5');
    await t.enterText(find.byType(TextFormField), '-');
    await t.enterText(find.byType(TextFormField), '');
    expect(got, const [NumberValue(12.5), TextValue('-'), NoValue()]);

    got.clear();
    await show(t, field(.text, const TextValue('plc1'), onChanged: got.add));
    await t.enterText(find.byType(TextFormField), 'plc2');
    expect(got, const [TextValue('plc2')]);

    got.clear();
    await show(
      t,
      field(.toggle, const FlagValue(on: false), onChanged: got.add),
    );
    await t.tap(find.byType(AppSwitch));
    expect(got, const [FlagValue(on: true)]);
  });

  testWidgets('a form submits typed values by field id', (t) async {
    Map<String, ParamValue>? sent;
    await t.pumpWidget(
      frame(
        ActionForm(
          fields: [
            field(.text, const TextValue('plc1')),
            ParamFieldVm(
              id: 'port',
              label: 'Port',
              kind: .number,
              value: const NumberValue(502),
              onChanged: (_) {},
            ),
            ParamFieldVm(
              id: 'on',
              label: 'On',
              kind: .toggle,
              value: const FlagValue(on: true),
              onChanged: (_) {},
            ),
            ParamFieldVm(
              id: 'file',
              label: 'File',
              kind: .file,
              onChanged: (_) {},
            ),
          ],
          submit: 'Send',
          onSubmit: (v) {
            sent = v;
            return null;
          },
        ),
      ),
    );
    await t.tap(find.text('Send'));
    await t.pump();
    expect(sent, {
      'p': const TextValue('plc1'),
      'port': const NumberValue(502),
      'on': const FlagValue(on: true),
      'file': const NoValue(),
    });
  });

  testWidgets('an optional field of an edit is cleared and given back', (
    t,
  ) async {
    Map<String, ParamValue>? sent;
    ParamFieldVm limit({bool clearable = true}) => ParamFieldVm(
      id: 'max',
      label: 'Max',
      kind: .number,
      value: const NumberValue(5),
      clearable: clearable,
      onChanged: (_) {},
    );
    Future<void> form(List<ParamFieldVm> fields) => t.pumpWidget(
      frame(
        ActionForm(
          fields: fields,
          submit: 'Edit',
          onSubmit: (v) {
            sent = v;
            return null;
          },
        ),
      ),
    );
    await form([
      limit(),
      ParamFieldVm(
        id: 'source',
        label: 'Source',
        kind: .text,
        value: const TextValue('a'),
        required: true,
        onChanged: (_) {},
      ),
    ]);
    // a required field has no Clear
    expect(find.text(S.current.paramClear), findsOneWidget);

    await t.tap(find.text(S.current.paramClear));
    await t.pump();
    expect(find.text(S.current.paramCleared), findsOneWidget);
    expect(find.text('5'), findsNothing);
    await t.tap(find.text('Edit'));
    await t.pump();
    expect(sent?['max'], const ClearedValue(NumberValue(5)));

    // Undo gives the field back as it was
    await t.tap(find.text(S.current.paramUndoClear));
    await t.pump();
    expect(find.text(S.current.paramCleared), findsNothing);
    expect(find.text('5'), findsOneWidget);
    await t.tap(find.text('Edit'));
    await t.pump();
    expect(sent?['max'], const NumberValue(5));

    // a field that cannot be cleared shows no Clear
    await form([limit(clearable: false)]);
    expect(find.text(S.current.paramClear), findsNothing);
  });
}
