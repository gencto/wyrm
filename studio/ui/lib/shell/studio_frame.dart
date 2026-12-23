import 'dart:async';

import 'package:equatable/equatable.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter/services.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../buttons/problems_pill.dart';
import '../containers/fault_boundary.dart';
import '../containers/refresh_frame.dart';
import '../indicators/app_icon.dart';
import '../indicators/level_badge.dart';
import '../models/change_words.dart';
import '../overlays/problems_drawer.dart';
import '../overlays/review_panel.dart';
import '../overlays/search_palette.dart';
import 'studio_shell.dart';
import 'top_bar.dart';
import 'window_bar.dart';
import 'window_controls.dart';
import 'workspace_rail.dart';

// What the Studio shell is drawn from (docs/studio.md §7.1), as typed
// values: the connector maps the domain into these; `StudioFrame` words
// them in the language on screen and draws them with [StudioShell],
// [TopBar], [ProblemsDrawer] and [ReviewPanel] (studio-rules §3, §5).

/// A workspace of the rail, in its order, with its icon and its name.
enum WorkspaceTab {
  explorer(AppIcon.wsExplorer),
  links(AppIcon.wsLinks),
  flows(AppIcon.wsFlows),
  views(AppIcon.wsViews),
  history(AppIcon.wsHistory),
  access(AppIcon.wsAccess),
  sites(AppIcon.wsSites),
  assistant(AppIcon.wsAssistant),
  system(AppIcon.wsSystem);

  const WorkspaceTab(this.icon);

  final AppIcon icon;

  String get label => switch (this) {
    explorer => S.current.wsExplorer,
    links => S.current.wsLinks,
    flows => S.current.wsFlows,
    views => S.current.wsViews,
    history => S.current.wsHistory,
    access => S.current.wsAccess,
    sites => S.current.wsSites,
    assistant => S.current.wsAssistant,
    system => S.current.wsSystem,
  };
}

/// How a site the session reaches is tied to the one it logged into, by
/// the word the search palette shows (the same in every language).
enum SiteTie {
  self('this'),
  downstream('downstream'),
  upstream('upstream');

  const SiteTie(this.word);

  final String word;
}

/// A site of the switcher.
/// Why the site on screen shows answers that are not live
/// (docs/design/specs/offline.md §2).
enum StaleCause {
  /// The gateway socket is lost.
  lost,

  /// Its broker does not answer.
  away,

  /// Its answers come from the cache and are read again.
  cached,
}

/// The shell's banner while what is shown is not live.
final class StaleNoticeVm extends Equatable {
  const StaleNoticeVm(this.cause, {this.since, this.now});

  /// The gateway socket is lost, nothing else known.
  static const lost = StaleNoticeVm(StaleCause.lost);

  final StaleCause cause;

  /// Since when it is stale, when known.
  final DateTime? since;

  /// The time its age is told at (`clock.now`).
  final DateTime? now;

  @override
  List<Object?> get props => [cause, since, now];
}

final class SiteChoiceVm extends Equatable {
  const SiteChoiceVm({
    required this.site,
    required this.tie,
    this.via,
    this.state = SiteMark.up,
  });

  final String site;
  final SiteTie tie;

  /// Whether its broker answers (docs/design/specs/offline.md §2).
  final SiteMark state;

  /// Its broker does not answer the one above it.
  bool get away => state == SiteMark.away;

  /// The site it is reached through, when not directly.
  final String? via;

  @override
  List<Object?> get props => [site, tie, via, state];
}

/// A staged change, with the level it needs and the user's on its key.
final class ReviewCardData extends Equatable {
  const ReviewCardData({
    required this.id,
    required this.op,
    required this.key,
    required this.field,
    required this.from,
    required this.to,
    required this.level,
    required this.have,
    required this.allowed,
  });

  final String id;
  final ChangeOpTag op;
  final String key;
  final String field;
  final ChangeSideVm from;
  final ChangeSideVm to;
  final AccessLevel level;
  final AccessLevel have;
  final bool allowed;

  @override
  List<Object?> get props => [
    id,
    op,
    key,
    field,
    from,
    to,
    level,
    have,
    allowed,
  ];
}

/// An action the last apply ran that answered: its title, the full key of
/// its node, and the id `Show` gives back.
final class ReviewAnsweredData extends Equatable {
  const ReviewAnsweredData({
    required this.id,
    required this.title,
    required this.key,
  });

  final String id;
  final String title;
  final String key;

  @override
  List<Object?> get props => [id, title, key];
}

/// A link of the site, for the search palette.
final class SearchLinkVm extends Equatable {
  const SearchLinkVm({required this.id, this.driver});

  final String id;
  final String? driver;

  @override
  List<Object?> get props => [id, driver];
}

/// A node of the tree, for the search palette.
final class SearchNodeVm extends Equatable {
  const SearchNodeVm({
    required this.key,
    required this.title,
    required this.icon,
  });

  final String key;
  final String title;

  /// The glyph of the node's kind, as the tree draws it.
  final AppIcon icon;

  @override
  List<Object?> get props => [key, title, icon];
}

/// Where the shell is asked to go: what the search palette picked, or the
/// `Show` of an answer in the review drawer.
sealed class SearchPick extends Equatable {
  const SearchPick();
}

/// A workspace of the rail.
final class PickWorkspace extends SearchPick {
  const PickWorkspace(this.tab);

  final WorkspaceTab tab;

  @override
  List<Object?> get props => [tab];
}

/// A site to view.
final class PickSite extends SearchPick {
  const PickSite(this.site);

  final String site;

  @override
  List<Object?> get props => [site];
}

/// An action the last apply ran that answered ([ReviewAnsweredData.id]):
/// its node in Explorer with the action picked, so the answer is on screen.
final class PickAnswer extends SearchPick {
  const PickAnswer(this.id);

  final String id;

  @override
  List<Object?> get props => [id];
}

/// A node to show in Explorer, by its full key.
final class PickKey extends SearchPick {
  const PickKey(this.key);

  final String key;

  @override
  List<Object?> get props => [key];
}

/// What the shell draws.
final class StudioFrameVm extends Equatable {
  const StudioFrameVm({
    required this.site,
    required this.root,
    required this.user,
    required this.role,
    required this.locale,
    required this.theme,
    this.home = true,
    this.via = const [],
    this.sites = const [],
    this.stale,
    this.changes = 0,
    this.problemsCount,
    this.problemsBad = false,
    this.problemsOpen = false,
    this.problems = const [],
    this.waiting = const IMapConst({}),
    this.reviewOpen = false,
    this.reviewError,
    this.applying = false,
    this.cards = const [],
    this.answered = const [],
    this.level,
    this.audit = 'sys/audit',
    this.links = const [],
    this.nodes = const [],
    this.refreshing = const ISetConst({}),
    this.window = const WindowBarVm(),
    this.shown = const IListConst(WorkspaceTab.values),
  });

  /// The site on screen and its root (`wy/<site>`).
  final String site;
  final String root;

  /// The site on screen is the one logged into.
  final bool home;

  /// The sites it is reached through.
  final List<String> via;
  final List<SiteChoiceVm> sites;

  /// What is shown is not live, and why (docs/design/specs/offline.md
  /// §2); null while it is live.
  final StaleNoticeVm? stale;

  /// The gateway socket is up.
  bool get connected => stale?.cause != StaleCause.lost;
  final int changes;
  final String user;
  final String role;
  final String locale;
  final ThemeMode theme;

  /// What the problems pill counts; null hides it.
  final int? problemsCount;
  final bool problemsBad;
  final bool problemsOpen;

  /// Every failure of this session, newest first.
  final List<ProblemVm> problems;

  /// What waits for the person, by the tab whose rail item counts it: links
  /// in quarantine, drafts of an assistant.
  final IMap<WorkspaceTab, int> waiting;
  final bool reviewOpen;
  final ReviewRefusalVm? reviewError;
  final bool applying;
  final List<ReviewCardData> cards;

  /// The actions the last apply ran that answered; they go with a new
  /// stage, a new apply and Discard all.
  final List<ReviewAnsweredData> answered;

  /// The user's level under `downstream` of the site on screen; null in
  /// a frame that says no rights line.
  final AccessLevel? level;

  /// `sys/audit/<link>` the applied writes are recorded in.
  final String audit;
  final List<SearchLinkVm> links;
  final List<SearchNodeVm> nodes;

  /// The workspaces reading again what they show.
  final ISet<WorkspaceTab> refreshing;

  /// The frameless window's side of the top bar.
  final WindowBarVm window;

  /// The workspaces of the rail, in rail order: those the session's role
  /// reaches (ADR 0062, the exception to rule 8 of docs/studio.md §2).
  final IList<WorkspaceTab> shown;

  @override
  List<Object?> get props => [
    site,
    root,
    home,
    via,
    sites,
    stale,
    changes,
    user,
    role,
    locale,
    theme,
    problemsCount,
    problemsBad,
    problemsOpen,
    problems,
    waiting,
    reviewOpen,
    reviewError,
    applying,
    cards,
    answered,
    level,
    audit,
    links,
    nodes,
    refreshing,
    window,
    shown,
  ];
}

/// The Studio shell from typed values: the top bar, the rail and the
/// workspace [child], the Problems drawer and the review panel. It words
/// them in the language on screen; ⌘K (Ctrl-K) opens the search palette,
/// whose pick goes to [onSearch]. [lock] wraps the shell (the idle lock,
/// ADR 0050 §1.4).
class StudioFrame extends StatelessWidget {
  const StudioFrame({
    required this.vm,
    required this.active,
    required this.child,
    required this.onTab,
    required this.onSite,
    required this.onSearch,
    required this.onReview,
    required this.onApply,
    required this.onDiscard,
    required this.onRemoveChange,
    required this.onLogOut,
    required this.onSecurity,
    required this.onProblems,
    required this.onClearProblems,
    required this.onRetryProblem,
    required this.onProblemDetails,
    required this.onLanguage,
    required this.onTheme,
    this.lock,
    super.key,
  });

  final StudioFrameVm vm;
  final WorkspaceTab active;
  final Widget child;
  final TransitionBuilder? lock;
  final ValueChanged<WorkspaceTab> onTab;
  final ValueChanged<String> onSite;
  final ValueChanged<SearchPick> onSearch;

  /// `Review and apply` opens the review drawer (true); its close button
  /// and the scrim close it (false).
  final ValueChanged<bool> onReview;
  final VoidCallback onApply;
  final VoidCallback onDiscard;
  final ValueChanged<String> onRemoveChange;
  final VoidCallback onLogOut;
  final VoidCallback onSecurity;
  final VoidCallback onProblems;
  final VoidCallback onClearProblems;
  final ValueChanged<int> onRetryProblem;
  final ValueChanged<int> onProblemDetails;
  final ValueChanged<String> onLanguage;
  final ValueChanged<ThemeMode> onTheme;

  /// `…/plc1/t2`: the last two segments of a key.
  static String _short(String key) {
    final parts = key.split('/');
    return parts.length <= 3
        ? key
        : '…/${parts.sublist(parts.length - 2).join('/')}';
  }

  /// A key below the site (`downstream/plc1/t1`).
  static String _relative(String key) => key.split('/').skip(2).join('/');

  /// The banner's words while what is shown is not live; null while it is.
  String? get _staleWords {
    final s = S.current;
    final n = vm.stale;
    final since = n?.since;
    final ago = since == null
        ? null
        : Formats.ago(since, now: _laterOf(n?.now, since));
    return switch ((n?.cause, ago)) {
      (null, _) => null,
      (StaleCause.lost, _) => s.offline,
      (StaleCause.away, final a?) => s.staleAway(vm.site, a),
      (StaleCause.away, null) => s.staleAwayNoAge(vm.site),
      (StaleCause.cached, final a) => s.staleCached(vm.site, a ?? s.agoNow),
    };
  }

  /// [now], or [since] when the clock has not ticked past it yet.
  static DateTime _laterOf(DateTime? now, DateTime since) =>
      now == null || now.isBefore(since) ? since : now;

  TopBarVm get _topBar {
    final s = S.current;
    final siteAway = vm.sites.any((c) => c.away && c.site == vm.site);
    return TopBarVm(
      site: vm.site,
      siteDetail: vm.via.isEmpty
          ? (vm.home ? s.thisBroker : null)
          : s.viaSite(vm.via.join(' · ')),
      sites: [
        for (final c in vm.sites)
          SiteItemVm(
            site: c.site,
            current: c.site == vm.site,
            state: c.state,
            detail: switch (c.tie) {
              SiteTie.self => s.thisBroker,
              SiteTie.upstream => s.upstream,
              SiteTie.downstream => c.via == null ? null : s.viaSite(c.via!),
            },
          ),
      ],
      connected: vm.connected,
      siteAway: siteAway,
      changes: vm.changes,
      reviewReason: s.nothingStaged,
      user: vm.user,
      role: vm.role,
      locale: vm.locale,
      theme: vm.theme,
      problems: switch (vm.problemsCount) {
        null => null,
        final n => ProblemsPillVm(
          label: s.problemsCount(n),
          bad: vm.problemsBad,
          open: vm.problemsOpen,
        ),
      },
    );
  }

  List<SearchEntryVm<SearchPick>> get _entries => [
    for (final t in vm.shown)
      SearchEntryVm(id: PickWorkspace(t), title: t.label, icon: t.icon),
    for (final c in vm.sites)
      SearchEntryVm(
        id: PickSite(c.site),
        title: c.site,
        icon: AppIcon.nodeSite,
        detail: c.tie.word,
      ),
    for (final l in vm.links)
      SearchEntryVm(
        id: PickKey('${vm.root}/downstream/${l.id}'),
        title: l.id,
        icon: AppIcon.nodeLink,
        detail: l.driver,
      ),
    for (final n in vm.nodes)
      SearchEntryVm(
        id: PickKey(n.key),
        title: n.title,
        icon: n.icon,
        detail: _relative(n.key),
      ),
  ];

  /// The "Go to" entry for a typed key (with a `/`), full or below the site.
  SearchEntryVm<SearchPick>? _goTo(String text) {
    if (text.isEmpty || !text.contains('/')) {
      return null;
    }
    final key = text.startsWith('wy/') ? text : '${vm.root}/$text';
    return SearchEntryVm(
      id: PickKey(key),
      title: S.current.goTo(_relative(key)),
      icon: AppIcon.uiChevronRight,
    );
  }

  Future<void> _search(BuildContext context) async {
    final picked = await SearchPalette.show(
      context,
      hint: S.current.searchHint,
      entries: _entries,
      goTo: _goTo,
    );
    if (picked != null) {
      onSearch(picked);
    }
  }

  List<ChangeCardVm> get _cards => [
    for (final c in vm.cards)
      ChangeCardVm(
        id: c.id,
        op: c.op,
        // a link's params: the whole key, so the site is never hidden
        key_: c.key.contains('/sys/links/') ? c.key : _short(c.key),
        // a link's params: which of them change
        field: switch (c.to) {
          ChangeSideParamsVm(:final names) => S.current.changeFieldOf(
            c.field,
            names,
          ),
          _ => c.field,
        },
        from: c.from.text,
        to: c.to.text,
        allowed: c.allowed,
        levelText: c.allowed
            ? S.current.needsLevelYouHaveIt(c.level.label)
            : S.current.needsLevelYouHave(c.level.label, c.have.label),
      ),
  ];

  @override
  Widget build(BuildContext context) {
    final s = S.current;
    final blocked = vm.cards.where((c) => !c.allowed).length;
    void search() => unawaited(_search(context));
    // The rail is made of the shown tabs, in order: a rail index is the
    // tab at it. A tab that left the rail selects none until the shell
    // moves to Explorer.
    final tabs = vm.shown;
    final shell = StudioShell(
      selected: tabs.contains(active) ? tabs.indexOf(active) : 0,
      onSelect: (i) => onTab(tabs[i]),
      more: s.more,
      offline: _staleWords,
      rail: [
        for (final t in tabs)
          RailItemVm(
            icon: t.icon,
            label: t.label,
            badge: switch (vm.waiting[t]) {
              null || 0 => null,
              final n => '$n',
            },
          ),
      ],
      topBar: (context, compact, _) => TopBar(
        vm: _topBar,
        window: vm.window,
        compact: compact,
        labels: TopBarLabels(
          search: s.searchHint,
          review: s.reviewAndApply,
          reviewShort: s.review,
          offline: s.legendOffline,
        ),
        onSite: onSite,
        onSearch: search,
        onReview: () => onReview(true),
        onLogOut: onLogOut,
        onSecurity: onSecurity,
        onProblems: onProblems,
        onLanguage: onLanguage,
        onTheme: onTheme,
      ),
      side: !vm.problemsOpen
          ? null
          : FaultBoundary(
              panel: .drawer,
              child: ProblemsDrawer(
                problems: vm.problems,
                labels: ProblemsLabels(
                  title: s.problemsTitle,
                  clear: s.problemsClear,
                  close: s.problemsClose,
                  note: s.problemsNote,
                  empty: s.problemsEmpty,
                  details: s.errDetails,
                  retry: s.errTryAgain,
                  shown: s.problemsShown,
                ),
                onClose: onProblems,
                onClear: onClearProblems,
                onRetry: onRetryProblem,
                onDetails: onProblemDetails,
              ),
            ),
      onScrim: () => onReview(false),
      drawerTop: vm.window.trailing > 0 ? WindowControls.height : 0,
      drawer: !vm.reviewOpen
          ? null
          : ReviewPanel(
              cards: _cards,
              error: vm.reviewError?.detail,
              answered: [
                for (final a in vm.answered)
                  AnsweredVm(id: a.id, title: a.title, key_: _short(a.key)),
              ],
              onShow: (id) => onSearch(PickAnswer(id)),
              applying: vm.applying,
              labels: ReviewLabels(
                title: s.stagedChanges(vm.cards.length),
                rights: s.rightsLine(
                  vm.site,
                  vm.user,
                  vm.role,
                  vm.level?.label ?? '',
                ),
                apply: s.applyChanges(vm.cards.length - blocked),
                ask: blocked == 0 ? null : s.askAdminFor(blocked),
                askReason: s.askAdminReason,
                discard: s.discardAll,
                empty: s.nothingStaged,
                note: s.reviewNote(vm.audit),
                audit: vm.audit,
                refused: vm.reviewError?.title ?? s.brokerRefused,
                close: s.closeLabel,
              ),
              onApply: onApply,
              onDiscard: onDiscard,
              onClose: () => onReview(false),
              onRemove: onRemoveChange,
            ),
      // Stale while revalidate (docs/studio.md §6.7): the workspace keeps
      // its content while it reads again.
      child: RefreshFrame(
        refreshing: vm.refreshing.contains(active),
        label: s.updating,
        // A workspace that throws while it builds is replaced by a card;
        // the shell and the other tabs keep working
        // (docs/design/specs/errors.md §5).
        child: FaultBoundary(panel: .workspace, child: child),
      ),
    );
    return CallbackShortcuts(
      bindings: {
        const SingleActivator(LogicalKeyboardKey.keyK, meta: true): search,
        const SingleActivator(LogicalKeyboardKey.keyK, control: true): search,
      },
      child: Focus(
        autofocus: true,
        child: lock?.call(context, shell) ?? shell,
      ),
    );
  }
}
