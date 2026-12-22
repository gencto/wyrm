import 'package:app/mappers/flow_condition_mappers.dart';
import 'package:business/wyrm/mappers/table_blocks.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/cond_match.dart';
import 'package:models/cond_op.dart';
import 'package:models/filter_mode.dart';
import 'package:ui/flows/condition_words.dart';
import 'package:ui/flows/row_value.dart';

/// The conditions of the table blocks between the domain and the builder
/// (flow-editor.md §29): every operator, match and mode crosses both ways,
/// and an operator of a newer engine crosses under its name.
void main() {
  test('every operator crosses and comes back the same', () {
    for (final op in CondOp.values) {
      final ref = CondOperator.of(op).ref;
      expect(ref.op, isNotNull, reason: op.wire);
      expect(condOperatorOf(ref), CondOperator.of(op));
      expect(op.vm.domain, op);
    }
    expect(
      {for (final op in CondOp.values) op.vm},
      ConditionOp.values.toSet(),
    );
  });

  test('an operator this Studio does not know keeps its name', () {
    const near = CondOperator('near');
    expect(near.ref, const OperatorRef.named('near'));
    expect(near.ref.label, 'near');
    expect(condOperatorOf(near.ref), near);
    expect(condOperatorOf(null), CondOperator.none);
  });

  test('match and mode cross both ways', () {
    for (final m in CondMatch.values) {
      expect(m.vm.domain, m);
    }
    for (final m in FilterMode.values) {
      expect(m.vm.domain, m);
    }
  });

  test('what the builder hands on is what the editor writes', () {
    final edits = condEditsOf(const [
      ConditionOneEdit(
        ConditionEdit(
          from: 1,
          column: 'n',
          op: OperatorRef(ConditionOp.between),
          value: ConditionPairEdit('1', '5'),
        ),
      ),
      ConditionGroupEdit(ConditionMatch.any, [
        ConditionEdit(
          column: 'name',
          op: OperatorRef(ConditionOp.oneOf),
          value: ConditionItemsEdit(['a, b', 'c']),
        ),
        ConditionEdit(
          from: 0,
          column: 'x',
          op: OperatorRef.named('near'),
          value: ConditionTextEdit('7'),
        ),
      ]),
    ]);
    expect(edits, [
      CondOneEdit(
        CondEdit(
          from: 1,
          column: 'n',
          op: CondOperator.of(CondOp.between),
          value: const CondPairEdit('1', '5'),
        ),
      ),
      CondGroupEdit(
        CondMatch.any,
        [
          CondEdit(
            column: 'name',
            op: CondOperator.of(CondOp.oneOf),
            value: CondItemsEdit(['a, b', 'c'].lock),
          ),
          const CondEdit(
            from: 0,
            column: 'x',
            op: CondOperator('near'),
            value: CondTextEdit('7'),
          ),
        ].lock,
      ),
    ]);
  });
}
