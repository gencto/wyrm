import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/draft_change.dart';
import 'package:models/draft_fault.dart';
import 'package:models/draft_hold.dart';
import 'package:models/draft_side.dart';
import 'package:models/draft_state.dart';
import 'package:models/draft_undo.dart';
import 'package:models/inbox_draft.dart';
import 'package:models/json_value.dart';
import 'package:models/view_project_entry.dart';

import '../../common/memo.dart';
import '../../redux/app_state.dart';
import '../../redux/drafts/models/drafts_state.dart';
import '../decode/decoded.dart';
import '../decode/draft_texts.dart';
import '../decode/flow_proposal.dart';
import '../decode/view_doc.dart';
import '../views/view_project.dart';
import 'apply_draft.dart';
import 'draft_base.dart';
import 'draft_reach.dart';

/// The draft on screen beside what it changes: what the person decides on.
/// Accept writes exactly [made] ([sameOutcome]), so what is shown here is
/// what it allows.
final class DraftShown {
  const DraftShown({
    required this.draft,
    required this.read,
    this.now,
    this.made,
    this.flow,
    this.faults = const IListConst([]),
    this.stale = const ISetConst({}),
    this.hold,
    this.undo = DraftUndo.none,
    this.reach = const DraftReach(),
  });

  final InboxDraft draft;

  /// What it changes was read; the rest says nothing before.
  final bool read;

  /// The project before the draft; null: there is none, or it is a flow.
  final DraftProject? now;

  /// The project after it; null when it cannot be applied ([faults]).
  final DraftMade? made;

  /// The flow it changes, as it is on the broker.
  final DraftBaseFlow? flow;

  /// Why it cannot be applied to what is there now.
  final IList<DraftFault> faults;

  /// The changes made from something that is not there any more.
  final ISet<int> stale;

  /// Why Accept waits; null: it does not.
  final DraftHold? hold;
  final DraftUndo undo;

  /// What it lets the project or the flow do that it did not do before.
  final DraftReach reach;

  bool get waiting => draft.state == DraftState.waiting;

  /// Accept does something: with `replace` a stale draft too.
  bool get acceptable => waiting && read && faults.isEmpty && hold == null;
  bool get replaceable =>
      waiting && read && faults.isEmpty && hold == DraftHold.stale;
}

final _shown = Memo<DraftShown?>();

/// The draft on screen of [s]; null when none is.
DraftShown? draftShownOf(AppState s) {
  final d = s.drafts;
  final id = d.selected;
  final draft = d.inbox.where((x) => x.id == id).firstOrNull;
  if (draft == null) {
    return null;
  }
  final entry = s.views.projects
      .where((p) => p.id == draft.draft.project)
      .firstOrNull;
  return _shown.of(
    [
      draft,
      d.base,
      entry,
      s.viewEditor.project,
      s.viewEditor.docs,
      s.flowEditor.dirty,
      s.site,
    ],
    () => switch (draft.draft.changes.first) {
      final FlowDraftChange c => _flow(s, draft, c),
      _ => _project(s, draft, entry),
    },
  );
}

/// What [d] would do to [now], for its state: the outcome of one waiting,
/// what one accepted did, nothing for one declined over what is there now.
DraftShown projectShownOf(
  InboxDraft d,
  DraftProject? now, {
  required bool open,
  ViewProjectEntry? entry,
}) {
  final applied = d.applied;
  if (d.state == DraftState.accepted && applied != null && now != null) {
    final was = applied.was == null ? null : undoDraft(applied, now);
    return DraftShown(
      draft: d,
      read: true,
      now: was ?? (applied.was == null ? null : now),
      made: DraftMade(now, applied),
      undo: switch (was) {
        _ when applied.was == null => switch (stillAsMade(applied, now)) {
          _ when open => DraftUndo.openInBuilder,
          true when _untouched(entry) => DraftUndo.possible,
          _ => DraftUndo.changed,
        },
        null => DraftUndo.changed,
        _ => DraftUndo.possible,
      },
      reach: was == null && applied.was != null
          ? const DraftReach()
          : DraftReach.ofProject(was, now),
    );
  }
  final stale = d.state == DraftState.waiting
      ? staleChangesOf(d.draft, now)
      : const ISetConst<int>({});
  final hold = stale.isEmpty ? null : DraftHold.stale;
  return switch (applyDraft(d.draft, now)) {
    final DraftMade made => DraftShown(
      draft: d,
      read: true,
      now: now,
      made: made,
      stale: stale,
      hold: hold,
      reach: DraftReach.ofProject(now, made.next),
    ),
    DraftBroken(:final faults) => DraftShown(
      draft: d,
      read: true,
      now: now,
      faults: faults,
      stale: stale,
      hold: hold,
    ),
  };
}

/// Whether [a] and [b] write the same texts over the same texts and allow
/// the same: what was shown is what would happen now.
bool sameOutcome(DraftShown a, DraftShown b) =>
    a.made != null &&
    a.made?.applied == b.made?.applied &&
    a.stale == b.stale &&
    a.reach.uses == b.reach.uses;

/// Nobody published the project, gave it to a group or let it set values.
bool _untouched(ViewProjectEntry? e) =>
    e != null && e.versions.isEmpty && e.groups.isEmpty && !e.writes;

DraftShown _project(AppState s, InboxDraft d, ViewProjectEntry? entry) {
  final open = builderProjectOf(s.viewEditor, d.draft.project, entry);
  final base = s.drafts.base;
  return open == null && base is! DraftBaseProject
      ? DraftShown(draft: d, read: false)
      : projectShownOf(
          d,
          open ?? (base! as DraftBaseProject).project,
          open: open != null,
          entry: entry,
        );
}

DraftShown _flow(AppState s, InboxDraft d, FlowDraftChange c) {
  final place = d.place;
  final here =
      place != null &&
      place.root == SelectSite(s).root &&
      place.gateway == s.site.gateway?.origin;
  final base = s.drafts.base;
  if (d.state == DraftState.waiting && !here) {
    return DraftShown(
      draft: d,
      read: true,
      hold: DraftHold.otherSite,
      reach: place == null
          ? const DraftReach()
          : DraftReach.ofFlow(null, c.def, place.root),
    );
  }
  if (base is! DraftBaseFlow || place == null) {
    return DraftShown(draft: d, read: false);
  }
  final stale = (c.base ?? 0) != base.version;
  final def = switch (flowProposalOf(c, base)) {
    Valid(:final value) => value.def,
    Invalid() => c.def,
  };
  return DraftShown(
    draft: d,
    read: true,
    flow: base,
    stale: stale && d.state == DraftState.waiting
        ? const ISetConst({0})
        : const ISetConst({}),
    hold: s.flowEditor.dirty
        ? DraftHold.flowBusy
        : stale
        ? DraftHold.stale
        : null,
    reach: DraftReach.ofFlow(base.def, def, place.root),
  );
}

/// The page or the file of the change on screen.
final class DraftPageShown {
  const DraftPageShown({
    this.page,
    this.doc,
    this.html,
    this.params = const {},
    this.bindings = const ViewBindings(),
  });

  /// The page of the project the change is about; null when there is none
  /// on this side.
  final ViewPageDef? page;

  /// Its document with the parameters filled.
  final ViewDoc? doc;

  /// The text of the HTML file of the change.
  final String? html;

  /// The parameters it is shown with, by name.
  final Map<String, String> params;
  final ViewBindings bindings;

  /// What is written at the root of the data model, as a running view has
  /// it.
  Map<String, String> get root => switch (params.values.firstOrNull) {
    final key? => {r'$name': key.split('/').last, r'$key': key},
    null => const {},
  };
}

final _page = Memo<DraftPageShown?>();

/// What the stage of the inbox shows of [s]: the page or the file of the
/// change picked, before or after the draft. Null for a change with no
/// picture (the project's fields, a flow).
DraftPageShown? draftPageOf(AppState s) {
  final shown = draftShownOf(s);
  final d = s.drafts;
  return _page.of([shown, d.change, d.side, d.params], () {
    final project = d.side == DraftSide.now ? shown?.now : shown?.made?.next;
    final changes = shown?.draft.draft.changes;
    if (shown == null || changes == null || d.change >= changes.length) {
      return null;
    }
    return switch (changes[d.change]) {
      PageDraftChange(:final page) => _pageOf(project, page, d),
      ArtifactDraftChange(:final file) => DraftPageShown(
        html: project?.docs[file],
      ),
      ProjectDraftChange() || FlowDraftChange() => null,
    };
  });
}

DraftPageShown _pageOf(DraftProject? project, String id, DraftsState d) {
  final page = project == null ? null : viewProjectIn(project)?.page(id);
  if (project == null || page == null) {
    return const DraftPageShown();
  }
  final params = page.safeParams({
    for (final MapEntry(key: name, value: under) in page.params.entries)
      name: ?d.params[under],
  });
  final doc = parseViewDoc(project.docs[page.doc] ?? '', params: params);
  return DraftPageShown(
    page: page,
    doc: doc,
    params: params,
    bindings: bindingsOf(doc),
  );
}

/// What changed in a flow, block by block.
final class FlowDiff {
  const FlowDiff({
    this.added = const {},
    this.removed = const {},
    this.changed = const {},
    this.wires = false,
  });

  /// From the definition [was] (null: there was none) to [now].
  factory FlowDiff.of(DraftBaseFlow? was, FlowDraftChange now) {
    final before = was?.def;
    final a = before == null
        ? const IMapConst<String, JsonValue>({})
        : flowNodesOf(before);
    final b = flowNodesOf(now.def);
    return FlowDiff(
      added: {...b.keys.where((k) => !a.containsKey(k))},
      removed: {...a.keys.where((k) => !b.containsKey(k))},
      changed: {
        for (final e in b.entries)
          if (a[e.key] case final old? when old != e.value) e.key,
      },
      wires: before?.fields['edges'] != now.def.fields['edges'],
    );
  }

  final Set<String> added;
  final Set<String> removed;
  final Set<String> changed;

  /// The wires between the blocks are others.
  final bool wires;
}
