import 'dart:convert';

import 'package:material_ui/material_ui.dart';

/// A company group as a person reads it (company-signin.md §3): an LDAP
/// group is its DN, `cn=OT-Engineers,ou=Groups,dc=corp,dc=example`, and
/// a list shows the value of its first part, `OT-Engineers`; the full DN
/// goes in the list's tooltip ([groupsTip]). A name that is not a DN (an
/// OpenID Connect claim, an Entra object id) is shown as it is.
String groupName(String group) => _firstValue(group) ?? group;

/// [groups] as a list reads them: their short names, comma separated.
String groupNames(Iterable<String> groups) => groups.map(groupName).join(', ');

/// The full names of [groups], one per line, when a list shows any of them
/// cut; null when every name is shown whole.
String? groupsTip(Iterable<String> groups) =>
    groups.any((g) => groupName(g) != g) ? groups.join('\n') : null;

final _attribute = RegExp(r'^\s*([A-Za-z][A-Za-z0-9-]*|\d+(\.\d+)*)\s*=');
const _hex = '0123456789abcdefABCDEF';

/// The value of the first RDN of [dn] (RFC 4514 escapes undone); null when
/// [dn] is not a DN or its value is empty or a `#` BER string.
String? _firstValue(String dn) {
  final head = _attribute.firstMatch(dn);
  if (head == null) {
    return null;
  }
  final bytes = <int>[];
  var i = head.end;
  for (; i < dn.length; i++) {
    final ch = dn[i];
    if (ch == ',' || ch == '+' || ch == ';') {
      break;
    }
    if (ch != r'\') {
      bytes.addAll(utf8.encode(ch));
      continue;
    }
    if (_isHex(dn, i + 1) && _isHex(dn, i + 2)) {
      bytes.add(int.parse(dn.substring(i + 1, i + 3), radix: 16));
      i += 2;
    } else if (i + 1 < dn.length) {
      bytes.addAll(utf8.encode(dn[i + 1]));
      i += 1;
    } else {
      return null;
    }
  }
  final value = utf8.decode(bytes, allowMalformed: true).trim();
  if (value.isEmpty || dn.substring(head.end).trimLeft().startsWith('#')) {
    return null;
  }
  return value;
}

bool _isHex(String s, int i) => i < s.length && _hex.contains(s[i]);

/// [child] with [tip] as its tooltip, or [child] alone when [tip] is null.
Widget withGroupsTip(String? tip, Widget child) => switch (tip) {
  final t? => Tooltip(
    message: t,
    waitDuration: const Duration(milliseconds: 600),
    child: child,
  ),
  null => child,
};
