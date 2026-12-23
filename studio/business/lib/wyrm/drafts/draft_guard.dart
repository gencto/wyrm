/// The buttons of the inbox wait: what is on screen, or where it stands,
/// changed by no hand of the person, who may be about to press. Each one
/// is itself only, so the end of an older one does not end a newer.
final class DraftGuard {
  DraftGuard();

  /// How long they wait: enough to see that something moved.
  static const life = Duration(seconds: 1);
}
