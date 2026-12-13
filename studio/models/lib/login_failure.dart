/// Why a log-in did not open a session, as the page draws it
/// (docs/design/specs/login.md §5, company-signin.md §1 *Answers and their
/// screens*).
enum LoginFailure {
  /// A wrong user or password; never which of the two.
  wrong,

  /// No gateway answered.
  unreachable,

  /// `local_not_allowed`: local accounts are for administrators only, or
  /// off.
  localNotAllowed,

  /// `directory_unreachable`: the LDAP directory did not answer; the
  /// password was not checked.
  directoryUnreachable,

  /// `idp_unreachable`: the gateway cannot reach the company's IdP.
  idpUnreachable,

  /// `account_disabled`: an administrator turned the account off.
  accountDisabled,

  /// `name_clash`: the name is already a local account on the site.
  nameClash,

  /// `sso_cancelled`: the person or the IdP ended the browser sign-in.
  ssoCancelled,

  /// `sso_refused`: the gateway did not take what the IdP answered.
  ssoRefused,
}
