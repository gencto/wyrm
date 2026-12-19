/// How current a broker answer that Studio shows is
/// (docs/design/specs/offline.md §2).
enum Freshness {
  /// Its site answers now: the value is the last the broker sent.
  live,

  /// The last answer Studio holds, from before the gateway socket was lost
  /// or the site went away, or from the cache: shown with its mark and its
  /// age, never as current.
  stale,

  /// Nothing is known: no answer was ever held, or what was held cannot
  /// say the state now (a status read from a stale value).
  unknown,
}
