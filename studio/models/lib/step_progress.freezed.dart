// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'step_progress.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$StepProgress {

 FlowStepState get state;/// The words of its last report (at most 256 characters).
 String? get message;/// When it started running and when it ended.
 DateTime? get start; DateTime? get end;/// A step with `total`: the `done` events counted, and the total.
 int? get count; int? get total;
/// Create a copy of StepProgress
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$StepProgressCopyWith<StepProgress> get copyWith => _$StepProgressCopyWithImpl<StepProgress>(this as StepProgress, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as StepProgress;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is StepProgress&&(identical(other.state, _this.state) || other.state == _this.state)&&(identical(other.message, _this.message) || other.message == _this.message)&&(identical(other.start, _this.start) || other.start == _this.start)&&(identical(other.end, _this.end) || other.end == _this.end)&&(identical(other.count, _this.count) || other.count == _this.count)&&(identical(other.total, _this.total) || other.total == _this.total));
}


@override
int get hashCode {
  final _this = this as StepProgress;
  return Object.hash(runtimeType,_this.state,_this.message,_this.start,_this.end,_this.count,_this.total);
}

@override
String toString() {
  final _this = this as StepProgress;
  return 'StepProgress(state: ${_this.state}, message: ${_this.message}, start: ${_this.start}, end: ${_this.end}, count: ${_this.count}, total: ${_this.total})';
}


}

/// @nodoc
abstract mixin class $StepProgressCopyWith<$Res>  {
  factory $StepProgressCopyWith(StepProgress value, $Res Function(StepProgress) _then) = _$StepProgressCopyWithImpl;
@useResult
$Res call({
 FlowStepState state, String? message, DateTime? start, DateTime? end, int? count, int? total
});




}
/// @nodoc
class _$StepProgressCopyWithImpl<$Res>
    implements $StepProgressCopyWith<$Res> {
  _$StepProgressCopyWithImpl(this._self, this._then);

  final StepProgress _self;
  final $Res Function(StepProgress) _then;

/// Create a copy of StepProgress
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? state = null,Object? message = freezed,Object? start = freezed,Object? end = freezed,Object? count = freezed,Object? total = freezed,}) {
  return _then(StepProgress(
state: null == state ? _self.state : state // ignore: cast_nullable_to_non_nullable
as FlowStepState,message: freezed == message ? _self.message : message // ignore: cast_nullable_to_non_nullable
as String?,start: freezed == start ? _self.start : start // ignore: cast_nullable_to_non_nullable
as DateTime?,end: freezed == end ? _self.end : end // ignore: cast_nullable_to_non_nullable
as DateTime?,count: freezed == count ? _self.count : count // ignore: cast_nullable_to_non_nullable
as int?,total: freezed == total ? _self.total : total // ignore: cast_nullable_to_non_nullable
as int?,
  ));
}

}



/// @nodoc


class _StepProgress implements StepProgress {
  const _StepProgress({required this.state, this.message, this.start, this.end, this.count, this.total});
  

@override final  FlowStepState state;
/// The words of its last report (at most 256 characters).
@override final  String? message;
/// When it started running and when it ended.
@override final  DateTime? start;
@override final  DateTime? end;
/// A step with `total`: the `done` events counted, and the total.
@override final  int? count;
@override final  int? total;

/// Create a copy of StepProgress
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$StepProgressCopyWith<_StepProgress> get copyWith => __$StepProgressCopyWithImpl<_StepProgress>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _StepProgress&&(identical(other.state, state) || other.state == state)&&(identical(other.message, message) || other.message == message)&&(identical(other.start, start) || other.start == start)&&(identical(other.end, end) || other.end == end)&&(identical(other.count, count) || other.count == count)&&(identical(other.total, total) || other.total == total));
}


@override
int get hashCode {
    return Object.hash(runtimeType,state,message,start,end,count,total);
}

@override
String toString() {
    return 'StepProgress(state: $state, message: $message, start: $start, end: $end, count: $count, total: $total)';
}


}

/// @nodoc
abstract mixin class _$StepProgressCopyWith<$Res> implements $StepProgressCopyWith<$Res> {
  factory _$StepProgressCopyWith(_StepProgress value, $Res Function(_StepProgress) _then) = __$StepProgressCopyWithImpl;
@override @useResult
$Res call({
 FlowStepState state, String? message, DateTime? start, DateTime? end, int? count, int? total
});




}
/// @nodoc
class __$StepProgressCopyWithImpl<$Res>
    implements _$StepProgressCopyWith<$Res> {
  __$StepProgressCopyWithImpl(this._self, this._then);

  final _StepProgress _self;
  final $Res Function(_StepProgress) _then;

/// Create a copy of StepProgress
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? state = null,Object? message = freezed,Object? start = freezed,Object? end = freezed,Object? count = freezed,Object? total = freezed,}) {
  return _then(_StepProgress(
state: null == state ? _self.state : state // ignore: cast_nullable_to_non_nullable
as FlowStepState,message: freezed == message ? _self.message : message // ignore: cast_nullable_to_non_nullable
as String?,start: freezed == start ? _self.start : start // ignore: cast_nullable_to_non_nullable
as DateTime?,end: freezed == end ? _self.end : end // ignore: cast_nullable_to_non_nullable
as DateTime?,count: freezed == count ? _self.count : count // ignore: cast_nullable_to_non_nullable
as int?,total: freezed == total ? _self.total : total // ignore: cast_nullable_to_non_nullable
as int?,
  ));
}


}

// dart format on
