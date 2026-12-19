import 'package:models/json_value.dart';
import 'package:models/view_compare.dart';
import 'package:models/view_part_state.dart';

import 'view_doc.dart';
import 'view_draft.dart';
import 'view_props.dart';

/// A condition as the builder's form shows it
/// (docs/design/specs/views-builder.md, phase 8): the key read, how it is
/// compared, and the value it is compared with, as typed.
final class ViewConditionForm {
  const ViewConditionForm({
    this.key = '',
    this.compare = ViewCompare.equals,
    this.value = '',
  });

  /// A full key (`wy/…`), or one relative to where the part is
  /// (`{device}/fault`, `fault` in a template). Empty: no condition yet.
  final String key;
  final ViewCompare compare;
  final String value;

  ViewConditionForm withKey(String text) =>
      ViewConditionForm(key: text.trim(), compare: compare, value: value);

  ViewConditionForm withCompare(ViewCompare next) =>
      ViewConditionForm(key: key, compare: next, value: value);

  ViewConditionForm withValue(String text) =>
      ViewConditionForm(key: key, compare: compare, value: text.trim());
}

/// One rule of a part: the state it shows while [when] holds.
final class ViewRuleForm {
  const ViewRuleForm({
    this.when = const ViewConditionForm(value: 'true'),
    this.state = ViewPartState.alarm,
  });

  final ViewConditionForm when;
  final ViewPartState state;
}

/// *Rules* of one part: when it is shown, and the states its rules give
/// it.
final class ViewRulesForm {
  const ViewRulesForm({
    this.show = const ViewConditionForm(),
    this.rules = const [],
    this.states = false,
  });

  /// *Show when*; an empty key: always.
  final ViewConditionForm show;

  /// *State by rule*, the first that holds wins.
  final List<ViewRuleForm> rules;

  /// The part has a state a rule can give (a value, a lamp, a symbol, a
  /// text, a shape, a pipe).
  final bool states;

  /// The condition [at]: a rule's, or *Show when* for null. Null when
  /// there is no such rule.
  ViewConditionForm? conditionAt(int? at) =>
      at == null ? show : rules.elementAtOrNull(at)?.when;

  /// The same form with the condition [at] being [next].
  ViewRulesForm withCondition(int? at, ViewConditionForm next) => at == null
      ? ViewRulesForm(show: next, rules: rules, states: states)
      : _withRule(at, (r) => ViewRuleForm(when: next, state: r.state));

  /// The same form with the rule [at] giving [state].
  ViewRulesForm withState(int at, ViewPartState state) =>
      _withRule(at, (r) => ViewRuleForm(when: r.when, state: state));

  ViewRulesForm _withRule(int at, ViewRuleForm Function(ViewRuleForm) f) =>
      _withRules([...rules]..[at] = f(rules[at]));

  /// The same form with one more rule at the end.
  ViewRulesForm added() => _withRules([...rules, const ViewRuleForm()]);

  /// The same form without the rule [at].
  ViewRulesForm removed(int at) => _withRules([
    for (final (i, r) in rules.indexed)
      if (i != at) r,
  ]);

  ViewRulesForm _withRules(List<ViewRuleForm> next) =>
      ViewRulesForm(show: show, rules: next, states: states);
}

/// The parts a rule gives a state.
const _stated = {'Value', 'Lamp', 'Symbol', 'Text', 'Shape', 'Pipe'};

/// *Rules* of the part [id] of [d]; null for the page's root (it is always
/// shown and has no state) and for a part that is not there.
ViewRulesForm? rulesFormOf(ViewPageDraft d, String id) {
  final part = d.parts[id];
  if (part == null || id == ViewPageDraft.root) {
    return null;
  }
  final states = _stated.contains(partTypeOf(part));
  return ViewRulesForm(
    show: _conditionOf(part.fields['showWhen']) ?? const ViewConditionForm(),
    rules: [
      if (states)
        if (part.fields['rules'] case JsonList(:final items))
          for (final r in items)
            if (r case final JsonMap rule)
              ViewRuleForm(
                when:
                    _conditionOf(rule.fields['when']) ??
                    const ViewConditionForm(),
                state: switch (rule.fields['state']) {
                  JsonText(:final text) =>
                    ViewPartState.fromWire(text) ?? .normal,
                  _ => .normal,
                },
              ),
    ],
    states: states,
  );
}

ViewConditionForm? _conditionOf(JsonValue? v) {
  if (v is! JsonMap) {
    return null;
  }
  final compare =
      ViewCompare.values
          .where((c) => v.fields.containsKey(c.wire))
          .firstOrNull ??
      ViewCompare.equals;
  return ViewConditionForm(
    key: switch (v.fields['path']) {
      JsonText(:final text) => keyOfPath(text),
      _ => '',
    },
    compare: compare,
    value: switch (v.fields[compare.wire]) {
      JsonText(:final text) => text,
      JsonNumber(:final value) => '$value',
      JsonBool(:final value) => '$value',
      _ => '',
    },
  );
}

/// [c] as a document writes it. `above` and `below` take a number (0 for
/// what is none); `equals` and `not` a literal as typed.
Map<String, Object?> _conditionJson(ViewConditionForm c) => {
  'path': bindPathOf(c.key),
  c.compare.wire: switch (c.compare) {
    .equals || .not => literalOf(c.value),
    .above || .below => num.tryParse(c.value.trim()) ?? 0,
  },
};

/// [d] with the part [id] shown and stated as [form] says: its `showWhen`
/// (taken away with an empty key) and its `rules` (taken away with none).
/// A rule whose key is still empty is kept as it is typed; it holds for
/// nothing until it has one.
ViewPageDraft withRulesForm(ViewPageDraft d, String id, ViewRulesForm form) {
  final next = setProp(
    d,
    id,
    'showWhen',
    form.show.key.isEmpty ? null : JsonValue.of(_conditionJson(form.show)),
  );
  if (!form.states) {
    return next;
  }
  return setProp(
    next,
    id,
    'rules',
    form.rules.isEmpty
        ? null
        : JsonValue.of([
            for (final r in form.rules)
              {'when': _conditionJson(r.when), 'state': r.state.wire},
          ]),
  );
}
