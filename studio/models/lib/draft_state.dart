/// Where a draft of the inbox stands.
enum DraftState {
  waiting('waiting'),
  accepted('accepted'),
  declined('declined');

  const DraftState(this.wire);

  /// The name kept in Studio's store and told to the author.
  final String wire;

  static DraftState? fromWire(String s) =>
      values.where((v) => v.wire == s).firstOrNull;
}
