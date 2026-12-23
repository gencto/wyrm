/// A field of `ask` that not every agent link takes (ADR 0058,
/// amendment 2): a link refuses an ask with a field it does not declare.
enum AskField {
  /// Which Studio answers the model's calls.
  studio('studio'),

  /// What the person did with a draft.
  draft('draft');

  const AskField(this.wire);

  /// Its name among the parameters of the action.
  final String wire;
}
