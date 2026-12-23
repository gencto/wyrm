/// What the agent link asks Studio for while it plans (`studio_calls[].op`
/// of a task's record; ADR 0058, amendment 2).
enum StudioCallOp {
  projects('projects'),
  read('read'),
  draft('draft'),
  open('open');

  const StudioCallOp(this.wire);

  final String wire;

  static StudioCallOp? fromWire(String s) =>
      values.where((v) => v.wire == s).firstOrNull;
}
