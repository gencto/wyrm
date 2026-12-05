import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/view_editor/actions/edit_view_draft_action.dart';
import 'package:business/redux/views/actions/create_view_project_action.dart';
import 'package:business/redux/views/actions/publish_view_project_action.dart';
import 'package:business/redux/views/actions/remove_view_project_action.dart';
import 'package:business/redux/views/actions/set_view_project_meta_action.dart';
import 'package:business/redux/views/actions/unpublish_view_project_action.dart';
import 'package:business/wyrm/views/new_view_project.dart';
import 'package:business/wyrm/views/view_editor.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:models/view_project_meta.dart';
import 'package:ui/overlays/confirm_dialog.dart';
import 'package:ui/overlays/name_dialog.dart';
import 'package:ui/overlays/new_view_dialog.dart';
import 'package:ui/pages/views_page.dart';

import '../mappers/view_project_mappers.dart';
import '../navigation/view_project_actions.dart';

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
          access: asked.access.lock,
          writes: asked.writes,
        ),
        template: asked.template.domain,
      ),
    );
  }
}

/// An action of the inspector of the project picked in Views: what asks
/// first asks here; the rest starts its one action. The project is read
/// when the action runs.
Future<void> runViewsAction(BuildContext context, ViewsAction a) async {
  final p = SelectViews(StoreProvider.state<AppState>(context)).pickedProject;
  if (p == null) {
    return;
  }
  switch (a) {
    case .remove:
      await removeView(context);
    case .details:
      await editViewDetails(context);
    case .open:
      await StoreProvider.dispatchAndWait<AppState>(
        context,
        RunViewInStudioAction(p.id),
      );
    case .edit:
      await StoreProvider.dispatchAndWait<AppState>(
        context,
        EditViewAction(p.id),
      );
    case .publish:
      await StoreProvider.dispatchAndWait<AppState>(
        context,
        PublishViewProjectAction(p.id),
      );
    case .unpublish:
      await StoreProvider.dispatchAndWait<AppState>(
        context,
        UnpublishViewProjectAction(p.id),
      );
  }
}

/// *+ Page* in the builder: asks the page's name, then adds a dashboard
/// page to the draft.
Future<void> addViewPage(BuildContext context) async {
  final name = await NameDialog.ask(
    context,
    title: S.current.viewEdNewPageTitle,
    message: S.current.viewEdNewPageNote,
    label: S.current.viewEdPageName,
    confirm: S.current.viewEdAdd,
    cancel: S.current.cancel,
  );
  if (name != null && context.mounted) {
    await StoreProvider.dispatchAndWait<AppState>(
      context,
      EditViewDraftAction(ViewEditAddPage(name)),
    );
  }
}

/// *+ Group* in the builder's *Menu*: asks the group's name, then adds it
/// to the project's menu.
Future<void> addViewMenuGroup(BuildContext context) async {
  final name = await NameDialog.ask(
    context,
    title: S.current.viewEdNewGroupTitle,
    message: S.current.viewEdNewGroupNote,
    label: S.current.viewEdGroupName,
    confirm: S.current.viewEdAdd,
    cancel: S.current.cancel,
  );
  if (name != null && context.mounted) {
    await StoreProvider.dispatchAndWait<AppState>(
      context,
      EditViewDraftAction(MenuEditAddGroup(name)),
    );
  }
}

/// *Details…* of the project picked in Views: its name, tags, description,
/// who may open it and whether it may set values.
Future<void> editViewDetails(BuildContext context) async {
  final p = SelectViews(StoreProvider.state<AppState>(context)).pickedProject;
  if (p == null) {
    return;
  }
  final asked = await NewViewDialog.ask(
    context,
    idOf: (_) => p.id,
    editing: NewViewVm(
      name: p.title,
      tags: p.tags.unlockView,
      description: p.description,
      access: p.access.unlockView,
      writes: p.writes,
    ),
  );
  if (asked != null && context.mounted) {
    await StoreProvider.dispatchAndWait<AppState>(
      context,
      SetViewProjectMetaAction(
        p.id,
        ViewProjectMeta(
          title: asked.name,
          tags: asked.tags.lock,
          description: asked.description,
          style: p.style,
          access: asked.access.lock,
          writes: asked.writes,
        ),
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
