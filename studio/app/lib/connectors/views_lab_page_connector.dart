import 'package:async_redux/async_redux.dart';
import 'package:auto_route/auto_route.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/clock/actions/tick_clock_action.dart';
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
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:material_ui/material_ui.dart';
import 'package:models/view_origin.dart';
import 'package:ui/models/value_changed.dart';
import 'package:ui/pages/views_lab_data.dart';
import 'package:ui/pages/views_lab_page.dart';
import 'package:ui/shell/window_bar.dart';
import 'package:ui/views/catalog/wyrm_catalog.dart';
import 'package:ui/views/view_checks.dart';
import 'package:ui/views/view_stage.dart';
import 'package:ui/views/view_surface.dart';

import '../common/every.dart';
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
    onInit: (store) =>
        store.dispatch(OpenViewsLabAction(catalog: wyrmCatalogSchemas())),
    onDispose: (store) => store.dispatchSync(CloseViewsLabAction()),
    builder: (context, vm) => Every(
      period: const Duration(seconds: 10),
      enabled: vm.stage.shell != null,
      onTick: vm.onTick,
      child: ViewsLabPage(
        onBack: vm.onBack,
        window: vm.window,
        theme: vm.theme,
        samples: viewSampleTitles.unlockView,
        pasted: vm.pasted,
        sample: vm.sample,
        onRefine: vm.onRefine,
        project: vm.project,
        draft: vm.draft,
        onShowDraft: vm.onShowDraft,
        result: vm.result,
        width: vm.width,
        density: vm.density,
        stage: vm.stage,
        onAction: vm.onAction,
        onItem: vm.onItem,
        onCrumb: vm.onCrumb,
        onPageBack: vm.onPageBack,
        tab: vm.tab,
        checks: vm.checks.unlockView,
        problems: vm.problems,
        onSaveProject: vm.onSaveProject,
      ),
    ),
  );
}

/// Factory that creates a view-model for the StoreConnector.
class _Factory extends VmFactory<AppState, ViewsLabPageConnector, _Vm>
    with Selectors {
  _Factory(super._connector);

  @override
  _Vm fromStore() {
    final draft = views.draft;
    return _Vm(
      window: windowBar(fullScreen: window.fullScreen),
      theme: FieldVm(
        value: theme.mode == .light ? .light : .dark,
        onChanged: (m) => dispatchSync(SetThemeModeAction(m)),
      ),
      pasted: views.sample is ViewOriginPasted ? views.sample.title : null,
      sample: FieldVm(
        value: views.sample.title,
        onChanged: (name) =>
            dispatchSync(PickViewSampleAction(viewSampleTitled(name))),
      ),
      onRefine: views.sample.sample?.refine != null && views.refine.isEmpty
          ? () => dispatchSync(ApplyViewRefineAction())
          : null,
      project: FieldVm(
        value: views.project,
        enabled: views.sample.sample?.project != null,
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
      stage: viewStageOf(views, now: clock.now, format: trendFormat()),
      tab: FieldVm(
        value: views.tab.lab,
        onChanged: (t) => dispatchSync(SetTabAction(t.domain)),
      ),
      checks: [for (final c in views.shownChecks) c.vm].lock,
      problems: views.problems,
      onBack: () => dispatch(GoAction.pop()),
      onAction: (a) => dispatch(RunViewAction(a.name, a.context)),
      onItem: (link) => dispatchSync(OpenViewPageAction.menu(link)),
      onCrumb: (i) => dispatchSync(GoViewCrumbAction(i)),
      onPageBack: views.stack.length > 1
          ? () => dispatchSync(BackViewPageAction())
          : null,
      onTick: () => dispatchSync(TickClockAction()),
    );
  }
}

/// The view-model holds the part of the Store state the dumb-widget needs.
class _Vm extends Vm {
  _Vm({
    required this.window,
    required this.theme,
    required this.pasted,
    required this.sample,
    required this.onRefine,
    required this.project,
    required this.draft,
    required this.onShowDraft,
    required this.result,
    required this.width,
    required this.density,
    required this.stage,
    required this.tab,
    required this.checks,
    required this.problems,
    required this.onBack,
    required this.onAction,
    required this.onItem,
    required this.onCrumb,
    required this.onPageBack,
    required this.onSaveProject,
    required this.onTick,
  }) : super(
         equals: [
           window,
           theme,
           pasted,
           sample,
           onRefine != null,
           project,
           draft,
           onShowDraft != null,
           result,
           width,
           density,
           stage,
           tab,
           checks,
           problems,
           onPageBack != null,
           onSaveProject != null,
         ],
       );

  final WindowBarVm window;
  final FieldVm<ThemeMode> theme;
  final String? pasted;
  final FieldVm<String> sample;
  final VoidCallback? onRefine;
  final FieldVm<bool> project;
  final FieldVm<String?> draft;
  final VoidCallback? onShowDraft;
  final String result;
  final FieldVm<LabWidth> width;
  final FieldVm<LabDensity> density;
  final ViewStageVm stage;
  final FieldVm<LabTab> tab;
  final IList<ViewCheckVm> checks;
  final int problems;
  final VoidCallback onBack;
  final ValueChanged<ViewActionVm> onAction;
  final ValueChanged<String> onItem;
  final ValueChanged<int> onCrumb;
  final VoidCallback? onPageBack;
  final VoidCallback? onSaveProject;
  final VoidCallback onTick;
}
