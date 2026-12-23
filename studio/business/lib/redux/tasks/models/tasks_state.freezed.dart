// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'tasks_state.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$TasksState {

 IMap<String, AgentTask> get table; IList<String> get view; String? get selectedTask; IMap<String, IList<TaskEvent>> get events;/// By task: its last draft, when Studio did not take it.
 IMap<String, RefusedDraft> get refusedDrafts;/// By task: what the assistant proposes to open.
 IMap<String, IList<StudioPlace>> get offers;
/// Create a copy of TasksState
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$TasksStateCopyWith<TasksState> get copyWith => _$TasksStateCopyWithImpl<TasksState>(this as TasksState, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as TasksState;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is TasksState&&(identical(other.table, _this.table) || other.table == _this.table)&&const DeepCollectionEquality().equals(other.view, _this.view)&&(identical(other.selectedTask, _this.selectedTask) || other.selectedTask == _this.selectedTask)&&(identical(other.events, _this.events) || other.events == _this.events)&&(identical(other.refusedDrafts, _this.refusedDrafts) || other.refusedDrafts == _this.refusedDrafts)&&(identical(other.offers, _this.offers) || other.offers == _this.offers));
}


@override
int get hashCode {
  final _this = this as TasksState;
  return Object.hash(runtimeType,_this.table,const DeepCollectionEquality().hash(_this.view),_this.selectedTask,_this.events,_this.refusedDrafts,_this.offers);
}

@override
String toString() {
  final _this = this as TasksState;
  return 'TasksState(table: ${_this.table}, view: ${_this.view}, selectedTask: ${_this.selectedTask}, events: ${_this.events}, refusedDrafts: ${_this.refusedDrafts}, offers: ${_this.offers})';
}


}

/// @nodoc
abstract mixin class $TasksStateCopyWith<$Res>  {
  factory $TasksStateCopyWith(TasksState value, $Res Function(TasksState) _then) = _$TasksStateCopyWithImpl;
@useResult
$Res call({
 IMap<String, AgentTask> table, IList<String> view, String? selectedTask, IMap<String, IList<TaskEvent>> events, IMap<String, RefusedDraft> refusedDrafts, IMap<String, IList<StudioPlace>> offers
});




}
/// @nodoc
class _$TasksStateCopyWithImpl<$Res>
    implements $TasksStateCopyWith<$Res> {
  _$TasksStateCopyWithImpl(this._self, this._then);

  final TasksState _self;
  final $Res Function(TasksState) _then;

/// Create a copy of TasksState
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? table = null,Object? view = null,Object? selectedTask = freezed,Object? events = null,Object? refusedDrafts = null,Object? offers = null,}) {
  return _then(TasksState(
table: null == table ? _self.table : table // ignore: cast_nullable_to_non_nullable
as IMap<String, AgentTask>,view: null == view ? _self.view : view // ignore: cast_nullable_to_non_nullable
as IList<String>,selectedTask: freezed == selectedTask ? _self.selectedTask : selectedTask // ignore: cast_nullable_to_non_nullable
as String?,events: null == events ? _self.events : events // ignore: cast_nullable_to_non_nullable
as IMap<String, IList<TaskEvent>>,refusedDrafts: null == refusedDrafts ? _self.refusedDrafts : refusedDrafts // ignore: cast_nullable_to_non_nullable
as IMap<String, RefusedDraft>,offers: null == offers ? _self.offers : offers // ignore: cast_nullable_to_non_nullable
as IMap<String, IList<StudioPlace>>,
  ));
}

}



/// @nodoc


class _TasksState implements TasksState {
  const _TasksState({this.table = const IMapConst({}), this.view = const IListConst([]), this.selectedTask, this.events = const IMapConst({}), this.refusedDrafts = const IMapConst({}), this.offers = const IMapConst({})});
  

@override@JsonKey() final  IMap<String, AgentTask> table;
@override@JsonKey() final  IList<String> view;
@override final  String? selectedTask;
@override@JsonKey() final  IMap<String, IList<TaskEvent>> events;
/// By task: its last draft, when Studio did not take it.
@override@JsonKey() final  IMap<String, RefusedDraft> refusedDrafts;
/// By task: what the assistant proposes to open.
@override@JsonKey() final  IMap<String, IList<StudioPlace>> offers;

/// Create a copy of TasksState
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$TasksStateCopyWith<_TasksState> get copyWith => __$TasksStateCopyWithImpl<_TasksState>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _TasksState&&(identical(other.table, table) || other.table == table)&&const DeepCollectionEquality().equals(other.view, view)&&(identical(other.selectedTask, selectedTask) || other.selectedTask == selectedTask)&&(identical(other.events, events) || other.events == events)&&(identical(other.refusedDrafts, refusedDrafts) || other.refusedDrafts == refusedDrafts)&&(identical(other.offers, offers) || other.offers == offers));
}


@override
int get hashCode {
    return Object.hash(runtimeType,table,const DeepCollectionEquality().hash(view),selectedTask,events,refusedDrafts,offers);
}

@override
String toString() {
    return 'TasksState(table: $table, view: $view, selectedTask: $selectedTask, events: $events, refusedDrafts: $refusedDrafts, offers: $offers)';
}


}

/// @nodoc
abstract mixin class _$TasksStateCopyWith<$Res> implements $TasksStateCopyWith<$Res> {
  factory _$TasksStateCopyWith(_TasksState value, $Res Function(_TasksState) _then) = __$TasksStateCopyWithImpl;
@override @useResult
$Res call({
 IMap<String, AgentTask> table, IList<String> view, String? selectedTask, IMap<String, IList<TaskEvent>> events, IMap<String, RefusedDraft> refusedDrafts, IMap<String, IList<StudioPlace>> offers
});




}
/// @nodoc
class __$TasksStateCopyWithImpl<$Res>
    implements _$TasksStateCopyWith<$Res> {
  __$TasksStateCopyWithImpl(this._self, this._then);

  final _TasksState _self;
  final $Res Function(_TasksState) _then;

/// Create a copy of TasksState
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? table = null,Object? view = null,Object? selectedTask = freezed,Object? events = null,Object? refusedDrafts = null,Object? offers = null,}) {
  return _then(_TasksState(
table: null == table ? _self.table : table // ignore: cast_nullable_to_non_nullable
as IMap<String, AgentTask>,view: null == view ? _self.view : view // ignore: cast_nullable_to_non_nullable
as IList<String>,selectedTask: freezed == selectedTask ? _self.selectedTask : selectedTask // ignore: cast_nullable_to_non_nullable
as String?,events: null == events ? _self.events : events // ignore: cast_nullable_to_non_nullable
as IMap<String, IList<TaskEvent>>,refusedDrafts: null == refusedDrafts ? _self.refusedDrafts : refusedDrafts // ignore: cast_nullable_to_non_nullable
as IMap<String, RefusedDraft>,offers: null == offers ? _self.offers : offers // ignore: cast_nullable_to_non_nullable
as IMap<String, IList<StudioPlace>>,
  ));
}


}

// dart format on
