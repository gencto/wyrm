/// Why what the site on screen shows is not live
/// (docs/design/specs/offline.md §2).
enum StaleReason {
  /// The gateway socket is lost (case A).
  lost,

  /// The gateway answers, the site's broker does not (case B).
  away,

  /// It came from the answer cache and is read again.
  cached,
}
