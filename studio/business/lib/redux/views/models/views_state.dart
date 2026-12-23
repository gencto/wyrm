import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';
import 'package:models/grant.dart';
import 'package:models/json_value.dart';
import 'package:models/view_alarm_level.dart';
import 'package:models/view_check.dart';
import 'package:models/view_key_state.dart';
import 'package:models/view_origin.dart';
import 'package:models/view_place.dart';
import 'package:models/view_project_entry.dart';
import 'package:models/view_projects_filter.dart';
import 'package:models/view_result.dart';
import 'package:models/view_sample.dart';
import 'package:models/view_share.dart';
import 'package:models/views_density.dart';
import 'package:models/views_tab.dart';
import 'package:models/views_width.dart';

part 'views_state.freezed.dart';

@freezed
abstract class ViewsState with _$ViewsState {
  const factory ViewsState({
    @Default(ViewOrigin.sample(ViewSample.demoPlant)) ViewOrigin sample,
    @Default('') String source,
    @Default('') String refine,
    @Default(IMapConst({})) IMap<String, String> docs,
    @Default(IMapConst({})) IMap<String, JsonMap> catalog,
    @Default(ViewsWidth.desktop) ViewsWidth width,
    @Default(ViewsDensity.auto) ViewsDensity density,
    @Default(ViewsTab.checks) ViewsTab tab,
    @Default(false) bool project,
    @Default(IListConst([])) IList<ViewPlace> stack,
    @Default(IMapConst({})) IMap<String, Object> data,
    @Default(IMapConst({})) IMap<String, IList<String>> children,
    @Default(IListConst([])) IList<ViewCheck> checks,
    ViewResult? result,
    @Default(false) bool open,
    @Default(IMapConst({})) IMap<String, ViewKeyState> keys,
    @Default(IMapConst({})) IMap<String, ViewAlarmLevel> alarms,
    @Default(IListConst([])) IList<Grant> grants,
    @Default('') String draft,

    /// The view projects Studio keeps on this computer, the first one kept
    /// first (docs/studio.md §7.9): the tray's menu names them.
    @Default(IListConst([])) IList<ViewProjectEntry> projects,

    /// The file of the manifest of a kept project on screen (a preview
    /// window); null: the manifest of the sample on screen.
    String? manifest,

    /// The project on screen may not set values or run actions (a kept
    /// project whose *May set values* is off, in its preview window).
    @Default(false) bool readOnly,

    /// The site lets HTML pages set values (`artifact_writes`, ADR 0058),
    /// as the gateway said when the project opened; null: not asked.
    bool? artifactWrites,

    /// The server of the project on screen says its HTML pages may be drawn
    /// in a browser (the viewer, which keeps no projects of its own). Read
    /// through `SelectViews.artifactsInBrowser`.
    @Default(false) bool servedInBrowser,

    /// A kept project runs inside Studio (*Open* in Views), not in the lab.
    @Default(false) bool running,

    /// The kept project *Edit* handed to the lab, until the lab takes it.
    String? editing,

    /// The project picked in the Views workspace, by its id.
    String? selectedProject,

    /// Which projects the Views workspace lists.
    @Default(ViewProjectsFilter.all) ViewProjectsFilter projectsFilter,
    @Default(ViewShare()) ViewShare share,

    /// The actions (`<key> <action>`) of the project asked for in the
    /// browser that a session for one project does not serve (ADR 0078):
    /// the person is asked before it opens. Empty: nothing to ask.
    @Default(IListConst([])) IList<String> unservedActions,
  }) = _ViewsState;
}
