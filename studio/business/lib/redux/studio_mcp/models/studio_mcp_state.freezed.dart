// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'studio_mcp_state.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$StudioMcpState {

/// The person turned it on.
 bool get enabled;/// The loopback port it listens on; null: it does not.
 int? get port;
/// Create a copy of StudioMcpState
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$StudioMcpStateCopyWith<StudioMcpState> get copyWith => _$StudioMcpStateCopyWithImpl<StudioMcpState>(this as StudioMcpState, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as StudioMcpState;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is StudioMcpState&&(identical(other.enabled, _this.enabled) || other.enabled == _this.enabled)&&(identical(other.port, _this.port) || other.port == _this.port));
}


@override
int get hashCode {
  final _this = this as StudioMcpState;
  return Object.hash(runtimeType,_this.enabled,_this.port);
}

@override
String toString() {
  final _this = this as StudioMcpState;
  return 'StudioMcpState(enabled: ${_this.enabled}, port: ${_this.port})';
}


}

/// @nodoc
abstract mixin class $StudioMcpStateCopyWith<$Res>  {
  factory $StudioMcpStateCopyWith(StudioMcpState value, $Res Function(StudioMcpState) _then) = _$StudioMcpStateCopyWithImpl;
@useResult
$Res call({
 bool enabled, int? port
});




}
/// @nodoc
class _$StudioMcpStateCopyWithImpl<$Res>
    implements $StudioMcpStateCopyWith<$Res> {
  _$StudioMcpStateCopyWithImpl(this._self, this._then);

  final StudioMcpState _self;
  final $Res Function(StudioMcpState) _then;

/// Create a copy of StudioMcpState
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? enabled = null,Object? port = freezed,}) {
  return _then(StudioMcpState(
enabled: null == enabled ? _self.enabled : enabled // ignore: cast_nullable_to_non_nullable
as bool,port: freezed == port ? _self.port : port // ignore: cast_nullable_to_non_nullable
as int?,
  ));
}

}



/// @nodoc


class _StudioMcpState implements StudioMcpState {
  const _StudioMcpState({this.enabled = false, this.port});
  

/// The person turned it on.
@override@JsonKey() final  bool enabled;
/// The loopback port it listens on; null: it does not.
@override final  int? port;

/// Create a copy of StudioMcpState
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$StudioMcpStateCopyWith<_StudioMcpState> get copyWith => __$StudioMcpStateCopyWithImpl<_StudioMcpState>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _StudioMcpState&&(identical(other.enabled, enabled) || other.enabled == enabled)&&(identical(other.port, port) || other.port == port));
}


@override
int get hashCode {
    return Object.hash(runtimeType,enabled,port);
}

@override
String toString() {
    return 'StudioMcpState(enabled: $enabled, port: $port)';
}


}

/// @nodoc
abstract mixin class _$StudioMcpStateCopyWith<$Res> implements $StudioMcpStateCopyWith<$Res> {
  factory _$StudioMcpStateCopyWith(_StudioMcpState value, $Res Function(_StudioMcpState) _then) = __$StudioMcpStateCopyWithImpl;
@override @useResult
$Res call({
 bool enabled, int? port
});




}
/// @nodoc
class __$StudioMcpStateCopyWithImpl<$Res>
    implements _$StudioMcpStateCopyWith<$Res> {
  __$StudioMcpStateCopyWithImpl(this._self, this._then);

  final _StudioMcpState _self;
  final $Res Function(_StudioMcpState) _then;

/// Create a copy of StudioMcpState
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? enabled = null,Object? port = freezed,}) {
  return _then(_StudioMcpState(
enabled: null == enabled ? _self.enabled : enabled // ignore: cast_nullable_to_non_nullable
as bool,port: freezed == port ? _self.port : port // ignore: cast_nullable_to_non_nullable
as int?,
  ));
}


}

// dart format on
