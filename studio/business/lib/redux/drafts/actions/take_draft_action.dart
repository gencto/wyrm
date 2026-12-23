import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter/foundation.dart' show setEquals;
import 'package:models/draft.dart';
import 'package:models/draft_change.dart';
import 'package:models/draft_fault.dart';
import 'package:models/draft_place.dart';
import 'package:models/draft_source.dart';
import 'package:models/draft_state.dart';
import 'package:models/inbox_draft.dart';
import 'package:models/view_check_level.dart';
import 'package:models/view_key_state.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../../../wyrm/calls.dart';
import '../../../wyrm/decode/decoded.dart';
import '../../../wyrm/decode/draft.dart';
import '../../../wyrm/decode/draft_texts.dart';
import '../../../wyrm/decode/draft_uses.dart';
import '../../../wyrm/decode/flow_check.dart';
import '../../../wyrm/decode/flow_def.dart';
import '../../../wyrm/decode/flow_proposal.dart';
import '../../../wyrm/decode/view_schema.dart';
import '../../../wyrm/drafts/apply_draft.dart';
import '../../../wyrm/drafts/check_draft.dart';
import '../../../wyrm/drafts/draft_answer.dart';
import '../../../wyrm/drafts/inbox.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import 'draft_reads.dart';
import 'keep_drafts_action.dart';

/// Takes the draft [text] (JSON of `contracts/studio/draft.schema.json`)
/// into the inbox: the one way in, for the chat and for Studio's MCP server
/// (ADR 0058, amendment 2). [source] says who proposed it: the caller knows
/// it, the text never says it.
///
/// It is read and checked first; then it waits for the person and changes
/// nothing. [answer] is for the author, once the dispatch ended:
///
///     final take = TakeDraftAction(text, source: source);
///     await store.dispatchAndWait(take);
///     switch (take.answer) { … }
///
/// A draft that is refused is an answer, not a failure: nothing opens on the
/// person's screen.
class TakeDraftAction extends Action with ReadsDraftBase {
  TakeDraftAction(this.text, {required this.source}) : super(quiet: true);

  final String text;
  final DraftSource source;

  /// Whether the draft waits, and all that was found in it.
  DraftAnswer get answer => _answer;
  DraftAnswer _answer = _refused('Studio could not check the draft now.');

  /// How long the keys of a draft may take to be found out about.
  static const keysWait = Duration(seconds: 10);

  /// How many of them are asked about at a time.
  static const keysAtOnce = 8;

  @override
  Future<AppState?> reduce() async {
    if (drafts.waiting >= maxWaitingDrafts) {
      _answer = _full;
      return null;
    }
    switch (draftOf(text)) {
      case DraftUnreadable(:final faults):
        _answer = DraftRefused(faults);
      case DraftReadable(:final draft):
        await switch (draft.changes.first) {
          final FlowDraftChange c => _takeFlow(draft, c),
          _ => _takeView(draft),
        };
    }
    return null;
  }

  Future<void> _takeView(Draft d) async {
    final catalog = viewCatalogOf(deps.viewCatalog);
    if (catalog.isEmpty) {
      return; // without its catalog Studio checks nothing, and takes nothing
    }
    final now = await projectNow(d.project ?? '');
    switch (applyDraft(d, now)) {
      case DraftBroken(:final faults):
        _answer = DraftRefused(faults);
      case final DraftMade made when made.changesNothing:
        _answer = _refused('The draft changes nothing.');
      case final DraftMade made:
        final root = site.root;
        final tree = await _keys(draftKeysOf(now, made.next, root));
        await _take(d, [
          for (final i in staleChangesOf(d, now)) _staleFault(i),
          ...draftFaultsOf(
            d,
            now,
            made.next,
            catalog: catalog.unlock,
            tree: tree,
            grants: site.grants.unlock,
            root: root,
          ),
        ]);
    }
  }

  Future<void> _takeFlow(Draft d, FlowDraftChange c) async {
    final (root, gateway) = (site.root, site.gateway?.origin);
    if (root == null || gateway == null || deps.session == null) {
      _answer = _refused('No site is open in Studio to check the flow on.');
      return;
    }
    final base = await flowNow(root, c.id);
    final named = flowIdIn(c.def);
    if (named != null && named != c.id) {
      _answer = _refused(
        'The definition says its id is `$named`; the change is of `${c.id}`.',
      );
      return;
    }
    final FlowProposal proposal;
    switch (flowProposalOf(c, base)) {
      case Valid(:final value):
        proposal = value;
      case Invalid(:final field, :final reason):
        _answer = _refused('The definition does not read: `$field` $reason.');
        return;
    }
    // Both as the editor writes them: it gives every block a place.
    final same = switch (base.def) {
      final was? => switch (flowProposalOf(
        FlowDraftChange(id: c.id, def: was),
        base,
      )) {
        Valid(:final value) => value.def == proposal.def,
        Invalid() => false,
      },
      null => false,
    };
    if (same) {
      _answer = _refused('The draft changes nothing.');
      return;
    }
    final faults = [
      if ((c.base ?? 0) != base.version) _staleFault(0),
      ...flowReachFaultsOf(0, c.def, root, site.grants.unlock),
      // The editor writes the definition again: a use it would lose or
      // widen is one the author did not write.
      if (!setEquals(
        flowUsesOf(c.def, root).uses,
        flowUsesOf(proposal.def, root).uses,
      ))
        const DraftFault(
          level: ViewCheckLevel.bad,
          text: 'The flow editor does not keep every key of the definition.',
          change: 0,
        ),
      ?await _validate(root, proposal),
    ];
    if (site.root != root || site.gateway?.origin != gateway) {
      _answer = _refused('Another site was opened in Studio meanwhile.');
      return;
    }
    await _take(
      d,
      faults,
      place: DraftPlace(gateway: gateway, root: root),
    );
  }

  /// What the engine says of the flow; null when it takes it.
  Future<DraftFault?> _validate(String root, FlowProposal p) async {
    String? no;
    try {
      final rows = await deps.wyrm
          .invoke(
            '$root/dataflows',
            'validate',
            defArgs(valueOf(p.def.entries)),
          )
          .toList();
      no = switch (flowCheckOf(rows)) {
        Valid(value: FlowCheck(ok: true)) => null,
        Valid(value: FlowCheck(:final error)) =>
          error ?? 'The broker does not take the flow.',
        Invalid() => 'The answer of `validate` does not read.',
      };
    } on WyrmException catch (e) {
      no = 'The broker did not check the flow: ${e.message}';
    }
    return no == null
        ? null
        : DraftFault(level: ViewCheckLevel.bad, text: no, change: 0);
  }

  /// What the broker says of [keys]; one that did not answer in time is not
  /// here, and the checks say so where it matters.
  Future<Map<String, ViewKeyState>> _keys(Set<String> keys) async {
    final out = <String, ViewKeyState>{};
    final session = deps.session;
    if (session == null) {
      return out;
    }
    final left = keys.take(maxDraftKeys).toList().reversed.toList();
    final until = Stopwatch()..start();
    Future<void> some() async {
      while (left.isNotEmpty && until.elapsed < keysWait) {
        final key = left.removeLast();
        try {
          await session.api.meta(key).timeout(keysWait - until.elapsed);
          out[key] = const ViewKeyState.ok();
        } on WyrmException catch (e) {
          out[key] = ViewKeyState.refused(e.status);
        } on Exception {
          out[key] = const ViewKeyState.failed();
        }
      }
    }

    await Future.wait([for (var i = 0; i < keysAtOnce; i++) some()]);
    return Map.of(out);
  }

  Future<void> _take(
    Draft d,
    Iterable<DraftFault> found, {
    DraftPlace? place,
  }) async {
    final faults = found.toIList();
    if (faults.any((f) => f.level == ViewCheckLevel.bad)) {
      _answer = DraftRefused(faults);
      return;
    }
    final put = _PutTaken(d, source, faults, place);
    dispatchSync(put);
    final id = put.id;
    if (id == null) {
      _answer = _full;
      return;
    }
    await dispatchAndWait(KeepDraftsAction({id}), notify: false);
    _answer = DraftTaken(id, faults);
  }
}

/// The last step, all at once: many drafts may be checked at a time, and
/// none takes the number or the place of another.
class _PutTaken extends Action {
  _PutTaken(this.draft, this.source, this.faults, this.place);

  final Draft draft;
  final DraftSource source;
  final IList<DraftFault> faults;
  final DraftPlace? place;

  /// The id it was given; null when the inbox is full.
  String? id;

  @override
  AppState? reduce() {
    final nowUs = deps.clock().toUtc().microsecondsSinceEpoch;
    final kept = keptDrafts(state.drafts.inbox, nowUs);
    final waiting = kept.where((d) => d.state == DraftState.waiting);
    if (waiting.length >= maxWaitingDrafts) {
      return null;
    }
    final given = id = 'd-${state.drafts.next}';
    return state.copyWith.drafts(
      next: state.drafts.next + 1,
      inbox: kept.insert(
        0,
        InboxDraft(
          id: given,
          draft: draft,
          source: source,
          receivedUs: nowUs,
          faults: faults,
          place: place,
        ),
      ),
    );
  }
}

final DraftRefused _full = _refused(
  'The inbox is full: $maxWaitingDrafts drafts wait for the person.',
);

DraftRefused _refused(String text) => DraftRefused(
  [DraftFault(level: ViewCheckLevel.bad, text: text)].lock,
);

DraftFault _staleFault(int change) => DraftFault(
  level: ViewCheckLevel.warn,
  text: 'It was made from an older text; read it again. Accept waits.',
  change: change,
);
