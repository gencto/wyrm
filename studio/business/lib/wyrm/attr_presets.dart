import 'package:wyrm_client/wyrm_client.dart';

// The rows Studio suggests for a provider's attributes (ADR 0061 §2.10).
// The gateway has no default mapping: an upgrade never starts to read
// personal data that nobody chose. An admin adds these rows, removes the
// ones not wanted, and nothing is read before that.

/// A provider whose usual attribute rows Studio suggests.
enum AttrPreset {
  entra(SignInKind.oidc),
  google(SignInKind.oidc),
  keycloak(SignInKind.oidc),
  okta(SignInKind.oidc),
  activeDirectory(SignInKind.ldap),
  openLdap(SignInKind.ldap);

  const AttrPreset(this.kind);

  /// The kind of method the rows are for.
  final SignInKind kind;

  /// The presets for a method of [kind].
  static List<AttrPreset> of(SignInKind kind) => [
    for (final p in values)
      if (p.kind == kind) p,
  ];

  /// The rows of the preset.
  List<AttrRow> get rows => switch (this) {
    entra => const [
      AttrRow(name: 'display_name', from: 'name'),
      AttrRow(name: 'email', from: 'email'),
      AttrRow(name: 'language', from: 'xms_pl'),
      AttrRow(name: 'country', from: 'ctry'),
    ],
    google => const [
      AttrRow(name: 'display_name', from: 'name'),
      AttrRow(name: 'email', from: 'email'),
      AttrRow(name: 'domain', from: 'hd'),
      AttrRow(name: 'photo', from: 'picture', type: AttrType.image),
    ],
    keycloak || okta => const [
      AttrRow(name: 'display_name', from: 'name'),
      AttrRow(name: 'email', from: 'email'),
      AttrRow(name: 'given_name', from: 'given_name'),
      AttrRow(name: 'family_name', from: 'family_name'),
      AttrRow(name: 'language', from: 'locale'),
      AttrRow(name: 'phone', from: 'phone_number'),
    ],
    activeDirectory => const [
      AttrRow(name: 'display_name', from: 'displayName'),
      AttrRow(name: 'email', from: 'mail'),
      AttrRow(name: 'phone', from: 'telephoneNumber'),
      AttrRow(name: 'mobile', from: 'mobile'),
      AttrRow(name: 'title', from: 'title'),
      AttrRow(name: 'department', from: 'department'),
      AttrRow(name: 'company', from: 'company'),
      AttrRow(name: 'office', from: 'physicalDeliveryOfficeName'),
      AttrRow(name: 'employee_id', from: 'employeeID'),
      AttrRow(
        name: 'manager',
        from: 'manager',
        transform: AttrTransform.rdn,
      ),
      AttrRow(name: 'language', from: 'preferredLanguage'),
      AttrRow(name: 'photo', from: 'thumbnailPhoto', type: AttrType.image),
    ],
    openLdap => const [
      AttrRow(name: 'display_name', from: 'displayName'),
      AttrRow(name: 'email', from: 'mail'),
      AttrRow(name: 'phone', from: 'telephoneNumber'),
      AttrRow(name: 'mobile', from: 'mobile'),
      AttrRow(name: 'title', from: 'title'),
      AttrRow(name: 'department', from: 'departmentNumber'),
      AttrRow(name: 'employee_id', from: 'employeeNumber'),
      AttrRow(
        name: 'manager',
        from: 'manager',
        transform: AttrTransform.rdn,
      ),
      AttrRow(name: 'language', from: 'preferredLanguage'),
      AttrRow(name: 'photo', from: 'jpegPhoto', type: AttrType.image),
    ],
  };

  /// Okta's org authorization server gives the claims through UserInfo
  /// only; the others put them in the ID token.
  AttrSource get from =>
      this == okta ? AttrSource.userInfo : AttrSource.idToken;

  /// Google's pictures come from this host.
  List<String> get pictureHosts =>
      this == google ? const ['lh3.googleusercontent.com'] : const [];

  /// [mapping] with the preset's rows added: a row whose name is already
  /// there stays as it was.
  AttrMapping addTo(AttrMapping? mapping) {
    final m = mapping ?? const AttrMapping();
    final names = {for (final r in m.rows) r.name};
    return m.copyWith(
      rows: [
        ...m.rows,
        for (final r in rows)
          if (!names.contains(r.name)) r,
      ],
      from: mapping == null ? from : m.from,
      pictureHosts: {...m.pictureHosts, ...pictureHosts}.toList(),
    );
  }
}
