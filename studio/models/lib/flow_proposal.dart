import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';

import 'flow_draft.dart';
import 'flow_target.dart';

part 'flow_proposal.freezed.dart';

/// The flow a `deploy` step of an agent plan puts in place (ADR 0049,
/// amendment 2026-12-23): what the person reads before approving it, and
/// its definition.
@freezed
abstract class FlowProposal with _$FlowProposal {
  const factory FlowProposal({
    required String id,

    /// How many blocks it has.
    required int blocks,

    /// The deployed version it was written on; null: a new flow.
    int? base,

    /// The earlier version it brings back.
    int? restores,

    /// Everything it writes or invokes.
    @Default(IListConst([])) IList<FlowTarget> targets,

    /// Every key expression it reads.
    @Default(IListConst([])) IList<String> sources,

    /// The definition as it is sent.
    @Default(IMapConst({})) IMap<String, Object?> def,

    /// [def] as the flow editor draws it; null when Studio cannot
    /// ([unreadable] names the field).
    FlowDraft? draft,

    /// The blocks of [draft] whose place the definition gives.
    @Default(ISetConst({})) ISet<String> placed,
    String? unreadable,
  }) = _FlowProposal;
}
