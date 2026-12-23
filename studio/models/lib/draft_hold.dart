/// Why *Accept* of a draft waits.
enum DraftHold {
  /// What it was made from changed since: ask again, or replace anyway.
  stale,

  /// The flow editor holds changes nobody deployed.
  flowBusy,

  /// The flow was checked on another site than the one on screen.
  otherSite,
}
