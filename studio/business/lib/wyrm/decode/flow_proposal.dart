import 'package:models/draft_change.dart';
import 'package:models/json_value.dart';

import '../calls.dart';
import '../drafts/draft_base.dart';
import 'decoded.dart';
import 'draft_texts.dart';
import 'flow_def.dart';

/// The flow of a draft as the editor opens it, and the definition Deploy
/// then writes: the checks and the screen look at that one, not at what the
/// author wrote, so what is shown is what is deployed.
final class DraftFlowDef {
  const DraftFlowDef(this.read, this.def);

  final FlowRead read;
  final JsonMap def;
}

/// [c] on top of the flow as it is ([base]).
Decoded<DraftFlowDef> flowProposalOf(FlowDraftChange c, DraftBaseFlow base) {
  final json = flowDefOf(
    c.def,
    c.id,
    base: base.version,
    layout: flowLayoutOf(base.def),
  );
  return switch (flowReadOf(c.id, valueOf(json))) {
    Valid(:final value) => switch (JsonValue.of(
      defJsonOf(value.draft, base.version + 1),
    )) {
      final JsonMap def => Valid(DraftFlowDef(value, def)),
      _ => const Invalid('flow def', '', 'not a map'),
    },
    Invalid(:final field, :final reason) => Invalid('flow def', field, reason),
  };
}
