import 'package:models/grant.dart';
import 'package:models/workspace.dart';
import 'package:wyrm_client/wyrm_client.dart'
    show Perm, SectionReach, SessionReach, SiteSection;

/// A control the user may not use: it needs [level] on [path] (the key
/// below the site), which the user's grants do not reach (docs/studio.md
/// §2 rule 8: shown, never hidden). `ui` words it.
final class Lack {
  const Lack(this.level, this.path);

  final Perm level;
  final String path;

  @override
  bool operator ==(Object other) =>
      other is Lack && other.level == level && other.path == path;

  @override
  int get hashCode => Object.hash(level, path);
}

/// [key] as the gateway checks it (`Gateway::as_own`, ADR 0018): a key of a
/// site in [downstream] is read as the same key of [home], because the
/// roles are written for the home site and `/api/me` gives its keys. Other
/// keys are as they are.
String asOwn(
  String key, {
  required String? home,
  required Iterable<String> downstream,
}) {
  if (home == null || !key.startsWith('wy/')) {
    return key;
  }
  final rest = key.substring(3);
  final cut = rest.indexOf('/');
  final site = cut < 0 ? rest : rest.substring(0, cut);
  if (site == home || !downstream.contains(site)) {
    return key;
  }
  return 'wy/$home${cut < 0 ? '' : rest.substring(cut)}';
}

/// The levels from the highest down.
const List<Perm> _levels = [Perm.config, Perm.write, Perm.read, Perm.list];

/// The reach of [grants] for a gateway that does not send `reach` (older
/// than ADR 0062), on the sections of [home]. A copy of the gateway's
/// `Grants::any` and `Grants::covers` that leans to "reaches" (decision 3:
/// when in doubt, ask): two chunks that both hold `$*` count as meeting.
/// No [max] (`/api/me` not read) reaches nothing.
SessionReach reachOfGrants(Iterable<Grant> grants, Perm? max, String home) {
  final list = grants.toList();
  return SessionReach(
    sections: {
      for (final s in SiteSection.values)
        s: _sectionReach(list, max, 'wy/$home/${s.wire}/**'),
    },
  );
}

SectionReach _sectionReach(List<Grant> grants, Perm? max, String target) {
  Perm highest(bool Function(Perm) holds) =>
      _levels.where(holds).firstOrNull ?? Perm.none;
  return SectionReach(
    any: highest((p) => _any(grants, max, target, p)),
    all: highest((p) => _covers(grants, max, target, p)),
  );
}

/// `Grants::any`: a grant at [need] touches [target] before a lower grant
/// covers all of it.
bool _any(List<Grant> grants, Perm? max, String target, Perm need) {
  if (max == null || max < need) {
    return false;
  }
  final t = target.split('/');
  for (final g in grants) {
    final k = g.key.split('/');
    if (!_intersects(k, t)) {
      continue;
    }
    if (g.level >= need) {
      return true;
    }
    if (_includes(k, t)) {
      return false;
    }
  }
  return false;
}

/// `Grants::covers`: the first grant that touches [target] also covers it,
/// at [need] once capped by [max].
bool _covers(List<Grant> grants, Perm? max, String target, Perm need) {
  if (max == null) {
    return false;
  }
  final t = target.split('/');
  for (final g in grants) {
    final k = g.key.split('/');
    if (!_intersects(k, t)) {
      continue;
    }
    final level = g.level > max ? max : g.level;
    return _includes(k, t) && level >= need;
  }
  return false;
}

bool _partial(String chunk) => chunk.contains(r'$*');

/// A chunk with `$*` (any text, none included) as a pattern of one chunk.
RegExp _glob(String chunk) => RegExp(
  '^${chunk.split(r'$*').map(RegExp.escape).join('.*')}\$',
);

/// Two chunks have a chunk in common. Two chunks with `$*` are taken to
/// meet, which can only say "yes" more often.
bool _meet(String x, String y) {
  if (x == '*' || y == '*' || (_partial(x) && _partial(y))) {
    return true;
  }
  if (_partial(x)) {
    return _glob(x).hasMatch(y);
  }
  if (_partial(y)) {
    return _glob(y).hasMatch(x);
  }
  return x == y;
}

/// Some key is in both key expressions (chunks with `*`, `**`, `$*`).
bool _intersects(List<String> a, List<String> b) {
  final memo = <int, bool>{};
  bool at(int i, int j) => memo[i * 1000 + j] ??= () {
    if (i == a.length && j == b.length) {
      return true;
    }
    if (i < a.length && a[i] == '**') {
      return at(i + 1, j) || (j < b.length && at(i, j + 1));
    }
    if (j < b.length && b[j] == '**') {
      return at(i, j + 1) || (i < a.length && at(i + 1, j));
    }
    if (i == a.length || j == b.length) {
      return false;
    }
    return _meet(a[i], b[j]) && at(i + 1, j + 1);
  }();
  return at(0, 0);
}

/// Every key of [b] is in [a]. A chunk of [a] with `$*` includes a plain
/// chunk it matches and nothing else, so the answer leans to "no".
bool _includes(List<String> a, List<String> b) {
  final memo = <int, bool>{};
  bool at(int i, int j) => memo[i * 1000 + j] ??= () {
    if (i == a.length) {
      return j == b.length;
    }
    if (a[i] == '**') {
      return at(i + 1, j) || (j < b.length && at(i, j + 1));
    }
    if (j == b.length || b[j] == '**') {
      return false;
    }
    if (a[i] == '*') {
      return !_partial(b[j]) && at(i + 1, j + 1);
    }
    if (b[j].contains('*')) {
      return false;
    }
    if (_partial(a[i])) {
      return _glob(a[i]).hasMatch(b[j]) && at(i + 1, j + 1);
    }
    return a[i] == b[j] && at(i + 1, j + 1);
  }();
  return at(0, 0);
}

/// What a workspace of the rail needs (ADR 0062, docs/studio.md §2, the
/// exception to rule 8): a workspace whose need the session does not reach
/// leaves the rail; "My access" names it with its need.
sealed class WorkspaceNeed {
  const WorkspaceNeed();
}

/// Some part of [section] at [level] or more.
final class SectionNeed extends WorkspaceNeed {
  const SectionNeed(this.section, this.level);

  final SiteSection section;
  final Perm level;
}

/// Shown to every session.
final class NoNeed extends WorkspaceNeed {
  const NoNeed();
}

/// The need of each workspace. Explorer is shown to every session (it is
/// where a hidden workspace's route goes); History and Access are too, and
/// show a non-admin their own pages (the history of the points they read,
/// "My access"). Views are kept in Studio itself, and each project says who
/// may open it, so the workspace is shown to every session too. The
/// Assistant finds its agent in `sys/links`, so it
/// follows `sys` until the agent link can be found another way.
WorkspaceNeed needOf(Workspace w) => switch (w) {
  Workspace.explorer ||
  Workspace.history ||
  Workspace.access ||
  Workspace.views => const NoNeed(),
  Workspace.flows => const SectionNeed(SiteSection.dataflows, Perm.list),
  Workspace.links ||
  Workspace.sites ||
  Workspace.system ||
  Workspace.assistant => const SectionNeed(SiteSection.sys, Perm.list),
};

/// [w] is in the rail for a session that reaches [reach].
bool shows(Workspace w, SessionReach reach) => switch (needOf(w)) {
  NoNeed() => true,
  SectionNeed(:final section, :final level) => reach.reaches(
    section,
    level,
  ),
};
