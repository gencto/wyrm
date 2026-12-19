// Who may open a published view project (docs/design/specs/views-builder.md,
// "Who may open"): company groups, matched as the gateway's role map
// matches them (ADR 0060), admins always, a local account only where no
// group is named, a role list from before groups for admins only.
import 'package:business/wyrm/views/view_access.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/group_source.dart';
import 'package:models/view_project_entry.dart';
import 'package:models/view_version_entry.dart';
import 'package:wyrm_client/wyrm_client.dart';

ViewProjectEntry _project({
  List<String> groups = const [],
  List<String> legacyRoles = const [],
  bool published = true,
  bool withdrawn = false,
}) => ViewProjectEntry(
  id: 'pumps',
  title: 'Pumps',
  created: DateTime.utc(2026),
  groups: groups.lock,
  legacyRoles: legacyRoles.lock,
  versions: [
    if (published)
      ViewVersionEntry(number: 1, who: 'admin', published: DateTime.utc(2026)),
  ].lock,
  withdrawn: withdrawn,
);

const _ldapEngineer = ProjectViewer(
  groups: [
    'CN=OT-Engineers,OU=Groups,DC=corp',
    'CN=OT-Leads,OU=Groups,DC=corp',
  ],
  source: GroupSource.ldap,
);

const _local = ProjectViewer();

const _admin = ProjectViewer(admin: true);

GatewayIdentity _me({
  required List<Grant> grants,
  Perm max = Perm.config,
  String? kind,
  List<String> groups = const [],
}) => GatewayIdentity(
  sub: 'user:ivan',
  roles: const [],
  grants: grants,
  max: max,
  exp: 0,
  site: 'plant',
  sourceKind: kind,
  groups: groups,
);

void main() {
  group('a group as the gateway matches it', () {
    test('LDAP: the DN in any case or its first RDN value in any case', () {
      const dn = 'CN=OT-Engineers,OU=Groups,DC=corp';
      expect(groupIs(dn, 'OT-Engineers', .ldap), isTrue);
      expect(groupIs(dn, 'ot-engineers', .ldap), isTrue);
      expect(groupIs(dn, 'cn=ot-engineers,ou=groups,dc=corp', .ldap), isTrue);
      // a name inside another RDN is not the group
      expect(
        groupIs('CN=x,OU=OT-Engineers,DC=corp', 'OT-Engineers', .ldap),
        isFalse,
      );
      expect(groupIs(dn, 'Groups', .ldap), isFalse);
    });

    test('OIDC: the claim value as it is, case included', () {
      expect(groupIs('ot-engineers', 'ot-engineers', .oidc), isTrue);
      expect(groupIs('ot-engineers', 'OT-Engineers', .oidc), isFalse);
      // no RDN rule for a claim value that looks like a DN
      expect(groupIs('CN=a,DC=b', 'a', .oidc), isFalse);
    });

    test('no known kind: the stricter rule, the value as it is', () {
      expect(groupIs('CN=a,DC=b', 'a', null), isFalse);
      expect(groupIs('a', 'a', null), isTrue);
    });

    test('the first RDN value as the gateway reads it', () {
      expect(firstRdnValue(r'CN=a\,b,DC=c'), 'a,b');
      expect(firstRdnValue('CN=a+UID=b,DC=c'), 'a');
      expect(firstRdnValue('CN= spaced ,DC=c'), 'spaced');
      expect(firstRdnValue(r'CN=a\'), isNull);
      expect(firstRdnValue('CN=,DC=c'), isNull);
      expect(firstRdnValue('no-equals'), isNull);
    });
  });

  group('who may open a project', () {
    test('no group named: everyone who may use the viewer', () {
      final p = _project();
      expect(mayOpenProject(p, _local), isTrue);
      expect(mayOpenProject(p, _ldapEngineer), isTrue);
      expect(mayOpenProject(p, _admin), isTrue);
    });

    test('groups named: their people and admins', () {
      final p = _project(groups: ['ot-engineers']);
      expect(mayOpenProject(p, _ldapEngineer), isTrue);
      expect(mayOpenProject(p, _admin), isTrue);
      expect(
        mayOpenProject(
          p,
          const ProjectViewer(
            groups: ['CN=Operators,OU=Groups,DC=corp'],
            source: .ldap,
          ),
        ),
        isFalse,
      );
    });

    test('a local account carries no group: only where none is named', () {
      expect(
        mayOpenProject(_project(groups: ['OT-Engineers']), _local),
        isFalse,
      );
    });

    test('a role list from before groups: admins only', () {
      final p = _project(legacyRoles: ['operator']);
      expect(mayOpenProject(p, _admin), isTrue);
      expect(mayOpenProject(p, _local), isFalse);
      // a group named like the old role opens nothing either
      expect(
        mayOpenProject(
          p,
          const ProjectViewer(groups: ['operator'], source: .oidc),
        ),
        isFalse,
      );
    });

    test('the viewer serves only a published project open to the viewer', () {
      expect(viewerServes(_project(), _local), isTrue);
      expect(viewerServes(null, _admin), isFalse);
      // an account without a role reads nothing at the gateway: nothing
      // here either, whoever the project is open to
      expect(
        viewerServes(_project(), const ProjectViewer(hasRole: false)),
        isFalse,
      );
      expect(
        viewerServes(
          _project(),
          const ProjectViewer(admin: true, hasRole: false),
        ),
        isFalse,
      );
      expect(viewerServes(_project(published: false), _admin), isFalse);
      expect(viewerServes(_project(withdrawn: true), _admin), isFalse);
      expect(viewerServes(_project(groups: ['x']), _local), isFalse);
    });
  });

  group('the viewer from /api/me', () {
    test('an admin reaches sys at config by the first matching grant', () {
      final admin = _me(grants: const [Grant('wy/**', Perm.config)]);
      expect(ProjectViewer.of(admin).admin, isTrue);
      // a narrower grant first decides, as the gateway decides
      final narrowed = _me(
        grants: const [
          Grant('wy/plant/sys/**', Perm.read),
          Grant('wy/**', Perm.config),
        ],
      );
      expect(isSiteAdmin(narrowed), isFalse);
      // capped by max
      expect(
        isSiteAdmin(
          _me(grants: const [Grant('wy/**', Perm.config)], max: Perm.write),
        ),
        isFalse,
      );
      // an engineer reaches no sys
      expect(
        isSiteAdmin(
          _me(grants: const [Grant('wy/plant/downstream/**', Perm.config)]),
        ),
        isFalse,
      );
    });

    test('the groups and their kind come over; an unknown kind is none', () {
      final ldap = ProjectViewer.of(
        _me(grants: const [], kind: 'ldap', groups: ['CN=a,DC=b']),
      );
      expect(ldap.source, GroupSource.ldap);
      expect(ldap.groups, ['CN=a,DC=b']);
      expect(
        ProjectViewer.of(_me(grants: const [], kind: 'saml')).source,
        isNull,
      );
      expect(ProjectViewer.of(_me(grants: const [])).groups, isEmpty);
    });
  });
}
