import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/draft_fault.dart';

/// What the author of a draft is told (`{ok, id?, faults}` of
/// `contracts/studio/calls.json`): the chat's calls and the tools of
/// Studio's MCP server write it out.
sealed class DraftAnswer {
  const DraftAnswer(this.faults);

  /// Everything found, not only the first.
  final IList<DraftFault> faults;
}

/// The draft waits for the person under [id]; [faults] are warnings.
final class DraftTaken extends DraftAnswer {
  const DraftTaken(this.id, super.faults);

  final String id;
}

/// The draft is not in the inbox: one of [faults] at least is bad.
final class DraftRefused extends DraftAnswer {
  const DraftRefused(super.faults);
}
