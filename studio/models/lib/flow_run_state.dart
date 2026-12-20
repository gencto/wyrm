/// Where the last run of a flow's pipeline stands (spec 06 0.2.42, ADR
/// 0076): never started, running, done (every step done or cancelled), or
/// failed. A run is never cancelled.
enum FlowRunState {
  idle('idle'),
  running('running'),
  done('done'),
  failed('failed');

  const FlowRunState(this.wire);

  /// The name the progress map writes.
  final String wire;

  static FlowRunState? fromWire(String s) =>
      values.where((v) => v.wire == s).firstOrNull;
}
