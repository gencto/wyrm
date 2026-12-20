// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'repeat_progress.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$RepeatProgress {

 FlowStepState get state; int get instances; int get done; int get failed; int get running;/// Each instance: its row, its step (in `steps`) and its label, in
/// row order.
 IList<RepeatRow> get rows;
/// Create a copy of RepeatProgress
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$RepeatProgressCopyWith<RepeatProgress> get copyWith => _$RepeatProgressCopyWithImpl<RepeatProgress>(this as RepeatProgress, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as RepeatProgress;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is RepeatProgress&&(identical(other.state, _this.state) || other.state == _this.state)&&(identical(other.instances, _this.instances) || other.instances == _this.instances)&&(identical(other.done, _this.done) || other.done == _this.done)&&(identical(other.failed, _this.failed) || other.failed == _this.failed)&&(identical(other.running, _this.running) || other.running == _this.running)&&const DeepCollectionEquality().equals(other.rows, _this.rows));
}


@override
int get hashCode {
  final _this = this as RepeatProgress;
  return Object.hash(runtimeType,_this.state,_this.instances,_this.done,_this.failed,_this.running,const DeepCollectionEquality().hash(_this.rows));
}

@override
String toString() {
  final _this = this as RepeatProgress;
  return 'RepeatProgress(state: ${_this.state}, instances: ${_this.instances}, done: ${_this.done}, failed: ${_this.failed}, running: ${_this.running}, rows: ${_this.rows})';
}


}

/// @nodoc
abstract mixin class $RepeatProgressCopyWith<$Res>  {
  factory $RepeatProgressCopyWith(RepeatProgress value, $Res Function(RepeatProgress) _then) = _$RepeatProgressCopyWithImpl;
@useResult
$Res call({
 FlowStepState state, int instances, int done, int failed, int running, IList<RepeatRow> rows
});




}
/// @nodoc
class _$RepeatProgressCopyWithImpl<$Res>
    implements $RepeatProgressCopyWith<$Res> {
  _$RepeatProgressCopyWithImpl(this._self, this._then);

  final RepeatProgress _self;
  final $Res Function(RepeatProgress) _then;

/// Create a copy of RepeatProgress
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? state = null,Object? instances = null,Object? done = null,Object? failed = null,Object? running = null,Object? rows = null,}) {
  return _then(RepeatProgress(
state: null == state ? _self.state : state // ignore: cast_nullable_to_non_nullable
as FlowStepState,instances: null == instances ? _self.instances : instances // ignore: cast_nullable_to_non_nullable
as int,done: null == done ? _self.done : done // ignore: cast_nullable_to_non_nullable
as int,failed: null == failed ? _self.failed : failed // ignore: cast_nullable_to_non_nullable
as int,running: null == running ? _self.running : running // ignore: cast_nullable_to_non_nullable
as int,rows: null == rows ? _self.rows : rows // ignore: cast_nullable_to_non_nullable
as IList<RepeatRow>,
  ));
}

}



/// @nodoc


class _RepeatProgress implements RepeatProgress {
  const _RepeatProgress({required this.state, this.instances = 0, this.done = 0, this.failed = 0, this.running = 0, this.rows = const IListConst([])});
  

@override final  FlowStepState state;
@override@JsonKey() final  int instances;
@override@JsonKey() final  int done;
@override@JsonKey() final  int failed;
@override@JsonKey() final  int running;
/// Each instance: its row, its step (in `steps`) and its label, in
/// row order.
@override@JsonKey() final  IList<RepeatRow> rows;

/// Create a copy of RepeatProgress
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$RepeatProgressCopyWith<_RepeatProgress> get copyWith => __$RepeatProgressCopyWithImpl<_RepeatProgress>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _RepeatProgress&&(identical(other.state, state) || other.state == state)&&(identical(other.instances, instances) || other.instances == instances)&&(identical(other.done, done) || other.done == done)&&(identical(other.failed, failed) || other.failed == failed)&&(identical(other.running, running) || other.running == running)&&const DeepCollectionEquality().equals(other.rows, rows));
}


@override
int get hashCode {
    return Object.hash(runtimeType,state,instances,done,failed,running,const DeepCollectionEquality().hash(rows));
}

@override
String toString() {
    return 'RepeatProgress(state: $state, instances: $instances, done: $done, failed: $failed, running: $running, rows: $rows)';
}


}

/// @nodoc
abstract mixin class _$RepeatProgressCopyWith<$Res> implements $RepeatProgressCopyWith<$Res> {
  factory _$RepeatProgressCopyWith(_RepeatProgress value, $Res Function(_RepeatProgress) _then) = __$RepeatProgressCopyWithImpl;
@override @useResult
$Res call({
 FlowStepState state, int instances, int done, int failed, int running, IList<RepeatRow> rows
});




}
/// @nodoc
class __$RepeatProgressCopyWithImpl<$Res>
    implements _$RepeatProgressCopyWith<$Res> {
  __$RepeatProgressCopyWithImpl(this._self, this._then);

  final _RepeatProgress _self;
  final $Res Function(_RepeatProgress) _then;

/// Create a copy of RepeatProgress
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? state = null,Object? instances = null,Object? done = null,Object? failed = null,Object? running = null,Object? rows = null,}) {
  return _then(_RepeatProgress(
state: null == state ? _self.state : state // ignore: cast_nullable_to_non_nullable
as FlowStepState,instances: null == instances ? _self.instances : instances // ignore: cast_nullable_to_non_nullable
as int,done: null == done ? _self.done : done // ignore: cast_nullable_to_non_nullable
as int,failed: null == failed ? _self.failed : failed // ignore: cast_nullable_to_non_nullable
as int,running: null == running ? _self.running : running // ignore: cast_nullable_to_non_nullable
as int,rows: null == rows ? _self.rows : rows // ignore: cast_nullable_to_non_nullable
as IList<RepeatRow>,
  ));
}


}

// dart format on
