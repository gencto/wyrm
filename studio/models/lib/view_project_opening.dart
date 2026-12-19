/// Who may open a published view project (docs/design/specs/views-builder.md,
/// "Who may open"). Admins open every project in each case.
enum ViewProjectOpening {
  /// No group named: everyone who may use the viewer.
  everyone,

  /// The people of the groups it names (company accounts only).
  groups,

  /// It was kept with a list of roles, before groups: admins only, until
  /// its details are saved again.
  adminsOnly,
}
