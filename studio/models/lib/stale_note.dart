import 'package:freezed_annotation/freezed_annotation.dart';

import 'stale_reason.dart';

part 'stale_note.freezed.dart';

/// What the shell's banner tells while what the site on screen shows is
/// not live (docs/design/specs/offline.md §2): why, since when, and the
/// time its age is told at (`clock.now`).
@freezed
abstract class StaleNote with _$StaleNote {
  const factory StaleNote({
    required StaleReason reason,

    /// Since when it is stale; null when not known.
    DateTime? since,

    /// The time the age is told at.
    DateTime? now,
  }) = _StaleNote;
}
