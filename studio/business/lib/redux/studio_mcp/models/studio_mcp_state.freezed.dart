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
 int? get port;/// This Studio can run it: a desktop program, not a page of a browser.
 bool get offered;/// Its usual port was taken: it listens on another one.
 bool get moved;/// It is on and no port could be opened.
 bool get fault;/// The clients that hold a token, the first one added first.
 IList<McpClientInfo> get clients;/// The last calls of each client (by its id), the newest first; in
/// memory only.
 IMap<String, IList<McpCall>> get calls;
/// Create a copy of StudioMcpState
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$StudioMcpStateCopyWith<StudioMcpState> get copyWith => _$StudioMcpStateCopyWithImpl<StudioMcpState>(this as StudioMcpState, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as StudioMcpState;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is StudioMcpState&&(identical(other.enabled, _this.enabled) || other.enabled == _this.enabled)&&(identical(other.port, _this.port) || other.port == _this.port)&&(identical(other.offered, _this.offered) || other.offered == _this.offered)&&(identical(other.moved, _this.moved) || other.moved == _this.moved)&&(identical(other.fault, _this.fault) || other.fault == _this.fault)&&const DeepCollectionEquality().equals(other.clients, _this.clients)&&(identical(other.calls, _this.calls) || other.calls == _this.calls));
}


@override
int get hashCode {
  final _this = this as StudioMcpState;
  return Object.hash(runtimeType,_this.enabled,_this.port,_this.offered,_this.moved,_this.fault,const DeepCollectionEquality().hash(_this.clients),_this.calls);
}

@override
String toString() {
  final _this = this as StudioMcpState;
  return 'StudioMcpState(enabled: ${_this.enabled}, port: ${_this.port}, offered: ${_this.offered}, moved: ${_this.moved}, fault: ${_this.fault}, clients: ${_this.clients}, calls: ${_this.calls})';
}


}

/// @nodoc
abstract mixin class $StudioMcpStateCopyWith<$Res>  {
  factory $StudioMcpStateCopyWith(StudioMcpState value, $Res Function(StudioMcpState) _then) = _$StudioMcpStateCopyWithImpl;
@useResult
$Res call({
 bool enabled, int? port, bool offered, bool moved, bool fault, IList<McpClientInfo> clients, IMap<String, IList<McpCall>> calls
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
@pragma('vm:prefer-inline') @override $Res call({Object? enabled = null,Object? port = freezed,Object? offered = null,Object? moved = null,Object? fault = null,Object? clients = null,Object? calls = null,}) {
  return _then(StudioMcpState(
enabled: null == enabled ? _self.enabled : enabled // ignore: cast_nullable_to_non_nullable
as bool,port: freezed == port ? _self.port : port // ignore: cast_nullable_to_non_nullable
as int?,offered: null == offered ? _self.offered : offered // ignore: cast_nullable_to_non_nullable
as bool,moved: null == moved ? _self.moved : moved // ignore: cast_nullable_to_non_nullable
as bool,fault: null == fault ? _self.fault : fault // ignore: cast_nullable_to_non_nullable
as bool,clients: null == clients ? _self.clients : clients // ignore: cast_nullable_to_non_nullable
as IList<McpClientInfo>,calls: null == calls ? _self.calls : calls // ignore: cast_nullable_to_non_nullable
as IMap<String, IList<McpCall>>,
  ));
}

}



/// @nodoc


class _StudioMcpState implements StudioMcpState {
  const _StudioMcpState({this.enabled = false, this.port, this.offered = false, this.moved = false, this.fault = false, this.clients = const IListConst([]), this.calls = const IMapConst({})});
  

/// The person turned it on.
@override@JsonKey() final  bool enabled;
/// The loopback port it listens on; null: it does not.
@override final  int? port;
/// This Studio can run it: a desktop program, not a page of a browser.
@override@JsonKey() final  bool offered;
/// Its usual port was taken: it listens on another one.
@override@JsonKey() final  bool moved;
/// It is on and no port could be opened.
@override@JsonKey() final  bool fault;
/// The clients that hold a token, the first one added first.
@override@JsonKey() final  IList<McpClientInfo> clients;
/// The last calls of each client (by its id), the newest first; in
/// memory only.
@override@JsonKey() final  IMap<String, IList<McpCall>> calls;

/// Create a copy of StudioMcpState
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$StudioMcpStateCopyWith<_StudioMcpState> get copyWith => __$StudioMcpStateCopyWithImpl<_StudioMcpState>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _StudioMcpState&&(identical(other.enabled, enabled) || other.enabled == enabled)&&(identical(other.port, port) || other.port == port)&&(identical(other.offered, offered) || other.offered == offered)&&(identical(other.moved, moved) || other.moved == moved)&&(identical(other.fault, fault) || other.fault == fault)&&const DeepCollectionEquality().equals(other.clients, clients)&&(identical(other.calls, calls) || other.calls == calls));
}


@override
int get hashCode {
    return Object.hash(runtimeType,enabled,port,offered,moved,fault,const DeepCollectionEquality().hash(clients),calls);
}

@override
String toString() {
    return 'StudioMcpState(enabled: $enabled, port: $port, offered: $offered, moved: $moved, fault: $fault, clients: $clients, calls: $calls)';
}


}

/// @nodoc
abstract mixin class _$StudioMcpStateCopyWith<$Res> implements $StudioMcpStateCopyWith<$Res> {
  factory _$StudioMcpStateCopyWith(_StudioMcpState value, $Res Function(_StudioMcpState) _then) = __$StudioMcpStateCopyWithImpl;
@override @useResult
$Res call({
 bool enabled, int? port, bool offered, bool moved, bool fault, IList<McpClientInfo> clients, IMap<String, IList<McpCall>> calls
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
@override @pragma('vm:prefer-inline') $Res call({Object? enabled = null,Object? port = freezed,Object? offered = null,Object? moved = null,Object? fault = null,Object? clients = null,Object? calls = null,}) {
  return _then(_StudioMcpState(
enabled: null == enabled ? _self.enabled : enabled // ignore: cast_nullable_to_non_nullable
as bool,port: freezed == port ? _self.port : port // ignore: cast_nullable_to_non_nullable
as int?,offered: null == offered ? _self.offered : offered // ignore: cast_nullable_to_non_nullable
as bool,moved: null == moved ? _self.moved : moved // ignore: cast_nullable_to_non_nullable
as bool,fault: null == fault ? _self.fault : fault // ignore: cast_nullable_to_non_nullable
as bool,clients: null == clients ? _self.clients : clients // ignore: cast_nullable_to_non_nullable
as IList<McpClientInfo>,calls: null == calls ? _self.calls : calls // ignore: cast_nullable_to_non_nullable
as IMap<String, IList<McpCall>>,
  ));
}


}

// dart format on
