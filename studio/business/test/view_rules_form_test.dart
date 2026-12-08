// *Rules* of the builder (docs/design/specs/views-builder.md, phase 8): a
// part's `showWhen` and `rules` read as a form and written back as the
// document's JSON.
import 'package:business/wyrm/decode/view_doc.dart';
import 'package:business/wyrm/decode/view_draft.dart';
import 'package:business/wyrm/decode/view_rules_form.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/json_value.dart';
import 'package:models/view_compare.dart';
import 'package:models/view_part_state.dart';

void main() {
  ViewPageDraft withPart(String type) =>
      addPart(emptyGridPage('p'), type)!.draft;

  Map<Object?, Object?> raw(ViewPageDraft d, String id) => d.parts[id]!.raw;

  test('a part without rules: an empty form; the root has none', () {
    final d = withPart('Value');
    final form = rulesFormOf(d, 'value1')!;
    expect((form.show.key, form.rules.length, form.states), ('', 0, true));
    expect(rulesFormOf(d, ViewPageDraft.root), isNull);
    expect(rulesFormOf(d, 'nothing'), isNull);
    // A button is shown or not; it has no state a rule gives.
    expect(rulesFormOf(withPart('Button'), 'button1')!.states, isFalse);
    // An empty form writes nothing.
    expect(withRulesForm(d, 'value1', form), d);
  });

  test('Show when: a full key is absolute, the value a literal', () {
    final d = withPart('Button');
    var form = rulesFormOf(d, 'button1')!;
    form = form.withCondition(
      null,
      form.show.withKey(' wy/plant/a/fault ').withValue('true'),
    );
    var done = withRulesForm(d, 'button1', form);
    expect(raw(done, 'button1')['showWhen'], {
      'path': '/wy/plant/a/fault',
      'equals': true,
    });
    expect(raw(done, 'button1').containsKey('rules'), isFalse);

    // Read back as typed, then compared another way: one comparison stays.
    form = rulesFormOf(done, 'button1')!;
    expect(
      (form.show.key, form.show.compare, form.show.value),
      ('wy/plant/a/fault', ViewCompare.equals, 'true'),
    );
    done = withRulesForm(
      done,
      'button1',
      form.withCondition(
        null,
        form.show.withCompare(ViewCompare.above).withValue('80'),
      ),
    );
    expect(raw(done, 'button1')['showWhen'], {
      'path': '/wy/plant/a/fault',
      'above': 80,
    });

    // A key of the page's variable, and of a template, stay relative.
    for (final key in ['{pump}/fault', 'fault']) {
      final rel = withRulesForm(
        d,
        'button1',
        form.withCondition(null, form.show.withKey(key)),
      );
      expect((raw(rel, 'button1')['showWhen']! as Map)['path'], key);
    }

    // An empty key takes it away.
    done = withRulesForm(
      done,
      'button1',
      form.withCondition(null, form.show.withKey('')),
    );
    expect(raw(done, 'button1').containsKey('showWhen'), isFalse);
  });

  test('above and below write a number; what is none is 0', () {
    final d = withPart('Text');
    final form = rulesFormOf(d, 'text1')!;
    final done = withRulesForm(
      d,
      'text1',
      form.withCondition(
        null,
        const ViewConditionForm(
          key: 'wy/a',
          compare: ViewCompare.below,
          value: 'cold',
        ),
      ),
    );
    expect(raw(done, 'text1')['showWhen'], {'path': '/wy/a', 'below': 0});
  });

  test('rules: added, edited, removed, in order', () {
    final d = withPart('Value');
    var form = rulesFormOf(d, 'value1')!.added().added();
    form = form
        .withCondition(0, form.rules[0].when.withKey('wy/plant/a/fault'))
        .withCondition(
          1,
          form.rules[1].when
              .withKey('wy/plant/a/temp')
              .withCompare(ViewCompare.above)
              .withValue('80.5'),
        )
        .withState(1, ViewPartState.warn);
    var done = withRulesForm(d, 'value1', form);
    expect(raw(done, 'value1')['rules'], [
      {
        'when': {'path': '/wy/plant/a/fault', 'equals': true},
        'state': 'alarm',
      },
      {
        'when': {'path': '/wy/plant/a/temp', 'above': 80.5},
        'state': 'warn',
      },
    ]);

    // Written and read back: the same document.
    final again = rulesFormOf(done, 'value1')!;
    expect(withRulesForm(done, 'value1', again), done);
    expect(again.rules.map((r) => r.state), [
      ViewPartState.alarm,
      ViewPartState.warn,
    ]);

    done = withRulesForm(done, 'value1', again.removed(0));
    expect((raw(done, 'value1')['rules']! as List).single, {
      'when': {'path': '/wy/plant/a/temp', 'above': 80.5},
      'state': 'warn',
    });
    done = withRulesForm(
      done,
      'value1',
      rulesFormOf(done, 'value1')!.removed(0),
    );
    expect(raw(done, 'value1').containsKey('rules'), isFalse);
  });

  test('a rule without a key is kept, and the checks name it', () {
    final d = withPart('Lamp');
    final done = withRulesForm(d, 'lamp1', rulesFormOf(d, 'lamp1')!.added());
    expect(rulesFormOf(done, 'lamp1')!.rules.single.when.key, '');
    final bindings = bindingsOf(parseViewDoc(pageDraftText(done)));
    expect(bindings.faults['lamp1'], contains('empty'));
    expect(bindings.keys, isEmpty);
  });

  test('the keys of showWhen and of rules are read by the page', () {
    var d = withPart('Value');
    final form = rulesFormOf(d, 'value1')!.added();
    d = withRulesForm(
      d,
      'value1',
      form
          .withCondition(null, form.show.withKey('wy/plant/a/run'))
          .withCondition(0, form.rules[0].when.withKey('wy/plant/a/fault')),
    );
    final bindings = bindingsOf(parseViewDoc(pageDraftText(d)));
    expect(bindings.faults, isEmpty);
    expect(bindings.keys, {'wy/plant/a/run', 'wy/plant/a/fault'});
  });

  test('a document written by hand: an unknown state reads as normal', () {
    final d = setProp(
      withPart('Text'),
      'text1',
      'rules',
      JsonValue.of(const [
        {
          'when': {'path': '/wy/a', 'not': 'auto'},
          'state': 'purple',
        },
      ]),
    );
    final rule = rulesFormOf(d, 'text1')!.rules.single;
    expect(
      (rule.when.key, rule.when.compare, rule.when.value, rule.state),
      ('wy/a', ViewCompare.not, 'auto', ViewPartState.normal),
    );
  });
}
