/// What Cloudflare Access in front of a gateway waits for (ADR 0080):
/// the log-in page asks for a service token.
enum AccessTokenAsk {
  /// It let nothing through: no token is kept for this gateway.
  token,

  /// It refused the kept token: expired or wrong, or the application has
  /// no *Service Auth* policy with it.
  refused,

  /// What was typed is no client ID and secret; nothing was kept.
  invalid,
}
