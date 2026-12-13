import 'package:flutter_test/flutter_test.dart';
import 'package:ui/models/group_names.dart';

/// Company groups in lists (company-signin.md §3, finding 10 of PR #258).
void main() {
  test('an LDAP DN shows the value of its first part', () {
    expect(
      groupName('cn=OT-Engineers,ou=Groups,dc=corp,dc=example'),
      'OT-Engineers',
    );
    expect(groupName('CN = Line 2 ,OU=x'), 'Line 2');
    expect(groupName(r'cn=Smith\, J.,ou=People'), 'Smith, J.');
    expect(groupName(r'cn=Ol\C3\A9na,dc=x'), 'Oléna');
    expect(groupName('2.5.4.3=ops,dc=x'), 'ops');
    expect(groupName('cn=a+uid=b,dc=x'), 'a');
  });

  test('a name that is not a DN stays whole', () {
    expect(groupName('OT-Engineers'), 'OT-Engineers');
    expect(
      groupName('5f0c7d2e-11aa-4b1e-9c33-2f1a0b9d7e41'),
      '5f0c7d2e-11aa-4b1e-9c33-2f1a0b9d7e41',
    );
    expect(groupName('/plant/operators'), '/plant/operators');
    expect(groupName('cn=,dc=x'), 'cn=,dc=x');
    expect(groupName('cn=#04024869,dc=x'), 'cn=#04024869,dc=x');
    expect(groupName(r'cn=bad\'), r'cn=bad\');
  });

  test('the tooltip lists the full names only when one was cut', () {
    expect(groupNames(['cn=ops,dc=x', 'All-Staff']), 'ops, All-Staff');
    expect(groupsTip(['cn=ops,dc=x', 'All-Staff']), 'cn=ops,dc=x\nAll-Staff');
    expect(groupsTip(['ops', 'All-Staff']), isNull);
  });
}
