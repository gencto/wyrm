// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'stale_note.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$StaleNote {

 StaleReason get reason;/// Since when it is stale; null when not known.
 DateTime? get since;/// The time the age is told at.
 DateTime? get now;
/// Create a copy of StaleNote
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$StaleNoteCopyWith<StaleNote> get copyWith => _$StaleNoteCopyWithImpl<StaleNote>(this as StaleNote, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as StaleNote;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is StaleNote&&(identical(other.reason, _this.reason) || other.reason == _this.reason)&&(identical(other.since, _this.since) || other.since == _this.since)&&(identical(other.now, _this.now) || other.now == _this.now));
}


@override
int get hashCode {
  final _this = this as StaleNote;
  return Object.hash(runtimeType,_this.reason,_this.since,_this.now);
}

@override
String toString() {
  final _this = this as StaleNote;
  return 'StaleNote(reason: ${_this.reason}, since: ${_this.since}, now: ${_this.now})';
}


}

/// @nodoc
abstract mixin class $StaleNoteCopyWith<$Res>  {
  factory $StaleNoteCopyWith(StaleNote value, $Res Function(StaleNote) _then) = _$StaleNoteCopyWithImpl;
@useResult
$Res call({
 StaleReason reason, DateTime? since, DateTime? now
});




}
/// @nodoc
class _$StaleNoteCopyWithImpl<$Res>
    implements $StaleNoteCopyWith<$Res> {
  _$StaleNoteCopyWithImpl(this._self, this._then);

  final StaleNote _self;
  final $Res Function(StaleNote) _then;

/// Create a copy of StaleNote
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? reason = null,Object? since = freezed,Object? now = freezed,}) {
  return _then(StaleNote(
reason: null == reason ? _self.reason : reason // ignore: cast_nullable_to_non_nullable
as StaleReason,since: freezed == since ? _self.since : since // ignore: cast_nullable_to_non_nullable
as DateTime?,now: freezed == now ? _self.now : now // ignore: cast_nullable_to_non_nullable
as DateTime?,
  ));
}

}



/// @nodoc


class _StaleNote implements StaleNote {
  const _StaleNote({required this.reason, this.since, this.now});
  

@override final  StaleReason reason;
/// Since when it is stale; null when not known.
@override final  DateTime? since;
/// The time the age is told at.
@override final  DateTime? now;

/// Create a copy of StaleNote
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$StaleNoteCopyWith<_StaleNote> get copyWith => __$StaleNoteCopyWithImpl<_StaleNote>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _StaleNote&&(identical(other.reason, reason) || other.reason == reason)&&(identical(other.since, since) || other.since == since)&&(identical(other.now, now) || other.now == now));
}


@override
int get hashCode {
    return Object.hash(runtimeType,reason,since,now);
}

@override
String toString() {
    return 'StaleNote(reason: $reason, since: $since, now: $now)';
}


}

/// @nodoc
abstract mixin class _$StaleNoteCopyWith<$Res> implements $StaleNoteCopyWith<$Res> {
  factory _$StaleNoteCopyWith(_StaleNote value, $Res Function(_StaleNote) _then) = __$StaleNoteCopyWithImpl;
@override @useResult
$Res call({
 StaleReason reason, DateTime? since, DateTime? now
});




}
/// @nodoc
class __$StaleNoteCopyWithImpl<$Res>
    implements _$StaleNoteCopyWith<$Res> {
  __$StaleNoteCopyWithImpl(this._self, this._then);

  final _StaleNote _self;
  final $Res Function(_StaleNote) _then;

/// Create a copy of StaleNote
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? reason = null,Object? since = freezed,Object? now = freezed,}) {
  return _then(_StaleNote(
reason: null == reason ? _self.reason : reason // ignore: cast_nullable_to_non_nullable
as StaleReason,since: freezed == since ? _self.since : since // ignore: cast_nullable_to_non_nullable
as DateTime?,now: freezed == now ? _self.now : now // ignore: cast_nullable_to_non_nullable
as DateTime?,
  ));
}


}

// dart format on
