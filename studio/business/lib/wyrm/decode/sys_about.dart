import 'package:models/sys_about.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'decoded.dart';

/// The [SysAbout] of a node's meta; a `description` that is not a text is
/// [Invalid].
Decoded<SysAbout> sysAboutOf(NodeMeta m) => switch (m.attr?['description']) {
  null || VNull() => Valid(SysAbout(unit: m.unit?.toString())),
  VStr(:final v) => Valid(SysAbout(description: v, unit: m.unit?.toString())),
  _ => const Invalid('sys node', 'description', 'not a text'),
};
