// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'site_state.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$SiteState {

 GatewayAddress? get gateway; String? get user; String? get name; String? get role; bool get connected; String? get current; IList<Grant> get grants; IList<SiteChoice> get choices;/// The highest level the session may use (`/api/me` `max`), set with
/// [grants] at log-in; null while `/api/me` is not read, and then no
/// grant gives any right (the cap is closed).
 Perm? get max;/// Where the roles of a company account come from (`/api/me`, ADR 0060
/// §3.2): the method as it is named (null for a local account), the
/// groups it sent, the roles they gave and the roles given by hand.
 String? get source; IList<String> get groups; IList<String> get groupRoles; IList<HandRole> get handRoles;/// What the grants reach per section (`/api/me` `reach`, ADR 0062),
/// as the gateway computes it; null from an older gateway.
 SessionReach? get reach;/// The gateway's user management answers this user (`/api/me`
/// `admin`); null from an older gateway.
 bool? get admin;/// The person's own identity attributes (`/api/me`, ADR 0061), when the
/// gateway read them (seconds since the epoch), and how they stand.
/// Held in memory for the session only; they never decide a right.
 IMap<String, IdentityAttr> get attrs; int? get attrsAt; AttrState get attrsState;/// What the shell keeps live for the switcher while it is on screen:
/// the list of the home site's `downstream`, so a broker authorized,
/// connected or removed there is in the choices without a new login
/// (`FollowSitesAction`). Null while the shell is not shown.
 LiveSet? get follow;/// When the gateway socket was lost; null while it is up
/// (docs/design/specs/offline.md §2, case A).
 DateTime? get lostAt;/// The sites whose reads failed because their broker could not be
/// reached while the socket stayed up, and since when (case B by a
/// failure); a site leaves it when an answer of its own comes.
 IMap<String, DateTime> get unreached;/// The sites whose tables were filled from the answer cache and not
/// answered since, and when the cache took them (§3).
 IMap<String, DateTime> get cachedAt;/// The sign-in method of this session's account, by its id: `/api/me`
/// `source` (ADR 0060), `local` for a local account. The account's
/// own, not the button last used on this gateway (`session.lastKind`),
/// which another person on this computer may have pressed.
 String? get method;
/// Create a copy of SiteState
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$SiteStateCopyWith<SiteState> get copyWith => _$SiteStateCopyWithImpl<SiteState>(this as SiteState, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as SiteState;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is SiteState&&(identical(other.gateway, _this.gateway) || other.gateway == _this.gateway)&&(identical(other.user, _this.user) || other.user == _this.user)&&(identical(other.name, _this.name) || other.name == _this.name)&&(identical(other.role, _this.role) || other.role == _this.role)&&(identical(other.connected, _this.connected) || other.connected == _this.connected)&&(identical(other.current, _this.current) || other.current == _this.current)&&const DeepCollectionEquality().equals(other.grants, _this.grants)&&const DeepCollectionEquality().equals(other.choices, _this.choices)&&(identical(other.max, _this.max) || other.max == _this.max)&&(identical(other.source, _this.source) || other.source == _this.source)&&const DeepCollectionEquality().equals(other.groups, _this.groups)&&const DeepCollectionEquality().equals(other.groupRoles, _this.groupRoles)&&const DeepCollectionEquality().equals(other.handRoles, _this.handRoles)&&(identical(other.reach, _this.reach) || other.reach == _this.reach)&&(identical(other.admin, _this.admin) || other.admin == _this.admin)&&(identical(other.attrs, _this.attrs) || other.attrs == _this.attrs)&&(identical(other.attrsAt, _this.attrsAt) || other.attrsAt == _this.attrsAt)&&(identical(other.attrsState, _this.attrsState) || other.attrsState == _this.attrsState)&&(identical(other.follow, _this.follow) || other.follow == _this.follow)&&(identical(other.lostAt, _this.lostAt) || other.lostAt == _this.lostAt)&&(identical(other.unreached, _this.unreached) || other.unreached == _this.unreached)&&(identical(other.cachedAt, _this.cachedAt) || other.cachedAt == _this.cachedAt)&&(identical(other.method, _this.method) || other.method == _this.method));
}


@override
int get hashCode {
  final _this = this as SiteState;
  return Object.hashAll([runtimeType,_this.gateway,_this.user,_this.name,_this.role,_this.connected,_this.current,const DeepCollectionEquality().hash(_this.grants),const DeepCollectionEquality().hash(_this.choices),_this.max,_this.source,const DeepCollectionEquality().hash(_this.groups),const DeepCollectionEquality().hash(_this.groupRoles),const DeepCollectionEquality().hash(_this.handRoles),_this.reach,_this.admin,_this.attrs,_this.attrsAt,_this.attrsState,_this.follow,_this.lostAt,_this.unreached,_this.cachedAt,_this.method]);
}

@override
String toString() {
  final _this = this as SiteState;
  return 'SiteState(gateway: ${_this.gateway}, user: ${_this.user}, name: ${_this.name}, role: ${_this.role}, connected: ${_this.connected}, current: ${_this.current}, grants: ${_this.grants}, choices: ${_this.choices}, max: ${_this.max}, source: ${_this.source}, groups: ${_this.groups}, groupRoles: ${_this.groupRoles}, handRoles: ${_this.handRoles}, reach: ${_this.reach}, admin: ${_this.admin}, attrs: ${_this.attrs}, attrsAt: ${_this.attrsAt}, attrsState: ${_this.attrsState}, follow: ${_this.follow}, lostAt: ${_this.lostAt}, unreached: ${_this.unreached}, cachedAt: ${_this.cachedAt}, method: ${_this.method})';
}


}

/// @nodoc
abstract mixin class $SiteStateCopyWith<$Res>  {
  factory $SiteStateCopyWith(SiteState value, $Res Function(SiteState) _then) = _$SiteStateCopyWithImpl;
@useResult
$Res call({
 GatewayAddress? gateway, String? user, String? name, String? role, bool connected, String? current, IList<Grant> grants, IList<SiteChoice> choices, Perm? max, String? source, IList<String> groups, IList<String> groupRoles, IList<HandRole> handRoles, SessionReach? reach, bool? admin, IMap<String, IdentityAttr> attrs, int? attrsAt, AttrState attrsState, LiveSet? follow, DateTime? lostAt, IMap<String, DateTime> unreached, IMap<String, DateTime> cachedAt, String? method
});


$SessionReachCopyWith<$Res>? get reach;$LiveSetCopyWith<$Res>? get follow;

}
/// @nodoc
class _$SiteStateCopyWithImpl<$Res>
    implements $SiteStateCopyWith<$Res> {
  _$SiteStateCopyWithImpl(this._self, this._then);

  final SiteState _self;
  final $Res Function(SiteState) _then;

/// Create a copy of SiteState
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? gateway = freezed,Object? user = freezed,Object? name = freezed,Object? role = freezed,Object? connected = null,Object? current = freezed,Object? grants = null,Object? choices = null,Object? max = freezed,Object? source = freezed,Object? groups = null,Object? groupRoles = null,Object? handRoles = null,Object? reach = freezed,Object? admin = freezed,Object? attrs = null,Object? attrsAt = freezed,Object? attrsState = null,Object? follow = freezed,Object? lostAt = freezed,Object? unreached = null,Object? cachedAt = null,Object? method = freezed,}) {
  return _then(SiteState(
gateway: freezed == gateway ? _self.gateway : gateway // ignore: cast_nullable_to_non_nullable
as GatewayAddress?,user: freezed == user ? _self.user : user // ignore: cast_nullable_to_non_nullable
as String?,name: freezed == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String?,role: freezed == role ? _self.role : role // ignore: cast_nullable_to_non_nullable
as String?,connected: null == connected ? _self.connected : connected // ignore: cast_nullable_to_non_nullable
as bool,current: freezed == current ? _self.current : current // ignore: cast_nullable_to_non_nullable
as String?,grants: null == grants ? _self.grants : grants // ignore: cast_nullable_to_non_nullable
as IList<Grant>,choices: null == choices ? _self.choices : choices // ignore: cast_nullable_to_non_nullable
as IList<SiteChoice>,max: freezed == max ? _self.max : max // ignore: cast_nullable_to_non_nullable
as Perm?,source: freezed == source ? _self.source : source // ignore: cast_nullable_to_non_nullable
as String?,groups: null == groups ? _self.groups : groups // ignore: cast_nullable_to_non_nullable
as IList<String>,groupRoles: null == groupRoles ? _self.groupRoles : groupRoles // ignore: cast_nullable_to_non_nullable
as IList<String>,handRoles: null == handRoles ? _self.handRoles : handRoles // ignore: cast_nullable_to_non_nullable
as IList<HandRole>,reach: freezed == reach ? _self.reach : reach // ignore: cast_nullable_to_non_nullable
as SessionReach?,admin: freezed == admin ? _self.admin : admin // ignore: cast_nullable_to_non_nullable
as bool?,attrs: null == attrs ? _self.attrs : attrs // ignore: cast_nullable_to_non_nullable
as IMap<String, IdentityAttr>,attrsAt: freezed == attrsAt ? _self.attrsAt : attrsAt // ignore: cast_nullable_to_non_nullable
as int?,attrsState: null == attrsState ? _self.attrsState : attrsState // ignore: cast_nullable_to_non_nullable
as AttrState,follow: freezed == follow ? _self.follow : follow // ignore: cast_nullable_to_non_nullable
as LiveSet?,lostAt: freezed == lostAt ? _self.lostAt : lostAt // ignore: cast_nullable_to_non_nullable
as DateTime?,unreached: null == unreached ? _self.unreached : unreached // ignore: cast_nullable_to_non_nullable
as IMap<String, DateTime>,cachedAt: null == cachedAt ? _self.cachedAt : cachedAt // ignore: cast_nullable_to_non_nullable
as IMap<String, DateTime>,method: freezed == method ? _self.method : method // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}
/// Create a copy of SiteState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$SessionReachCopyWith<$Res>? get reach {
    if (_self.reach == null) {
    return null;
  }

  return $SessionReachCopyWith<$Res>(_self.reach!, (value) {
    return _then(_self.copyWith(reach: value));
  });
}/// Create a copy of SiteState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$LiveSetCopyWith<$Res>? get follow {
    if (_self.follow == null) {
    return null;
  }

  return $LiveSetCopyWith<$Res>(_self.follow!, (value) {
    return _then(_self.copyWith(follow: value));
  });
}
}



/// @nodoc


class _SiteState implements SiteState {
  const _SiteState({this.gateway, this.user, this.name, this.role, this.connected = false, this.current, this.grants = const IListConst([]), this.choices = const IListConst([]), this.max, this.source, this.groups = const IListConst([]), this.groupRoles = const IListConst([]), this.handRoles = const IListConst([]), this.reach, this.admin, this.attrs = const IMapConst({}), this.attrsAt, this.attrsState = AttrState.none, this.follow, this.lostAt, this.unreached = const IMapConst({}), this.cachedAt = const IMapConst({}), this.method});
  

@override final  GatewayAddress? gateway;
@override final  String? user;
@override final  String? name;
@override final  String? role;
@override@JsonKey() final  bool connected;
@override final  String? current;
@override@JsonKey() final  IList<Grant> grants;
@override@JsonKey() final  IList<SiteChoice> choices;
/// The highest level the session may use (`/api/me` `max`), set with
/// [grants] at log-in; null while `/api/me` is not read, and then no
/// grant gives any right (the cap is closed).
@override final  Perm? max;
/// Where the roles of a company account come from (`/api/me`, ADR 0060
/// §3.2): the method as it is named (null for a local account), the
/// groups it sent, the roles they gave and the roles given by hand.
@override final  String? source;
@override@JsonKey() final  IList<String> groups;
@override@JsonKey() final  IList<String> groupRoles;
@override@JsonKey() final  IList<HandRole> handRoles;
/// What the grants reach per section (`/api/me` `reach`, ADR 0062),
/// as the gateway computes it; null from an older gateway.
@override final  SessionReach? reach;
/// The gateway's user management answers this user (`/api/me`
/// `admin`); null from an older gateway.
@override final  bool? admin;
/// The person's own identity attributes (`/api/me`, ADR 0061), when the
/// gateway read them (seconds since the epoch), and how they stand.
/// Held in memory for the session only; they never decide a right.
@override@JsonKey() final  IMap<String, IdentityAttr> attrs;
@override final  int? attrsAt;
@override@JsonKey() final  AttrState attrsState;
/// What the shell keeps live for the switcher while it is on screen:
/// the list of the home site's `downstream`, so a broker authorized,
/// connected or removed there is in the choices without a new login
/// (`FollowSitesAction`). Null while the shell is not shown.
@override final  LiveSet? follow;
/// When the gateway socket was lost; null while it is up
/// (docs/design/specs/offline.md §2, case A).
@override final  DateTime? lostAt;
/// The sites whose reads failed because their broker could not be
/// reached while the socket stayed up, and since when (case B by a
/// failure); a site leaves it when an answer of its own comes.
@override@JsonKey() final  IMap<String, DateTime> unreached;
/// The sites whose tables were filled from the answer cache and not
/// answered since, and when the cache took them (§3).
@override@JsonKey() final  IMap<String, DateTime> cachedAt;
/// The sign-in method of this session's account, by its id: `/api/me`
/// `source` (ADR 0060), `local` for a local account. The account's
/// own, not the button last used on this gateway (`session.lastKind`),
/// which another person on this computer may have pressed.
@override final  String? method;

/// Create a copy of SiteState
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$SiteStateCopyWith<_SiteState> get copyWith => __$SiteStateCopyWithImpl<_SiteState>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _SiteState&&(identical(other.gateway, gateway) || other.gateway == gateway)&&(identical(other.user, user) || other.user == user)&&(identical(other.name, name) || other.name == name)&&(identical(other.role, role) || other.role == role)&&(identical(other.connected, connected) || other.connected == connected)&&(identical(other.current, current) || other.current == current)&&const DeepCollectionEquality().equals(other.grants, grants)&&const DeepCollectionEquality().equals(other.choices, choices)&&(identical(other.max, max) || other.max == max)&&(identical(other.source, source) || other.source == source)&&const DeepCollectionEquality().equals(other.groups, groups)&&const DeepCollectionEquality().equals(other.groupRoles, groupRoles)&&const DeepCollectionEquality().equals(other.handRoles, handRoles)&&(identical(other.reach, reach) || other.reach == reach)&&(identical(other.admin, admin) || other.admin == admin)&&(identical(other.attrs, attrs) || other.attrs == attrs)&&(identical(other.attrsAt, attrsAt) || other.attrsAt == attrsAt)&&(identical(other.attrsState, attrsState) || other.attrsState == attrsState)&&(identical(other.follow, follow) || other.follow == follow)&&(identical(other.lostAt, lostAt) || other.lostAt == lostAt)&&(identical(other.unreached, unreached) || other.unreached == unreached)&&(identical(other.cachedAt, cachedAt) || other.cachedAt == cachedAt)&&(identical(other.method, method) || other.method == method));
}


@override
int get hashCode {
    return Object.hashAll([runtimeType,gateway,user,name,role,connected,current,const DeepCollectionEquality().hash(grants),const DeepCollectionEquality().hash(choices),max,source,const DeepCollectionEquality().hash(groups),const DeepCollectionEquality().hash(groupRoles),const DeepCollectionEquality().hash(handRoles),reach,admin,attrs,attrsAt,attrsState,follow,lostAt,unreached,cachedAt,method]);
}

@override
String toString() {
    return 'SiteState(gateway: $gateway, user: $user, name: $name, role: $role, connected: $connected, current: $current, grants: $grants, choices: $choices, max: $max, source: $source, groups: $groups, groupRoles: $groupRoles, handRoles: $handRoles, reach: $reach, admin: $admin, attrs: $attrs, attrsAt: $attrsAt, attrsState: $attrsState, follow: $follow, lostAt: $lostAt, unreached: $unreached, cachedAt: $cachedAt, method: $method)';
}


}

/// @nodoc
abstract mixin class _$SiteStateCopyWith<$Res> implements $SiteStateCopyWith<$Res> {
  factory _$SiteStateCopyWith(_SiteState value, $Res Function(_SiteState) _then) = __$SiteStateCopyWithImpl;
@override @useResult
$Res call({
 GatewayAddress? gateway, String? user, String? name, String? role, bool connected, String? current, IList<Grant> grants, IList<SiteChoice> choices, Perm? max, String? source, IList<String> groups, IList<String> groupRoles, IList<HandRole> handRoles, SessionReach? reach, bool? admin, IMap<String, IdentityAttr> attrs, int? attrsAt, AttrState attrsState, LiveSet? follow, DateTime? lostAt, IMap<String, DateTime> unreached, IMap<String, DateTime> cachedAt, String? method
});


@override $SessionReachCopyWith<$Res>? get reach;@override $LiveSetCopyWith<$Res>? get follow;

}
/// @nodoc
class __$SiteStateCopyWithImpl<$Res>
    implements _$SiteStateCopyWith<$Res> {
  __$SiteStateCopyWithImpl(this._self, this._then);

  final _SiteState _self;
  final $Res Function(_SiteState) _then;

/// Create a copy of SiteState
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? gateway = freezed,Object? user = freezed,Object? name = freezed,Object? role = freezed,Object? connected = null,Object? current = freezed,Object? grants = null,Object? choices = null,Object? max = freezed,Object? source = freezed,Object? groups = null,Object? groupRoles = null,Object? handRoles = null,Object? reach = freezed,Object? admin = freezed,Object? attrs = null,Object? attrsAt = freezed,Object? attrsState = null,Object? follow = freezed,Object? lostAt = freezed,Object? unreached = null,Object? cachedAt = null,Object? method = freezed,}) {
  return _then(_SiteState(
gateway: freezed == gateway ? _self.gateway : gateway // ignore: cast_nullable_to_non_nullable
as GatewayAddress?,user: freezed == user ? _self.user : user // ignore: cast_nullable_to_non_nullable
as String?,name: freezed == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String?,role: freezed == role ? _self.role : role // ignore: cast_nullable_to_non_nullable
as String?,connected: null == connected ? _self.connected : connected // ignore: cast_nullable_to_non_nullable
as bool,current: freezed == current ? _self.current : current // ignore: cast_nullable_to_non_nullable
as String?,grants: null == grants ? _self.grants : grants // ignore: cast_nullable_to_non_nullable
as IList<Grant>,choices: null == choices ? _self.choices : choices // ignore: cast_nullable_to_non_nullable
as IList<SiteChoice>,max: freezed == max ? _self.max : max // ignore: cast_nullable_to_non_nullable
as Perm?,source: freezed == source ? _self.source : source // ignore: cast_nullable_to_non_nullable
as String?,groups: null == groups ? _self.groups : groups // ignore: cast_nullable_to_non_nullable
as IList<String>,groupRoles: null == groupRoles ? _self.groupRoles : groupRoles // ignore: cast_nullable_to_non_nullable
as IList<String>,handRoles: null == handRoles ? _self.handRoles : handRoles // ignore: cast_nullable_to_non_nullable
as IList<HandRole>,reach: freezed == reach ? _self.reach : reach // ignore: cast_nullable_to_non_nullable
as SessionReach?,admin: freezed == admin ? _self.admin : admin // ignore: cast_nullable_to_non_nullable
as bool?,attrs: null == attrs ? _self.attrs : attrs // ignore: cast_nullable_to_non_nullable
as IMap<String, IdentityAttr>,attrsAt: freezed == attrsAt ? _self.attrsAt : attrsAt // ignore: cast_nullable_to_non_nullable
as int?,attrsState: null == attrsState ? _self.attrsState : attrsState // ignore: cast_nullable_to_non_nullable
as AttrState,follow: freezed == follow ? _self.follow : follow // ignore: cast_nullable_to_non_nullable
as LiveSet?,lostAt: freezed == lostAt ? _self.lostAt : lostAt // ignore: cast_nullable_to_non_nullable
as DateTime?,unreached: null == unreached ? _self.unreached : unreached // ignore: cast_nullable_to_non_nullable
as IMap<String, DateTime>,cachedAt: null == cachedAt ? _self.cachedAt : cachedAt // ignore: cast_nullable_to_non_nullable
as IMap<String, DateTime>,method: freezed == method ? _self.method : method // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}

/// Create a copy of SiteState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$SessionReachCopyWith<$Res>? get reach {
    if (_self.reach == null) {
    return null;
  }

  return $SessionReachCopyWith<$Res>(_self.reach!, (value) {
    return _then(_self.copyWith(reach: value));
  });
}/// Create a copy of SiteState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$LiveSetCopyWith<$Res>? get follow {
    if (_self.follow == null) {
    return null;
  }

  return $LiveSetCopyWith<$Res>(_self.follow!, (value) {
    return _then(_self.copyWith(follow: value));
  });
}
}

// dart format on
