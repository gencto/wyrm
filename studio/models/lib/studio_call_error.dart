/// Why Studio does not answer a call of the agent link or of a client of
/// its MCP server (`error.code`; ADR 0058, amendment 2).
enum StudioCallError {
  closed('closed'),
  notAllowed('not_allowed'),
  notFound('not_found'),
  tooBig('too_big'),
  stale('stale'),
  invalid('invalid');

  const StudioCallError(this.wire);

  final String wire;

  static StudioCallError? fromWire(String s) =>
      values.where((v) => v.wire == s).firstOrNull;
}
