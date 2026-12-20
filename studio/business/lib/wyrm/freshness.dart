import 'package:models/freshness.dart';
import 'package:models/plain_value.dart';
import 'package:models/site_reach.dart';

import '../redux/app_state.dart';
import 'failures.dart';

/// How current what Studio shows is (docs/design/specs/offline.md §2), in
/// one place: every status selector asks here before it turns a value into
/// a state, so a stale value is never drawn as the state now.
final class _Fresh with Selectors, StateAlone {
  _Fresh(this.state);

  @override
  final AppState state;

  /// The point above [s] that says whether its broker is connected
  /// (`wy/<parent>/downstream/<node>/connected`), when the switcher lists
  /// [s] below another site.
  String? _connectedKey(String s) {
    for (final c in site.choices) {
      if (c.site == s) {
        final p = c.parent;
        final n = c.node;
        return p == null || n == null ? null : 'wy/$p/downstream/$n/connected';
      }
    }
    return null;
  }

  String? _parentOf(String s) {
    for (final c in site.choices) {
      if (c.site == s) {
        return c.parent;
      }
    }
    return null;
  }

  /// Whether the broker of site [s] answers ([depth] bounds a loop in a
  /// list that names a site its own parent).
  SiteReach reachOf(String s, [int depth = 0]) {
    if (!site.connected) {
      return SiteReach.unknown;
    }
    if (site.unreached.containsKey(s)) {
      return SiteReach.away;
    }
    final key = _connectedKey(s);
    if (key == null) {
      // the site logged into, an upstream, a site the switcher does not
      // list: the socket says it
      return SiteReach.reached;
    }
    if (_parentOf(s) case final p? when depth < 16) {
      switch (reachOf(p, depth + 1)) {
        case SiteReach.away:
          return SiteReach.away;
        case SiteReach.unknown:
          return SiteReach.unknown;
        case SiteReach.reached:
          break;
      }
    }
    if (live.restored.contains(key)) {
      return SiteReach.unknown;
    }
    return switch (live.values[key]?.value) {
      PlainValueFlag(value: false) => SiteReach.away,
      PlainValueFlag(value: true) => SiteReach.reached,
      _ => SiteReach.unknown,
    };
  }

  /// How current the answers of site [s] are: stale while the socket is
  /// lost, while its broker is away and while its tables come from the
  /// cache. A site whose `connected` is not read yet is live: nothing says
  /// it is away.
  Freshness siteFreshness(String s) {
    if (!site.connected) {
      return Freshness.stale;
    }
    if (reachOf(s) == SiteReach.away) {
      return Freshness.stale;
    }
    if (site.cachedAt.containsKey(s)) {
      return Freshness.stale;
    }
    return Freshness.live;
  }

  /// Since when the answers of site [s] are stale; null while they are live
  /// or when the time is not known.
  DateTime? staleSince(String s) {
    if (!site.connected) {
      return site.lostAt;
    }
    if (reachOf(s) == SiteReach.away) {
      if (site.unreached[s] case final t?) {
        return t;
      }
      // the sample that said it is away, or the one above it
      String? at = s;
      for (var i = 0; at != null && i < 16; i++) {
        final key = _connectedKey(at);
        if (key != null) {
          final v = live.values[key];
          if (v != null && v.value == const PlainValue.flag(false)) {
            return v.time;
          }
        }
        at = _parentOf(at);
      }
      return null;
    }
    return site.cachedAt[s];
  }

  /// How current the value of [key] is: its site's freshness, and stale
  /// while it came from the cache and no sample confirmed it.
  Freshness freshnessOf(String key) {
    final s = siteOf(key);
    if (s == null) {
      return site.connected ? Freshness.live : Freshness.stale;
    }
    final f = siteFreshness(s);
    if (f != Freshness.live) {
      return f;
    }
    return live.restored.contains(key) ? Freshness.stale : Freshness.live;
  }
}

// The freshness of what Studio shows, as functions of the state: the
// selectors of `SelectSite` and `SelectLive` call them.
SiteReach siteReachOf(AppState s, String site) => _Fresh(s).reachOf(site);

Freshness siteFreshnessOf(AppState s, String site) =>
    _Fresh(s).siteFreshness(site);

DateTime? staleSinceOf(AppState s, String site) => _Fresh(s).staleSince(site);

Freshness freshnessOfKey(AppState s, String key) => _Fresh(s).freshnessOf(key);
