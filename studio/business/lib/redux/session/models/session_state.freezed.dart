// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'session_state.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$SessionState {

 String? get token; IList<SignInMethod> get signInMethods; LocalAccess get localMode; IMap<String, String> get lastKind; bool get noRole; String? get account; String? get accountMethod; IList<String> get groups; AccessAsk? get access; bool get accessFailed;
/// Create a copy of SessionState
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$SessionStateCopyWith<SessionState> get copyWith => _$SessionStateCopyWithImpl<SessionState>(this as SessionState, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as SessionState;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is SessionState&&(identical(other.token, _this.token) || other.token == _this.token)&&const DeepCollectionEquality().equals(other.signInMethods, _this.signInMethods)&&(identical(other.localMode, _this.localMode) || other.localMode == _this.localMode)&&(identical(other.lastKind, _this.lastKind) || other.lastKind == _this.lastKind)&&(identical(other.noRole, _this.noRole) || other.noRole == _this.noRole)&&(identical(other.account, _this.account) || other.account == _this.account)&&(identical(other.accountMethod, _this.accountMethod) || other.accountMethod == _this.accountMethod)&&const DeepCollectionEquality().equals(other.groups, _this.groups)&&(identical(other.access, _this.access) || other.access == _this.access)&&(identical(other.accessFailed, _this.accessFailed) || other.accessFailed == _this.accessFailed));
}


@override
int get hashCode {
  final _this = this as SessionState;
  return Object.hash(runtimeType,_this.token,const DeepCollectionEquality().hash(_this.signInMethods),_this.localMode,_this.lastKind,_this.noRole,_this.account,_this.accountMethod,const DeepCollectionEquality().hash(_this.groups),_this.access,_this.accessFailed);
}

@override
String toString() {
  final _this = this as SessionState;
  return 'SessionState(token: ${_this.token}, signInMethods: ${_this.signInMethods}, localMode: ${_this.localMode}, lastKind: ${_this.lastKind}, noRole: ${_this.noRole}, account: ${_this.account}, accountMethod: ${_this.accountMethod}, groups: ${_this.groups}, access: ${_this.access}, accessFailed: ${_this.accessFailed})';
}


}

/// @nodoc
abstract mixin class $SessionStateCopyWith<$Res>  {
  factory $SessionStateCopyWith(SessionState value, $Res Function(SessionState) _then) = _$SessionStateCopyWithImpl;
@useResult
$Res call({
 String? token, IList<SignInMethod> signInMethods, LocalAccess localMode, IMap<String, String> lastKind, bool noRole, String? account, String? accountMethod, IList<String> groups, AccessAsk? access, bool accessFailed
});


$AccessAskCopyWith<$Res>? get access;

}
/// @nodoc
class _$SessionStateCopyWithImpl<$Res>
    implements $SessionStateCopyWith<$Res> {
  _$SessionStateCopyWithImpl(this._self, this._then);

  final SessionState _self;
  final $Res Function(SessionState) _then;

/// Create a copy of SessionState
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? token = freezed,Object? signInMethods = null,Object? localMode = null,Object? lastKind = null,Object? noRole = null,Object? account = freezed,Object? accountMethod = freezed,Object? groups = null,Object? access = freezed,Object? accessFailed = null,}) {
  return _then(SessionState(
token: freezed == token ? _self.token : token // ignore: cast_nullable_to_non_nullable
as String?,signInMethods: null == signInMethods ? _self.signInMethods : signInMethods // ignore: cast_nullable_to_non_nullable
as IList<SignInMethod>,localMode: null == localMode ? _self.localMode : localMode // ignore: cast_nullable_to_non_nullable
as LocalAccess,lastKind: null == lastKind ? _self.lastKind : lastKind // ignore: cast_nullable_to_non_nullable
as IMap<String, String>,noRole: null == noRole ? _self.noRole : noRole // ignore: cast_nullable_to_non_nullable
as bool,account: freezed == account ? _self.account : account // ignore: cast_nullable_to_non_nullable
as String?,accountMethod: freezed == accountMethod ? _self.accountMethod : accountMethod // ignore: cast_nullable_to_non_nullable
as String?,groups: null == groups ? _self.groups : groups // ignore: cast_nullable_to_non_nullable
as IList<String>,access: freezed == access ? _self.access : access // ignore: cast_nullable_to_non_nullable
as AccessAsk?,accessFailed: null == accessFailed ? _self.accessFailed : accessFailed // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}
/// Create a copy of SessionState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$AccessAskCopyWith<$Res>? get access {
    if (_self.access == null) {
    return null;
  }

  return $AccessAskCopyWith<$Res>(_self.access!, (value) {
    return _then(_self.copyWith(access: value));
  });
}
}



/// @nodoc


class _SessionState implements SessionState {
  const _SessionState({this.token, this.signInMethods = const IListConst([]), this.localMode = LocalAccess.on, this.lastKind = const IMapConst({}), this.noRole = false, this.account, this.accountMethod, this.groups = const IListConst([]), this.access, this.accessFailed = false});
  

@override final  String? token;
@override@JsonKey() final  IList<SignInMethod> signInMethods;
@override@JsonKey() final  LocalAccess localMode;
@override@JsonKey() final  IMap<String, String> lastKind;
@override@JsonKey() final  bool noRole;
@override final  String? account;
@override final  String? accountMethod;
@override@JsonKey() final  IList<String> groups;
@override final  AccessAsk? access;
@override@JsonKey() final  bool accessFailed;

/// Create a copy of SessionState
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$SessionStateCopyWith<_SessionState> get copyWith => __$SessionStateCopyWithImpl<_SessionState>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _SessionState&&(identical(other.token, token) || other.token == token)&&const DeepCollectionEquality().equals(other.signInMethods, signInMethods)&&(identical(other.localMode, localMode) || other.localMode == localMode)&&(identical(other.lastKind, lastKind) || other.lastKind == lastKind)&&(identical(other.noRole, noRole) || other.noRole == noRole)&&(identical(other.account, account) || other.account == account)&&(identical(other.accountMethod, accountMethod) || other.accountMethod == accountMethod)&&const DeepCollectionEquality().equals(other.groups, groups)&&(identical(other.access, access) || other.access == access)&&(identical(other.accessFailed, accessFailed) || other.accessFailed == accessFailed));
}


@override
int get hashCode {
    return Object.hash(runtimeType,token,const DeepCollectionEquality().hash(signInMethods),localMode,lastKind,noRole,account,accountMethod,const DeepCollectionEquality().hash(groups),access,accessFailed);
}

@override
String toString() {
    return 'SessionState(token: $token, signInMethods: $signInMethods, localMode: $localMode, lastKind: $lastKind, noRole: $noRole, account: $account, accountMethod: $accountMethod, groups: $groups, access: $access, accessFailed: $accessFailed)';
}


}

/// @nodoc
abstract mixin class _$SessionStateCopyWith<$Res> implements $SessionStateCopyWith<$Res> {
  factory _$SessionStateCopyWith(_SessionState value, $Res Function(_SessionState) _then) = __$SessionStateCopyWithImpl;
@override @useResult
$Res call({
 String? token, IList<SignInMethod> signInMethods, LocalAccess localMode, IMap<String, String> lastKind, bool noRole, String? account, String? accountMethod, IList<String> groups, AccessAsk? access, bool accessFailed
});


@override $AccessAskCopyWith<$Res>? get access;

}
/// @nodoc
class __$SessionStateCopyWithImpl<$Res>
    implements _$SessionStateCopyWith<$Res> {
  __$SessionStateCopyWithImpl(this._self, this._then);

  final _SessionState _self;
  final $Res Function(_SessionState) _then;

/// Create a copy of SessionState
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? token = freezed,Object? signInMethods = null,Object? localMode = null,Object? lastKind = null,Object? noRole = null,Object? account = freezed,Object? accountMethod = freezed,Object? groups = null,Object? access = freezed,Object? accessFailed = null,}) {
  return _then(_SessionState(
token: freezed == token ? _self.token : token // ignore: cast_nullable_to_non_nullable
as String?,signInMethods: null == signInMethods ? _self.signInMethods : signInMethods // ignore: cast_nullable_to_non_nullable
as IList<SignInMethod>,localMode: null == localMode ? _self.localMode : localMode // ignore: cast_nullable_to_non_nullable
as LocalAccess,lastKind: null == lastKind ? _self.lastKind : lastKind // ignore: cast_nullable_to_non_nullable
as IMap<String, String>,noRole: null == noRole ? _self.noRole : noRole // ignore: cast_nullable_to_non_nullable
as bool,account: freezed == account ? _self.account : account // ignore: cast_nullable_to_non_nullable
as String?,accountMethod: freezed == accountMethod ? _self.accountMethod : accountMethod // ignore: cast_nullable_to_non_nullable
as String?,groups: null == groups ? _self.groups : groups // ignore: cast_nullable_to_non_nullable
as IList<String>,access: freezed == access ? _self.access : access // ignore: cast_nullable_to_non_nullable
as AccessAsk?,accessFailed: null == accessFailed ? _self.accessFailed : accessFailed // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}

/// Create a copy of SessionState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$AccessAskCopyWith<$Res>? get access {
    if (_self.access == null) {
    return null;
  }

  return $AccessAskCopyWith<$Res>(_self.access!, (value) {
    return _then(_self.copyWith(access: value));
  });
}
}

// dart format on
