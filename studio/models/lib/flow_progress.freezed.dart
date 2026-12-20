// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'flow_progress.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$FlowProgress {

 String get pipeline; int get run; FlowRunState get state; DateTime? get start; DateTime? get end; IMap<String, StepProgress> get steps; IMap<String, RepeatProgress> get repeated;
/// Create a copy of FlowProgress
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$FlowProgressCopyWith<FlowProgress> get copyWith => _$FlowProgressCopyWithImpl<FlowProgress>(this as FlowProgress, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as FlowProgress;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is FlowProgress&&(identical(other.pipeline, _this.pipeline) || other.pipeline == _this.pipeline)&&(identical(other.run, _this.run) || other.run == _this.run)&&(identical(other.state, _this.state) || other.state == _this.state)&&(identical(other.start, _this.start) || other.start == _this.start)&&(identical(other.end, _this.end) || other.end == _this.end)&&(identical(other.steps, _this.steps) || other.steps == _this.steps)&&(identical(other.repeated, _this.repeated) || other.repeated == _this.repeated));
}


@override
int get hashCode {
  final _this = this as FlowProgress;
  return Object.hash(runtimeType,_this.pipeline,_this.run,_this.state,_this.start,_this.end,_this.steps,_this.repeated);
}

@override
String toString() {
  final _this = this as FlowProgress;
  return 'FlowProgress(pipeline: ${_this.pipeline}, run: ${_this.run}, state: ${_this.state}, start: ${_this.start}, end: ${_this.end}, steps: ${_this.steps}, repeated: ${_this.repeated})';
}


}

/// @nodoc
abstract mixin class $FlowProgressCopyWith<$Res>  {
  factory $FlowProgressCopyWith(FlowProgress value, $Res Function(FlowProgress) _then) = _$FlowProgressCopyWithImpl;
@useResult
$Res call({
 String pipeline, int run, FlowRunState state, DateTime? start, DateTime? end, IMap<String, StepProgress> steps, IMap<String, RepeatProgress> repeated
});




}
/// @nodoc
class _$FlowProgressCopyWithImpl<$Res>
    implements $FlowProgressCopyWith<$Res> {
  _$FlowProgressCopyWithImpl(this._self, this._then);

  final FlowProgress _self;
  final $Res Function(FlowProgress) _then;

/// Create a copy of FlowProgress
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? pipeline = null,Object? run = null,Object? state = null,Object? start = freezed,Object? end = freezed,Object? steps = null,Object? repeated = null,}) {
  return _then(FlowProgress(
pipeline: null == pipeline ? _self.pipeline : pipeline // ignore: cast_nullable_to_non_nullable
as String,run: null == run ? _self.run : run // ignore: cast_nullable_to_non_nullable
as int,state: null == state ? _self.state : state // ignore: cast_nullable_to_non_nullable
as FlowRunState,start: freezed == start ? _self.start : start // ignore: cast_nullable_to_non_nullable
as DateTime?,end: freezed == end ? _self.end : end // ignore: cast_nullable_to_non_nullable
as DateTime?,steps: null == steps ? _self.steps : steps // ignore: cast_nullable_to_non_nullable
as IMap<String, StepProgress>,repeated: null == repeated ? _self.repeated : repeated // ignore: cast_nullable_to_non_nullable
as IMap<String, RepeatProgress>,
  ));
}

}



/// @nodoc


class _FlowProgress implements FlowProgress {
  const _FlowProgress({required this.pipeline, required this.run, required this.state, this.start, this.end, this.steps = const IMapConst({}), this.repeated = const IMapConst({})});
  

@override final  String pipeline;
@override final  int run;
@override final  FlowRunState state;
@override final  DateTime? start;
@override final  DateTime? end;
@override@JsonKey() final  IMap<String, StepProgress> steps;
@override@JsonKey() final  IMap<String, RepeatProgress> repeated;

/// Create a copy of FlowProgress
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$FlowProgressCopyWith<_FlowProgress> get copyWith => __$FlowProgressCopyWithImpl<_FlowProgress>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _FlowProgress&&(identical(other.pipeline, pipeline) || other.pipeline == pipeline)&&(identical(other.run, run) || other.run == run)&&(identical(other.state, state) || other.state == state)&&(identical(other.start, start) || other.start == start)&&(identical(other.end, end) || other.end == end)&&(identical(other.steps, steps) || other.steps == steps)&&(identical(other.repeated, repeated) || other.repeated == repeated));
}


@override
int get hashCode {
    return Object.hash(runtimeType,pipeline,run,state,start,end,steps,repeated);
}

@override
String toString() {
    return 'FlowProgress(pipeline: $pipeline, run: $run, state: $state, start: $start, end: $end, steps: $steps, repeated: $repeated)';
}


}

/// @nodoc
abstract mixin class _$FlowProgressCopyWith<$Res> implements $FlowProgressCopyWith<$Res> {
  factory _$FlowProgressCopyWith(_FlowProgress value, $Res Function(_FlowProgress) _then) = __$FlowProgressCopyWithImpl;
@override @useResult
$Res call({
 String pipeline, int run, FlowRunState state, DateTime? start, DateTime? end, IMap<String, StepProgress> steps, IMap<String, RepeatProgress> repeated
});




}
/// @nodoc
class __$FlowProgressCopyWithImpl<$Res>
    implements _$FlowProgressCopyWith<$Res> {
  __$FlowProgressCopyWithImpl(this._self, this._then);

  final _FlowProgress _self;
  final $Res Function(_FlowProgress) _then;

/// Create a copy of FlowProgress
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? pipeline = null,Object? run = null,Object? state = null,Object? start = freezed,Object? end = freezed,Object? steps = null,Object? repeated = null,}) {
  return _then(_FlowProgress(
pipeline: null == pipeline ? _self.pipeline : pipeline // ignore: cast_nullable_to_non_nullable
as String,run: null == run ? _self.run : run // ignore: cast_nullable_to_non_nullable
as int,state: null == state ? _self.state : state // ignore: cast_nullable_to_non_nullable
as FlowRunState,start: freezed == start ? _self.start : start // ignore: cast_nullable_to_non_nullable
as DateTime?,end: freezed == end ? _self.end : end // ignore: cast_nullable_to_non_nullable
as DateTime?,steps: null == steps ? _self.steps : steps // ignore: cast_nullable_to_non_nullable
as IMap<String, StepProgress>,repeated: null == repeated ? _self.repeated : repeated // ignore: cast_nullable_to_non_nullable
as IMap<String, RepeatProgress>,
  ));
}


}

// dart format on
