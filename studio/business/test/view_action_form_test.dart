// *On press* of the builder (docs/design/specs/views-builder.md, phase 7):
// a part's action read as a form and written back as the document's JSON.
import 'package:business/wyrm/decode/view_action_form.dart';
import 'package:business/wyrm/decode/view_draft.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/view_action_kind.dart';

import 'support/view_samples.dart';

void main() {
  ViewPageDraft withButton() => addPart(emptyGridPage('p'), 'Button')!.draft;

  Map<Object?, Object?> raw(ViewPageDraft d, String id) => d.parts[id]!.raw;

  test('the samples read: a card opens, a slider and a button write', () {
    final plant = pageDraftOf(viewSample('demo-plant.a2ui.jsonl'))!;
    final card = actionFormOf(plant, 'device_card')!;
    expect(
      (card.kind, card.page, card.asks),
      (ViewActionKind.open, 'device', false),
    );
    final slider = actionFormOf(plant, 'dev_sp')!;
    expect(
      (slider.kind, slider.key, slider.value),
      (ViewActionKind.set, 'sp', r'$value'),
    );
    final button = actionFormOf(plant, 'dev_reset')!;
    expect(button.key, 'wy/plant/downstream/s7/plc1/cpu/mw');
    expect((button.value, button.confirm), ('0', 'Write 0 to MW10 on plc1?'));
    expect(actionFormOf(plant, 'title'), isNull);
  });

  test('a form written and read back is the same form', () {
    final plant = pageDraftOf(viewSample('demo-plant.a2ui.jsonl'))!;
    for (final id in ['device_card', 'dev_sp', 'dev_reset']) {
      final form = actionFormOf(plant, id)!;
      final again = withActionForm(
        plant,
        id,
        form,
        params: [
          if (form.kind == ViewActionKind.open) 'device',
        ],
      );
      expect(raw(again, id), raw(plant, id), reason: id);
    }
  });

  test(r'set: a full key is a text, a relative one a path with $key', () {
    final d = withButton();
    var form = actionFormOf(d, 'button1')!;
    expect(form.kind, isNull);
    form = form
        .withKind(ViewActionKind.set)
        .withField(.key, 'wy/plant/a/sp')
        .withField(.value, '22.5')
        .withField(.confirm, 'Write it?')
        .withField(.enabledPath, 'wy/plant/a/run')
        .withField(.enabledEquals, 'false');
    var done = withActionForm(d, 'button1', form);
    expect(raw(done, 'button1')['action'], {
      'event': {
        'name': 'wyrm.set',
        'context': {'key': 'wy/plant/a/sp', 'value': 22.5},
      },
    });
    expect(raw(done, 'button1')['confirm'], 'Write it?');
    // A full key is an absolute path: the page reads it.
    expect(raw(done, 'button1')['enabledWhen'], {
      'path': '/wy/plant/a/run',
      'equals': false,
    });
    expect(actionFormOf(done, 'button1')!.enabledPath, 'wy/plant/a/run');

    done = withActionForm(done, 'button1', form.withField(.key, '{pump}/sp'));
    expect(
      (raw(done, 'button1')['action']! as Map)['event'],
      containsPair('context', {
        'key': {'path': r'{pump}/sp/$key'},
        'value': 22.5,
      }),
    );
  });

  test('invoke and open; nothing takes all of it away', () {
    final d = withButton();
    final form = actionFormOf(d, 'button1')!;
    final invoke = withActionForm(
      d,
      'button1',
      form
          .withKind(ViewActionKind.invoke)
          .withField(.key, 'wy/plant/a/pump1')
          .withField(.action, 'start'),
    );
    expect(raw(invoke, 'button1')['action'], {
      'event': {
        'name': 'wyrm.invoke',
        'context': {'key': 'wy/plant/a/pump1', 'action': 'start'},
      },
    });
    final open = withActionForm(
      d,
      'button1',
      form.withKind(ViewActionKind.open).withField(.page, 'device'),
      params: ['device'],
    );
    expect(
      (raw(open, 'button1')['action']! as Map)['event'],
      containsPair('context', {
        'page': 'device',
        'params': {
          'device': {'path': r'$key'},
        },
      }),
    );
    final none = withActionForm(invoke, 'button1', form);
    expect(raw(none, 'button1').containsKey('action'), isFalse);
  });

  test('a control that writes starts with its own new value', () {
    final form = const ViewActionForm().withKind(ViewActionKind.set);
    expect(form.value, r'$value');
  });
}
