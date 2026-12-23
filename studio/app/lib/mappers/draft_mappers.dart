import 'dart:convert' show utf8;

import 'package:business/common/memo.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/wyrm/artifacts/artifact_rules.dart' show shownPlain;
import 'package:business/wyrm/decode/artifact_decl.dart';
import 'package:business/wyrm/decode/draft_texts.dart';
import 'package:business/wyrm/drafts/apply_draft.dart';
import 'package:business/wyrm/drafts/draft_shown.dart';
import 'package:business/wyrm/mcp/studio_host.dart';
import 'package:business/wyrm/views/view_project.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/draft_change.dart';
import 'package:models/draft_fault.dart';
import 'package:models/draft_hold.dart';
import 'package:models/draft_side.dart';
import 'package:models/draft_source.dart';
import 'package:models/draft_state.dart';
import 'package:models/draft_undo.dart';
import 'package:models/draft_use.dart';
import 'package:models/draft_use_kind.dart';
import 'package:models/inbox_draft.dart';
import 'package:models/refused_draft.dart';
import 'package:ui/assistant/offered_places.dart';
import 'package:ui/assistant/task_draft_card.dart';
import 'package:ui/assistant/task_made.dart';
import 'package:ui/charts/trend.dart' show TrendFormat;
import 'package:ui/drafts/draft_change_view.dart';
import 'package:ui/drafts/draft_effects.dart';
import 'package:ui/drafts/draft_head.dart';
import 'package:ui/drafts/draft_list.dart';
import 'package:ui/pages/drafts_page.dart';
import 'package:ui/views/view_checks.dart';
import 'package:ui/views/view_stage.dart';

import 'shell_mappers.dart';
import 'views_mappers.dart';

// The inbox of drafts (ADR 0058, amendment 2) as it is drawn. Every text of
// an author goes through [shownPlain]: a character nobody sees is written
// as its code, so a key or a title reads as it is.

/// The inbox and the draft on screen.
DraftsVm draftsVmOf(Selectors r, {required TrendFormat format}) => DraftsVm(
  rows: [for (final d in r.drafts.inbox) d.row],
  now: r.clock.now,
  waiting: r.drafts.waiting,
  open: switch (r.drafts.shown) {
    null => null,
    final shown => _openOf(r, shown, format),
  },
);

DraftOpenVm _openOf(Selectors r, DraftShown shown, TrendFormat format) {
  final drafts = r.state.drafts;
  final changes = shown.draft.draft.changes;
  final change = changes[drafts.change];
  return DraftOpenVm(
    head: _headOf(shown, busy: r.waiting.settleDraft || drafts.guard != null),
    changes: [for (final c in changes) _changeOf(c)],
    picked: drafts.change,
    side: switch (drafts.side) {
      DraftSide.now => .now,
      DraftSide.proposed => .proposed,
    },
    picture: _pictureOf(shown, change, r.drafts.page, r, format),
    // The difference of a page or a flow is two parses of up to 256 KiB:
    // made once for the draft as it is shown and the change picked, not on
    // every dispatch while the screen is open.
    effects: _effects.of([shown, change], () => _effectsOf(shown, change)),
  );
}

final _effects = Memo<DraftEffectsVm>();
final _fields = Memo<List<DraftFieldVm>>();

String _lines(String text) => text.split('\n').map(shownPlain).join('\n');

/// A draft as the list has it.
extension InboxDraftRow on InboxDraft {
  DraftRowVm get row => DraftRowVm(
    id: id,
    title: shownPlain(draft.title),
    when: DateTime.fromMicrosecondsSinceEpoch(receivedUs, isUtc: true),
    state: switch (state) {
      DraftState.waiting => .waiting,
      DraftState.accepted => .accepted,
      DraftState.declined => .declined,
    },
    client: switch (source) {
      ChatDraftSource() => null,
      ClientDraftSource(:final name) => shownPlain(name),
    },
  );
}

DraftHeadVm _headOf(DraftShown shown, {required bool busy}) {
  final d = shown.draft;
  final flow = switch (d.draft.changes.first) {
    FlowDraftChange(:final id) => id,
    _ => null,
  };
  return DraftHeadVm(
    row: d.row,
    why: switch (d.draft.why) {
      null => null,
      final why => _lines(why),
    },
    project: flow == null
        ? shownPlain(shown.now?.labels.title ?? d.draft.project ?? '')
        : null,
    flow: flow,
    site: d.place?.root.split('/').last ?? '',
    said: d.state == DraftState.declined ? d.said : null,
    read: shown.read,
    acceptable: shown.acceptable,
    replaceable: shown.replaceable,
    hold: switch (shown.waiting ? shown.hold : null) {
      DraftHold.stale => .stale,
      DraftHold.flowBusy => .flowBusy,
      DraftHold.otherSite => .otherSite,
      null => null,
    },
    undo: switch (shown.undo) {
      DraftUndo.possible => .possible,
      DraftUndo.changed => .changed,
      DraftUndo.openInBuilder => .openInBuilder,
      DraftUndo.none => .none,
    },
    busy: busy,
  );
}

/// What the assistant made in the task [id]: its drafts, and the places it
/// proposes to open.
TaskMadeVm taskMadeOf(Selectors r, String? id) => id == null
    ? const TaskMadeVm()
    : TaskMadeVm(
        drafts: [
          for (final d in r.draftsOf(id)) d.card,
          ?r.tasks.refusedDrafts[id]?.card,
        ],
        places: [
          for (final p
              in r.tasks.offers[id] ?? const IListConst<StudioPlace>([]))
            ?_placeOf(r, p),
        ],
      );

/// A place the assistant proposes, as its button names it. Null: a draft of
/// the inbox, which the assistant cannot name as a place (it has a card).
OfferedPlaceVm? _placeOf(Selectors r, StudioPlace place) => switch (place) {
  WorkspacePlace(:final workspace) => OfferedWorkspace(workspace.tab),
  NodePlace(:final key) => OfferedNode(shownPlain(key)),
  ProjectPlace(:final project, :final page) => OfferedProject(
    shownPlain(
      r.views.projects.where((p) => p.id == project).firstOrNull?.title ??
          project,
    ),
    page: page == null ? null : shownPlain(page),
  ),
  FlowPlace(:final id) => OfferedFlow(shownPlain(id)),
  InboxPlace() => null,
};

/// A draft in the conversation of the task it was made in.
extension InboxDraftCard on InboxDraft {
  TaskDraftCardVm get card => TaskDraftCardVm(
    id: id,
    title: shownPlain(draft.title),
    state: row.state,
    changes: [for (final c in draft.changes) _changeOf(c)],
    faults: _checksOf(faults),
  );
}

/// A draft of a task that was not taken.
extension RefusedDraftCard on RefusedDraft {
  TaskDraftCardVm get card => TaskDraftCardVm.refused(
    title: switch (title) {
      final t? => shownPlain(t),
      null => null,
    },
    faults: _checksOf(faults),
  );
}

/// What the checks found, what refuses the draft first.
List<ViewCheckVm> _checksOf(Iterable<DraftFault> faults) => [
  for (final f in faults)
    if (f.level == .bad) f.check,
  for (final f in faults)
    if (f.level != .bad) f.check,
];

DraftChangeVm _changeOf(DraftChange c) => switch (c) {
  ProjectDraftChange(:final base) => DraftChangeVm(
    kind: .project,
    name: '',
    isNew: base == null,
  ),
  PageDraftChange(:final base, :final page) => DraftChangeVm(
    kind: .page,
    name: page,
    isNew: base == null,
  ),
  ArtifactDraftChange(:final base, :final file) => DraftChangeVm(
    kind: .artifact,
    name: file,
    isNew: base == null,
  ),
  FlowDraftChange(:final base, :final id) => DraftChangeVm(
    kind: .flow,
    name: id,
    isNew: base == null,
  ),
};

DraftPictureVm _pictureOf(
  DraftShown shown,
  DraftChange change,
  DraftPageShown? page,
  Selectors r,
  TrendFormat format,
) => switch (change) {
  FlowDraftChange() => const DraftPictureVm(hasPicture: false),
  final ProjectDraftChange c => switch (_fields.of(
    [shown, c],
    () => _fieldsOf(shown, c),
  )) {
    [] => const DraftPictureVm(hasPicture: false),
    final fields => DraftPictureVm(fields: fields),
  },
  ArtifactDraftChange() => DraftPictureVm(html: _htmlOf(page?.html)),
  PageDraftChange() => switch (page?.doc) {
    null => const DraftPictureVm(),
    final doc => DraftPictureVm(
      page: ViewStageVm(
        surfaceId: doc.surfaceId ?? '',
        messages: doc.lines.lock,
        data: r.state.drafts.data,
        format: format,
      ),
      holdsHtml: artifactsOf(doc).isNotEmpty,
    ),
  },
};

final _html = Memo<DraftHtmlVm?>();

DraftHtmlVm? _htmlOf(String? text) => text == null
    ? null
    : _html.of(
        [text],
        () => DraftHtmlVm(
          text: _lines(text.replaceAll('\r\n', '\n').replaceAll('\t', '  ')),
          bytes: utf8.encode(text).length,
        ),
      );

/// The fields of the project the change [c] sets to something else.
List<DraftFieldVm> _fieldsOf(DraftShown shown, ProjectDraftChange c) {
  final (was, now) = (shown.now, shown.made?.next);
  if (now == null) {
    return const [];
  }
  String menu(ViewProject? p) => [
    for (final n in p?.nav ?? const <ViewNavDef>[]) _menuItem(n),
  ].join(', ');
  final before = was == null ? null : viewProjectIn(was);
  final after = viewProjectIn(now);
  DraftFieldVm field(DraftField f, String? a, String? b) => DraftFieldVm(
    field: f,
    was: _lines(a ?? ''),
    now: _lines(b ?? ''),
  );
  return [
    for (final f in [
      field(.title, was?.labels.title, now.labels.title),
      field(.description, was?.labels.description, now.labels.description),
      field(.tags, was?.labels.tags.join(', '), now.labels.tags.join(', ')),
      field(.style, was?.labels.style, now.labels.style),
      field(.home, before?.home, after?.home),
      field(.menu, menu(before), menu(after)),
    ])
      if (f.was != f.now) f,
  ];
}

String _menuItem(ViewNavDef n) {
  final name = n.label ?? n.page ?? '';
  return n.children.isEmpty
      ? name
      : '$name (${n.children.map(_menuItem).join(', ')})';
}

DraftEffectsVm _effectsOf(DraftShown shown, DraftChange change) {
  final reach = shown.reach;
  final parts = switch (change) {
    PageDraftChange(:final page) => switch (shown.made?.next.page(page)) {
      final now? => PartsDiff.of(shown.now?.page(page), now),
      null => null,
    },
    _ => null,
  };
  final flow = change is FlowDraftChange && shown.read
      ? FlowDiff.of(shown.flow, change)
      : null;
  List<String> ids(Set<String>? all) => [...?all?.map(shownPlain)]..sort();
  return DraftEffectsVm(
    known:
        shown.read &&
        shown.undo != DraftUndo.changed &&
        (change is FlowDraftChange || shown.made != null),
    added: ids(parts?.added ?? flow?.nodes.added),
    removed: ids(parts?.removed ?? flow?.nodes.removed),
    changed: ids(parts?.changed ?? flow?.nodes.changed),
    wires: flow?.wires ?? false,
    blocks: DraftNamesVm(
      added: ids(flow?.blocks.added),
      removed: ids(flow?.blocks.removed),
      changed: ids(flow?.blocks.changed),
    ),
    fields: ids(flow?.fields ?? _pageFields(shown, change)),
    rest: parts?.rest ?? false,
    partly:
        shown.read && (change is PageDraftChange || change is FlowDraftChange),
    uses: [
      for (final u in reach.uses) u.vm(flow: change is FlowDraftChange),
    ],
    maxperm: reach.maxpermChanges ? reach.maxperm : null,
    maxpermWas: reach.maxpermWas,
    checks: [
      for (final f in {...shown.draft.faults, ...shown.faults}) f.check,
    ],
  );
}

/// The fields of a page beside its document that change.
Set<String> _pageFields(DraftShown shown, DraftChange change) {
  if (change is! PageDraftChange) {
    return const {};
  }
  String? title(DraftProject? p) =>
      p == null ? null : viewProjectIn(p)?.page(change.page)?.title;
  final (was, now) = (title(shown.now), title(shown.made?.next));
  return {if (was != null && now != null && was != now) 'title'};
}

/// One thing a draft allows.
extension DraftUseLine on DraftUse {
  DraftUseVm vm({required bool flow}) => DraftUseVm(
    kind: switch (kind) {
      DraftUseKind.read => .read,
      DraftUseKind.query => .query,
      DraftUseKind.load => .load,
      DraftUseKind.set => .set,
      DraftUseKind.act => .act,
      DraftUseKind.command => .command,
    },
    key: shownPlain(action == null ? key : '$key/~act/$action'),
    page: flow ? null : place,
    block: flow ? place : null,
    placed: placed == null ? null : shownPlain(placed!),
    file: file,
    off: off,
  );
}

/// One thing the checks found.
extension DraftFaultLine on DraftFault {
  ViewCheckVm get check =>
      ViewCheckVm(tone: level.tone, text: shownPlain(text));
}
