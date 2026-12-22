/// How a company sign-in method checks a person (ADR 0060).
enum SignInMethodKind {
  /// OpenID Connect: the system browser and the company's IdP.
  oidc,

  /// LDAP / Active Directory: the name and the password, in the form.
  ldap,

  /// A kind of a newer gateway: this Studio cannot sign in with it.
  unknown,
}
