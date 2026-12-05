import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/views/actions/create_view_project_action.dart';
import 'package:business/redux/views/actions/remove_view_project_action.dart';
import 'package:business/wyrm/views/new_view_project.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:models/view_project_meta.dart';
import 'package:ui/overlays/confirm_dialog.dart';
import 'package:ui/overlays/new_view_dialog.dart';

import '../mappers/view_project_mappers.dart';

// The dialogs Views opens over [BuildContext] (studio-rules §4: a connector
// takes no context): each asks the person, then starts one action through
// the store above it.

/// *New view*: asks the name, tags, description and what to start from,
/// then keeps the new project.
Future<void> newView(BuildContext context) async {
  final taken = {
    for (final p in StoreProvider.state<AppState>(context).views.projects) p.id,
  };
  final asked = await NewViewDialog.ask(
    context,
    idOf: (name) => newViewProjectId(name, taken),
  );
  if (asked != null && context.mounted) {
    await StoreProvider.dispatchAndWait<AppState>(
      context,
      CreateViewProjectAction(
        ViewProjectMeta(
          title: asked.name,
          tags: asked.tags.lock,
          description: asked.description,
        ),
        template: asked.template.domain,
      ),
    );
  }
}

/// *Remove…* asks first, then removes the project picked in Views.
Future<void> removeView(BuildContext context) async {
  final picked = SelectViews(
    StoreProvider.state<AppState>(context),
  ).pickedProject;
  if (picked == null) {
    return;
  }
  final (id, name) = (picked.id, picked.title);
  final sure = await ConfirmDialog.ask(
    context,
    title: S.current.viewsRemoveTitle,
    message: S.current.viewsRemoveMessage(name),
    confirm: S.current.remove,
    cancel: S.current.cancel,
  );
  if (sure && context.mounted) {
    await StoreProvider.dispatchAndWait<AppState>(
      context,
      RemoveViewProjectAction(id),
    );
  }
}
