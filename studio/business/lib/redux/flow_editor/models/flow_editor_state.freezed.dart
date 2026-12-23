// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'flow_editor_state.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$FlowEditorState {

 String? get flowId; FlowDraft? get draft; bool get dirty; IList<FlowProblem> get problems; String? get selectedBlock; IList<NodeType> get types; int get version; PaletteTab get palette; IMap<String, LiveValue> get ports; FlowDraft? get deployed;/// Why the broker refused the deployed flow's watch for good.
 Status? get watchRefused; IMap<String, LiveValue> get previewPorts; IMap<String, LiveValue> get previewSinks;/// The broker's compiler refused the draft's preview.
 FlowProblem? get previewError;/// Why the broker has no preview for this session.
 Status? get previewOff;/// The field the value viewer shows.
 FieldAt? get viewedField; ISet<String> get selection; IList<FlowDraft> get undo; IList<FlowDraft> get redo; UndoTag? get undoTag; String? get clipboard; String get treeQuery; String? get scopePrompt; IList<FlowFrame> get frames; IList<BlockInfo> get library;/// Why custom blocks are off; null once the library answered.
 LibraryOff? get libraryOff;/// The route the editor was opened on (`newFlowId`: a new flow).
 String? get route;/// The pipeline popup shows over the editor (ADR 0076).
 bool get pipelineOpen;/// The repeated step the popup shows open, by its name.
 String? get pipelineRow; IMap<String, int> get shownCopies;/// The definition a task of the assistant or an accepted draft of the
/// inbox (ADR 0058) proposed, as it came, while
/// the draft started from it; null for any other draft.
 FlowDraft? get proposed;
/// Create a copy of FlowEditorState
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$FlowEditorStateCopyWith<FlowEditorState> get copyWith => _$FlowEditorStateCopyWithImpl<FlowEditorState>(this as FlowEditorState, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as FlowEditorState;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is FlowEditorState&&(identical(other.flowId, _this.flowId) || other.flowId == _this.flowId)&&(identical(other.draft, _this.draft) || other.draft == _this.draft)&&(identical(other.dirty, _this.dirty) || other.dirty == _this.dirty)&&const DeepCollectionEquality().equals(other.problems, _this.problems)&&(identical(other.selectedBlock, _this.selectedBlock) || other.selectedBlock == _this.selectedBlock)&&const DeepCollectionEquality().equals(other.types, _this.types)&&(identical(other.version, _this.version) || other.version == _this.version)&&(identical(other.palette, _this.palette) || other.palette == _this.palette)&&(identical(other.ports, _this.ports) || other.ports == _this.ports)&&(identical(other.deployed, _this.deployed) || other.deployed == _this.deployed)&&(identical(other.watchRefused, _this.watchRefused) || other.watchRefused == _this.watchRefused)&&(identical(other.previewPorts, _this.previewPorts) || other.previewPorts == _this.previewPorts)&&(identical(other.previewSinks, _this.previewSinks) || other.previewSinks == _this.previewSinks)&&(identical(other.previewError, _this.previewError) || other.previewError == _this.previewError)&&(identical(other.previewOff, _this.previewOff) || other.previewOff == _this.previewOff)&&(identical(other.viewedField, _this.viewedField) || other.viewedField == _this.viewedField)&&const DeepCollectionEquality().equals(other.selection, _this.selection)&&const DeepCollectionEquality().equals(other.undo, _this.undo)&&const DeepCollectionEquality().equals(other.redo, _this.redo)&&(identical(other.undoTag, _this.undoTag) || other.undoTag == _this.undoTag)&&(identical(other.clipboard, _this.clipboard) || other.clipboard == _this.clipboard)&&(identical(other.treeQuery, _this.treeQuery) || other.treeQuery == _this.treeQuery)&&(identical(other.scopePrompt, _this.scopePrompt) || other.scopePrompt == _this.scopePrompt)&&const DeepCollectionEquality().equals(other.frames, _this.frames)&&const DeepCollectionEquality().equals(other.library, _this.library)&&(identical(other.libraryOff, _this.libraryOff) || other.libraryOff == _this.libraryOff)&&(identical(other.route, _this.route) || other.route == _this.route)&&(identical(other.pipelineOpen, _this.pipelineOpen) || other.pipelineOpen == _this.pipelineOpen)&&(identical(other.pipelineRow, _this.pipelineRow) || other.pipelineRow == _this.pipelineRow)&&(identical(other.shownCopies, _this.shownCopies) || other.shownCopies == _this.shownCopies)&&(identical(other.proposed, _this.proposed) || other.proposed == _this.proposed));
}


@override
int get hashCode {
  final _this = this as FlowEditorState;
  return Object.hashAll([runtimeType,_this.flowId,_this.draft,_this.dirty,const DeepCollectionEquality().hash(_this.problems),_this.selectedBlock,const DeepCollectionEquality().hash(_this.types),_this.version,_this.palette,_this.ports,_this.deployed,_this.watchRefused,_this.previewPorts,_this.previewSinks,_this.previewError,_this.previewOff,_this.viewedField,const DeepCollectionEquality().hash(_this.selection),const DeepCollectionEquality().hash(_this.undo),const DeepCollectionEquality().hash(_this.redo),_this.undoTag,_this.clipboard,_this.treeQuery,_this.scopePrompt,const DeepCollectionEquality().hash(_this.frames),const DeepCollectionEquality().hash(_this.library),_this.libraryOff,_this.route,_this.pipelineOpen,_this.pipelineRow,_this.shownCopies,_this.proposed]);
}

@override
String toString() {
  final _this = this as FlowEditorState;
  return 'FlowEditorState(flowId: ${_this.flowId}, draft: ${_this.draft}, dirty: ${_this.dirty}, problems: ${_this.problems}, selectedBlock: ${_this.selectedBlock}, types: ${_this.types}, version: ${_this.version}, palette: ${_this.palette}, ports: ${_this.ports}, deployed: ${_this.deployed}, watchRefused: ${_this.watchRefused}, previewPorts: ${_this.previewPorts}, previewSinks: ${_this.previewSinks}, previewError: ${_this.previewError}, previewOff: ${_this.previewOff}, viewedField: ${_this.viewedField}, selection: ${_this.selection}, undo: ${_this.undo}, redo: ${_this.redo}, undoTag: ${_this.undoTag}, clipboard: ${_this.clipboard}, treeQuery: ${_this.treeQuery}, scopePrompt: ${_this.scopePrompt}, frames: ${_this.frames}, library: ${_this.library}, libraryOff: ${_this.libraryOff}, route: ${_this.route}, pipelineOpen: ${_this.pipelineOpen}, pipelineRow: ${_this.pipelineRow}, shownCopies: ${_this.shownCopies}, proposed: ${_this.proposed})';
}


}

/// @nodoc
abstract mixin class $FlowEditorStateCopyWith<$Res>  {
  factory $FlowEditorStateCopyWith(FlowEditorState value, $Res Function(FlowEditorState) _then) = _$FlowEditorStateCopyWithImpl;
@useResult
$Res call({
 String? flowId, FlowDraft? draft, bool dirty, IList<FlowProblem> problems, String? selectedBlock, IList<NodeType> types, int version, PaletteTab palette, IMap<String, LiveValue> ports, FlowDraft? deployed, Status? watchRefused, IMap<String, LiveValue> previewPorts, IMap<String, LiveValue> previewSinks, FlowProblem? previewError, Status? previewOff, FieldAt? viewedField, ISet<String> selection, IList<FlowDraft> undo, IList<FlowDraft> redo, UndoTag? undoTag, String? clipboard, String treeQuery, String? scopePrompt, IList<FlowFrame> frames, IList<BlockInfo> library, LibraryOff? libraryOff, String? route, bool pipelineOpen, String? pipelineRow, IMap<String, int> shownCopies, FlowDraft? proposed
});


$FlowDraftCopyWith<$Res>? get draft;$FlowDraftCopyWith<$Res>? get deployed;$FlowProblemCopyWith<$Res>? get previewError;$UndoTagCopyWith<$Res>? get undoTag;$LibraryOffCopyWith<$Res>? get libraryOff;$FlowDraftCopyWith<$Res>? get proposed;

}
/// @nodoc
class _$FlowEditorStateCopyWithImpl<$Res>
    implements $FlowEditorStateCopyWith<$Res> {
  _$FlowEditorStateCopyWithImpl(this._self, this._then);

  final FlowEditorState _self;
  final $Res Function(FlowEditorState) _then;

/// Create a copy of FlowEditorState
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? flowId = freezed,Object? draft = freezed,Object? dirty = null,Object? problems = null,Object? selectedBlock = freezed,Object? types = null,Object? version = null,Object? palette = null,Object? ports = null,Object? deployed = freezed,Object? watchRefused = freezed,Object? previewPorts = null,Object? previewSinks = null,Object? previewError = freezed,Object? previewOff = freezed,Object? viewedField = freezed,Object? selection = null,Object? undo = null,Object? redo = null,Object? undoTag = freezed,Object? clipboard = freezed,Object? treeQuery = null,Object? scopePrompt = freezed,Object? frames = null,Object? library = null,Object? libraryOff = freezed,Object? route = freezed,Object? pipelineOpen = null,Object? pipelineRow = freezed,Object? shownCopies = null,Object? proposed = freezed,}) {
  return _then(FlowEditorState(
flowId: freezed == flowId ? _self.flowId : flowId // ignore: cast_nullable_to_non_nullable
as String?,draft: freezed == draft ? _self.draft : draft // ignore: cast_nullable_to_non_nullable
as FlowDraft?,dirty: null == dirty ? _self.dirty : dirty // ignore: cast_nullable_to_non_nullable
as bool,problems: null == problems ? _self.problems : problems // ignore: cast_nullable_to_non_nullable
as IList<FlowProblem>,selectedBlock: freezed == selectedBlock ? _self.selectedBlock : selectedBlock // ignore: cast_nullable_to_non_nullable
as String?,types: null == types ? _self.types : types // ignore: cast_nullable_to_non_nullable
as IList<NodeType>,version: null == version ? _self.version : version // ignore: cast_nullable_to_non_nullable
as int,palette: null == palette ? _self.palette : palette // ignore: cast_nullable_to_non_nullable
as PaletteTab,ports: null == ports ? _self.ports : ports // ignore: cast_nullable_to_non_nullable
as IMap<String, LiveValue>,deployed: freezed == deployed ? _self.deployed : deployed // ignore: cast_nullable_to_non_nullable
as FlowDraft?,watchRefused: freezed == watchRefused ? _self.watchRefused : watchRefused // ignore: cast_nullable_to_non_nullable
as Status?,previewPorts: null == previewPorts ? _self.previewPorts : previewPorts // ignore: cast_nullable_to_non_nullable
as IMap<String, LiveValue>,previewSinks: null == previewSinks ? _self.previewSinks : previewSinks // ignore: cast_nullable_to_non_nullable
as IMap<String, LiveValue>,previewError: freezed == previewError ? _self.previewError : previewError // ignore: cast_nullable_to_non_nullable
as FlowProblem?,previewOff: freezed == previewOff ? _self.previewOff : previewOff // ignore: cast_nullable_to_non_nullable
as Status?,viewedField: freezed == viewedField ? _self.viewedField : viewedField // ignore: cast_nullable_to_non_nullable
as FieldAt?,selection: null == selection ? _self.selection : selection // ignore: cast_nullable_to_non_nullable
as ISet<String>,undo: null == undo ? _self.undo : undo // ignore: cast_nullable_to_non_nullable
as IList<FlowDraft>,redo: null == redo ? _self.redo : redo // ignore: cast_nullable_to_non_nullable
as IList<FlowDraft>,undoTag: freezed == undoTag ? _self.undoTag : undoTag // ignore: cast_nullable_to_non_nullable
as UndoTag?,clipboard: freezed == clipboard ? _self.clipboard : clipboard // ignore: cast_nullable_to_non_nullable
as String?,treeQuery: null == treeQuery ? _self.treeQuery : treeQuery // ignore: cast_nullable_to_non_nullable
as String,scopePrompt: freezed == scopePrompt ? _self.scopePrompt : scopePrompt // ignore: cast_nullable_to_non_nullable
as String?,frames: null == frames ? _self.frames : frames // ignore: cast_nullable_to_non_nullable
as IList<FlowFrame>,library: null == library ? _self.library : library // ignore: cast_nullable_to_non_nullable
as IList<BlockInfo>,libraryOff: freezed == libraryOff ? _self.libraryOff : libraryOff // ignore: cast_nullable_to_non_nullable
as LibraryOff?,route: freezed == route ? _self.route : route // ignore: cast_nullable_to_non_nullable
as String?,pipelineOpen: null == pipelineOpen ? _self.pipelineOpen : pipelineOpen // ignore: cast_nullable_to_non_nullable
as bool,pipelineRow: freezed == pipelineRow ? _self.pipelineRow : pipelineRow // ignore: cast_nullable_to_non_nullable
as String?,shownCopies: null == shownCopies ? _self.shownCopies : shownCopies // ignore: cast_nullable_to_non_nullable
as IMap<String, int>,proposed: freezed == proposed ? _self.proposed : proposed // ignore: cast_nullable_to_non_nullable
as FlowDraft?,
  ));
}
/// Create a copy of FlowEditorState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$FlowDraftCopyWith<$Res>? get draft {
    if (_self.draft == null) {
    return null;
  }

  return $FlowDraftCopyWith<$Res>(_self.draft!, (value) {
    return _then(_self.copyWith(draft: value));
  });
}/// Create a copy of FlowEditorState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$FlowDraftCopyWith<$Res>? get deployed {
    if (_self.deployed == null) {
    return null;
  }

  return $FlowDraftCopyWith<$Res>(_self.deployed!, (value) {
    return _then(_self.copyWith(deployed: value));
  });
}/// Create a copy of FlowEditorState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$FlowProblemCopyWith<$Res>? get previewError {
    if (_self.previewError == null) {
    return null;
  }

  return $FlowProblemCopyWith<$Res>(_self.previewError!, (value) {
    return _then(_self.copyWith(previewError: value));
  });
}/// Create a copy of FlowEditorState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$UndoTagCopyWith<$Res>? get undoTag {
    if (_self.undoTag == null) {
    return null;
  }

  return $UndoTagCopyWith<$Res>(_self.undoTag!, (value) {
    return _then(_self.copyWith(undoTag: value));
  });
}/// Create a copy of FlowEditorState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$LibraryOffCopyWith<$Res>? get libraryOff {
    if (_self.libraryOff == null) {
    return null;
  }

  return $LibraryOffCopyWith<$Res>(_self.libraryOff!, (value) {
    return _then(_self.copyWith(libraryOff: value));
  });
}/// Create a copy of FlowEditorState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$FlowDraftCopyWith<$Res>? get proposed {
    if (_self.proposed == null) {
    return null;
  }

  return $FlowDraftCopyWith<$Res>(_self.proposed!, (value) {
    return _then(_self.copyWith(proposed: value));
  });
}
}



/// @nodoc


class _FlowEditorState implements FlowEditorState {
  const _FlowEditorState({this.flowId, this.draft, this.dirty = false, this.problems = const IListConst([]), this.selectedBlock, this.types = const IListConst([]), this.version = 0, this.palette = PaletteTab.blocks, this.ports = const IMapConst({}), this.deployed, this.watchRefused, this.previewPorts = const IMapConst({}), this.previewSinks = const IMapConst({}), this.previewError, this.previewOff, this.viewedField, this.selection = const ISetConst({}), this.undo = const IListConst([]), this.redo = const IListConst([]), this.undoTag, this.clipboard, this.treeQuery = '', this.scopePrompt, this.frames = const IListConst([]), this.library = const IListConst([]), this.libraryOff, this.route, this.pipelineOpen = false, this.pipelineRow, this.shownCopies = const IMapConst({}), this.proposed});
  

@override final  String? flowId;
@override final  FlowDraft? draft;
@override@JsonKey() final  bool dirty;
@override@JsonKey() final  IList<FlowProblem> problems;
@override final  String? selectedBlock;
@override@JsonKey() final  IList<NodeType> types;
@override@JsonKey() final  int version;
@override@JsonKey() final  PaletteTab palette;
@override@JsonKey() final  IMap<String, LiveValue> ports;
@override final  FlowDraft? deployed;
/// Why the broker refused the deployed flow's watch for good.
@override final  Status? watchRefused;
@override@JsonKey() final  IMap<String, LiveValue> previewPorts;
@override@JsonKey() final  IMap<String, LiveValue> previewSinks;
/// The broker's compiler refused the draft's preview.
@override final  FlowProblem? previewError;
/// Why the broker has no preview for this session.
@override final  Status? previewOff;
/// The field the value viewer shows.
@override final  FieldAt? viewedField;
@override@JsonKey() final  ISet<String> selection;
@override@JsonKey() final  IList<FlowDraft> undo;
@override@JsonKey() final  IList<FlowDraft> redo;
@override final  UndoTag? undoTag;
@override final  String? clipboard;
@override@JsonKey() final  String treeQuery;
@override final  String? scopePrompt;
@override@JsonKey() final  IList<FlowFrame> frames;
@override@JsonKey() final  IList<BlockInfo> library;
/// Why custom blocks are off; null once the library answered.
@override final  LibraryOff? libraryOff;
/// The route the editor was opened on (`newFlowId`: a new flow).
@override final  String? route;
/// The pipeline popup shows over the editor (ADR 0076).
@override@JsonKey() final  bool pipelineOpen;
/// The repeated step the popup shows open, by its name.
@override final  String? pipelineRow;
@override@JsonKey() final  IMap<String, int> shownCopies;
/// The definition a task of the assistant or an accepted draft of the
/// inbox (ADR 0058) proposed, as it came, while
/// the draft started from it; null for any other draft.
@override final  FlowDraft? proposed;

/// Create a copy of FlowEditorState
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$FlowEditorStateCopyWith<_FlowEditorState> get copyWith => __$FlowEditorStateCopyWithImpl<_FlowEditorState>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _FlowEditorState&&(identical(other.flowId, flowId) || other.flowId == flowId)&&(identical(other.draft, draft) || other.draft == draft)&&(identical(other.dirty, dirty) || other.dirty == dirty)&&const DeepCollectionEquality().equals(other.problems, problems)&&(identical(other.selectedBlock, selectedBlock) || other.selectedBlock == selectedBlock)&&const DeepCollectionEquality().equals(other.types, types)&&(identical(other.version, version) || other.version == version)&&(identical(other.palette, palette) || other.palette == palette)&&(identical(other.ports, ports) || other.ports == ports)&&(identical(other.deployed, deployed) || other.deployed == deployed)&&(identical(other.watchRefused, watchRefused) || other.watchRefused == watchRefused)&&(identical(other.previewPorts, previewPorts) || other.previewPorts == previewPorts)&&(identical(other.previewSinks, previewSinks) || other.previewSinks == previewSinks)&&(identical(other.previewError, previewError) || other.previewError == previewError)&&(identical(other.previewOff, previewOff) || other.previewOff == previewOff)&&(identical(other.viewedField, viewedField) || other.viewedField == viewedField)&&const DeepCollectionEquality().equals(other.selection, selection)&&const DeepCollectionEquality().equals(other.undo, undo)&&const DeepCollectionEquality().equals(other.redo, redo)&&(identical(other.undoTag, undoTag) || other.undoTag == undoTag)&&(identical(other.clipboard, clipboard) || other.clipboard == clipboard)&&(identical(other.treeQuery, treeQuery) || other.treeQuery == treeQuery)&&(identical(other.scopePrompt, scopePrompt) || other.scopePrompt == scopePrompt)&&const DeepCollectionEquality().equals(other.frames, frames)&&const DeepCollectionEquality().equals(other.library, library)&&(identical(other.libraryOff, libraryOff) || other.libraryOff == libraryOff)&&(identical(other.route, route) || other.route == route)&&(identical(other.pipelineOpen, pipelineOpen) || other.pipelineOpen == pipelineOpen)&&(identical(other.pipelineRow, pipelineRow) || other.pipelineRow == pipelineRow)&&(identical(other.shownCopies, shownCopies) || other.shownCopies == shownCopies)&&(identical(other.proposed, proposed) || other.proposed == proposed));
}


@override
int get hashCode {
    return Object.hashAll([runtimeType,flowId,draft,dirty,const DeepCollectionEquality().hash(problems),selectedBlock,const DeepCollectionEquality().hash(types),version,palette,ports,deployed,watchRefused,previewPorts,previewSinks,previewError,previewOff,viewedField,const DeepCollectionEquality().hash(selection),const DeepCollectionEquality().hash(undo),const DeepCollectionEquality().hash(redo),undoTag,clipboard,treeQuery,scopePrompt,const DeepCollectionEquality().hash(frames),const DeepCollectionEquality().hash(library),libraryOff,route,pipelineOpen,pipelineRow,shownCopies,proposed]);
}

@override
String toString() {
    return 'FlowEditorState(flowId: $flowId, draft: $draft, dirty: $dirty, problems: $problems, selectedBlock: $selectedBlock, types: $types, version: $version, palette: $palette, ports: $ports, deployed: $deployed, watchRefused: $watchRefused, previewPorts: $previewPorts, previewSinks: $previewSinks, previewError: $previewError, previewOff: $previewOff, viewedField: $viewedField, selection: $selection, undo: $undo, redo: $redo, undoTag: $undoTag, clipboard: $clipboard, treeQuery: $treeQuery, scopePrompt: $scopePrompt, frames: $frames, library: $library, libraryOff: $libraryOff, route: $route, pipelineOpen: $pipelineOpen, pipelineRow: $pipelineRow, shownCopies: $shownCopies, proposed: $proposed)';
}


}

/// @nodoc
abstract mixin class _$FlowEditorStateCopyWith<$Res> implements $FlowEditorStateCopyWith<$Res> {
  factory _$FlowEditorStateCopyWith(_FlowEditorState value, $Res Function(_FlowEditorState) _then) = __$FlowEditorStateCopyWithImpl;
@override @useResult
$Res call({
 String? flowId, FlowDraft? draft, bool dirty, IList<FlowProblem> problems, String? selectedBlock, IList<NodeType> types, int version, PaletteTab palette, IMap<String, LiveValue> ports, FlowDraft? deployed, Status? watchRefused, IMap<String, LiveValue> previewPorts, IMap<String, LiveValue> previewSinks, FlowProblem? previewError, Status? previewOff, FieldAt? viewedField, ISet<String> selection, IList<FlowDraft> undo, IList<FlowDraft> redo, UndoTag? undoTag, String? clipboard, String treeQuery, String? scopePrompt, IList<FlowFrame> frames, IList<BlockInfo> library, LibraryOff? libraryOff, String? route, bool pipelineOpen, String? pipelineRow, IMap<String, int> shownCopies, FlowDraft? proposed
});


@override $FlowDraftCopyWith<$Res>? get draft;@override $FlowDraftCopyWith<$Res>? get deployed;@override $FlowProblemCopyWith<$Res>? get previewError;@override $UndoTagCopyWith<$Res>? get undoTag;@override $LibraryOffCopyWith<$Res>? get libraryOff;@override $FlowDraftCopyWith<$Res>? get proposed;

}
/// @nodoc
class __$FlowEditorStateCopyWithImpl<$Res>
    implements _$FlowEditorStateCopyWith<$Res> {
  __$FlowEditorStateCopyWithImpl(this._self, this._then);

  final _FlowEditorState _self;
  final $Res Function(_FlowEditorState) _then;

/// Create a copy of FlowEditorState
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? flowId = freezed,Object? draft = freezed,Object? dirty = null,Object? problems = null,Object? selectedBlock = freezed,Object? types = null,Object? version = null,Object? palette = null,Object? ports = null,Object? deployed = freezed,Object? watchRefused = freezed,Object? previewPorts = null,Object? previewSinks = null,Object? previewError = freezed,Object? previewOff = freezed,Object? viewedField = freezed,Object? selection = null,Object? undo = null,Object? redo = null,Object? undoTag = freezed,Object? clipboard = freezed,Object? treeQuery = null,Object? scopePrompt = freezed,Object? frames = null,Object? library = null,Object? libraryOff = freezed,Object? route = freezed,Object? pipelineOpen = null,Object? pipelineRow = freezed,Object? shownCopies = null,Object? proposed = freezed,}) {
  return _then(_FlowEditorState(
flowId: freezed == flowId ? _self.flowId : flowId // ignore: cast_nullable_to_non_nullable
as String?,draft: freezed == draft ? _self.draft : draft // ignore: cast_nullable_to_non_nullable
as FlowDraft?,dirty: null == dirty ? _self.dirty : dirty // ignore: cast_nullable_to_non_nullable
as bool,problems: null == problems ? _self.problems : problems // ignore: cast_nullable_to_non_nullable
as IList<FlowProblem>,selectedBlock: freezed == selectedBlock ? _self.selectedBlock : selectedBlock // ignore: cast_nullable_to_non_nullable
as String?,types: null == types ? _self.types : types // ignore: cast_nullable_to_non_nullable
as IList<NodeType>,version: null == version ? _self.version : version // ignore: cast_nullable_to_non_nullable
as int,palette: null == palette ? _self.palette : palette // ignore: cast_nullable_to_non_nullable
as PaletteTab,ports: null == ports ? _self.ports : ports // ignore: cast_nullable_to_non_nullable
as IMap<String, LiveValue>,deployed: freezed == deployed ? _self.deployed : deployed // ignore: cast_nullable_to_non_nullable
as FlowDraft?,watchRefused: freezed == watchRefused ? _self.watchRefused : watchRefused // ignore: cast_nullable_to_non_nullable
as Status?,previewPorts: null == previewPorts ? _self.previewPorts : previewPorts // ignore: cast_nullable_to_non_nullable
as IMap<String, LiveValue>,previewSinks: null == previewSinks ? _self.previewSinks : previewSinks // ignore: cast_nullable_to_non_nullable
as IMap<String, LiveValue>,previewError: freezed == previewError ? _self.previewError : previewError // ignore: cast_nullable_to_non_nullable
as FlowProblem?,previewOff: freezed == previewOff ? _self.previewOff : previewOff // ignore: cast_nullable_to_non_nullable
as Status?,viewedField: freezed == viewedField ? _self.viewedField : viewedField // ignore: cast_nullable_to_non_nullable
as FieldAt?,selection: null == selection ? _self.selection : selection // ignore: cast_nullable_to_non_nullable
as ISet<String>,undo: null == undo ? _self.undo : undo // ignore: cast_nullable_to_non_nullable
as IList<FlowDraft>,redo: null == redo ? _self.redo : redo // ignore: cast_nullable_to_non_nullable
as IList<FlowDraft>,undoTag: freezed == undoTag ? _self.undoTag : undoTag // ignore: cast_nullable_to_non_nullable
as UndoTag?,clipboard: freezed == clipboard ? _self.clipboard : clipboard // ignore: cast_nullable_to_non_nullable
as String?,treeQuery: null == treeQuery ? _self.treeQuery : treeQuery // ignore: cast_nullable_to_non_nullable
as String,scopePrompt: freezed == scopePrompt ? _self.scopePrompt : scopePrompt // ignore: cast_nullable_to_non_nullable
as String?,frames: null == frames ? _self.frames : frames // ignore: cast_nullable_to_non_nullable
as IList<FlowFrame>,library: null == library ? _self.library : library // ignore: cast_nullable_to_non_nullable
as IList<BlockInfo>,libraryOff: freezed == libraryOff ? _self.libraryOff : libraryOff // ignore: cast_nullable_to_non_nullable
as LibraryOff?,route: freezed == route ? _self.route : route // ignore: cast_nullable_to_non_nullable
as String?,pipelineOpen: null == pipelineOpen ? _self.pipelineOpen : pipelineOpen // ignore: cast_nullable_to_non_nullable
as bool,pipelineRow: freezed == pipelineRow ? _self.pipelineRow : pipelineRow // ignore: cast_nullable_to_non_nullable
as String?,shownCopies: null == shownCopies ? _self.shownCopies : shownCopies // ignore: cast_nullable_to_non_nullable
as IMap<String, int>,proposed: freezed == proposed ? _self.proposed : proposed // ignore: cast_nullable_to_non_nullable
as FlowDraft?,
  ));
}

/// Create a copy of FlowEditorState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$FlowDraftCopyWith<$Res>? get draft {
    if (_self.draft == null) {
    return null;
  }

  return $FlowDraftCopyWith<$Res>(_self.draft!, (value) {
    return _then(_self.copyWith(draft: value));
  });
}/// Create a copy of FlowEditorState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$FlowDraftCopyWith<$Res>? get deployed {
    if (_self.deployed == null) {
    return null;
  }

  return $FlowDraftCopyWith<$Res>(_self.deployed!, (value) {
    return _then(_self.copyWith(deployed: value));
  });
}/// Create a copy of FlowEditorState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$FlowProblemCopyWith<$Res>? get previewError {
    if (_self.previewError == null) {
    return null;
  }

  return $FlowProblemCopyWith<$Res>(_self.previewError!, (value) {
    return _then(_self.copyWith(previewError: value));
  });
}/// Create a copy of FlowEditorState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$UndoTagCopyWith<$Res>? get undoTag {
    if (_self.undoTag == null) {
    return null;
  }

  return $UndoTagCopyWith<$Res>(_self.undoTag!, (value) {
    return _then(_self.copyWith(undoTag: value));
  });
}/// Create a copy of FlowEditorState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$LibraryOffCopyWith<$Res>? get libraryOff {
    if (_self.libraryOff == null) {
    return null;
  }

  return $LibraryOffCopyWith<$Res>(_self.libraryOff!, (value) {
    return _then(_self.copyWith(libraryOff: value));
  });
}/// Create a copy of FlowEditorState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$FlowDraftCopyWith<$Res>? get proposed {
    if (_self.proposed == null) {
    return null;
  }

  return $FlowDraftCopyWith<$Res>(_self.proposed!, (value) {
    return _then(_self.copyWith(proposed: value));
  });
}
}

// dart format on
