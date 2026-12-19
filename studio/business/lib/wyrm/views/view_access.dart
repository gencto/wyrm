import 'package:models/group_source.dart';
import 'package:models/view_project_entry.dart';
import 'package:models/view_project_opening.dart';
import 'package:wyrm_client/wyrm_client.dart' show GatewayIdentity, Perm;

import '../keys.dart';

// Who may open a published view project (docs/design/specs/views-builder.md,
// "Who may open"; owner decision 2026-12-08). A project names company
// groups; Studio's viewer server asks the gateway who the viewer is
// (`/api/me` with the viewer's own session) and serves the project only when
// [viewerServes] says so. This gates screens, not data: every value and
// action of a viewer still goes through the gateway with the viewer's own
// grants.

/// The viewer as `/api/me` of its session tells it.
final class ProjectViewer {
  const ProjectViewer({
    this.groups = const [],
    this.source,
    this.admin = false,
    this.hasRole = true,
  });

  /// [me] as the viewer server reads it: the kind of its sign-in method
  /// decoded once (an unknown or missing kind matches groups exactly, the
  /// stricter rule).
  factory ProjectViewer.of(GatewayIdentity me) => ProjectViewer(
    groups: me.groups,
    source: switch (me.sourceKind) {
      final k? => GroupSource.fromWire(k),
      null => null,
    },
    admin: isSiteAdmin(me),
    hasRole: me.roles.isNotEmpty,
  );

  /// The account has a role at the gateway. One without (it signed in at
  /// the company and waits for access) reads nothing there, so no project
  /// is served to it either.
  final bool hasRole;

  /// The groups the company sent for a company account; none for a local
  /// account.
  final List<String> groups;

  /// The kind of method the groups came from; null for a local account.
  final GroupSource? source;

  /// The session reaches `sys` of its site at `config` (ADR 0009: only the
  /// admin role does).
  final bool admin;
}

/// The session [me] reaches `wy/<site>/sys` at `config`, by the gateway's
/// rule: the first grant whose pattern matches decides, capped by `max`.
bool isSiteAdmin(GatewayIdentity me) {
  final key = 'wy/${me.site}/sys';
  for (final g in me.grants) {
    if (keyMatches(g.k, key)) {
      final level = g.p > me.max ? me.max : g.p;
      return level >= Perm.config;
    }
  }
  return false;
}

/// The project [p] opens for [who]: admins always; else as the project
/// names it. A local account carries no group, so it opens only a project
/// that names none. A project kept with a role list (before groups) opens
/// for admins only until its details are saved.
bool mayOpenProject(ViewProjectEntry p, ProjectViewer who) {
  if (who.admin) {
    return true;
  }
  return switch (p.opening) {
    ViewProjectOpening.everyone => true,
    ViewProjectOpening.adminsOnly => false,
    ViewProjectOpening.groups => p.groups.any(
      (named) => who.groups.any((g) => groupIs(g, named, who.source)),
    ),
  };
}

/// The viewer serves [p] to [who]: it is kept, published, not withdrawn
/// and open to [who]. Every other case answers with the same page, *This
/// view is not available*, which names no reason.
bool viewerServes(ViewProjectEntry? p, ProjectViewer who) =>
    p != null &&
    p.published != null &&
    !p.withdrawn &&
    who.hasRole &&
    mayOpenProject(p, who);

/// The group [carried] (as the account carries it) is the group [named]
/// (as the project names it), as the gateway's role map matches
/// (`Method::roles_for`): an OIDC value as it is; an LDAP DN in any case,
/// or by its first RDN value in any case (`OT-Engineers` for
/// `CN=OT-Engineers,OU=Groups,DC=corp`).
bool groupIs(String carried, String named, GroupSource? source) =>
    switch (source) {
      GroupSource.ldap =>
        _sameIgnoringAsciiCase(carried, named) ||
            switch (firstRdnValue(carried)) {
              final v? => _sameIgnoringAsciiCase(v, named),
              null => false,
            },
      GroupSource.oidc || null => carried == named,
    };

/// `OT-Engineers` of `CN=OT-Engineers,OU=Groups,DC=corp`: the value of the
/// first RDN, an escaped character kept (`\,` is a comma), up to the first
/// `,` or `+`, trimmed; null when there is no `=`, the value is empty, or
/// it ends in a lone `\` (as the gateway's `first_rdn_value`).
String? firstRdnValue(String dn) {
  final at = dn.indexOf('=');
  if (at < 0) {
    return null;
  }
  final out = StringBuffer();
  final rest = dn.substring(at + 1).runes.toList();
  for (var i = 0; i < rest.length; i++) {
    final c = rest[i];
    if (c == _backslash) {
      if (++i == rest.length) {
        return null;
      }
      out.writeCharCode(rest[i]);
    } else if (c == _comma || c == _plus) {
      break;
    } else {
      out.writeCharCode(c);
    }
  }
  final value = out.toString().trim();
  return value.isEmpty ? null : value;
}

const _backslash = 0x5C;
const _comma = 0x2C;
const _plus = 0x2B;

/// As Rust's `eq_ignore_ascii_case`: only `A`–`Z` fold.
bool _sameIgnoringAsciiCase(String a, String b) {
  if (a.length != b.length) {
    return false;
  }
  for (var i = 0; i < a.length; i++) {
    if (_lower(a.codeUnitAt(i)) != _lower(b.codeUnitAt(i))) {
      return false;
    }
  }
  return true;
}

int _lower(int c) => c >= 0x41 && c <= 0x5A ? c + 0x20 : c;
