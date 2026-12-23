import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter/foundation.dart' show setEquals;
import 'package:models/draft.dart';
import 'package:models/draft_change.dart';
import 'package:models/draft_fault.dart';
import 'package:models/draft_place.dart';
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
import '../../../wyrm/drafts/draft_base.dart';
import '../../../wyrm/drafts/draft_checked.dart';
import '../../common/action.dart';
import 'draft_reads.dart';

/// An action that checks a draft: the one check there is, for a draft that
/// goes into the inbox and for one its author only asks about.
mixin ChecksDraft on Action, ReadsDraftBase {
  /// How long the keys of a draft may take to be found out about.
  static const keysWait = Duration(seconds: 10);

  /// How many of them are asked about at a time.
  static const keysAtOnce = 8;

  /// Reads the draft [text] (JSON of `contracts/studio/draft.schema.json`)
  /// and checks it against what it changes, the catalog, the person's
  /// rights and the broker. Nothing is kept.
  Future<DraftChecked> check(String text) async => switch (draftOf(text)) {
    DraftUnreadable(:final faults) => DraftChecked(faults),
    DraftReadable(:final draft) => await switch (draft.changes.first) {
      final FlowDraftChange c => _checkFlow(draft, c),
      _ => _checkView(draft),
    },
  };

  Future<DraftChecked> _checkView(Draft d) async {
    final catalog = viewCatalogOf(deps.viewCatalog);
    if (catalog.isEmpty) {
      // without its catalog Studio checks nothing, and takes nothing
      return DraftChecked.bad('Studio could not check the draft now.');
    }
    final now = await projectNow(d.project ?? '');
    final base = DraftBaseProject(now);
    switch (applyDraft(d, now)) {
      case DraftBroken(:final faults):
        return DraftChecked(faults, draft: d, base: base);
      case final DraftMade made when made.changesNothing:
        return DraftChecked.bad(
          'The draft changes nothing.',
          draft: d,
          base: base,
        );
      case final DraftMade made:
        final root = site.root;
        final tree = await _keys(draftKeysOf(now, made.next, root));
        final faults = [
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
        ];
        return DraftChecked(faults.lock, draft: d, base: base);
    }
  }

  Future<DraftChecked> _checkFlow(Draft d, FlowDraftChange c) async {
    final (root, gateway) = (site.root, site.gateway?.origin);
    if (root == null || gateway == null || deps.session == null) {
      return DraftChecked.bad(
        'No site is open in Studio to check the flow on.',
        draft: d,
      );
    }
    final base = await flowNow(root, c.id);
    final named = flowIdIn(c.def);
    if (named != null && named != c.id) {
      return DraftChecked.bad(
        'The definition says its id is `$named`; the change is of `${c.id}`.',
        draft: d,
        base: base,
      );
    }
    final DraftFlowDef proposal;
    switch (flowProposalOf(c, base)) {
      case Valid(:final value):
        proposal = value;
      case Invalid(:final field, :final reason):
        return DraftChecked.bad(
          'The definition does not read: `$field` $reason.',
          draft: d,
          base: base,
        );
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
      return DraftChecked.bad(
        'The draft changes nothing.',
        draft: d,
        base: base,
      );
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
      return DraftChecked.bad(
        'Another site was opened in Studio meanwhile.',
        draft: d,
      );
    }
    return DraftChecked(
      faults.lock,
      draft: d,
      base: base,
      place: DraftPlace(gateway: gateway, root: root),
    );
  }

  /// What the engine says of the flow; null when it takes it.
  Future<DraftFault?> _validate(String root, DraftFlowDef p) async {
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
}

DraftFault _staleFault(int change) => DraftFault(
  level: ViewCheckLevel.warn,
  text: 'It was made from an older text; read it again. Accept waits.',
  change: change,
);
