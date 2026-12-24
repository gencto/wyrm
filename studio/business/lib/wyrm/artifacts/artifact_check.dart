import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/grant.dart';
import 'package:models/view_artifact.dart';
import 'package:models/view_check.dart';
import 'package:models/view_check_level.dart';
import 'package:wyrm_client/wyrm_client.dart' show Perm;

import '../decode/artifact_decl.dart';
import '../views/view_project.dart';
import 'artifact_page.dart';
import 'artifact_rules.dart';

/// The lines of the Checks tab for one HTML page (ADR 0058): what the
/// project declares for it, what of that the viewer may not read or write,
/// and why its writes are refused. [html] is its file, null when the
/// project has none of that name; [part] the part that holds it, null for a
/// page of its own; [siteWrites] the switch of the site, null while it is
/// not read.
List<ViewCheck> checkArtifact(
  ViewArtifact a,
  String? html,
  List<Grant> grants, {
  String? part,
  bool? siteWrites,
}) {
  final out = <ViewCheck>[];
  void line(ViewCheckLevel level, String text, [String? key]) =>
      out.add(ViewCheck(level: level, text: text, part: part, key: key));

  if (!isArtifactFile(a.file)) {
    line(.bad, '`${shownPlain(a.file)}` is not a name like `plan.html`.');
  } else if (html == null) {
    line(.bad, 'The project has no file `${a.file}`.');
  } else {
    switch (artifactFileFault(html)) {
      case .empty:
        line(.bad, '`${a.file}` is empty.');
      case .tooLarge:
        line(.bad, '`${a.file}` is larger than 1 MiB.');
      case .webRtc:
        line(.bad, '`${a.file}` names `RTCPeerConnection`: it is not drawn.');
      case .frame:
        line(
          .bad,
          '`${a.file}` holds a frame or a `link` element, or declares a '
          'shadow tree: it is not drawn.',
        );
      case null:
        line(.ok, '`${a.file}` runs in a frame of its own.');
    }
  }

  var usable = 0;
  void patterns(IList<String> all, {required bool writes}) {
    final verb = writes ? 'write' : 'read';
    if (all.length > ArtifactLimits.patterns) {
      line(
        .bad,
        'It declares ${all.length} patterns to $verb; the first '
        '${ArtifactLimits.patterns} count.',
      );
    }
    for (final p in all.take(ArtifactLimits.patterns)) {
      if (artifactPatternFault(p, writes: writes) case final fault?) {
        line(.bad, '`${shownPlain(p)}` allows nothing: $fault.', p);
        continue;
      }
      if (artifactCutFault(p) case final fault?) {
        line(
          .warn,
          '`$p` is too wide for a session in a browser: $fault. *Open in '
          'browser* hands no session over with it.',
          p,
        );
      }
      if (levelOn(nodesOf(p), grants) < (writes ? Perm.write : Perm.read)) {
        line(.warn, 'You may not $verb all of `$p`.', p);
      } else {
        usable++;
        line(.ok, 'It may $verb `$p`.', p);
      }
    }
  }

  patterns(a.reads, writes: false);
  for (final q in a.queries) {
    if (artifactQueryName(q) == null) {
      line(.bad, '`${shownPlain(q)}` is not `dql:<name>`.');
    } else {
      usable++;
      line(.ok, 'It may read the stored query `$q`.');
    }
  }
  patterns(a.writes, writes: true);
  if (a.writes.isNotEmpty) {
    if (siteWrites == false) {
      line(
        .warn,
        'This site forbids HTML pages to set values: every write is refused.',
      );
    } else if (html != null && !isWellFormedText(html)) {
      line(
        .warn,
        '`${a.file}` is not well-formed text (half of a surrogate pair): it '
        'cannot be allowed to set values, every write is refused.',
      );
    } else if (!artifactMayWrite(a, html)) {
      line(
        .warn,
        a.allowWrites == null
            ? 'Setting values is off for it: every write is refused.'
            : 'The file changed since it was allowed to set values: every '
                  'write is refused until you allow it again.',
      );
    }
  }
  if (usable == 0) {
    line(.warn, 'It may read nothing: the project declares no key for it.');
  }

  final claim = artifactClaimOf(html ?? '');
  if (claim.unread) {
    line(.warn, 'The block `wyrm-artifact` of `${a.file}` does not read.');
  }
  void asked(IList<String> wanted, IList<String> given, String what) {
    for (final p in wanted) {
      if (!given.contains(p)) {
        line(.warn, 'The file asks to $what `${shownPlain(p)}`: not declared.');
      }
    }
  }

  asked(claim.reads, a.reads, 'read');
  asked(claim.queries, a.queries, 'read');
  asked(claim.writes, a.writes, 'write');
  return out;
}
