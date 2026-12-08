/// Where a company sign-in in the browser is (board `SignInSso`).
enum SsoStep {
  /// The gateway gave the address and the browser was asked to open it.
  browserOpened,

  /// The person is at the company's page; Studio waits for the return.
  waitingForIdp,

  /// The return came: the one-time code is being exchanged for the session.
  session,
}
