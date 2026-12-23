// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'views_state.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$ViewsState {

 ViewOrigin get sample; String get source; String get refine; IMap<String, String> get docs; IMap<String, JsonMap> get catalog; ViewsWidth get width; ViewsDensity get density; ViewsTab get tab; bool get project; IList<ViewPlace> get stack; IMap<String, Object> get data; IMap<String, IList<String>> get children; IList<ViewCheck> get checks; ViewResult? get result; bool get open; IMap<String, ViewKeyState> get keys; IMap<String, ViewAlarmLevel> get alarms; IList<Grant> get grants; String get draft;/// The view projects Studio keeps on this computer, the first one kept
/// first (docs/studio.md §7.9): the tray's menu names them.
 IList<ViewProjectEntry> get projects;/// The file of the manifest of a kept project on screen (a preview
/// window); null: the manifest of the sample on screen.
 String? get manifest;/// The project on screen may not set values or run actions (a kept
/// project whose *May set values* is off, in its preview window).
 bool get readOnly;/// The site lets HTML pages set values (`artifact_writes`, ADR 0058),
/// as the gateway said when the project opened; null: not asked.
 bool? get artifactWrites;/// The server of the project on screen says its HTML pages may be drawn
/// in a browser (the viewer, which keeps no projects of its own). Read
/// through `SelectViews.artifactsInBrowser`.
 bool get servedInBrowser;/// A kept project runs inside Studio (*Open* in Views), not in the lab.
 bool get running;/// The kept project *Edit* handed to the lab, until the lab takes it.
 String? get editing;/// The project picked in the Views workspace, by its id.
 String? get selectedProject;/// Which projects the Views workspace lists.
 ViewProjectsFilter get projectsFilter; ViewShare get share;/// The actions (`<key> <action>`) of the project asked for in the
/// browser that a session for one project does not serve (ADR 0078):
/// the person is asked before it opens. Empty: nothing to ask.
 IList<String> get unservedActions;
/// Create a copy of ViewsState
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ViewsStateCopyWith<ViewsState> get copyWith => _$ViewsStateCopyWithImpl<ViewsState>(this as ViewsState, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as ViewsState;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is ViewsState&&(identical(other.sample, _this.sample) || other.sample == _this.sample)&&(identical(other.source, _this.source) || other.source == _this.source)&&(identical(other.refine, _this.refine) || other.refine == _this.refine)&&(identical(other.docs, _this.docs) || other.docs == _this.docs)&&(identical(other.catalog, _this.catalog) || other.catalog == _this.catalog)&&(identical(other.width, _this.width) || other.width == _this.width)&&(identical(other.density, _this.density) || other.density == _this.density)&&(identical(other.tab, _this.tab) || other.tab == _this.tab)&&(identical(other.project, _this.project) || other.project == _this.project)&&const DeepCollectionEquality().equals(other.stack, _this.stack)&&(identical(other.data, _this.data) || other.data == _this.data)&&(identical(other.children, _this.children) || other.children == _this.children)&&const DeepCollectionEquality().equals(other.checks, _this.checks)&&(identical(other.result, _this.result) || other.result == _this.result)&&(identical(other.open, _this.open) || other.open == _this.open)&&(identical(other.keys, _this.keys) || other.keys == _this.keys)&&(identical(other.alarms, _this.alarms) || other.alarms == _this.alarms)&&const DeepCollectionEquality().equals(other.grants, _this.grants)&&(identical(other.draft, _this.draft) || other.draft == _this.draft)&&const DeepCollectionEquality().equals(other.projects, _this.projects)&&(identical(other.manifest, _this.manifest) || other.manifest == _this.manifest)&&(identical(other.readOnly, _this.readOnly) || other.readOnly == _this.readOnly)&&(identical(other.artifactWrites, _this.artifactWrites) || other.artifactWrites == _this.artifactWrites)&&(identical(other.servedInBrowser, _this.servedInBrowser) || other.servedInBrowser == _this.servedInBrowser)&&(identical(other.running, _this.running) || other.running == _this.running)&&(identical(other.editing, _this.editing) || other.editing == _this.editing)&&(identical(other.selectedProject, _this.selectedProject) || other.selectedProject == _this.selectedProject)&&(identical(other.projectsFilter, _this.projectsFilter) || other.projectsFilter == _this.projectsFilter)&&(identical(other.share, _this.share) || other.share == _this.share)&&const DeepCollectionEquality().equals(other.unservedActions, _this.unservedActions));
}


@override
int get hashCode {
  final _this = this as ViewsState;
  return Object.hashAll([runtimeType,_this.sample,_this.source,_this.refine,_this.docs,_this.catalog,_this.width,_this.density,_this.tab,_this.project,const DeepCollectionEquality().hash(_this.stack),_this.data,_this.children,const DeepCollectionEquality().hash(_this.checks),_this.result,_this.open,_this.keys,_this.alarms,const DeepCollectionEquality().hash(_this.grants),_this.draft,const DeepCollectionEquality().hash(_this.projects),_this.manifest,_this.readOnly,_this.artifactWrites,_this.servedInBrowser,_this.running,_this.editing,_this.selectedProject,_this.projectsFilter,_this.share,const DeepCollectionEquality().hash(_this.unservedActions)]);
}

@override
String toString() {
  final _this = this as ViewsState;
  return 'ViewsState(sample: ${_this.sample}, source: ${_this.source}, refine: ${_this.refine}, docs: ${_this.docs}, catalog: ${_this.catalog}, width: ${_this.width}, density: ${_this.density}, tab: ${_this.tab}, project: ${_this.project}, stack: ${_this.stack}, data: ${_this.data}, children: ${_this.children}, checks: ${_this.checks}, result: ${_this.result}, open: ${_this.open}, keys: ${_this.keys}, alarms: ${_this.alarms}, grants: ${_this.grants}, draft: ${_this.draft}, projects: ${_this.projects}, manifest: ${_this.manifest}, readOnly: ${_this.readOnly}, artifactWrites: ${_this.artifactWrites}, servedInBrowser: ${_this.servedInBrowser}, running: ${_this.running}, editing: ${_this.editing}, selectedProject: ${_this.selectedProject}, projectsFilter: ${_this.projectsFilter}, share: ${_this.share}, unservedActions: ${_this.unservedActions})';
}


}

/// @nodoc
abstract mixin class $ViewsStateCopyWith<$Res>  {
  factory $ViewsStateCopyWith(ViewsState value, $Res Function(ViewsState) _then) = _$ViewsStateCopyWithImpl;
@useResult
$Res call({
 ViewOrigin sample, String source, String refine, IMap<String, String> docs, IMap<String, JsonMap> catalog, ViewsWidth width, ViewsDensity density, ViewsTab tab, bool project, IList<ViewPlace> stack, IMap<String, Object> data, IMap<String, IList<String>> children, IList<ViewCheck> checks, ViewResult? result, bool open, IMap<String, ViewKeyState> keys, IMap<String, ViewAlarmLevel> alarms, IList<Grant> grants, String draft, IList<ViewProjectEntry> projects, String? manifest, bool readOnly, bool? artifactWrites, bool servedInBrowser, bool running, String? editing, String? selectedProject, ViewProjectsFilter projectsFilter, ViewShare share, IList<String> unservedActions
});


$ViewOriginCopyWith<$Res> get sample;$ViewResultCopyWith<$Res>? get result;$ViewShareCopyWith<$Res> get share;

}
/// @nodoc
class _$ViewsStateCopyWithImpl<$Res>
    implements $ViewsStateCopyWith<$Res> {
  _$ViewsStateCopyWithImpl(this._self, this._then);

  final ViewsState _self;
  final $Res Function(ViewsState) _then;

/// Create a copy of ViewsState
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? sample = null,Object? source = null,Object? refine = null,Object? docs = null,Object? catalog = null,Object? width = null,Object? density = null,Object? tab = null,Object? project = null,Object? stack = null,Object? data = null,Object? children = null,Object? checks = null,Object? result = freezed,Object? open = null,Object? keys = null,Object? alarms = null,Object? grants = null,Object? draft = null,Object? projects = null,Object? manifest = freezed,Object? readOnly = null,Object? artifactWrites = freezed,Object? servedInBrowser = null,Object? running = null,Object? editing = freezed,Object? selectedProject = freezed,Object? projectsFilter = null,Object? share = null,Object? unservedActions = null,}) {
  return _then(ViewsState(
sample: null == sample ? _self.sample : sample // ignore: cast_nullable_to_non_nullable
as ViewOrigin,source: null == source ? _self.source : source // ignore: cast_nullable_to_non_nullable
as String,refine: null == refine ? _self.refine : refine // ignore: cast_nullable_to_non_nullable
as String,docs: null == docs ? _self.docs : docs // ignore: cast_nullable_to_non_nullable
as IMap<String, String>,catalog: null == catalog ? _self.catalog : catalog // ignore: cast_nullable_to_non_nullable
as IMap<String, JsonMap>,width: null == width ? _self.width : width // ignore: cast_nullable_to_non_nullable
as ViewsWidth,density: null == density ? _self.density : density // ignore: cast_nullable_to_non_nullable
as ViewsDensity,tab: null == tab ? _self.tab : tab // ignore: cast_nullable_to_non_nullable
as ViewsTab,project: null == project ? _self.project : project // ignore: cast_nullable_to_non_nullable
as bool,stack: null == stack ? _self.stack : stack // ignore: cast_nullable_to_non_nullable
as IList<ViewPlace>,data: null == data ? _self.data : data // ignore: cast_nullable_to_non_nullable
as IMap<String, Object>,children: null == children ? _self.children : children // ignore: cast_nullable_to_non_nullable
as IMap<String, IList<String>>,checks: null == checks ? _self.checks : checks // ignore: cast_nullable_to_non_nullable
as IList<ViewCheck>,result: freezed == result ? _self.result : result // ignore: cast_nullable_to_non_nullable
as ViewResult?,open: null == open ? _self.open : open // ignore: cast_nullable_to_non_nullable
as bool,keys: null == keys ? _self.keys : keys // ignore: cast_nullable_to_non_nullable
as IMap<String, ViewKeyState>,alarms: null == alarms ? _self.alarms : alarms // ignore: cast_nullable_to_non_nullable
as IMap<String, ViewAlarmLevel>,grants: null == grants ? _self.grants : grants // ignore: cast_nullable_to_non_nullable
as IList<Grant>,draft: null == draft ? _self.draft : draft // ignore: cast_nullable_to_non_nullable
as String,projects: null == projects ? _self.projects : projects // ignore: cast_nullable_to_non_nullable
as IList<ViewProjectEntry>,manifest: freezed == manifest ? _self.manifest : manifest // ignore: cast_nullable_to_non_nullable
as String?,readOnly: null == readOnly ? _self.readOnly : readOnly // ignore: cast_nullable_to_non_nullable
as bool,artifactWrites: freezed == artifactWrites ? _self.artifactWrites : artifactWrites // ignore: cast_nullable_to_non_nullable
as bool?,servedInBrowser: null == servedInBrowser ? _self.servedInBrowser : servedInBrowser // ignore: cast_nullable_to_non_nullable
as bool,running: null == running ? _self.running : running // ignore: cast_nullable_to_non_nullable
as bool,editing: freezed == editing ? _self.editing : editing // ignore: cast_nullable_to_non_nullable
as String?,selectedProject: freezed == selectedProject ? _self.selectedProject : selectedProject // ignore: cast_nullable_to_non_nullable
as String?,projectsFilter: null == projectsFilter ? _self.projectsFilter : projectsFilter // ignore: cast_nullable_to_non_nullable
as ViewProjectsFilter,share: null == share ? _self.share : share // ignore: cast_nullable_to_non_nullable
as ViewShare,unservedActions: null == unservedActions ? _self.unservedActions : unservedActions // ignore: cast_nullable_to_non_nullable
as IList<String>,
  ));
}
/// Create a copy of ViewsState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$ViewOriginCopyWith<$Res> get sample {
  
  return $ViewOriginCopyWith<$Res>(_self.sample, (value) {
    return _then(_self.copyWith(sample: value));
  });
}/// Create a copy of ViewsState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$ViewResultCopyWith<$Res>? get result {
    if (_self.result == null) {
    return null;
  }

  return $ViewResultCopyWith<$Res>(_self.result!, (value) {
    return _then(_self.copyWith(result: value));
  });
}/// Create a copy of ViewsState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$ViewShareCopyWith<$Res> get share {
  
  return $ViewShareCopyWith<$Res>(_self.share, (value) {
    return _then(_self.copyWith(share: value));
  });
}
}



/// @nodoc


class _ViewsState implements ViewsState {
  const _ViewsState({this.sample = const ViewOrigin.sample(ViewSample.demoPlant), this.source = '', this.refine = '', this.docs = const IMapConst({}), this.catalog = const IMapConst({}), this.width = ViewsWidth.desktop, this.density = ViewsDensity.auto, this.tab = ViewsTab.checks, this.project = false, this.stack = const IListConst([]), this.data = const IMapConst({}), this.children = const IMapConst({}), this.checks = const IListConst([]), this.result, this.open = false, this.keys = const IMapConst({}), this.alarms = const IMapConst({}), this.grants = const IListConst([]), this.draft = '', this.projects = const IListConst([]), this.manifest, this.readOnly = false, this.artifactWrites, this.servedInBrowser = false, this.running = false, this.editing, this.selectedProject, this.projectsFilter = ViewProjectsFilter.all, this.share = const ViewShare(), this.unservedActions = const IListConst([])});
  

@override@JsonKey() final  ViewOrigin sample;
@override@JsonKey() final  String source;
@override@JsonKey() final  String refine;
@override@JsonKey() final  IMap<String, String> docs;
@override@JsonKey() final  IMap<String, JsonMap> catalog;
@override@JsonKey() final  ViewsWidth width;
@override@JsonKey() final  ViewsDensity density;
@override@JsonKey() final  ViewsTab tab;
@override@JsonKey() final  bool project;
@override@JsonKey() final  IList<ViewPlace> stack;
@override@JsonKey() final  IMap<String, Object> data;
@override@JsonKey() final  IMap<String, IList<String>> children;
@override@JsonKey() final  IList<ViewCheck> checks;
@override final  ViewResult? result;
@override@JsonKey() final  bool open;
@override@JsonKey() final  IMap<String, ViewKeyState> keys;
@override@JsonKey() final  IMap<String, ViewAlarmLevel> alarms;
@override@JsonKey() final  IList<Grant> grants;
@override@JsonKey() final  String draft;
/// The view projects Studio keeps on this computer, the first one kept
/// first (docs/studio.md §7.9): the tray's menu names them.
@override@JsonKey() final  IList<ViewProjectEntry> projects;
/// The file of the manifest of a kept project on screen (a preview
/// window); null: the manifest of the sample on screen.
@override final  String? manifest;
/// The project on screen may not set values or run actions (a kept
/// project whose *May set values* is off, in its preview window).
@override@JsonKey() final  bool readOnly;
/// The site lets HTML pages set values (`artifact_writes`, ADR 0058),
/// as the gateway said when the project opened; null: not asked.
@override final  bool? artifactWrites;
/// The server of the project on screen says its HTML pages may be drawn
/// in a browser (the viewer, which keeps no projects of its own). Read
/// through `SelectViews.artifactsInBrowser`.
@override@JsonKey() final  bool servedInBrowser;
/// A kept project runs inside Studio (*Open* in Views), not in the lab.
@override@JsonKey() final  bool running;
/// The kept project *Edit* handed to the lab, until the lab takes it.
@override final  String? editing;
/// The project picked in the Views workspace, by its id.
@override final  String? selectedProject;
/// Which projects the Views workspace lists.
@override@JsonKey() final  ViewProjectsFilter projectsFilter;
@override@JsonKey() final  ViewShare share;
/// The actions (`<key> <action>`) of the project asked for in the
/// browser that a session for one project does not serve (ADR 0078):
/// the person is asked before it opens. Empty: nothing to ask.
@override@JsonKey() final  IList<String> unservedActions;

/// Create a copy of ViewsState
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$ViewsStateCopyWith<_ViewsState> get copyWith => __$ViewsStateCopyWithImpl<_ViewsState>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _ViewsState&&(identical(other.sample, sample) || other.sample == sample)&&(identical(other.source, source) || other.source == source)&&(identical(other.refine, refine) || other.refine == refine)&&(identical(other.docs, docs) || other.docs == docs)&&(identical(other.catalog, catalog) || other.catalog == catalog)&&(identical(other.width, width) || other.width == width)&&(identical(other.density, density) || other.density == density)&&(identical(other.tab, tab) || other.tab == tab)&&(identical(other.project, project) || other.project == project)&&const DeepCollectionEquality().equals(other.stack, stack)&&(identical(other.data, data) || other.data == data)&&(identical(other.children, children) || other.children == children)&&const DeepCollectionEquality().equals(other.checks, checks)&&(identical(other.result, result) || other.result == result)&&(identical(other.open, open) || other.open == open)&&(identical(other.keys, keys) || other.keys == keys)&&(identical(other.alarms, alarms) || other.alarms == alarms)&&const DeepCollectionEquality().equals(other.grants, grants)&&(identical(other.draft, draft) || other.draft == draft)&&const DeepCollectionEquality().equals(other.projects, projects)&&(identical(other.manifest, manifest) || other.manifest == manifest)&&(identical(other.readOnly, readOnly) || other.readOnly == readOnly)&&(identical(other.artifactWrites, artifactWrites) || other.artifactWrites == artifactWrites)&&(identical(other.servedInBrowser, servedInBrowser) || other.servedInBrowser == servedInBrowser)&&(identical(other.running, running) || other.running == running)&&(identical(other.editing, editing) || other.editing == editing)&&(identical(other.selectedProject, selectedProject) || other.selectedProject == selectedProject)&&(identical(other.projectsFilter, projectsFilter) || other.projectsFilter == projectsFilter)&&(identical(other.share, share) || other.share == share)&&const DeepCollectionEquality().equals(other.unservedActions, unservedActions));
}


@override
int get hashCode {
    return Object.hashAll([runtimeType,sample,source,refine,docs,catalog,width,density,tab,project,const DeepCollectionEquality().hash(stack),data,children,const DeepCollectionEquality().hash(checks),result,open,keys,alarms,const DeepCollectionEquality().hash(grants),draft,const DeepCollectionEquality().hash(projects),manifest,readOnly,artifactWrites,servedInBrowser,running,editing,selectedProject,projectsFilter,share,const DeepCollectionEquality().hash(unservedActions)]);
}

@override
String toString() {
    return 'ViewsState(sample: $sample, source: $source, refine: $refine, docs: $docs, catalog: $catalog, width: $width, density: $density, tab: $tab, project: $project, stack: $stack, data: $data, children: $children, checks: $checks, result: $result, open: $open, keys: $keys, alarms: $alarms, grants: $grants, draft: $draft, projects: $projects, manifest: $manifest, readOnly: $readOnly, artifactWrites: $artifactWrites, servedInBrowser: $servedInBrowser, running: $running, editing: $editing, selectedProject: $selectedProject, projectsFilter: $projectsFilter, share: $share, unservedActions: $unservedActions)';
}


}

/// @nodoc
abstract mixin class _$ViewsStateCopyWith<$Res> implements $ViewsStateCopyWith<$Res> {
  factory _$ViewsStateCopyWith(_ViewsState value, $Res Function(_ViewsState) _then) = __$ViewsStateCopyWithImpl;
@override @useResult
$Res call({
 ViewOrigin sample, String source, String refine, IMap<String, String> docs, IMap<String, JsonMap> catalog, ViewsWidth width, ViewsDensity density, ViewsTab tab, bool project, IList<ViewPlace> stack, IMap<String, Object> data, IMap<String, IList<String>> children, IList<ViewCheck> checks, ViewResult? result, bool open, IMap<String, ViewKeyState> keys, IMap<String, ViewAlarmLevel> alarms, IList<Grant> grants, String draft, IList<ViewProjectEntry> projects, String? manifest, bool readOnly, bool? artifactWrites, bool servedInBrowser, bool running, String? editing, String? selectedProject, ViewProjectsFilter projectsFilter, ViewShare share, IList<String> unservedActions
});


@override $ViewOriginCopyWith<$Res> get sample;@override $ViewResultCopyWith<$Res>? get result;@override $ViewShareCopyWith<$Res> get share;

}
/// @nodoc
class __$ViewsStateCopyWithImpl<$Res>
    implements _$ViewsStateCopyWith<$Res> {
  __$ViewsStateCopyWithImpl(this._self, this._then);

  final _ViewsState _self;
  final $Res Function(_ViewsState) _then;

/// Create a copy of ViewsState
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? sample = null,Object? source = null,Object? refine = null,Object? docs = null,Object? catalog = null,Object? width = null,Object? density = null,Object? tab = null,Object? project = null,Object? stack = null,Object? data = null,Object? children = null,Object? checks = null,Object? result = freezed,Object? open = null,Object? keys = null,Object? alarms = null,Object? grants = null,Object? draft = null,Object? projects = null,Object? manifest = freezed,Object? readOnly = null,Object? artifactWrites = freezed,Object? servedInBrowser = null,Object? running = null,Object? editing = freezed,Object? selectedProject = freezed,Object? projectsFilter = null,Object? share = null,Object? unservedActions = null,}) {
  return _then(_ViewsState(
sample: null == sample ? _self.sample : sample // ignore: cast_nullable_to_non_nullable
as ViewOrigin,source: null == source ? _self.source : source // ignore: cast_nullable_to_non_nullable
as String,refine: null == refine ? _self.refine : refine // ignore: cast_nullable_to_non_nullable
as String,docs: null == docs ? _self.docs : docs // ignore: cast_nullable_to_non_nullable
as IMap<String, String>,catalog: null == catalog ? _self.catalog : catalog // ignore: cast_nullable_to_non_nullable
as IMap<String, JsonMap>,width: null == width ? _self.width : width // ignore: cast_nullable_to_non_nullable
as ViewsWidth,density: null == density ? _self.density : density // ignore: cast_nullable_to_non_nullable
as ViewsDensity,tab: null == tab ? _self.tab : tab // ignore: cast_nullable_to_non_nullable
as ViewsTab,project: null == project ? _self.project : project // ignore: cast_nullable_to_non_nullable
as bool,stack: null == stack ? _self.stack : stack // ignore: cast_nullable_to_non_nullable
as IList<ViewPlace>,data: null == data ? _self.data : data // ignore: cast_nullable_to_non_nullable
as IMap<String, Object>,children: null == children ? _self.children : children // ignore: cast_nullable_to_non_nullable
as IMap<String, IList<String>>,checks: null == checks ? _self.checks : checks // ignore: cast_nullable_to_non_nullable
as IList<ViewCheck>,result: freezed == result ? _self.result : result // ignore: cast_nullable_to_non_nullable
as ViewResult?,open: null == open ? _self.open : open // ignore: cast_nullable_to_non_nullable
as bool,keys: null == keys ? _self.keys : keys // ignore: cast_nullable_to_non_nullable
as IMap<String, ViewKeyState>,alarms: null == alarms ? _self.alarms : alarms // ignore: cast_nullable_to_non_nullable
as IMap<String, ViewAlarmLevel>,grants: null == grants ? _self.grants : grants // ignore: cast_nullable_to_non_nullable
as IList<Grant>,draft: null == draft ? _self.draft : draft // ignore: cast_nullable_to_non_nullable
as String,projects: null == projects ? _self.projects : projects // ignore: cast_nullable_to_non_nullable
as IList<ViewProjectEntry>,manifest: freezed == manifest ? _self.manifest : manifest // ignore: cast_nullable_to_non_nullable
as String?,readOnly: null == readOnly ? _self.readOnly : readOnly // ignore: cast_nullable_to_non_nullable
as bool,artifactWrites: freezed == artifactWrites ? _self.artifactWrites : artifactWrites // ignore: cast_nullable_to_non_nullable
as bool?,servedInBrowser: null == servedInBrowser ? _self.servedInBrowser : servedInBrowser // ignore: cast_nullable_to_non_nullable
as bool,running: null == running ? _self.running : running // ignore: cast_nullable_to_non_nullable
as bool,editing: freezed == editing ? _self.editing : editing // ignore: cast_nullable_to_non_nullable
as String?,selectedProject: freezed == selectedProject ? _self.selectedProject : selectedProject // ignore: cast_nullable_to_non_nullable
as String?,projectsFilter: null == projectsFilter ? _self.projectsFilter : projectsFilter // ignore: cast_nullable_to_non_nullable
as ViewProjectsFilter,share: null == share ? _self.share : share // ignore: cast_nullable_to_non_nullable
as ViewShare,unservedActions: null == unservedActions ? _self.unservedActions : unservedActions // ignore: cast_nullable_to_non_nullable
as IList<String>,
  ));
}

/// Create a copy of ViewsState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$ViewOriginCopyWith<$Res> get sample {
  
  return $ViewOriginCopyWith<$Res>(_self.sample, (value) {
    return _then(_self.copyWith(sample: value));
  });
}/// Create a copy of ViewsState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$ViewResultCopyWith<$Res>? get result {
    if (_self.result == null) {
    return null;
  }

  return $ViewResultCopyWith<$Res>(_self.result!, (value) {
    return _then(_self.copyWith(result: value));
  });
}/// Create a copy of ViewsState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$ViewShareCopyWith<$Res> get share {
  
  return $ViewShareCopyWith<$Res>(_self.share, (value) {
    return _then(_self.copyWith(share: value));
  });
}
}

// dart format on
