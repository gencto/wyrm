import 'package:models/grant.dart';
import 'package:models/view_artifact.dart';
import 'package:wyrm_client/wyrm_client.dart' show Perm;

import '../artifacts/artifact_rules.dart';
import '../keys.dart';

/// One page of a view project (docs/design/specs/genui-views.md §3.3).
final class ViewPageDef {
  const ViewPageDef({
    required this.id,
    required this.title,
    required this.doc,
    this.params = const {},
    this.artifact,
  });

  final String id;

  /// May carry a parameter: `Device {device}`.
  final String title;

  /// The file of the page: its A2UI document, or the HTML of [artifact].
  final String doc;

  /// The page is an HTML file that fills the content (kind `html`, ADR
  /// 0058); null: an A2UI page.
  final ViewArtifact? artifact;

  /// Parameter name → the node its value is a child of.
  final Map<String, String> params;

  /// Those of [given] that this page takes: a value of a parameter it
  /// declares, and a plain key under the node declared for it. A link or a
  /// document chooses a value, and it is written into keys and into the
  /// patterns of an HTML page: `**` or `a/..` there would widen them.
  Map<String, String> safeParams(Map<String, String> given) => {
    for (final MapEntry(key: name, :value) in given.entries)
      if (params[name] case final under?
          when isArtifactKey(under) &&
              isArtifactKey(value) &&
              value.startsWith('$under/'))
        name: value,
  };

  /// The title with each parameter replaced by the last segment of its
  /// value.
  String titleFor(Map<String, String> values) {
    var out = title;
    for (final e in values.entries) {
      out = out.replaceAll('{${e.key}}', e.value.split('/').last);
    }
    return out;
  }
}

/// One entry of a project's menu: a page, or a group whose items are pages
/// (written out, or one per child of a parameter's node).
final class ViewNavDef {
  const ViewNavDef({
    this.page,
    this.label,
    this.each,
    this.children = const [],
  });

  final String? page;
  final String? label;

  /// The parameter of [page] that takes one value per child (a group).
  final String? each;
  final List<ViewNavDef> children;
}

/// A view project: the manifest around the pages.
final class ViewProject {
  const ViewProject({
    required this.id,
    required this.title,
    required this.home,
    required this.pages,
    required this.nav,
    this.rotate = const [],
    this.everySeconds = 20,
  });

  final String id;
  final String title;
  final String home;
  final List<ViewPageDef> pages;
  final List<ViewNavDef> nav;

  /// `page?param=value` entries the kiosk shows in turn.
  final List<String> rotate;
  final int everySeconds;

  ViewPageDef? page(String id) {
    for (final p in pages) {
      if (p.id == id) {
        return p;
      }
    }
    return null;
  }

  /// The nodes whose children the menu shows (one item per child).
  Set<String> get listed => {
    for (final n in nav)
      if (n.each case final each?) ?page(n.page ?? '')?.params[each],
  };
}

/// The level a user with [grants] has on [key]: the highest of the grants
/// that match it.
Perm levelOn(String key, List<Grant> grants) {
  var best = Perm.none;
  for (final Grant(key: pattern, :level) in grants) {
    if (keyMatches(pattern, key) || keyMatches('$pattern/**', key)) {
      if (level > best) {
        best = level;
      }
    }
  }
  return best;
}

/// A page stays in a viewer's menu when it reads no key at all or the
/// viewer may read at least one of [keys] (§3.3).
bool pageShown(Set<String> keys, List<Grant> grants) =>
    keys.isEmpty || keys.any((k) => levelOn(k, grants) >= Perm.read);
