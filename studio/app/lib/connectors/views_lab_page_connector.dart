import 'dart:async';

import 'package:async_redux/async_redux.dart';
import 'package:auto_route/auto_route.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/theme/actions/set_theme_mode_action.dart';
import 'package:business/redux/views/actions/apply_view_refine_action.dart';
import 'package:business/redux/views/actions/back_view_page_action.dart';
import 'package:business/redux/views/actions/close_views_lab_action.dart';
import 'package:business/redux/views/actions/go_view_crumb_action.dart';
import 'package:business/redux/views/actions/open_view_page_action.dart';
import 'package:business/redux/views/actions/open_views_lab_action.dart';
import 'package:business/redux/views/actions/pick_view_sample_action.dart';
import 'package:business/redux/views/actions/run_view_action.dart';
import 'package:business/redux/views/actions/save_view_project_action.dart';
import 'package:business/redux/views/actions/set_density_action.dart';
import 'package:business/redux/views/actions/set_draft_action.dart';
import 'package:business/redux/views/actions/set_tab_action.dart';
import 'package:business/redux/views/actions/set_view_project_action.dart';
import 'package:business/redux/views/actions/set_view_source_action.dart';
import 'package:business/redux/views/actions/set_width_action.dart';
import 'package:business/wyrm/views/view_now.dart';
import 'package:business/wyrm/views/view_project.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter/foundation.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:models/view_check.dart';
import 'package:models/view_origin.dart';
import 'package:models/view_sample.dart';
import 'package:ui/buttons/pill_tabs.dart';
import 'package:ui/charts/trend.dart';
import 'package:ui/models/value_changed.dart';
import 'package:ui/pages/views_lab_data.dart';
import 'package:ui/pages/views_lab_page.dart';
import 'package:ui/shell/window_bar.dart';
import 'package:ui/views/catalog/wyrm_catalog.dart';
import 'package:ui/views/view_checks.dart';
import 'package:ui/views/view_preview.dart';
import 'package:ui/views/view_project_shell.dart';
import 'package:ui/views/view_style.dart';
import 'package:ui/views/view_surface.dart';

import '../common/trend.dart';
import '../common/window.dart';
import '../mappers/views_mappers.dart';
import '../navigation/go_action.dart';

/// The views lab (docs/design/specs/genui-views.md §4), reached from
/// System. While it is on screen the view bridge keeps the document's keys
/// subscribed; leaving it closes them.
@RoutePage()
class ViewsLabPageConnector extends StatelessWidget {
  const ViewsLabPageConnector({super.key});

  @override
  Widget build(BuildContext context) => StoreConnector<AppState, _Vm>(
    debug: this,
    vm: () => _Factory(this),
    onInit: (store) => unawaited(
      store.dispatchAndWait(
        OpenViewsLabAction(catalog: wyrmCatalogSchemas()),
      ),
    ),
    onDispose: (store) => store.dispatchSync(CloseViewsLabAction()),
    builder: (context, vm) => ViewsLabPage(
      onBack: vm.onBack,
      window: vm.window,
      theme: vm.theme,
      samples: vm.samples,
      sample: vm.sample,
      onRefine: vm.onRefine,
      project: vm.project,
      draft: vm.draft,
      onShowDraft: vm.onShowDraft,
      result: vm.result,
      width: vm.width,
      density: vm.density,
      surfaceId: vm.surfaceId,
      messages: vm.messages,
      data: vm.data.unlockView,
      format: vm.format,
      onAction: vm.onAction,
      shell: vm.shell,
      onItem: vm.onItem,
      onCrumb: vm.onCrumb,
      onPageBack: vm.onPageBack,
      tab: vm.tab,
      checks: vm.checks,
      problems: vm.problems,
      onSaveProject: vm.onSaveProject,
    ),
  );
}

/// A kept project in its own preview window (docs/studio.md §7.9): the
/// lab's stage alone, on the same state. The preview engine shows the
/// project (`ShowViewProjectAction`) before it draws this.
class ViewPreviewConnector extends StatelessWidget {
  const ViewPreviewConnector({super.key});

  @override
  Widget build(BuildContext context) => StoreConnector<AppState, _Vm>(
    debug: this,
    vm: () => _Factory(this),
    builder: (context, vm) => ViewPreview(
      surfaceId: vm.surfaceId,
      messages: vm.messages,
      data: vm.data.unlockView,
      format: vm.format,
      onAction: vm.onAction,
      shell: vm.shell,
      onItem: vm.onItem,
      onCrumb: vm.onCrumb,
      onPageBack: vm.onPageBack,
    ),
  );
}

/// Factory that creates a view-model for the StoreConnector.
class _Factory extends VmFactory<AppState, StatelessWidget, _Vm>
    with Selectors {
  _Factory(super._connector);

  @override
  _Vm fromStore() {
    final now = viewNow(state.views);
    final sample = views.sample.sample;
    final checks = [
      if (now.fault case final f?) ViewCheck(level: .bad, text: f),
      ...views.checks,
    ];
    final draft = views.draft;
    return _Vm(
      window: windowBar(fullScreen: window.fullScreen),
      theme: FieldVm(
        value: theme.mode == .light ? .light : .dark,
        onChanged: (m) => dispatchSync(SetThemeModeAction(m)),
      ),
      samples: [
        for (final s in ViewSample.values)
          PillTabVm(id: s.title, label: s.title),
        if (views.sample is ViewOriginPasted)
          PillTabVm(id: views.sample.title, label: S.current.viewsPasted),
      ],
      sample: FieldVm(
        value: views.sample.title,
        onChanged: (name) =>
            dispatchSync(PickViewSampleAction(viewSampleTitled(name))),
      ),
      onRefine: sample?.refine != null && views.refine.isEmpty
          ? () => dispatchSync(ApplyViewRefineAction())
          : null,
      project: FieldVm(
        value: views.project,
        enabled: sample?.project != null,
        onChanged: (on) => dispatchSync(SetViewProjectAction(on: on)),
      ),
      onSaveProject: views.project
          ? () => dispatch(SaveViewProjectAction())
          : null,
      draft: FieldVm(
        value: draft,
        onChanged: (text) => dispatchSync(SetDraftAction(text ?? '')),
      ),
      onShowDraft: draft.trim().isEmpty
          ? null
          : () => dispatchSync(SetViewSourceAction(draft)),
      result: views.result ?? '',
      width: FieldVm(
        value: views.width.lab,
        onChanged: (w) => dispatchSync(SetWidthAction(w.domain)),
      ),
      density: FieldVm(
        value: views.density.lab,
        onChanged: (d) => dispatchSync(SetDensityAction(d.domain)),
      ),
      surfaceId: now.doc.surfaceId ?? '',
      messages: now.doc.lines,
      data: views.data,
      format: trendFormat(),
      shell: _shell(now),
      tab: FieldVm(
        value: views.tab.lab,
        onChanged: (t) => dispatchSync(SetTabAction(t.domain)),
      ),
      checks: [
        for (final c in checks)
          ViewCheckVm(
            tone: c.level.tone,
            text: c.text,
            where: c.part ?? c.key ?? '',
          ),
      ],
      problems: checks.where((c) => c.level != .ok).length,
      onBack: () => dispatch(GoAction.pop()),
      onAction: (a) => dispatch(RunViewAction(a.name, a.context)),
      onItem: (id) {
        final uri = Uri.parse(id);
        dispatchSync(
          OpenViewPageAction(
            uri.path,
            params: uri.queryParameters,
            root: true,
          ),
        );
      },
      onCrumb: (i) => dispatchSync(GoViewCrumbAction(i)),
      onPageBack: views.stack.length > 1
          ? () => dispatchSync(BackViewPageAction())
          : null,
    );
  }

  /// The frame and the menu around the page; null with *Project* off.
  ViewProjectVm? _shell(ViewNow now) {
    final project = now.project;
    final place = now.place;
    if (project == null || place == null) {
      return null;
    }
    final docs = views.docs.unlockView;
    final grants = views.grants.unlockView;

    // A badge counts the active alarms whose source is a key the page
    // reads, or lies under one.
    (int, ViewState) badge(Set<String> keys) {
      var n = 0;
      var worst = ViewState.warn;
      for (final MapEntry(key: source, value: level) in views.alarms.entries) {
        if (keys.any((k) => source == k || source.startsWith('$k/'))) {
          n++;
          if (level == .bad) {
            worst = .alarm;
          }
        }
      }
      return (n, worst);
    }

    ViewNavItemVm? item(String page, [Map<String, String> params = const {}]) {
      final def = project.page(page);
      final keys = pageKeys(project, page, docs, params);
      // A page none of whose keys the viewer may read is not in the menu.
      if (def == null || !pageShown(keys, grants)) {
        return null;
      }
      final (n, worst) = badge(keys);
      return ViewNavItemVm(
        id: Uri(
          path: page,
          queryParameters: params.isEmpty ? null : params,
        ).toString(),
        label: params.isEmpty
            ? def.titleFor(params)
            : params.values.first.split('/').last,
        selected:
            place.page == page && mapEquals(place.params.unlockView, params),
        badge: n,
        badgeState: worst,
      );
    }

    ViewNavItemVm? entry(ViewNavDef n) {
      final each = n.each;
      final page = n.page;
      if (page != null && each != null) {
        final under = project.page(page)?.params[each];
        return ViewNavItemVm(
          id: '',
          label: n.label ?? page,
          children: [
            for (final name in views.children[under ?? ''] ?? const <String>[])
              ?item(page, {each: '$under/$name'}),
          ],
        );
      }
      if (page != null) {
        return item(page);
      }
      return ViewNavItemVm(
        id: '',
        label: n.label ?? '',
        children: [for (final c in n.children) ?entry(c)],
      );
    }

    final t = DateTime.now();
    final stack = views.stack.isEmpty ? [place] : views.stack.unlockView;
    final rotate = project.rotate;
    return ViewProjectVm(
      title: project.title,
      items: [for (final n in project.nav) ?entry(n)],
      crumbs: [
        for (final p in stack)
          switch (project.page(p.page)) {
            final def? => [
              for (final n in project.nav)
                if (n.page == p.page && n.each != null) ?n.label,
              def.titleFor(p.params.unlockView),
            ].join(' › '),
            null => p.page,
          },
      ],
      clock:
          '${t.hour.toString().padLeft(2, '0')}:'
          '${t.minute.toString().padLeft(2, '0')}',
      alarms: views.alarms.length,
      alarmText: views.alarms.keys.take(3).join(' · '),
      rotation: rotate.length,
      rotationAt: rotate
          .indexOf(
            Uri(
              path: place.page,
              queryParameters: place.params.isEmpty
                  ? null
                  : place.params.unlockView,
            ).toString(),
          )
          .clamp(0, rotate.isEmpty ? 0 : rotate.length - 1),
    );
  }
}

/// The view-model holds the part of the Store state the dumb-widget needs.
class _Vm extends Vm {
  _Vm({
    required this.window,
    required this.theme,
    required this.samples,
    required this.sample,
    required this.onRefine,
    required this.project,
    required this.draft,
    required this.onShowDraft,
    required this.result,
    required this.width,
    required this.density,
    required this.surfaceId,
    required this.messages,
    required this.data,
    required this.format,
    required this.shell,
    required this.tab,
    required this.checks,
    required this.problems,
    required this.onBack,
    required this.onAction,
    required this.onItem,
    required this.onCrumb,
    required this.onPageBack,
    required this.onSaveProject,
  }) : super(
         equals: [
           window,
           theme,
           samples,
           sample,
           onRefine != null,
           project,
           draft,
           onShowDraft != null,
           result,
           width,
           density,
           surfaceId,
           messages,
           data,
           format,
           shell,
           tab,
           checks,
           problems,
           onPageBack != null,
           onSaveProject != null,
         ],
       );

  final WindowBarVm window;
  final FieldVm<ThemeMode> theme;
  final List<PillTabVm> samples;
  final FieldVm<String> sample;
  final VoidCallback? onRefine;
  final FieldVm<bool> project;
  final FieldVm<String?> draft;
  final VoidCallback? onShowDraft;
  final String result;
  final FieldVm<LabWidth> width;
  final FieldVm<LabDensity> density;
  final String surfaceId;
  final List<String> messages;
  final IMap<String, Object> data;
  final TrendFormat format;
  final ViewProjectVm? shell;
  final FieldVm<LabTab> tab;
  final List<ViewCheckVm> checks;
  final int problems;
  final VoidCallback onBack;
  final ValueChanged<ViewActionVm> onAction;
  final ValueChanged<String> onItem;
  final ValueChanged<int> onCrumb;
  final VoidCallback? onPageBack;
  final VoidCallback? onSaveProject;
}
