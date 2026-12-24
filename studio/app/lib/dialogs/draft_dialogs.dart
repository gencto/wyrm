import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/drafts/actions/decline_draft_action.dart';
import 'package:business/wyrm/artifacts/artifact_addresses.dart';
import 'package:business/wyrm/artifacts/artifact_page.dart';
import 'package:business/wyrm/artifacts/artifact_rules.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/models/trusted_draft.dart';
import 'package:ui/overlays/confirm_dialog.dart';
import 'package:ui/overlays/reason_dialog.dart';

// The dialogs of the inbox of drafts over [BuildContext] (studio-rules §4).

/// *Decline* of the draft [id]: asks what should be different, which the
/// author reads; it may stay empty.
Future<void> declineDraft(BuildContext context, String id) async {
  final s = S.current;
  final said = await ReasonDialog.ask(
    context,
    title: s.draftDecline,
    message: s.draftDeclineWhy,
    hint: s.draftDeclineHint,
    confirm: s.draftDecline,
    cancel: s.cancel,
  );
  if (said != null && context.mounted) {
    await StoreProvider.dispatchAndWait<AppState>(
      context,
      DeclineDraftAction(id, said: said),
    );
  }
}

/// *Accept* (and *Replace anyway*, [replace]) of the draft [id], done by
/// [accept]. A
/// draft that adds or changes an HTML page first asks whether the person
/// trusts where the page came from (ADR 0058, amendment 5); on a no
/// nothing is put in place.
Future<void> acceptDraft(
  BuildContext context,
  String id,
  ValueChanged<TrustedDraft> accept, {
  bool replace = false,
}) async {
  final pages = SelectDrafts(
    StoreProvider.state<AppState>(context),
  ).pagesToTrust(id);
  var trusted = const <String>{};
  if (pages.isNotEmpty) {
    final yes = await askPageTrust(
      context,
      files: [for (final p in pages) p.file],
      found: addressesIn(pages.map((p) => p.html)),
      model: true,
    );
    if (!yes || !context.mounted) {
      return;
    }
    // the word is for these texts and no others
    trusted = {for (final p in pages) artifactHash(p.html)};
  }
  accept(TrustedDraft(id, trusted, replace: replace));
}

/// Asks whether the person trusts where the HTML pages [files] came from,
/// with the addresses [found] in them; [model]: a draft holds them, else a
/// file of a disk. The person did not choose what the dialog says, so its
/// confirm button waits ([ConfirmDialog.settle]).
Future<bool> askPageTrust(
  BuildContext context, {
  required List<String> files,
  required PageAddresses found,
  required bool model,
}) {
  final s = S.current;
  final names = files.map(shownPlain).join(', ');
  return ConfirmDialog.ask(
    context,
    title: s.pageTrustTitle,
    message: [
      if (model)
        s.pageTrustDraft(names, s.pageTrustInBrowser)
      else
        s.pageTrustFile(names, s.pageTrustInBrowser),
      if (found.shown.isEmpty) s.pageTrustNone else s.pageTrustFound,
    ].join('\n\n'),
    lines: [
      ...found.shown,
      if (found.more > 0) s.pageTrustMore(found.more),
    ],
    after: s.pageTrustAfter,
    confirm: s.pageTrustConfirm,
    cancel: s.cancel,
    danger: false,
    unasked: true,
  );
}
