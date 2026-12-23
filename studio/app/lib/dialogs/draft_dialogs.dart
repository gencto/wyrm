import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/drafts/actions/decline_draft_action.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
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
