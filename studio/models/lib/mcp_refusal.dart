/// Why Studio's MCP server refused a call of a tool (ADR 0079).
enum McpRefusal {
  /// Studio waits for its person behind the idle lock.
  locked('locked'),

  /// Nobody is logged in.
  loggedOut('logged_out'),

  /// The client has not been given it, or the person's rights do not
  /// reach it.
  notAllowed('not_allowed'),
  notFound('not_found'),
  tooBig('too_big'),

  /// The document changed while it was read.
  stale('stale'),

  /// The arguments do not read.
  invalid('invalid'),

  /// An editor holds unsaved changes, or a dialog is open.
  busy('busy'),

  /// It was tried and did not work.
  failed('failed');

  const McpRefusal(this.wire);

  /// Its name on the wire.
  final String wire;
}
