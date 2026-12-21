import 'package:equatable/equatable.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/flow_block.dart';
import 'package:models/flow_draft.dart';
import 'package:models/flow_problem.dart';

import '../flow_each.dart';
import '../mappers/flow_blocks.dart';

/// One item of an instance's list in the inspector: its text, what is
/// wrong with it by the engine's rules, and the engine's own words on it
/// from the last check.
final class EachItemView extends Equatable {
  const EachItemView(this.item, {this.problem, this.refusal});

  final String item;
  final EachItemProblem? problem;
  final String? refusal;

  @override
  List<Object?> get props => [item, problem, refusal];
}

/// The `Each` section of the inspector of an instance of a custom block
/// (flow-editor.md §31): whether the instance is made once per item, its
/// list, the block input that takes the item, and what is wrong.
final class EachSectionView extends Equatable {
  const EachSectionView({
    required this.on,
    this.items = const IListConst([]),
    this.input,
    this.inputs = const IListConst([]),
    this.inputProblem,
    this.inputRefusal,
    this.place,
    this.tooMany = false,
    this.dangling = 0,
    this.refusals = const IListConst([]),
  });

  /// The instance has the key `each`.
  final bool on;

  /// The list: copy `n` is `items[n]`.
  final IList<EachItemView> items;

  /// The block input that takes the item; null: none.
  final String? input;

  /// The inputs that may take it ([eachInputsOf]).
  final IList<String> inputs;
  final EachInputProblem? inputProblem;

  /// The engine's words on `input`.
  final String? inputRefusal;

  /// Why no instance here takes a list at all.
  final EachPlaceProblem? place;

  /// More than [eachMaxItems] items.
  final bool tooMany;

  /// How many wires name a copy the list does not have.
  final int dangling;

  /// The engine's words on the list as a whole.
  final IList<String> refusals;

  @override
  List<Object?> get props => [
    on,
    items,
    input,
    inputs,
    inputProblem,
    inputRefusal,
    place,
    tooMany,
    dangling,
    refusals,
  ];
}

/// The `Each` section of block [b] of the canvas draft [d]; null when [b]
/// is no instance of a custom block, or the broker has no custom blocks.
///
/// [flow] is the flow itself and [inside] the custom block whose inside
/// the canvas shows (null on the flow's own level): where a list is
/// refused ([eachPlaceProblemOf]). [engineId] is the id the engine names
/// [b] by, and [problems] what its last check said.
EachSectionView? eachSectionOf(
  FlowDraft d,
  FlowBlock b, {
  required FlowDraft? flow,
  required String? inside,
  required String? engineId,
  required IList<FlowProblem> problems,
  required bool customBlocks,
}) {
  if (!customBlocks || !isInstance(b.type)) {
    return null;
  }
  final each = eachOf(b);
  final place = flow == null ? null : eachPlaceProblemOf(flow, inside);
  if (each == null) {
    return EachSectionView(on: false, place: place);
  }
  final said = eachRefusalsOf(problems, engineId ?? b.id);
  final wrong = eachItemProblems(each.items);
  return EachSectionView(
    on: true,
    items: [
      for (final (i, item) in each.items.indexed)
        EachItemView(item, problem: wrong[i], refusal: said.items[i]),
    ].lock,
    input: each.input,
    inputs: eachInputsOf(d, b).lock,
    inputProblem: eachInputProblemOf(d, b, each),
    inputRefusal: said.input,
    place: place,
    tooMany: each.items.length > eachMaxItems,
    dangling: danglingWiresOf(d, b.id),
    refusals: said.whole,
  );
}
