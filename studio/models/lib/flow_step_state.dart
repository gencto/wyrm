/// Where one progress step of a flow stands in the last run of its
/// pipeline (spec 06 0.2.42, ADR 0076): its `state` in the map of
/// `dataflows/<id>/progress/<pipeline>`.
enum FlowStepState {
  pending('pending'),
  running('running'),
  done('done'),
  failed('failed'),
  cancelled('cancelled');

  const FlowStepState(this.wire);

  /// The name the progress map writes.
  final String wire;

  static FlowStepState? fromWire(String s) =>
      values.where((v) => v.wire == s).firstOrNull;
}
