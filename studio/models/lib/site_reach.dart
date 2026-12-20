/// Whether a site's broker answers, as far as Studio can tell now
/// (docs/design/specs/offline.md §2): the site switcher's mark.
enum SiteReach {
  /// It answers: the gateway socket is up and, for a broker below, the
  /// node above reads it connected.
  reached,

  /// It does not answer: the node above reads it not connected, a broker
  /// it is reached through is away, or its reads failed for want of it.
  away,

  /// Nothing says: the gateway socket is lost, or its `connected` was
  /// never read, or only the cache holds it.
  unknown,
}
