import 'package:async_redux/async_redux.dart';
import 'package:business/dependencies.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/flow_editor/actions/write_clipboard_action.dart';
import 'package:business/redux/view_editor/actions/edit_view_draft_action.dart';
import 'package:business/redux/views/actions/create_view_project_action.dart';
import 'package:business/redux/views/actions/drop_unserved_actions_action.dart';
import 'package:business/redux/views/actions/open_view_in_browser_action.dart';
import 'package:business/redux/views/actions/publish_view_project_action.dart';
import 'package:business/redux/views/actions/remove_view_project_action.dart';
import 'package:business/redux/views/actions/set_view_project_meta_action.dart';
import 'package:business/redux/views/actions/set_view_share_action.dart';
import 'package:business/redux/views/actions/set_view_share_network_action.dart';
import 'package:business/redux/views/actions/set_view_share_port_action.dart';
import 'package:business/redux/views/actions/unpublish_view_project_action.dart';
import 'package:business/wyrm/decode/view_props.dart';
import 'package:business/wyrm/views/new_view_project.dart';
import 'package:business/wyrm/views/view_bind.dart';
import 'package:business/wyrm/views/view_editor.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:models/view_project_meta.dart';
import 'package:models/view_share.dart';
import 'package:ui/overlays/bind_dialog.dart';
import 'package:ui/overlays/confirm_dialog.dart';
import 'package:ui/overlays/name_dialog.dart';
import 'package:ui/overlays/new_view_dialog.dart';
import 'package:ui/pages/view_editor_page.dart';
import 'package:ui/pages/views_page.dart';

import '../common/app_store.dart';
import '../common/install_file_actions.dart';
import '../mappers/view_project_mappers.dart';
import '../navigation/app_router.dart';
import '../navigation/go_action.dart';
import '../navigation/view_project_actions.dart';
import 'draft_dialogs.dart';
import 'viewer_server_dialogs.dart';

// The dialogs Views opens over [BuildContext] (studio-rules §4: a connector
// takes no context): each asks the person, then starts one action through
// the store above it.

/// *New view*: asks the name, tags, description, who may open it and what
/// to start from, then keeps the new project.
Future<void> newView(BuildContext context) async {
  final taken = {
    for (final p in StoreProvider.state<AppState>(context).views.projects) p.id,
  };
  final asked = await NewViewDialog.ask(
    context,
    idOf: (name) => newViewProjectId(name, taken),
    knownGroups: SelectViews(
      StoreProvider.state<AppState>(context),
    ).groupSuggestions,
  );
  if (asked != null && context.mounted) {
    await StoreProvider.dispatchAndWait<AppState>(
      context,
      CreateViewProjectAction(
        ViewProjectMeta(
          title: asked.name,
          tags: asked.tags.lock,
          description: asked.description,
          groups: asked.groups.lock,
          writes: asked.writes,
          artifactsInBrowser:
              asked.artifactsInBrowser ?? artifactsInBrowserDefault,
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
  if (a == .drafts) {
    await StoreProvider.dispatchAndWait<AppState>(
      context,
      GoAction.push(const DraftsRoute()),
    );
    return;
  }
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
    case .drafts:
      break; // above: it needs no project
    case .share:
      final share = StoreProvider.state<AppState>(context).views.share;
      await StoreProvider.dispatchAndWait<AppState>(
        context,
        SetViewShareAction(on: !share.on),
      );
    case .shareNetwork:
      final share = StoreProvider.state<AppState>(context).views.share;
      await StoreProvider.dispatchAndWait<AppState>(
        context,
        SetViewShareNetworkAction(on: !share.network),
      );
    case .sharePort:
      await pickSharePort(context);
    case .server:
      await showViewerServer(context);
    case .openBrowser:
      await openViewInBrowser(context, p.id);
    case .copyLink:
      final share = StoreProvider.state<AppState>(context).views.share;
      if (p.published != null && !p.withdrawn) {
        if (share.linkOf(p.id) case final link?) {
          await StoreProvider.dispatchAndWait<AppState>(
            context,
            WriteClipboardAction(link),
          );
        }
      }
  }
}

/// How many of the actions that will not run are named.
const _unservedNamed = 6;

/// *Open in browser*: opens the project [id] there; when its pages run
/// actions the browser's session does not serve, names them first and
/// goes on only if the person says so.
Future<void> openViewInBrowser(BuildContext context, String id) async {
  await StoreProvider.dispatchAndWait<AppState>(
    context,
    OpenViewInBrowserAction(id),
  );
  if (!context.mounted) {
    return;
  }
  final unserved = StoreProvider.state<AppState>(
    context,
  ).views.unservedActions;
  if (unserved.isEmpty) {
    return;
  }
  final more = unserved.length - _unservedNamed;
  final sure = await ConfirmDialog.ask(
    context,
    title: S.current.viewsUnservedTitle,
    message: S.current.viewsUnservedMessage(
      [
        ...unserved.take(_unservedNamed),
        if (more > 0) S.current.viewsUnservedMore(more),
      ].join('\n'),
    ),
    confirm: S.current.viewsUnservedOpen,
    cancel: S.current.cancel,
    danger: false,
  );
  if (context.mounted) {
    await StoreProvider.dispatchAndWait<AppState>(
      context,
      sure
          ? OpenViewInBrowserAction(id, anyway: true)
          : DropUnservedActionsAction(),
    );
  }
}

/// *Change the port…*: asks the port the shared views are served on.
Future<void> pickSharePort(BuildContext context) async {
  final now = StoreProvider.state<AppState>(context).views.share.portSetting;
  final typed = await NameDialog.ask(
    context,
    title: S.current.viewsPortTitle,
    message: S.current.viewsPortNote,
    label: S.current.viewsPortLabel,
    confirm: S.current.viewsPortConfirm,
    cancel: S.current.cancel,
    initial: '$now',
    accepts: (text) => switch (int.tryParse(text)) {
      final port? => ViewShare.portAllowed(port),
      null => false,
    },
  );
  final port = int.tryParse(typed ?? '');
  if (port != null && port != now && context.mounted) {
    await StoreProvider.dispatchAndWait<AppState>(
      context,
      SetViewSharePortAction(port),
    );
  }
}

/// *+ Page* in the builder: asks the page's name, then adds a dashboard
/// page to the draft.
Future<void> addViewPage(BuildContext context, EditorPageKind kind) async {
  if (kind == .html) {
    await StoreProvider.dispatchAndWait<AppState>(
      context,
      PickViewPageFileAction(
        trusts: (file, found) async =>
            context.mounted &&
            await askPageTrust(
              context,
              files: [file],
              found: found,
              model: false,
            ),
      ),
    );
    return;
  }
  final canvas = kind == .canvas;
  final name = await NameDialog.ask(
    context,
    title: S.current.viewEdNewPageTitle,
    message: canvas
        ? S.current.viewEdNewMimicNote
        : S.current.viewEdNewPageNote,
    label: S.current.viewEdPageName,
    confirm: S.current.viewEdAdd,
    cancel: S.current.cancel,
  );
  if (name != null && context.mounted) {
    await StoreProvider.dispatchAndWait<AppState>(
      context,
      EditViewDraftAction(ViewEditAddPage(name, canvas: canvas)),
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

/// *Bind…* of the property [name] of the part picked in the builder: the
/// tree of the viewed site, read with the session; the value picked there
/// is what the property reads (relative to the page's variable when it is
/// under it).
Future<void> bindViewProp(BuildContext context, String name) async {
  final store = AppStore.of(context);
  final editor = SelectViewEditor(store.state);
  final (draft, part) = (editor.draft, editor.selected);
  final root = SelectSite(store.state).root;
  if (draft == null || part == null || root == null) {
    return;
  }
  final api = (store.dependencies! as AppDependencies).wyrm;
  final params = editor.pageInfos
      .where((p) => p.id == editor.page)
      .firstOrNull
      ?.params;
  final bound = propFieldsOf(
    draft,
    part,
  ).where((f) => f.name == name && f.bound).firstOrNull;
  final answer = await BindDialog.ask(
    context,
    title: S.current.bindTitle(name, part),
    root: root,
    load: (key) async => [
      for (final n
          in key == root
              ? bindSectionsOf(root)
              : await bindNodesUnder(api, key))
        BindNodeVm(
          key: n.key,
          name: n.name,
          type: n.type?.wire,
          writable: n.writable,
          opens: n.hasNodes,
        ),
    ],
    relative: params == null || params.isEmpty
        ? null
        : (key) => relativeBindKey(key, params),
    bound: bound?.text,
  );
  if (answer != null && context.mounted) {
    await StoreProvider.dispatchAndWait<AppState>(
      context,
      EditViewDraftAction(
        ViewEditProp(
          name,
          answer.remove ? null : propValueOf(name, answer.key ?? ''),
        ),
      ),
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
      groups: p.groups.unlockView,
      legacyRoles: p.legacyRoles.unlockView,
      writes: p.writes,
      artifactsInBrowser: p.artifactsInBrowser,
    ),
    knownGroups: SelectViews(
      StoreProvider.state<AppState>(context),
    ).groupSuggestions,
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
          groups: asked.groups.lock,
          writes: asked.writes,
          artifactsInBrowser: asked.artifactsInBrowser ?? p.artifactsInBrowser,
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
