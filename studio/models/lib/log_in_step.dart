/// The three steps of the log-in page
/// (studio/docs/design/specs/login.md §3): where, how to get there, who.
enum LogInStep {
  /// The list of brokers: the person's own, those found on the network,
  /// another address.
  broker,

  /// Something stands between Studio and the broker picked: a CA to check,
  /// Cloudflare Access, no answer; or its answer is still awaited.
  way,

  /// The broker answered: the ways to log in it allows.
  signIn,
}
