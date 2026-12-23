import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/draft.dart';
import 'package:models/draft_fault.dart';
import 'package:models/draft_place.dart';
import 'package:models/view_check_level.dart';

import 'draft_base.dart';

/// What the check of a draft found.
final class DraftChecked {
  const DraftChecked(this.faults, {this.draft, this.base, this.place});

  /// One bad thing, [text], and nothing else to say.
  DraftChecked.bad(String text, {Draft? draft, DraftBase? base})
    : this(
        [DraftFault(level: ViewCheckLevel.bad, text: text)].lock,
        draft: draft,
        base: base,
      );

  /// Everything found, not only the first.
  final IList<DraftFault> faults;

  /// The draft as it was read; null when it is of another shape.
  final Draft? draft;

  /// What it changes, as it is now; null when that was not read.
  final DraftBase? base;

  /// Where a flow was checked.
  final DraftPlace? place;

  /// The draft that may go to the person; null when one of [faults] is bad.
  Draft? get good =>
      faults.any((f) => f.level == ViewCheckLevel.bad) ? null : draft;
}
