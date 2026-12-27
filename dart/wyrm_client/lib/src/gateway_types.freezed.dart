// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'gateway_types.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$GatewayInfo {

 String get site; String get version; bool get tls; GatewayRole get role;/// The standby's `host:port`, when the active announces one.
 String? get pair;/// The upstream sites of the broker.
 List<String> get up;/// The oldest Studio the gateway serves.
 String get minStudio;/// The CA code (32 hex digits), over TLS when the broker knows its CA.
/// Sent by an untrusted server: a client computes its own from [ca].
 String? get caFp;/// The CA certificate (DER).
 Uint8List? get ca;/// The DNS and IP names of the gateway's certificate.
 List<String> get names; DevicePolicy get devices;/// The company sign-in methods in the order to offer them (ADR 0060).
 List<SignInOption> get signIn;/// Who may log in with a local account.
 LocalAccess get local;/// What the gateway serves that a client asks for only when told.
 GatewayFeatures get features;/// The site lets HTML pages of a view set values and run actions
/// (`gateway.artifacts.writes`, ADR 0058); a gateway older than the
/// switch does not forbid it.
 bool get artifactWrites;
/// Create a copy of GatewayInfo
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$GatewayInfoCopyWith<GatewayInfo> get copyWith => _$GatewayInfoCopyWithImpl<GatewayInfo>(this as GatewayInfo, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as GatewayInfo;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is GatewayInfo&&(identical(other.site, _this.site) || other.site == _this.site)&&(identical(other.version, _this.version) || other.version == _this.version)&&(identical(other.tls, _this.tls) || other.tls == _this.tls)&&(identical(other.role, _this.role) || other.role == _this.role)&&(identical(other.pair, _this.pair) || other.pair == _this.pair)&&const DeepCollectionEquality().equals(other.up, _this.up)&&(identical(other.minStudio, _this.minStudio) || other.minStudio == _this.minStudio)&&(identical(other.caFp, _this.caFp) || other.caFp == _this.caFp)&&const DeepCollectionEquality().equals(other.ca, _this.ca)&&const DeepCollectionEquality().equals(other.names, _this.names)&&(identical(other.devices, _this.devices) || other.devices == _this.devices)&&const DeepCollectionEquality().equals(other.signIn, _this.signIn)&&(identical(other.local, _this.local) || other.local == _this.local)&&(identical(other.features, _this.features) || other.features == _this.features)&&(identical(other.artifactWrites, _this.artifactWrites) || other.artifactWrites == _this.artifactWrites));
}


@override
int get hashCode {
  final _this = this as GatewayInfo;
  return Object.hash(runtimeType,_this.site,_this.version,_this.tls,_this.role,_this.pair,const DeepCollectionEquality().hash(_this.up),_this.minStudio,_this.caFp,const DeepCollectionEquality().hash(_this.ca),const DeepCollectionEquality().hash(_this.names),_this.devices,const DeepCollectionEquality().hash(_this.signIn),_this.local,_this.features,_this.artifactWrites);
}

@override
String toString() {
  final _this = this as GatewayInfo;
  return 'GatewayInfo(site: ${_this.site}, version: ${_this.version}, tls: ${_this.tls}, role: ${_this.role}, pair: ${_this.pair}, up: ${_this.up}, minStudio: ${_this.minStudio}, caFp: ${_this.caFp}, ca: ${_this.ca}, names: ${_this.names}, devices: ${_this.devices}, signIn: ${_this.signIn}, local: ${_this.local}, features: ${_this.features}, artifactWrites: ${_this.artifactWrites})';
}


}

/// @nodoc
abstract mixin class $GatewayInfoCopyWith<$Res>  {
  factory $GatewayInfoCopyWith(GatewayInfo value, $Res Function(GatewayInfo) _then) = _$GatewayInfoCopyWithImpl;
@useResult
$Res call({
 String site, String version, bool tls, GatewayRole role, String? pair, List<String> up, String minStudio, String? caFp, Uint8List? ca, List<String> names, DevicePolicy devices, List<SignInOption> signIn, LocalAccess local, GatewayFeatures features, bool artifactWrites
});


$DevicePolicyCopyWith<$Res> get devices;$GatewayFeaturesCopyWith<$Res> get features;

}
/// @nodoc
class _$GatewayInfoCopyWithImpl<$Res>
    implements $GatewayInfoCopyWith<$Res> {
  _$GatewayInfoCopyWithImpl(this._self, this._then);

  final GatewayInfo _self;
  final $Res Function(GatewayInfo) _then;

/// Create a copy of GatewayInfo
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? site = null,Object? version = null,Object? tls = null,Object? role = null,Object? pair = freezed,Object? up = null,Object? minStudio = null,Object? caFp = freezed,Object? ca = freezed,Object? names = null,Object? devices = null,Object? signIn = null,Object? local = null,Object? features = null,Object? artifactWrites = null,}) {
  return _then(GatewayInfo(
site: null == site ? _self.site : site // ignore: cast_nullable_to_non_nullable
as String,version: null == version ? _self.version : version // ignore: cast_nullable_to_non_nullable
as String,tls: null == tls ? _self.tls : tls // ignore: cast_nullable_to_non_nullable
as bool,role: null == role ? _self.role : role // ignore: cast_nullable_to_non_nullable
as GatewayRole,pair: freezed == pair ? _self.pair : pair // ignore: cast_nullable_to_non_nullable
as String?,up: null == up ? _self.up : up // ignore: cast_nullable_to_non_nullable
as List<String>,minStudio: null == minStudio ? _self.minStudio : minStudio // ignore: cast_nullable_to_non_nullable
as String,caFp: freezed == caFp ? _self.caFp : caFp // ignore: cast_nullable_to_non_nullable
as String?,ca: freezed == ca ? _self.ca : ca // ignore: cast_nullable_to_non_nullable
as Uint8List?,names: null == names ? _self.names : names // ignore: cast_nullable_to_non_nullable
as List<String>,devices: null == devices ? _self.devices : devices // ignore: cast_nullable_to_non_nullable
as DevicePolicy,signIn: null == signIn ? _self.signIn : signIn // ignore: cast_nullable_to_non_nullable
as List<SignInOption>,local: null == local ? _self.local : local // ignore: cast_nullable_to_non_nullable
as LocalAccess,features: null == features ? _self.features : features // ignore: cast_nullable_to_non_nullable
as GatewayFeatures,artifactWrites: null == artifactWrites ? _self.artifactWrites : artifactWrites // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}
/// Create a copy of GatewayInfo
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$DevicePolicyCopyWith<$Res> get devices {
  
  return $DevicePolicyCopyWith<$Res>(_self.devices, (value) {
    return _then(_self.copyWith(devices: value));
  });
}/// Create a copy of GatewayInfo
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$GatewayFeaturesCopyWith<$Res> get features {
  
  return $GatewayFeaturesCopyWith<$Res>(_self.features, (value) {
    return _then(_self.copyWith(features: value));
  });
}
}


/// Adds pattern-matching-related methods to [GatewayInfo].
extension GatewayInfoPatterns on GatewayInfo {
/// A variant of `map` that fallback to returning `orElse`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeMap<TResult extends Object?>(TResult Function( _GatewayInfo value)?  $default,{required TResult orElse(),}){
final _that = this;
switch (_that) {
case _GatewayInfo() when $default != null:
return $default(_that);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// Callbacks receives the raw object, upcasted.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case final Subclass2 value:
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult map<TResult extends Object?>(TResult Function( _GatewayInfo value)  $default,){
final _that = this;
switch (_that) {
case _GatewayInfo():
return $default(_that);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `map` that fallback to returning `null`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>(TResult? Function( _GatewayInfo value)?  $default,){
final _that = this;
switch (_that) {
case _GatewayInfo() when $default != null:
return $default(_that);case _:
  return null;

}
}
/// A variant of `when` that fallback to an `orElse` callback.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>(TResult Function( String site,  String version,  bool tls,  GatewayRole role,  String? pair,  List<String> up,  String minStudio,  String? caFp,  Uint8List? ca,  List<String> names,  DevicePolicy devices,  List<SignInOption> signIn,  LocalAccess local,  GatewayFeatures features,  bool artifactWrites)?  $default,{required TResult orElse(),}) {final _that = this;
switch (_that) {
case _GatewayInfo() when $default != null:
return $default(_that.site,_that.version,_that.tls,_that.role,_that.pair,_that.up,_that.minStudio,_that.caFp,_that.ca,_that.names,_that.devices,_that.signIn,_that.local,_that.features,_that.artifactWrites);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// As opposed to `map`, this offers destructuring.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case Subclass2(:final field2):
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult when<TResult extends Object?>(TResult Function( String site,  String version,  bool tls,  GatewayRole role,  String? pair,  List<String> up,  String minStudio,  String? caFp,  Uint8List? ca,  List<String> names,  DevicePolicy devices,  List<SignInOption> signIn,  LocalAccess local,  GatewayFeatures features,  bool artifactWrites)  $default,) {final _that = this;
switch (_that) {
case _GatewayInfo():
return $default(_that.site,_that.version,_that.tls,_that.role,_that.pair,_that.up,_that.minStudio,_that.caFp,_that.ca,_that.names,_that.devices,_that.signIn,_that.local,_that.features,_that.artifactWrites);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `when` that fallback to returning `null`
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>(TResult? Function( String site,  String version,  bool tls,  GatewayRole role,  String? pair,  List<String> up,  String minStudio,  String? caFp,  Uint8List? ca,  List<String> names,  DevicePolicy devices,  List<SignInOption> signIn,  LocalAccess local,  GatewayFeatures features,  bool artifactWrites)?  $default,) {final _that = this;
switch (_that) {
case _GatewayInfo() when $default != null:
return $default(_that.site,_that.version,_that.tls,_that.role,_that.pair,_that.up,_that.minStudio,_that.caFp,_that.ca,_that.names,_that.devices,_that.signIn,_that.local,_that.features,_that.artifactWrites);case _:
  return null;

}
}

}

/// @nodoc


class _GatewayInfo extends GatewayInfo {
  const _GatewayInfo({required this.site, required this.version, required this.tls, this.role = GatewayRole.active, this.pair,  List<String> up = const <String>[], this.minStudio = '0', this.caFp, this.ca,  List<String> names = const <String>[], this.devices = const DevicePolicy(),  List<SignInOption> signIn = const <SignInOption>[], this.local = LocalAccess.on, this.features = const GatewayFeatures(), this.artifactWrites = true}): _up = up,_names = names,_signIn = signIn,super._();
  

@override final  String site;
@override final  String version;
@override final  bool tls;
@override@JsonKey() final  GatewayRole role;
/// The standby's `host:port`, when the active announces one.
@override final  String? pair;
/// The upstream sites of the broker.
 final  List<String> _up;
/// The upstream sites of the broker.
@override@JsonKey() List<String> get up {
  if (_up is EqualUnmodifiableListView) return _up;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_up);
}

/// The oldest Studio the gateway serves.
@override@JsonKey() final  String minStudio;
/// The CA code (32 hex digits), over TLS when the broker knows its CA.
/// Sent by an untrusted server: a client computes its own from [ca].
@override final  String? caFp;
/// The CA certificate (DER).
@override final  Uint8List? ca;
/// The DNS and IP names of the gateway's certificate.
 final  List<String> _names;
/// The DNS and IP names of the gateway's certificate.
@override@JsonKey() List<String> get names {
  if (_names is EqualUnmodifiableListView) return _names;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_names);
}

@override@JsonKey() final  DevicePolicy devices;
/// The company sign-in methods in the order to offer them (ADR 0060).
 final  List<SignInOption> _signIn;
/// The company sign-in methods in the order to offer them (ADR 0060).
@override@JsonKey() List<SignInOption> get signIn {
  if (_signIn is EqualUnmodifiableListView) return _signIn;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_signIn);
}

/// Who may log in with a local account.
@override@JsonKey() final  LocalAccess local;
/// What the gateway serves that a client asks for only when told.
@override@JsonKey() final  GatewayFeatures features;
/// The site lets HTML pages of a view set values and run actions
/// (`gateway.artifacts.writes`, ADR 0058); a gateway older than the
/// switch does not forbid it.
@override@JsonKey() final  bool artifactWrites;

/// Create a copy of GatewayInfo
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$GatewayInfoCopyWith<_GatewayInfo> get copyWith => __$GatewayInfoCopyWithImpl<_GatewayInfo>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _GatewayInfo&&(identical(other.site, site) || other.site == site)&&(identical(other.version, version) || other.version == version)&&(identical(other.tls, tls) || other.tls == tls)&&(identical(other.role, role) || other.role == role)&&(identical(other.pair, pair) || other.pair == pair)&&const DeepCollectionEquality().equals(other.up, _up)&&(identical(other.minStudio, minStudio) || other.minStudio == minStudio)&&(identical(other.caFp, caFp) || other.caFp == caFp)&&const DeepCollectionEquality().equals(other.ca, ca)&&const DeepCollectionEquality().equals(other.names, _names)&&(identical(other.devices, devices) || other.devices == devices)&&const DeepCollectionEquality().equals(other.signIn, _signIn)&&(identical(other.local, local) || other.local == local)&&(identical(other.features, features) || other.features == features)&&(identical(other.artifactWrites, artifactWrites) || other.artifactWrites == artifactWrites));
}


@override
int get hashCode {
    return Object.hash(runtimeType,site,version,tls,role,pair,const DeepCollectionEquality().hash(_up),minStudio,caFp,const DeepCollectionEquality().hash(ca),const DeepCollectionEquality().hash(_names),devices,const DeepCollectionEquality().hash(_signIn),local,features,artifactWrites);
}

@override
String toString() {
    return 'GatewayInfo(site: $site, version: $version, tls: $tls, role: $role, pair: $pair, up: $up, minStudio: $minStudio, caFp: $caFp, ca: $ca, names: $names, devices: $devices, signIn: $signIn, local: $local, features: $features, artifactWrites: $artifactWrites)';
}


}

/// @nodoc
abstract mixin class _$GatewayInfoCopyWith<$Res> implements $GatewayInfoCopyWith<$Res> {
  factory _$GatewayInfoCopyWith(_GatewayInfo value, $Res Function(_GatewayInfo) _then) = __$GatewayInfoCopyWithImpl;
@override @useResult
$Res call({
 String site, String version, bool tls, GatewayRole role, String? pair, List<String> up, String minStudio, String? caFp, Uint8List? ca, List<String> names, DevicePolicy devices, List<SignInOption> signIn, LocalAccess local, GatewayFeatures features, bool artifactWrites
});


@override $DevicePolicyCopyWith<$Res> get devices;@override $GatewayFeaturesCopyWith<$Res> get features;

}
/// @nodoc
class __$GatewayInfoCopyWithImpl<$Res>
    implements _$GatewayInfoCopyWith<$Res> {
  __$GatewayInfoCopyWithImpl(this._self, this._then);

  final _GatewayInfo _self;
  final $Res Function(_GatewayInfo) _then;

/// Create a copy of GatewayInfo
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? site = null,Object? version = null,Object? tls = null,Object? role = null,Object? pair = freezed,Object? up = null,Object? minStudio = null,Object? caFp = freezed,Object? ca = freezed,Object? names = null,Object? devices = null,Object? signIn = null,Object? local = null,Object? features = null,Object? artifactWrites = null,}) {
  return _then(_GatewayInfo(
site: null == site ? _self.site : site // ignore: cast_nullable_to_non_nullable
as String,version: null == version ? _self.version : version // ignore: cast_nullable_to_non_nullable
as String,tls: null == tls ? _self.tls : tls // ignore: cast_nullable_to_non_nullable
as bool,role: null == role ? _self.role : role // ignore: cast_nullable_to_non_nullable
as GatewayRole,pair: freezed == pair ? _self.pair : pair // ignore: cast_nullable_to_non_nullable
as String?,up: null == up ? _self._up : up // ignore: cast_nullable_to_non_nullable
as List<String>,minStudio: null == minStudio ? _self.minStudio : minStudio // ignore: cast_nullable_to_non_nullable
as String,caFp: freezed == caFp ? _self.caFp : caFp // ignore: cast_nullable_to_non_nullable
as String?,ca: freezed == ca ? _self.ca : ca // ignore: cast_nullable_to_non_nullable
as Uint8List?,names: null == names ? _self._names : names // ignore: cast_nullable_to_non_nullable
as List<String>,devices: null == devices ? _self.devices : devices // ignore: cast_nullable_to_non_nullable
as DevicePolicy,signIn: null == signIn ? _self._signIn : signIn // ignore: cast_nullable_to_non_nullable
as List<SignInOption>,local: null == local ? _self.local : local // ignore: cast_nullable_to_non_nullable
as LocalAccess,features: null == features ? _self.features : features // ignore: cast_nullable_to_non_nullable
as GatewayFeatures,artifactWrites: null == artifactWrites ? _self.artifactWrites : artifactWrites // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}

/// Create a copy of GatewayInfo
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$DevicePolicyCopyWith<$Res> get devices {
  
  return $DevicePolicyCopyWith<$Res>(_self.devices, (value) {
    return _then(_self.copyWith(devices: value));
  });
}/// Create a copy of GatewayInfo
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$GatewayFeaturesCopyWith<$Res> get features {
  
  return $GatewayFeaturesCopyWith<$Res>(_self.features, (value) {
    return _then(_self.copyWith(features: value));
  });
}
}

/// @nodoc
mixin _$DevicePolicy {

 bool get enabled; int get maxPerUser; int get passwordEveryDays; int get idleLockMaxMin; StepUp get stepUp; bool get allowDeviceCredential;
/// Create a copy of DevicePolicy
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$DevicePolicyCopyWith<DevicePolicy> get copyWith => _$DevicePolicyCopyWithImpl<DevicePolicy>(this as DevicePolicy, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as DevicePolicy;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is DevicePolicy&&(identical(other.enabled, _this.enabled) || other.enabled == _this.enabled)&&(identical(other.maxPerUser, _this.maxPerUser) || other.maxPerUser == _this.maxPerUser)&&(identical(other.passwordEveryDays, _this.passwordEveryDays) || other.passwordEveryDays == _this.passwordEveryDays)&&(identical(other.idleLockMaxMin, _this.idleLockMaxMin) || other.idleLockMaxMin == _this.idleLockMaxMin)&&(identical(other.stepUp, _this.stepUp) || other.stepUp == _this.stepUp)&&(identical(other.allowDeviceCredential, _this.allowDeviceCredential) || other.allowDeviceCredential == _this.allowDeviceCredential));
}


@override
int get hashCode {
  final _this = this as DevicePolicy;
  return Object.hash(runtimeType,_this.enabled,_this.maxPerUser,_this.passwordEveryDays,_this.idleLockMaxMin,_this.stepUp,_this.allowDeviceCredential);
}

@override
String toString() {
  final _this = this as DevicePolicy;
  return 'DevicePolicy(enabled: ${_this.enabled}, maxPerUser: ${_this.maxPerUser}, passwordEveryDays: ${_this.passwordEveryDays}, idleLockMaxMin: ${_this.idleLockMaxMin}, stepUp: ${_this.stepUp}, allowDeviceCredential: ${_this.allowDeviceCredential})';
}


}

/// @nodoc
abstract mixin class $DevicePolicyCopyWith<$Res>  {
  factory $DevicePolicyCopyWith(DevicePolicy value, $Res Function(DevicePolicy) _then) = _$DevicePolicyCopyWithImpl;
@useResult
$Res call({
 bool enabled, int maxPerUser, int passwordEveryDays, int idleLockMaxMin, StepUp stepUp, bool allowDeviceCredential
});




}
/// @nodoc
class _$DevicePolicyCopyWithImpl<$Res>
    implements $DevicePolicyCopyWith<$Res> {
  _$DevicePolicyCopyWithImpl(this._self, this._then);

  final DevicePolicy _self;
  final $Res Function(DevicePolicy) _then;

/// Create a copy of DevicePolicy
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? enabled = null,Object? maxPerUser = null,Object? passwordEveryDays = null,Object? idleLockMaxMin = null,Object? stepUp = null,Object? allowDeviceCredential = null,}) {
  return _then(DevicePolicy(
enabled: null == enabled ? _self.enabled : enabled // ignore: cast_nullable_to_non_nullable
as bool,maxPerUser: null == maxPerUser ? _self.maxPerUser : maxPerUser // ignore: cast_nullable_to_non_nullable
as int,passwordEveryDays: null == passwordEveryDays ? _self.passwordEveryDays : passwordEveryDays // ignore: cast_nullable_to_non_nullable
as int,idleLockMaxMin: null == idleLockMaxMin ? _self.idleLockMaxMin : idleLockMaxMin // ignore: cast_nullable_to_non_nullable
as int,stepUp: null == stepUp ? _self.stepUp : stepUp // ignore: cast_nullable_to_non_nullable
as StepUp,allowDeviceCredential: null == allowDeviceCredential ? _self.allowDeviceCredential : allowDeviceCredential // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}

}


/// Adds pattern-matching-related methods to [DevicePolicy].
extension DevicePolicyPatterns on DevicePolicy {
/// A variant of `map` that fallback to returning `orElse`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeMap<TResult extends Object?>(TResult Function( _DevicePolicy value)?  $default,{required TResult orElse(),}){
final _that = this;
switch (_that) {
case _DevicePolicy() when $default != null:
return $default(_that);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// Callbacks receives the raw object, upcasted.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case final Subclass2 value:
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult map<TResult extends Object?>(TResult Function( _DevicePolicy value)  $default,){
final _that = this;
switch (_that) {
case _DevicePolicy():
return $default(_that);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `map` that fallback to returning `null`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>(TResult? Function( _DevicePolicy value)?  $default,){
final _that = this;
switch (_that) {
case _DevicePolicy() when $default != null:
return $default(_that);case _:
  return null;

}
}
/// A variant of `when` that fallback to an `orElse` callback.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>(TResult Function( bool enabled,  int maxPerUser,  int passwordEveryDays,  int idleLockMaxMin,  StepUp stepUp,  bool allowDeviceCredential)?  $default,{required TResult orElse(),}) {final _that = this;
switch (_that) {
case _DevicePolicy() when $default != null:
return $default(_that.enabled,_that.maxPerUser,_that.passwordEveryDays,_that.idleLockMaxMin,_that.stepUp,_that.allowDeviceCredential);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// As opposed to `map`, this offers destructuring.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case Subclass2(:final field2):
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult when<TResult extends Object?>(TResult Function( bool enabled,  int maxPerUser,  int passwordEveryDays,  int idleLockMaxMin,  StepUp stepUp,  bool allowDeviceCredential)  $default,) {final _that = this;
switch (_that) {
case _DevicePolicy():
return $default(_that.enabled,_that.maxPerUser,_that.passwordEveryDays,_that.idleLockMaxMin,_that.stepUp,_that.allowDeviceCredential);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `when` that fallback to returning `null`
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>(TResult? Function( bool enabled,  int maxPerUser,  int passwordEveryDays,  int idleLockMaxMin,  StepUp stepUp,  bool allowDeviceCredential)?  $default,) {final _that = this;
switch (_that) {
case _DevicePolicy() when $default != null:
return $default(_that.enabled,_that.maxPerUser,_that.passwordEveryDays,_that.idleLockMaxMin,_that.stepUp,_that.allowDeviceCredential);case _:
  return null;

}
}

}

/// @nodoc


class _DevicePolicy extends DevicePolicy {
  const _DevicePolicy({this.enabled = false, this.maxPerUser = 5, this.passwordEveryDays = 30, this.idleLockMaxMin = 30, this.stepUp = StepUp.none, this.allowDeviceCredential = false}): super._();
  

@override@JsonKey() final  bool enabled;
@override@JsonKey() final  int maxPerUser;
@override@JsonKey() final  int passwordEveryDays;
@override@JsonKey() final  int idleLockMaxMin;
@override@JsonKey() final  StepUp stepUp;
@override@JsonKey() final  bool allowDeviceCredential;

/// Create a copy of DevicePolicy
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$DevicePolicyCopyWith<_DevicePolicy> get copyWith => __$DevicePolicyCopyWithImpl<_DevicePolicy>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _DevicePolicy&&(identical(other.enabled, enabled) || other.enabled == enabled)&&(identical(other.maxPerUser, maxPerUser) || other.maxPerUser == maxPerUser)&&(identical(other.passwordEveryDays, passwordEveryDays) || other.passwordEveryDays == passwordEveryDays)&&(identical(other.idleLockMaxMin, idleLockMaxMin) || other.idleLockMaxMin == idleLockMaxMin)&&(identical(other.stepUp, stepUp) || other.stepUp == stepUp)&&(identical(other.allowDeviceCredential, allowDeviceCredential) || other.allowDeviceCredential == allowDeviceCredential));
}


@override
int get hashCode {
    return Object.hash(runtimeType,enabled,maxPerUser,passwordEveryDays,idleLockMaxMin,stepUp,allowDeviceCredential);
}

@override
String toString() {
    return 'DevicePolicy(enabled: $enabled, maxPerUser: $maxPerUser, passwordEveryDays: $passwordEveryDays, idleLockMaxMin: $idleLockMaxMin, stepUp: $stepUp, allowDeviceCredential: $allowDeviceCredential)';
}


}

/// @nodoc
abstract mixin class _$DevicePolicyCopyWith<$Res> implements $DevicePolicyCopyWith<$Res> {
  factory _$DevicePolicyCopyWith(_DevicePolicy value, $Res Function(_DevicePolicy) _then) = __$DevicePolicyCopyWithImpl;
@override @useResult
$Res call({
 bool enabled, int maxPerUser, int passwordEveryDays, int idleLockMaxMin, StepUp stepUp, bool allowDeviceCredential
});




}
/// @nodoc
class __$DevicePolicyCopyWithImpl<$Res>
    implements _$DevicePolicyCopyWith<$Res> {
  __$DevicePolicyCopyWithImpl(this._self, this._then);

  final _DevicePolicy _self;
  final $Res Function(_DevicePolicy) _then;

/// Create a copy of DevicePolicy
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? enabled = null,Object? maxPerUser = null,Object? passwordEveryDays = null,Object? idleLockMaxMin = null,Object? stepUp = null,Object? allowDeviceCredential = null,}) {
  return _then(_DevicePolicy(
enabled: null == enabled ? _self.enabled : enabled // ignore: cast_nullable_to_non_nullable
as bool,maxPerUser: null == maxPerUser ? _self.maxPerUser : maxPerUser // ignore: cast_nullable_to_non_nullable
as int,passwordEveryDays: null == passwordEveryDays ? _self.passwordEveryDays : passwordEveryDays // ignore: cast_nullable_to_non_nullable
as int,idleLockMaxMin: null == idleLockMaxMin ? _self.idleLockMaxMin : idleLockMaxMin // ignore: cast_nullable_to_non_nullable
as int,stepUp: null == stepUp ? _self.stepUp : stepUp // ignore: cast_nullable_to_non_nullable
as StepUp,allowDeviceCredential: null == allowDeviceCredential ? _self.allowDeviceCredential : allowDeviceCredential // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}


}

/// @nodoc
mixin _$GatewayDevice {

 String get id; String get name;/// Null: a platform this client does not know ([DevicePlatform]).
 DevicePlatform? get platform; DeviceAlg get alg;/// Seconds since the Unix epoch.
 int get added; int get lastUsed; int get passwordAt; int get passwordDueAt; GatewayDeviceState get state;/// The device of this session.
 bool get thisSession; String? get removedBy; int? get removedAt;
/// Create a copy of GatewayDevice
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$GatewayDeviceCopyWith<GatewayDevice> get copyWith => _$GatewayDeviceCopyWithImpl<GatewayDevice>(this as GatewayDevice, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as GatewayDevice;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is GatewayDevice&&(identical(other.id, _this.id) || other.id == _this.id)&&(identical(other.name, _this.name) || other.name == _this.name)&&(identical(other.platform, _this.platform) || other.platform == _this.platform)&&(identical(other.alg, _this.alg) || other.alg == _this.alg)&&(identical(other.added, _this.added) || other.added == _this.added)&&(identical(other.lastUsed, _this.lastUsed) || other.lastUsed == _this.lastUsed)&&(identical(other.passwordAt, _this.passwordAt) || other.passwordAt == _this.passwordAt)&&(identical(other.passwordDueAt, _this.passwordDueAt) || other.passwordDueAt == _this.passwordDueAt)&&(identical(other.state, _this.state) || other.state == _this.state)&&(identical(other.thisSession, _this.thisSession) || other.thisSession == _this.thisSession)&&(identical(other.removedBy, _this.removedBy) || other.removedBy == _this.removedBy)&&(identical(other.removedAt, _this.removedAt) || other.removedAt == _this.removedAt));
}


@override
int get hashCode {
  final _this = this as GatewayDevice;
  return Object.hash(runtimeType,_this.id,_this.name,_this.platform,_this.alg,_this.added,_this.lastUsed,_this.passwordAt,_this.passwordDueAt,_this.state,_this.thisSession,_this.removedBy,_this.removedAt);
}

@override
String toString() {
  final _this = this as GatewayDevice;
  return 'GatewayDevice(id: ${_this.id}, name: ${_this.name}, platform: ${_this.platform}, alg: ${_this.alg}, added: ${_this.added}, lastUsed: ${_this.lastUsed}, passwordAt: ${_this.passwordAt}, passwordDueAt: ${_this.passwordDueAt}, state: ${_this.state}, thisSession: ${_this.thisSession}, removedBy: ${_this.removedBy}, removedAt: ${_this.removedAt})';
}


}

/// @nodoc
abstract mixin class $GatewayDeviceCopyWith<$Res>  {
  factory $GatewayDeviceCopyWith(GatewayDevice value, $Res Function(GatewayDevice) _then) = _$GatewayDeviceCopyWithImpl;
@useResult
$Res call({
 String id, String name, DevicePlatform? platform, DeviceAlg alg, int added, int lastUsed, int passwordAt, int passwordDueAt, GatewayDeviceState state, bool thisSession, String? removedBy, int? removedAt
});




}
/// @nodoc
class _$GatewayDeviceCopyWithImpl<$Res>
    implements $GatewayDeviceCopyWith<$Res> {
  _$GatewayDeviceCopyWithImpl(this._self, this._then);

  final GatewayDevice _self;
  final $Res Function(GatewayDevice) _then;

/// Create a copy of GatewayDevice
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? id = null,Object? name = null,Object? platform = freezed,Object? alg = null,Object? added = null,Object? lastUsed = null,Object? passwordAt = null,Object? passwordDueAt = null,Object? state = null,Object? thisSession = null,Object? removedBy = freezed,Object? removedAt = freezed,}) {
  return _then(GatewayDevice(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as String,name: null == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String,platform: freezed == platform ? _self.platform : platform // ignore: cast_nullable_to_non_nullable
as DevicePlatform?,alg: null == alg ? _self.alg : alg // ignore: cast_nullable_to_non_nullable
as DeviceAlg,added: null == added ? _self.added : added // ignore: cast_nullable_to_non_nullable
as int,lastUsed: null == lastUsed ? _self.lastUsed : lastUsed // ignore: cast_nullable_to_non_nullable
as int,passwordAt: null == passwordAt ? _self.passwordAt : passwordAt // ignore: cast_nullable_to_non_nullable
as int,passwordDueAt: null == passwordDueAt ? _self.passwordDueAt : passwordDueAt // ignore: cast_nullable_to_non_nullable
as int,state: null == state ? _self.state : state // ignore: cast_nullable_to_non_nullable
as GatewayDeviceState,thisSession: null == thisSession ? _self.thisSession : thisSession // ignore: cast_nullable_to_non_nullable
as bool,removedBy: freezed == removedBy ? _self.removedBy : removedBy // ignore: cast_nullable_to_non_nullable
as String?,removedAt: freezed == removedAt ? _self.removedAt : removedAt // ignore: cast_nullable_to_non_nullable
as int?,
  ));
}

}


/// Adds pattern-matching-related methods to [GatewayDevice].
extension GatewayDevicePatterns on GatewayDevice {
/// A variant of `map` that fallback to returning `orElse`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeMap<TResult extends Object?>(TResult Function( _GatewayDevice value)?  $default,{required TResult orElse(),}){
final _that = this;
switch (_that) {
case _GatewayDevice() when $default != null:
return $default(_that);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// Callbacks receives the raw object, upcasted.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case final Subclass2 value:
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult map<TResult extends Object?>(TResult Function( _GatewayDevice value)  $default,){
final _that = this;
switch (_that) {
case _GatewayDevice():
return $default(_that);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `map` that fallback to returning `null`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>(TResult? Function( _GatewayDevice value)?  $default,){
final _that = this;
switch (_that) {
case _GatewayDevice() when $default != null:
return $default(_that);case _:
  return null;

}
}
/// A variant of `when` that fallback to an `orElse` callback.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>(TResult Function( String id,  String name,  DevicePlatform? platform,  DeviceAlg alg,  int added,  int lastUsed,  int passwordAt,  int passwordDueAt,  GatewayDeviceState state,  bool thisSession,  String? removedBy,  int? removedAt)?  $default,{required TResult orElse(),}) {final _that = this;
switch (_that) {
case _GatewayDevice() when $default != null:
return $default(_that.id,_that.name,_that.platform,_that.alg,_that.added,_that.lastUsed,_that.passwordAt,_that.passwordDueAt,_that.state,_that.thisSession,_that.removedBy,_that.removedAt);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// As opposed to `map`, this offers destructuring.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case Subclass2(:final field2):
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult when<TResult extends Object?>(TResult Function( String id,  String name,  DevicePlatform? platform,  DeviceAlg alg,  int added,  int lastUsed,  int passwordAt,  int passwordDueAt,  GatewayDeviceState state,  bool thisSession,  String? removedBy,  int? removedAt)  $default,) {final _that = this;
switch (_that) {
case _GatewayDevice():
return $default(_that.id,_that.name,_that.platform,_that.alg,_that.added,_that.lastUsed,_that.passwordAt,_that.passwordDueAt,_that.state,_that.thisSession,_that.removedBy,_that.removedAt);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `when` that fallback to returning `null`
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>(TResult? Function( String id,  String name,  DevicePlatform? platform,  DeviceAlg alg,  int added,  int lastUsed,  int passwordAt,  int passwordDueAt,  GatewayDeviceState state,  bool thisSession,  String? removedBy,  int? removedAt)?  $default,) {final _that = this;
switch (_that) {
case _GatewayDevice() when $default != null:
return $default(_that.id,_that.name,_that.platform,_that.alg,_that.added,_that.lastUsed,_that.passwordAt,_that.passwordDueAt,_that.state,_that.thisSession,_that.removedBy,_that.removedAt);case _:
  return null;

}
}

}

/// @nodoc


class _GatewayDevice extends GatewayDevice {
  const _GatewayDevice({required this.id, required this.name, required this.platform, this.alg = DeviceAlg.es256, this.added = 0, this.lastUsed = 0, this.passwordAt = 0, this.passwordDueAt = 0, this.state = GatewayDeviceState.active, this.thisSession = false, this.removedBy, this.removedAt}): super._();
  

@override final  String id;
@override final  String name;
/// Null: a platform this client does not know ([DevicePlatform]).
@override final  DevicePlatform? platform;
@override@JsonKey() final  DeviceAlg alg;
/// Seconds since the Unix epoch.
@override@JsonKey() final  int added;
@override@JsonKey() final  int lastUsed;
@override@JsonKey() final  int passwordAt;
@override@JsonKey() final  int passwordDueAt;
@override@JsonKey() final  GatewayDeviceState state;
/// The device of this session.
@override@JsonKey() final  bool thisSession;
@override final  String? removedBy;
@override final  int? removedAt;

/// Create a copy of GatewayDevice
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$GatewayDeviceCopyWith<_GatewayDevice> get copyWith => __$GatewayDeviceCopyWithImpl<_GatewayDevice>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _GatewayDevice&&(identical(other.id, id) || other.id == id)&&(identical(other.name, name) || other.name == name)&&(identical(other.platform, platform) || other.platform == platform)&&(identical(other.alg, alg) || other.alg == alg)&&(identical(other.added, added) || other.added == added)&&(identical(other.lastUsed, lastUsed) || other.lastUsed == lastUsed)&&(identical(other.passwordAt, passwordAt) || other.passwordAt == passwordAt)&&(identical(other.passwordDueAt, passwordDueAt) || other.passwordDueAt == passwordDueAt)&&(identical(other.state, state) || other.state == state)&&(identical(other.thisSession, thisSession) || other.thisSession == thisSession)&&(identical(other.removedBy, removedBy) || other.removedBy == removedBy)&&(identical(other.removedAt, removedAt) || other.removedAt == removedAt));
}


@override
int get hashCode {
    return Object.hash(runtimeType,id,name,platform,alg,added,lastUsed,passwordAt,passwordDueAt,state,thisSession,removedBy,removedAt);
}

@override
String toString() {
    return 'GatewayDevice(id: $id, name: $name, platform: $platform, alg: $alg, added: $added, lastUsed: $lastUsed, passwordAt: $passwordAt, passwordDueAt: $passwordDueAt, state: $state, thisSession: $thisSession, removedBy: $removedBy, removedAt: $removedAt)';
}


}

/// @nodoc
abstract mixin class _$GatewayDeviceCopyWith<$Res> implements $GatewayDeviceCopyWith<$Res> {
  factory _$GatewayDeviceCopyWith(_GatewayDevice value, $Res Function(_GatewayDevice) _then) = __$GatewayDeviceCopyWithImpl;
@override @useResult
$Res call({
 String id, String name, DevicePlatform? platform, DeviceAlg alg, int added, int lastUsed, int passwordAt, int passwordDueAt, GatewayDeviceState state, bool thisSession, String? removedBy, int? removedAt
});




}
/// @nodoc
class __$GatewayDeviceCopyWithImpl<$Res>
    implements _$GatewayDeviceCopyWith<$Res> {
  __$GatewayDeviceCopyWithImpl(this._self, this._then);

  final _GatewayDevice _self;
  final $Res Function(_GatewayDevice) _then;

/// Create a copy of GatewayDevice
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? id = null,Object? name = null,Object? platform = freezed,Object? alg = null,Object? added = null,Object? lastUsed = null,Object? passwordAt = null,Object? passwordDueAt = null,Object? state = null,Object? thisSession = null,Object? removedBy = freezed,Object? removedAt = freezed,}) {
  return _then(_GatewayDevice(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as String,name: null == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String,platform: freezed == platform ? _self.platform : platform // ignore: cast_nullable_to_non_nullable
as DevicePlatform?,alg: null == alg ? _self.alg : alg // ignore: cast_nullable_to_non_nullable
as DeviceAlg,added: null == added ? _self.added : added // ignore: cast_nullable_to_non_nullable
as int,lastUsed: null == lastUsed ? _self.lastUsed : lastUsed // ignore: cast_nullable_to_non_nullable
as int,passwordAt: null == passwordAt ? _self.passwordAt : passwordAt // ignore: cast_nullable_to_non_nullable
as int,passwordDueAt: null == passwordDueAt ? _self.passwordDueAt : passwordDueAt // ignore: cast_nullable_to_non_nullable
as int,state: null == state ? _self.state : state // ignore: cast_nullable_to_non_nullable
as GatewayDeviceState,thisSession: null == thisSession ? _self.thisSession : thisSession // ignore: cast_nullable_to_non_nullable
as bool,removedBy: freezed == removedBy ? _self.removedBy : removedBy // ignore: cast_nullable_to_non_nullable
as String?,removedAt: freezed == removedAt ? _self.removedAt : removedAt // ignore: cast_nullable_to_non_nullable
as int?,
  ));
}


}

/// @nodoc
mixin _$GatewayUser {

 String get name; List<String> get roles; bool get disabled;/// Devices that can log in (ADR 0050).
 int get devices;/// Where the account comes from (ADR 0060): `local`, or the id of a
/// company sign-in method, with its label and kind while the gateway
/// still has the method.
 String get source; String? get sourceLabel; SourceKind? get sourceKind;
/// Create a copy of GatewayUser
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$GatewayUserCopyWith<GatewayUser> get copyWith => _$GatewayUserCopyWithImpl<GatewayUser>(this as GatewayUser, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as GatewayUser;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is GatewayUser&&(identical(other.name, _this.name) || other.name == _this.name)&&const DeepCollectionEquality().equals(other.roles, _this.roles)&&(identical(other.disabled, _this.disabled) || other.disabled == _this.disabled)&&(identical(other.devices, _this.devices) || other.devices == _this.devices)&&(identical(other.source, _this.source) || other.source == _this.source)&&(identical(other.sourceLabel, _this.sourceLabel) || other.sourceLabel == _this.sourceLabel)&&(identical(other.sourceKind, _this.sourceKind) || other.sourceKind == _this.sourceKind));
}


@override
int get hashCode {
  final _this = this as GatewayUser;
  return Object.hash(runtimeType,_this.name,const DeepCollectionEquality().hash(_this.roles),_this.disabled,_this.devices,_this.source,_this.sourceLabel,_this.sourceKind);
}

@override
String toString() {
  final _this = this as GatewayUser;
  return 'GatewayUser(name: ${_this.name}, roles: ${_this.roles}, disabled: ${_this.disabled}, devices: ${_this.devices}, source: ${_this.source}, sourceLabel: ${_this.sourceLabel}, sourceKind: ${_this.sourceKind})';
}


}

/// @nodoc
abstract mixin class $GatewayUserCopyWith<$Res>  {
  factory $GatewayUserCopyWith(GatewayUser value, $Res Function(GatewayUser) _then) = _$GatewayUserCopyWithImpl;
@useResult
$Res call({
 String name, List<String> roles, bool disabled, int devices, String source, String? sourceLabel, SourceKind? sourceKind
});




}
/// @nodoc
class _$GatewayUserCopyWithImpl<$Res>
    implements $GatewayUserCopyWith<$Res> {
  _$GatewayUserCopyWithImpl(this._self, this._then);

  final GatewayUser _self;
  final $Res Function(GatewayUser) _then;

/// Create a copy of GatewayUser
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? name = null,Object? roles = null,Object? disabled = null,Object? devices = null,Object? source = null,Object? sourceLabel = freezed,Object? sourceKind = freezed,}) {
  return _then(GatewayUser(
null == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String,null == roles ? _self.roles : roles // ignore: cast_nullable_to_non_nullable
as List<String>,disabled: null == disabled ? _self.disabled : disabled // ignore: cast_nullable_to_non_nullable
as bool,devices: null == devices ? _self.devices : devices // ignore: cast_nullable_to_non_nullable
as int,source: null == source ? _self.source : source // ignore: cast_nullable_to_non_nullable
as String,sourceLabel: freezed == sourceLabel ? _self.sourceLabel : sourceLabel // ignore: cast_nullable_to_non_nullable
as String?,sourceKind: freezed == sourceKind ? _self.sourceKind : sourceKind // ignore: cast_nullable_to_non_nullable
as SourceKind?,
  ));
}

}


/// Adds pattern-matching-related methods to [GatewayUser].
extension GatewayUserPatterns on GatewayUser {
/// A variant of `map` that fallback to returning `orElse`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeMap<TResult extends Object?>(TResult Function( _GatewayUser value)?  $default,{required TResult orElse(),}){
final _that = this;
switch (_that) {
case _GatewayUser() when $default != null:
return $default(_that);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// Callbacks receives the raw object, upcasted.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case final Subclass2 value:
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult map<TResult extends Object?>(TResult Function( _GatewayUser value)  $default,){
final _that = this;
switch (_that) {
case _GatewayUser():
return $default(_that);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `map` that fallback to returning `null`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>(TResult? Function( _GatewayUser value)?  $default,){
final _that = this;
switch (_that) {
case _GatewayUser() when $default != null:
return $default(_that);case _:
  return null;

}
}
/// A variant of `when` that fallback to an `orElse` callback.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>(TResult Function( String name,  List<String> roles,  bool disabled,  int devices,  String source,  String? sourceLabel,  SourceKind? sourceKind)?  $default,{required TResult orElse(),}) {final _that = this;
switch (_that) {
case _GatewayUser() when $default != null:
return $default(_that.name,_that.roles,_that.disabled,_that.devices,_that.source,_that.sourceLabel,_that.sourceKind);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// As opposed to `map`, this offers destructuring.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case Subclass2(:final field2):
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult when<TResult extends Object?>(TResult Function( String name,  List<String> roles,  bool disabled,  int devices,  String source,  String? sourceLabel,  SourceKind? sourceKind)  $default,) {final _that = this;
switch (_that) {
case _GatewayUser():
return $default(_that.name,_that.roles,_that.disabled,_that.devices,_that.source,_that.sourceLabel,_that.sourceKind);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `when` that fallback to returning `null`
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>(TResult? Function( String name,  List<String> roles,  bool disabled,  int devices,  String source,  String? sourceLabel,  SourceKind? sourceKind)?  $default,) {final _that = this;
switch (_that) {
case _GatewayUser() when $default != null:
return $default(_that.name,_that.roles,_that.disabled,_that.devices,_that.source,_that.sourceLabel,_that.sourceKind);case _:
  return null;

}
}

}

/// @nodoc


class _GatewayUser extends GatewayUser {
  const _GatewayUser(this.name,  List<String> roles, {this.disabled = false, this.devices = 0, this.source = GatewayUserDetail.localSource, this.sourceLabel, this.sourceKind}): _roles = roles,super._();
  

@override final  String name;
 final  List<String> _roles;
@override List<String> get roles {
  if (_roles is EqualUnmodifiableListView) return _roles;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_roles);
}

@override@JsonKey() final  bool disabled;
/// Devices that can log in (ADR 0050).
@override@JsonKey() final  int devices;
/// Where the account comes from (ADR 0060): `local`, or the id of a
/// company sign-in method, with its label and kind while the gateway
/// still has the method.
@override@JsonKey() final  String source;
@override final  String? sourceLabel;
@override final  SourceKind? sourceKind;

/// Create a copy of GatewayUser
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$GatewayUserCopyWith<_GatewayUser> get copyWith => __$GatewayUserCopyWithImpl<_GatewayUser>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _GatewayUser&&(identical(other.name, name) || other.name == name)&&const DeepCollectionEquality().equals(other.roles, _roles)&&(identical(other.disabled, disabled) || other.disabled == disabled)&&(identical(other.devices, devices) || other.devices == devices)&&(identical(other.source, source) || other.source == source)&&(identical(other.sourceLabel, sourceLabel) || other.sourceLabel == sourceLabel)&&(identical(other.sourceKind, sourceKind) || other.sourceKind == sourceKind));
}


@override
int get hashCode {
    return Object.hash(runtimeType,name,const DeepCollectionEquality().hash(_roles),disabled,devices,source,sourceLabel,sourceKind);
}

@override
String toString() {
    return 'GatewayUser(name: $name, roles: $roles, disabled: $disabled, devices: $devices, source: $source, sourceLabel: $sourceLabel, sourceKind: $sourceKind)';
}


}

/// @nodoc
abstract mixin class _$GatewayUserCopyWith<$Res> implements $GatewayUserCopyWith<$Res> {
  factory _$GatewayUserCopyWith(_GatewayUser value, $Res Function(_GatewayUser) _then) = __$GatewayUserCopyWithImpl;
@override @useResult
$Res call({
 String name, List<String> roles, bool disabled, int devices, String source, String? sourceLabel, SourceKind? sourceKind
});




}
/// @nodoc
class __$GatewayUserCopyWithImpl<$Res>
    implements _$GatewayUserCopyWith<$Res> {
  __$GatewayUserCopyWithImpl(this._self, this._then);

  final _GatewayUser _self;
  final $Res Function(_GatewayUser) _then;

/// Create a copy of GatewayUser
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? name = null,Object? roles = null,Object? disabled = null,Object? devices = null,Object? source = null,Object? sourceLabel = freezed,Object? sourceKind = freezed,}) {
  return _then(_GatewayUser(
null == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String,null == roles ? _self._roles : roles // ignore: cast_nullable_to_non_nullable
as List<String>,disabled: null == disabled ? _self.disabled : disabled // ignore: cast_nullable_to_non_nullable
as bool,devices: null == devices ? _self.devices : devices // ignore: cast_nullable_to_non_nullable
as int,source: null == source ? _self.source : source // ignore: cast_nullable_to_non_nullable
as String,sourceLabel: freezed == sourceLabel ? _self.sourceLabel : sourceLabel // ignore: cast_nullable_to_non_nullable
as String?,sourceKind: freezed == sourceKind ? _self.sourceKind : sourceKind // ignore: cast_nullable_to_non_nullable
as SourceKind?,
  ));
}


}

/// @nodoc
mixin _$SectionReach {

 Perm get any; Perm get all;
/// Create a copy of SectionReach
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$SectionReachCopyWith<SectionReach> get copyWith => _$SectionReachCopyWithImpl<SectionReach>(this as SectionReach, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as SectionReach;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is SectionReach&&(identical(other.any, _this.any) || other.any == _this.any)&&(identical(other.all, _this.all) || other.all == _this.all));
}


@override
int get hashCode {
  final _this = this as SectionReach;
  return Object.hash(runtimeType,_this.any,_this.all);
}

@override
String toString() {
  final _this = this as SectionReach;
  return 'SectionReach(any: ${_this.any}, all: ${_this.all})';
}


}

/// @nodoc
abstract mixin class $SectionReachCopyWith<$Res>  {
  factory $SectionReachCopyWith(SectionReach value, $Res Function(SectionReach) _then) = _$SectionReachCopyWithImpl;
@useResult
$Res call({
 Perm any, Perm all
});




}
/// @nodoc
class _$SectionReachCopyWithImpl<$Res>
    implements $SectionReachCopyWith<$Res> {
  _$SectionReachCopyWithImpl(this._self, this._then);

  final SectionReach _self;
  final $Res Function(SectionReach) _then;

/// Create a copy of SectionReach
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? any = null,Object? all = null,}) {
  return _then(SectionReach(
any: null == any ? _self.any : any // ignore: cast_nullable_to_non_nullable
as Perm,all: null == all ? _self.all : all // ignore: cast_nullable_to_non_nullable
as Perm,
  ));
}

}


/// Adds pattern-matching-related methods to [SectionReach].
extension SectionReachPatterns on SectionReach {
/// A variant of `map` that fallback to returning `orElse`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeMap<TResult extends Object?>(TResult Function( _SectionReach value)?  $default,{required TResult orElse(),}){
final _that = this;
switch (_that) {
case _SectionReach() when $default != null:
return $default(_that);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// Callbacks receives the raw object, upcasted.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case final Subclass2 value:
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult map<TResult extends Object?>(TResult Function( _SectionReach value)  $default,){
final _that = this;
switch (_that) {
case _SectionReach():
return $default(_that);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `map` that fallback to returning `null`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>(TResult? Function( _SectionReach value)?  $default,){
final _that = this;
switch (_that) {
case _SectionReach() when $default != null:
return $default(_that);case _:
  return null;

}
}
/// A variant of `when` that fallback to an `orElse` callback.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>(TResult Function( Perm any,  Perm all)?  $default,{required TResult orElse(),}) {final _that = this;
switch (_that) {
case _SectionReach() when $default != null:
return $default(_that.any,_that.all);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// As opposed to `map`, this offers destructuring.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case Subclass2(:final field2):
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult when<TResult extends Object?>(TResult Function( Perm any,  Perm all)  $default,) {final _that = this;
switch (_that) {
case _SectionReach():
return $default(_that.any,_that.all);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `when` that fallback to returning `null`
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>(TResult? Function( Perm any,  Perm all)?  $default,) {final _that = this;
switch (_that) {
case _SectionReach() when $default != null:
return $default(_that.any,_that.all);case _:
  return null;

}
}

}

/// @nodoc


class _SectionReach extends SectionReach {
  const _SectionReach({this.any = Perm.none, this.all = Perm.none}): super._();
  

@override@JsonKey() final  Perm any;
@override@JsonKey() final  Perm all;

/// Create a copy of SectionReach
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$SectionReachCopyWith<_SectionReach> get copyWith => __$SectionReachCopyWithImpl<_SectionReach>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _SectionReach&&(identical(other.any, any) || other.any == any)&&(identical(other.all, all) || other.all == all));
}


@override
int get hashCode {
    return Object.hash(runtimeType,any,all);
}

@override
String toString() {
    return 'SectionReach(any: $any, all: $all)';
}


}

/// @nodoc
abstract mixin class _$SectionReachCopyWith<$Res> implements $SectionReachCopyWith<$Res> {
  factory _$SectionReachCopyWith(_SectionReach value, $Res Function(_SectionReach) _then) = __$SectionReachCopyWithImpl;
@override @useResult
$Res call({
 Perm any, Perm all
});




}
/// @nodoc
class __$SectionReachCopyWithImpl<$Res>
    implements _$SectionReachCopyWith<$Res> {
  __$SectionReachCopyWithImpl(this._self, this._then);

  final _SectionReach _self;
  final $Res Function(_SectionReach) _then;

/// Create a copy of SectionReach
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? any = null,Object? all = null,}) {
  return _then(_SectionReach(
any: null == any ? _self.any : any // ignore: cast_nullable_to_non_nullable
as Perm,all: null == all ? _self.all : all // ignore: cast_nullable_to_non_nullable
as Perm,
  ));
}


}

/// @nodoc
mixin _$SessionReach {

 Map<SiteSection, SectionReach> get sections;
/// Create a copy of SessionReach
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$SessionReachCopyWith<SessionReach> get copyWith => _$SessionReachCopyWithImpl<SessionReach>(this as SessionReach, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as SessionReach;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is SessionReach&&const DeepCollectionEquality().equals(other.sections, _this.sections));
}


@override
int get hashCode {
  final _this = this as SessionReach;
  return Object.hash(runtimeType,const DeepCollectionEquality().hash(_this.sections));
}

@override
String toString() {
  final _this = this as SessionReach;
  return 'SessionReach(sections: ${_this.sections})';
}


}

/// @nodoc
abstract mixin class $SessionReachCopyWith<$Res>  {
  factory $SessionReachCopyWith(SessionReach value, $Res Function(SessionReach) _then) = _$SessionReachCopyWithImpl;
@useResult
$Res call({
 Map<SiteSection, SectionReach> sections
});




}
/// @nodoc
class _$SessionReachCopyWithImpl<$Res>
    implements $SessionReachCopyWith<$Res> {
  _$SessionReachCopyWithImpl(this._self, this._then);

  final SessionReach _self;
  final $Res Function(SessionReach) _then;

/// Create a copy of SessionReach
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? sections = null,}) {
  return _then(SessionReach(
sections: null == sections ? _self.sections : sections // ignore: cast_nullable_to_non_nullable
as Map<SiteSection, SectionReach>,
  ));
}

}


/// Adds pattern-matching-related methods to [SessionReach].
extension SessionReachPatterns on SessionReach {
/// A variant of `map` that fallback to returning `orElse`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeMap<TResult extends Object?>(TResult Function( _SessionReach value)?  $default,{required TResult orElse(),}){
final _that = this;
switch (_that) {
case _SessionReach() when $default != null:
return $default(_that);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// Callbacks receives the raw object, upcasted.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case final Subclass2 value:
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult map<TResult extends Object?>(TResult Function( _SessionReach value)  $default,){
final _that = this;
switch (_that) {
case _SessionReach():
return $default(_that);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `map` that fallback to returning `null`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>(TResult? Function( _SessionReach value)?  $default,){
final _that = this;
switch (_that) {
case _SessionReach() when $default != null:
return $default(_that);case _:
  return null;

}
}
/// A variant of `when` that fallback to an `orElse` callback.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>(TResult Function( Map<SiteSection, SectionReach> sections)?  $default,{required TResult orElse(),}) {final _that = this;
switch (_that) {
case _SessionReach() when $default != null:
return $default(_that.sections);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// As opposed to `map`, this offers destructuring.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case Subclass2(:final field2):
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult when<TResult extends Object?>(TResult Function( Map<SiteSection, SectionReach> sections)  $default,) {final _that = this;
switch (_that) {
case _SessionReach():
return $default(_that.sections);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `when` that fallback to returning `null`
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>(TResult? Function( Map<SiteSection, SectionReach> sections)?  $default,) {final _that = this;
switch (_that) {
case _SessionReach() when $default != null:
return $default(_that.sections);case _:
  return null;

}
}

}

/// @nodoc


class _SessionReach extends SessionReach {
  const _SessionReach({ Map<SiteSection, SectionReach> sections = const <SiteSection, SectionReach>{}}): _sections = sections,super._();
  

 final  Map<SiteSection, SectionReach> _sections;
@override@JsonKey() Map<SiteSection, SectionReach> get sections {
  if (_sections is EqualUnmodifiableMapView) return _sections;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableMapView(_sections);
}


/// Create a copy of SessionReach
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$SessionReachCopyWith<_SessionReach> get copyWith => __$SessionReachCopyWithImpl<_SessionReach>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _SessionReach&&const DeepCollectionEquality().equals(other.sections, _sections));
}


@override
int get hashCode {
    return Object.hash(runtimeType,const DeepCollectionEquality().hash(_sections));
}

@override
String toString() {
    return 'SessionReach(sections: $sections)';
}


}

/// @nodoc
abstract mixin class _$SessionReachCopyWith<$Res> implements $SessionReachCopyWith<$Res> {
  factory _$SessionReachCopyWith(_SessionReach value, $Res Function(_SessionReach) _then) = __$SessionReachCopyWithImpl;
@override @useResult
$Res call({
 Map<SiteSection, SectionReach> sections
});




}
/// @nodoc
class __$SessionReachCopyWithImpl<$Res>
    implements _$SessionReachCopyWith<$Res> {
  __$SessionReachCopyWithImpl(this._self, this._then);

  final _SessionReach _self;
  final $Res Function(_SessionReach) _then;

/// Create a copy of SessionReach
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? sections = null,}) {
  return _then(_SessionReach(
sections: null == sections ? _self._sections : sections // ignore: cast_nullable_to_non_nullable
as Map<SiteSection, SectionReach>,
  ));
}


}

/// @nodoc
mixin _$GatewayFeatures {

/// The WebSocket op `me` ([WyrmApi.me]).
 bool get meStream;/// `/api/viewers…`, the signed headers of a viewer server and
/// `return: "viewer:<id>"` (ADR 0078).
 bool get viewers;/// `POST /api/viewer-session`: a session cut to one project (ADR 0078).
 bool get viewerSession;
/// Create a copy of GatewayFeatures
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$GatewayFeaturesCopyWith<GatewayFeatures> get copyWith => _$GatewayFeaturesCopyWithImpl<GatewayFeatures>(this as GatewayFeatures, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as GatewayFeatures;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is GatewayFeatures&&(identical(other.meStream, _this.meStream) || other.meStream == _this.meStream)&&(identical(other.viewers, _this.viewers) || other.viewers == _this.viewers)&&(identical(other.viewerSession, _this.viewerSession) || other.viewerSession == _this.viewerSession));
}


@override
int get hashCode {
  final _this = this as GatewayFeatures;
  return Object.hash(runtimeType,_this.meStream,_this.viewers,_this.viewerSession);
}

@override
String toString() {
  final _this = this as GatewayFeatures;
  return 'GatewayFeatures(meStream: ${_this.meStream}, viewers: ${_this.viewers}, viewerSession: ${_this.viewerSession})';
}


}

/// @nodoc
abstract mixin class $GatewayFeaturesCopyWith<$Res>  {
  factory $GatewayFeaturesCopyWith(GatewayFeatures value, $Res Function(GatewayFeatures) _then) = _$GatewayFeaturesCopyWithImpl;
@useResult
$Res call({
 bool meStream, bool viewers, bool viewerSession
});




}
/// @nodoc
class _$GatewayFeaturesCopyWithImpl<$Res>
    implements $GatewayFeaturesCopyWith<$Res> {
  _$GatewayFeaturesCopyWithImpl(this._self, this._then);

  final GatewayFeatures _self;
  final $Res Function(GatewayFeatures) _then;

/// Create a copy of GatewayFeatures
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? meStream = null,Object? viewers = null,Object? viewerSession = null,}) {
  return _then(GatewayFeatures(
meStream: null == meStream ? _self.meStream : meStream // ignore: cast_nullable_to_non_nullable
as bool,viewers: null == viewers ? _self.viewers : viewers // ignore: cast_nullable_to_non_nullable
as bool,viewerSession: null == viewerSession ? _self.viewerSession : viewerSession // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}

}


/// Adds pattern-matching-related methods to [GatewayFeatures].
extension GatewayFeaturesPatterns on GatewayFeatures {
/// A variant of `map` that fallback to returning `orElse`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeMap<TResult extends Object?>(TResult Function( _GatewayFeatures value)?  $default,{required TResult orElse(),}){
final _that = this;
switch (_that) {
case _GatewayFeatures() when $default != null:
return $default(_that);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// Callbacks receives the raw object, upcasted.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case final Subclass2 value:
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult map<TResult extends Object?>(TResult Function( _GatewayFeatures value)  $default,){
final _that = this;
switch (_that) {
case _GatewayFeatures():
return $default(_that);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `map` that fallback to returning `null`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>(TResult? Function( _GatewayFeatures value)?  $default,){
final _that = this;
switch (_that) {
case _GatewayFeatures() when $default != null:
return $default(_that);case _:
  return null;

}
}
/// A variant of `when` that fallback to an `orElse` callback.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>(TResult Function( bool meStream,  bool viewers,  bool viewerSession)?  $default,{required TResult orElse(),}) {final _that = this;
switch (_that) {
case _GatewayFeatures() when $default != null:
return $default(_that.meStream,_that.viewers,_that.viewerSession);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// As opposed to `map`, this offers destructuring.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case Subclass2(:final field2):
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult when<TResult extends Object?>(TResult Function( bool meStream,  bool viewers,  bool viewerSession)  $default,) {final _that = this;
switch (_that) {
case _GatewayFeatures():
return $default(_that.meStream,_that.viewers,_that.viewerSession);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `when` that fallback to returning `null`
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>(TResult? Function( bool meStream,  bool viewers,  bool viewerSession)?  $default,) {final _that = this;
switch (_that) {
case _GatewayFeatures() when $default != null:
return $default(_that.meStream,_that.viewers,_that.viewerSession);case _:
  return null;

}
}

}

/// @nodoc


class _GatewayFeatures extends GatewayFeatures {
  const _GatewayFeatures({this.meStream = false, this.viewers = false, this.viewerSession = false}): super._();
  

/// The WebSocket op `me` ([WyrmApi.me]).
@override@JsonKey() final  bool meStream;
/// `/api/viewers…`, the signed headers of a viewer server and
/// `return: "viewer:<id>"` (ADR 0078).
@override@JsonKey() final  bool viewers;
/// `POST /api/viewer-session`: a session cut to one project (ADR 0078).
@override@JsonKey() final  bool viewerSession;

/// Create a copy of GatewayFeatures
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$GatewayFeaturesCopyWith<_GatewayFeatures> get copyWith => __$GatewayFeaturesCopyWithImpl<_GatewayFeatures>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _GatewayFeatures&&(identical(other.meStream, meStream) || other.meStream == meStream)&&(identical(other.viewers, viewers) || other.viewers == viewers)&&(identical(other.viewerSession, viewerSession) || other.viewerSession == viewerSession));
}


@override
int get hashCode {
    return Object.hash(runtimeType,meStream,viewers,viewerSession);
}

@override
String toString() {
    return 'GatewayFeatures(meStream: $meStream, viewers: $viewers, viewerSession: $viewerSession)';
}


}

/// @nodoc
abstract mixin class _$GatewayFeaturesCopyWith<$Res> implements $GatewayFeaturesCopyWith<$Res> {
  factory _$GatewayFeaturesCopyWith(_GatewayFeatures value, $Res Function(_GatewayFeatures) _then) = __$GatewayFeaturesCopyWithImpl;
@override @useResult
$Res call({
 bool meStream, bool viewers, bool viewerSession
});




}
/// @nodoc
class __$GatewayFeaturesCopyWithImpl<$Res>
    implements _$GatewayFeaturesCopyWith<$Res> {
  __$GatewayFeaturesCopyWithImpl(this._self, this._then);

  final _GatewayFeatures _self;
  final $Res Function(_GatewayFeatures) _then;

/// Create a copy of GatewayFeatures
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? meStream = null,Object? viewers = null,Object? viewerSession = null,}) {
  return _then(_GatewayFeatures(
meStream: null == meStream ? _self.meStream : meStream // ignore: cast_nullable_to_non_nullable
as bool,viewers: null == viewers ? _self.viewers : viewers // ignore: cast_nullable_to_non_nullable
as bool,viewerSession: null == viewerSession ? _self.viewerSession : viewerSession // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}


}

/// @nodoc
mixin _$GatewayIdentity {

/// `user:<name>` (or `user:<name>@<site>` below an upstream).
 String get sub; List<String> get roles; List<Grant> get grants;/// The highest level any grant gives.
 Perm get max;/// Session expiry, seconds since the Unix epoch.
 int get exp;/// The site this gateway serves.
 String get site;/// The sign-in method of a company account, by id and as it is named;
/// null for a local account.
 String? get source; String? get sourceLabel;/// The kind of that method as the wire names it (`oidc`, `ldap`); null
/// for a local account or a method removed since.
 String? get sourceKind;/// The groups the company sent at the last sign-in or re-check.
 List<String> get groups;/// The roles those groups gave.
 List<String> get groupRoles;/// The roles an admin gave by hand, with their ends.
 List<HandRole> get byHand;/// What the grants reach per section; null from a gateway older than
/// ADR 0062.
 SessionReach? get reach;/// The user management endpoints answer this user (`config` on all of
/// `sys`); null from a gateway older than ADR 0062.
 bool? get admin;/// The person's own identity attributes (ADR 0061): in the gateway's
/// memory only, never a right. Empty for a local account.
 Map<String, IdentityAttr> get attrs;/// When they were read, seconds since the Unix epoch.
 int? get attrsAt; AttrState get attrsState;/// The project this session is cut to (ADR 0078); null for every other
/// session.
 ViewerScope? get viewer;/// `https://<name>` of this gateway behind Cloudflare Tunnel (ADR 0080):
/// the same gateway at a second address. Told to a person's session
/// only; null without a tunnel and from an older gateway.
 String? get tunnel;/// The code of the CA of this gateway's certificate, told with [tunnel]:
/// through the tunnel no client sees that certificate. Null from a
/// gateway without TLS and from an older one.
 String? get caFp;
/// Create a copy of GatewayIdentity
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$GatewayIdentityCopyWith<GatewayIdentity> get copyWith => _$GatewayIdentityCopyWithImpl<GatewayIdentity>(this as GatewayIdentity, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as GatewayIdentity;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is GatewayIdentity&&(identical(other.sub, _this.sub) || other.sub == _this.sub)&&const DeepCollectionEquality().equals(other.roles, _this.roles)&&const DeepCollectionEquality().equals(other.grants, _this.grants)&&(identical(other.max, _this.max) || other.max == _this.max)&&(identical(other.exp, _this.exp) || other.exp == _this.exp)&&(identical(other.site, _this.site) || other.site == _this.site)&&(identical(other.source, _this.source) || other.source == _this.source)&&(identical(other.sourceLabel, _this.sourceLabel) || other.sourceLabel == _this.sourceLabel)&&(identical(other.sourceKind, _this.sourceKind) || other.sourceKind == _this.sourceKind)&&const DeepCollectionEquality().equals(other.groups, _this.groups)&&const DeepCollectionEquality().equals(other.groupRoles, _this.groupRoles)&&const DeepCollectionEquality().equals(other.byHand, _this.byHand)&&(identical(other.reach, _this.reach) || other.reach == _this.reach)&&(identical(other.admin, _this.admin) || other.admin == _this.admin)&&const DeepCollectionEquality().equals(other.attrs, _this.attrs)&&(identical(other.attrsAt, _this.attrsAt) || other.attrsAt == _this.attrsAt)&&(identical(other.attrsState, _this.attrsState) || other.attrsState == _this.attrsState)&&(identical(other.viewer, _this.viewer) || other.viewer == _this.viewer)&&(identical(other.tunnel, _this.tunnel) || other.tunnel == _this.tunnel)&&(identical(other.caFp, _this.caFp) || other.caFp == _this.caFp));
}


@override
int get hashCode {
  final _this = this as GatewayIdentity;
  return Object.hashAll([runtimeType,_this.sub,const DeepCollectionEquality().hash(_this.roles),const DeepCollectionEquality().hash(_this.grants),_this.max,_this.exp,_this.site,_this.source,_this.sourceLabel,_this.sourceKind,const DeepCollectionEquality().hash(_this.groups),const DeepCollectionEquality().hash(_this.groupRoles),const DeepCollectionEquality().hash(_this.byHand),_this.reach,_this.admin,const DeepCollectionEquality().hash(_this.attrs),_this.attrsAt,_this.attrsState,_this.viewer,_this.tunnel,_this.caFp]);
}

@override
String toString() {
  final _this = this as GatewayIdentity;
  return 'GatewayIdentity(sub: ${_this.sub}, roles: ${_this.roles}, grants: ${_this.grants}, max: ${_this.max}, exp: ${_this.exp}, site: ${_this.site}, source: ${_this.source}, sourceLabel: ${_this.sourceLabel}, sourceKind: ${_this.sourceKind}, groups: ${_this.groups}, groupRoles: ${_this.groupRoles}, byHand: ${_this.byHand}, reach: ${_this.reach}, admin: ${_this.admin}, attrs: ${_this.attrs}, attrsAt: ${_this.attrsAt}, attrsState: ${_this.attrsState}, viewer: ${_this.viewer}, tunnel: ${_this.tunnel}, caFp: ${_this.caFp})';
}


}

/// @nodoc
abstract mixin class $GatewayIdentityCopyWith<$Res>  {
  factory $GatewayIdentityCopyWith(GatewayIdentity value, $Res Function(GatewayIdentity) _then) = _$GatewayIdentityCopyWithImpl;
@useResult
$Res call({
 String sub, List<String> roles, List<Grant> grants, Perm max, int exp, String site, String? source, String? sourceLabel, String? sourceKind, List<String> groups, List<String> groupRoles, List<HandRole> byHand, SessionReach? reach, bool? admin, Map<String, IdentityAttr> attrs, int? attrsAt, AttrState attrsState, ViewerScope? viewer, String? tunnel, String? caFp
});


$SessionReachCopyWith<$Res>? get reach;$ViewerScopeCopyWith<$Res>? get viewer;

}
/// @nodoc
class _$GatewayIdentityCopyWithImpl<$Res>
    implements $GatewayIdentityCopyWith<$Res> {
  _$GatewayIdentityCopyWithImpl(this._self, this._then);

  final GatewayIdentity _self;
  final $Res Function(GatewayIdentity) _then;

/// Create a copy of GatewayIdentity
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? sub = null,Object? roles = null,Object? grants = null,Object? max = null,Object? exp = null,Object? site = null,Object? source = freezed,Object? sourceLabel = freezed,Object? sourceKind = freezed,Object? groups = null,Object? groupRoles = null,Object? byHand = null,Object? reach = freezed,Object? admin = freezed,Object? attrs = null,Object? attrsAt = freezed,Object? attrsState = null,Object? viewer = freezed,Object? tunnel = freezed,Object? caFp = freezed,}) {
  return _then(GatewayIdentity(
sub: null == sub ? _self.sub : sub // ignore: cast_nullable_to_non_nullable
as String,roles: null == roles ? _self.roles : roles // ignore: cast_nullable_to_non_nullable
as List<String>,grants: null == grants ? _self.grants : grants // ignore: cast_nullable_to_non_nullable
as List<Grant>,max: null == max ? _self.max : max // ignore: cast_nullable_to_non_nullable
as Perm,exp: null == exp ? _self.exp : exp // ignore: cast_nullable_to_non_nullable
as int,site: null == site ? _self.site : site // ignore: cast_nullable_to_non_nullable
as String,source: freezed == source ? _self.source : source // ignore: cast_nullable_to_non_nullable
as String?,sourceLabel: freezed == sourceLabel ? _self.sourceLabel : sourceLabel // ignore: cast_nullable_to_non_nullable
as String?,sourceKind: freezed == sourceKind ? _self.sourceKind : sourceKind // ignore: cast_nullable_to_non_nullable
as String?,groups: null == groups ? _self.groups : groups // ignore: cast_nullable_to_non_nullable
as List<String>,groupRoles: null == groupRoles ? _self.groupRoles : groupRoles // ignore: cast_nullable_to_non_nullable
as List<String>,byHand: null == byHand ? _self.byHand : byHand // ignore: cast_nullable_to_non_nullable
as List<HandRole>,reach: freezed == reach ? _self.reach : reach // ignore: cast_nullable_to_non_nullable
as SessionReach?,admin: freezed == admin ? _self.admin : admin // ignore: cast_nullable_to_non_nullable
as bool?,attrs: null == attrs ? _self.attrs : attrs // ignore: cast_nullable_to_non_nullable
as Map<String, IdentityAttr>,attrsAt: freezed == attrsAt ? _self.attrsAt : attrsAt // ignore: cast_nullable_to_non_nullable
as int?,attrsState: null == attrsState ? _self.attrsState : attrsState // ignore: cast_nullable_to_non_nullable
as AttrState,viewer: freezed == viewer ? _self.viewer : viewer // ignore: cast_nullable_to_non_nullable
as ViewerScope?,tunnel: freezed == tunnel ? _self.tunnel : tunnel // ignore: cast_nullable_to_non_nullable
as String?,caFp: freezed == caFp ? _self.caFp : caFp // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}
/// Create a copy of GatewayIdentity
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
}/// Create a copy of GatewayIdentity
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$ViewerScopeCopyWith<$Res>? get viewer {
    if (_self.viewer == null) {
    return null;
  }

  return $ViewerScopeCopyWith<$Res>(_self.viewer!, (value) {
    return _then(_self.copyWith(viewer: value));
  });
}
}


/// Adds pattern-matching-related methods to [GatewayIdentity].
extension GatewayIdentityPatterns on GatewayIdentity {
/// A variant of `map` that fallback to returning `orElse`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeMap<TResult extends Object?>(TResult Function( _GatewayIdentity value)?  $default,{required TResult orElse(),}){
final _that = this;
switch (_that) {
case _GatewayIdentity() when $default != null:
return $default(_that);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// Callbacks receives the raw object, upcasted.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case final Subclass2 value:
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult map<TResult extends Object?>(TResult Function( _GatewayIdentity value)  $default,){
final _that = this;
switch (_that) {
case _GatewayIdentity():
return $default(_that);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `map` that fallback to returning `null`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>(TResult? Function( _GatewayIdentity value)?  $default,){
final _that = this;
switch (_that) {
case _GatewayIdentity() when $default != null:
return $default(_that);case _:
  return null;

}
}
/// A variant of `when` that fallback to an `orElse` callback.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>(TResult Function( String sub,  List<String> roles,  List<Grant> grants,  Perm max,  int exp,  String site,  String? source,  String? sourceLabel,  String? sourceKind,  List<String> groups,  List<String> groupRoles,  List<HandRole> byHand,  SessionReach? reach,  bool? admin,  Map<String, IdentityAttr> attrs,  int? attrsAt,  AttrState attrsState,  ViewerScope? viewer,  String? tunnel,  String? caFp)?  $default,{required TResult orElse(),}) {final _that = this;
switch (_that) {
case _GatewayIdentity() when $default != null:
return $default(_that.sub,_that.roles,_that.grants,_that.max,_that.exp,_that.site,_that.source,_that.sourceLabel,_that.sourceKind,_that.groups,_that.groupRoles,_that.byHand,_that.reach,_that.admin,_that.attrs,_that.attrsAt,_that.attrsState,_that.viewer,_that.tunnel,_that.caFp);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// As opposed to `map`, this offers destructuring.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case Subclass2(:final field2):
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult when<TResult extends Object?>(TResult Function( String sub,  List<String> roles,  List<Grant> grants,  Perm max,  int exp,  String site,  String? source,  String? sourceLabel,  String? sourceKind,  List<String> groups,  List<String> groupRoles,  List<HandRole> byHand,  SessionReach? reach,  bool? admin,  Map<String, IdentityAttr> attrs,  int? attrsAt,  AttrState attrsState,  ViewerScope? viewer,  String? tunnel,  String? caFp)  $default,) {final _that = this;
switch (_that) {
case _GatewayIdentity():
return $default(_that.sub,_that.roles,_that.grants,_that.max,_that.exp,_that.site,_that.source,_that.sourceLabel,_that.sourceKind,_that.groups,_that.groupRoles,_that.byHand,_that.reach,_that.admin,_that.attrs,_that.attrsAt,_that.attrsState,_that.viewer,_that.tunnel,_that.caFp);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `when` that fallback to returning `null`
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>(TResult? Function( String sub,  List<String> roles,  List<Grant> grants,  Perm max,  int exp,  String site,  String? source,  String? sourceLabel,  String? sourceKind,  List<String> groups,  List<String> groupRoles,  List<HandRole> byHand,  SessionReach? reach,  bool? admin,  Map<String, IdentityAttr> attrs,  int? attrsAt,  AttrState attrsState,  ViewerScope? viewer,  String? tunnel,  String? caFp)?  $default,) {final _that = this;
switch (_that) {
case _GatewayIdentity() when $default != null:
return $default(_that.sub,_that.roles,_that.grants,_that.max,_that.exp,_that.site,_that.source,_that.sourceLabel,_that.sourceKind,_that.groups,_that.groupRoles,_that.byHand,_that.reach,_that.admin,_that.attrs,_that.attrsAt,_that.attrsState,_that.viewer,_that.tunnel,_that.caFp);case _:
  return null;

}
}

}

/// @nodoc


class _GatewayIdentity extends GatewayIdentity {
  const _GatewayIdentity({required this.sub, required  List<String> roles, required  List<Grant> grants, required this.max, required this.exp, required this.site, this.source, this.sourceLabel, this.sourceKind,  List<String> groups = const <String>[],  List<String> groupRoles = const <String>[],  List<HandRole> byHand = const <HandRole>[], this.reach, this.admin,  Map<String, IdentityAttr> attrs = const <String, IdentityAttr>{}, this.attrsAt, this.attrsState = AttrState.none, this.viewer, this.tunnel, this.caFp}): _roles = roles,_grants = grants,_groups = groups,_groupRoles = groupRoles,_byHand = byHand,_attrs = attrs,super._();
  

/// `user:<name>` (or `user:<name>@<site>` below an upstream).
@override final  String sub;
 final  List<String> _roles;
@override List<String> get roles {
  if (_roles is EqualUnmodifiableListView) return _roles;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_roles);
}

 final  List<Grant> _grants;
@override List<Grant> get grants {
  if (_grants is EqualUnmodifiableListView) return _grants;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_grants);
}

/// The highest level any grant gives.
@override final  Perm max;
/// Session expiry, seconds since the Unix epoch.
@override final  int exp;
/// The site this gateway serves.
@override final  String site;
/// The sign-in method of a company account, by id and as it is named;
/// null for a local account.
@override final  String? source;
@override final  String? sourceLabel;
/// The kind of that method as the wire names it (`oidc`, `ldap`); null
/// for a local account or a method removed since.
@override final  String? sourceKind;
/// The groups the company sent at the last sign-in or re-check.
 final  List<String> _groups;
/// The groups the company sent at the last sign-in or re-check.
@override@JsonKey() List<String> get groups {
  if (_groups is EqualUnmodifiableListView) return _groups;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_groups);
}

/// The roles those groups gave.
 final  List<String> _groupRoles;
/// The roles those groups gave.
@override@JsonKey() List<String> get groupRoles {
  if (_groupRoles is EqualUnmodifiableListView) return _groupRoles;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_groupRoles);
}

/// The roles an admin gave by hand, with their ends.
 final  List<HandRole> _byHand;
/// The roles an admin gave by hand, with their ends.
@override@JsonKey() List<HandRole> get byHand {
  if (_byHand is EqualUnmodifiableListView) return _byHand;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_byHand);
}

/// What the grants reach per section; null from a gateway older than
/// ADR 0062.
@override final  SessionReach? reach;
/// The user management endpoints answer this user (`config` on all of
/// `sys`); null from a gateway older than ADR 0062.
@override final  bool? admin;
/// The person's own identity attributes (ADR 0061): in the gateway's
/// memory only, never a right. Empty for a local account.
 final  Map<String, IdentityAttr> _attrs;
/// The person's own identity attributes (ADR 0061): in the gateway's
/// memory only, never a right. Empty for a local account.
@override@JsonKey() Map<String, IdentityAttr> get attrs {
  if (_attrs is EqualUnmodifiableMapView) return _attrs;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableMapView(_attrs);
}

/// When they were read, seconds since the Unix epoch.
@override final  int? attrsAt;
@override@JsonKey() final  AttrState attrsState;
/// The project this session is cut to (ADR 0078); null for every other
/// session.
@override final  ViewerScope? viewer;
/// `https://<name>` of this gateway behind Cloudflare Tunnel (ADR 0080):
/// the same gateway at a second address. Told to a person's session
/// only; null without a tunnel and from an older gateway.
@override final  String? tunnel;
/// The code of the CA of this gateway's certificate, told with [tunnel]:
/// through the tunnel no client sees that certificate. Null from a
/// gateway without TLS and from an older one.
@override final  String? caFp;

/// Create a copy of GatewayIdentity
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$GatewayIdentityCopyWith<_GatewayIdentity> get copyWith => __$GatewayIdentityCopyWithImpl<_GatewayIdentity>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _GatewayIdentity&&(identical(other.sub, sub) || other.sub == sub)&&const DeepCollectionEquality().equals(other.roles, _roles)&&const DeepCollectionEquality().equals(other.grants, _grants)&&(identical(other.max, max) || other.max == max)&&(identical(other.exp, exp) || other.exp == exp)&&(identical(other.site, site) || other.site == site)&&(identical(other.source, source) || other.source == source)&&(identical(other.sourceLabel, sourceLabel) || other.sourceLabel == sourceLabel)&&(identical(other.sourceKind, sourceKind) || other.sourceKind == sourceKind)&&const DeepCollectionEquality().equals(other.groups, _groups)&&const DeepCollectionEquality().equals(other.groupRoles, _groupRoles)&&const DeepCollectionEquality().equals(other.byHand, _byHand)&&(identical(other.reach, reach) || other.reach == reach)&&(identical(other.admin, admin) || other.admin == admin)&&const DeepCollectionEquality().equals(other.attrs, _attrs)&&(identical(other.attrsAt, attrsAt) || other.attrsAt == attrsAt)&&(identical(other.attrsState, attrsState) || other.attrsState == attrsState)&&(identical(other.viewer, viewer) || other.viewer == viewer)&&(identical(other.tunnel, tunnel) || other.tunnel == tunnel)&&(identical(other.caFp, caFp) || other.caFp == caFp));
}


@override
int get hashCode {
    return Object.hashAll([runtimeType,sub,const DeepCollectionEquality().hash(_roles),const DeepCollectionEquality().hash(_grants),max,exp,site,source,sourceLabel,sourceKind,const DeepCollectionEquality().hash(_groups),const DeepCollectionEquality().hash(_groupRoles),const DeepCollectionEquality().hash(_byHand),reach,admin,const DeepCollectionEquality().hash(_attrs),attrsAt,attrsState,viewer,tunnel,caFp]);
}

@override
String toString() {
    return 'GatewayIdentity(sub: $sub, roles: $roles, grants: $grants, max: $max, exp: $exp, site: $site, source: $source, sourceLabel: $sourceLabel, sourceKind: $sourceKind, groups: $groups, groupRoles: $groupRoles, byHand: $byHand, reach: $reach, admin: $admin, attrs: $attrs, attrsAt: $attrsAt, attrsState: $attrsState, viewer: $viewer, tunnel: $tunnel, caFp: $caFp)';
}


}

/// @nodoc
abstract mixin class _$GatewayIdentityCopyWith<$Res> implements $GatewayIdentityCopyWith<$Res> {
  factory _$GatewayIdentityCopyWith(_GatewayIdentity value, $Res Function(_GatewayIdentity) _then) = __$GatewayIdentityCopyWithImpl;
@override @useResult
$Res call({
 String sub, List<String> roles, List<Grant> grants, Perm max, int exp, String site, String? source, String? sourceLabel, String? sourceKind, List<String> groups, List<String> groupRoles, List<HandRole> byHand, SessionReach? reach, bool? admin, Map<String, IdentityAttr> attrs, int? attrsAt, AttrState attrsState, ViewerScope? viewer, String? tunnel, String? caFp
});


@override $SessionReachCopyWith<$Res>? get reach;@override $ViewerScopeCopyWith<$Res>? get viewer;

}
/// @nodoc
class __$GatewayIdentityCopyWithImpl<$Res>
    implements _$GatewayIdentityCopyWith<$Res> {
  __$GatewayIdentityCopyWithImpl(this._self, this._then);

  final _GatewayIdentity _self;
  final $Res Function(_GatewayIdentity) _then;

/// Create a copy of GatewayIdentity
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? sub = null,Object? roles = null,Object? grants = null,Object? max = null,Object? exp = null,Object? site = null,Object? source = freezed,Object? sourceLabel = freezed,Object? sourceKind = freezed,Object? groups = null,Object? groupRoles = null,Object? byHand = null,Object? reach = freezed,Object? admin = freezed,Object? attrs = null,Object? attrsAt = freezed,Object? attrsState = null,Object? viewer = freezed,Object? tunnel = freezed,Object? caFp = freezed,}) {
  return _then(_GatewayIdentity(
sub: null == sub ? _self.sub : sub // ignore: cast_nullable_to_non_nullable
as String,roles: null == roles ? _self._roles : roles // ignore: cast_nullable_to_non_nullable
as List<String>,grants: null == grants ? _self._grants : grants // ignore: cast_nullable_to_non_nullable
as List<Grant>,max: null == max ? _self.max : max // ignore: cast_nullable_to_non_nullable
as Perm,exp: null == exp ? _self.exp : exp // ignore: cast_nullable_to_non_nullable
as int,site: null == site ? _self.site : site // ignore: cast_nullable_to_non_nullable
as String,source: freezed == source ? _self.source : source // ignore: cast_nullable_to_non_nullable
as String?,sourceLabel: freezed == sourceLabel ? _self.sourceLabel : sourceLabel // ignore: cast_nullable_to_non_nullable
as String?,sourceKind: freezed == sourceKind ? _self.sourceKind : sourceKind // ignore: cast_nullable_to_non_nullable
as String?,groups: null == groups ? _self._groups : groups // ignore: cast_nullable_to_non_nullable
as List<String>,groupRoles: null == groupRoles ? _self._groupRoles : groupRoles // ignore: cast_nullable_to_non_nullable
as List<String>,byHand: null == byHand ? _self._byHand : byHand // ignore: cast_nullable_to_non_nullable
as List<HandRole>,reach: freezed == reach ? _self.reach : reach // ignore: cast_nullable_to_non_nullable
as SessionReach?,admin: freezed == admin ? _self.admin : admin // ignore: cast_nullable_to_non_nullable
as bool?,attrs: null == attrs ? _self._attrs : attrs // ignore: cast_nullable_to_non_nullable
as Map<String, IdentityAttr>,attrsAt: freezed == attrsAt ? _self.attrsAt : attrsAt // ignore: cast_nullable_to_non_nullable
as int?,attrsState: null == attrsState ? _self.attrsState : attrsState // ignore: cast_nullable_to_non_nullable
as AttrState,viewer: freezed == viewer ? _self.viewer : viewer // ignore: cast_nullable_to_non_nullable
as ViewerScope?,tunnel: freezed == tunnel ? _self.tunnel : tunnel // ignore: cast_nullable_to_non_nullable
as String?,caFp: freezed == caFp ? _self.caFp : caFp // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}

/// Create a copy of GatewayIdentity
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
}/// Create a copy of GatewayIdentity
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$ViewerScopeCopyWith<$Res>? get viewer {
    if (_self.viewer == null) {
    return null;
  }

  return $ViewerScopeCopyWith<$Res>(_self.viewer!, (value) {
    return _then(_self.copyWith(viewer: value));
  });
}
}

/// @nodoc
mixin _$GatewaySession {

 String get session;/// Seconds since the Unix epoch; 0 when the gateway did not say.
 int get exp;/// `code: "no_role"` (ADR 0060 §3.3): a company account signed in with
/// no role. The session reaches `/api/me`, the access request and the
/// sign-out, nothing else.
 bool get noRole;/// The groups the IdP or the directory sent, with [noRole].
 List<String> get groups;
/// Create a copy of GatewaySession
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$GatewaySessionCopyWith<GatewaySession> get copyWith => _$GatewaySessionCopyWithImpl<GatewaySession>(this as GatewaySession, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as GatewaySession;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is GatewaySession&&(identical(other.session, _this.session) || other.session == _this.session)&&(identical(other.exp, _this.exp) || other.exp == _this.exp)&&(identical(other.noRole, _this.noRole) || other.noRole == _this.noRole)&&const DeepCollectionEquality().equals(other.groups, _this.groups));
}


@override
int get hashCode {
  final _this = this as GatewaySession;
  return Object.hash(runtimeType,_this.session,_this.exp,_this.noRole,const DeepCollectionEquality().hash(_this.groups));
}



}

/// @nodoc
abstract mixin class $GatewaySessionCopyWith<$Res>  {
  factory $GatewaySessionCopyWith(GatewaySession value, $Res Function(GatewaySession) _then) = _$GatewaySessionCopyWithImpl;
@useResult
$Res call({
 String session, int exp, bool noRole, List<String> groups
});




}
/// @nodoc
class _$GatewaySessionCopyWithImpl<$Res>
    implements $GatewaySessionCopyWith<$Res> {
  _$GatewaySessionCopyWithImpl(this._self, this._then);

  final GatewaySession _self;
  final $Res Function(GatewaySession) _then;

/// Create a copy of GatewaySession
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? session = null,Object? exp = null,Object? noRole = null,Object? groups = null,}) {
  return _then(GatewaySession(
session: null == session ? _self.session : session // ignore: cast_nullable_to_non_nullable
as String,exp: null == exp ? _self.exp : exp // ignore: cast_nullable_to_non_nullable
as int,noRole: null == noRole ? _self.noRole : noRole // ignore: cast_nullable_to_non_nullable
as bool,groups: null == groups ? _self.groups : groups // ignore: cast_nullable_to_non_nullable
as List<String>,
  ));
}

}


/// Adds pattern-matching-related methods to [GatewaySession].
extension GatewaySessionPatterns on GatewaySession {
/// A variant of `map` that fallback to returning `orElse`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeMap<TResult extends Object?>(TResult Function( _GatewaySession value)?  $default,{required TResult orElse(),}){
final _that = this;
switch (_that) {
case _GatewaySession() when $default != null:
return $default(_that);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// Callbacks receives the raw object, upcasted.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case final Subclass2 value:
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult map<TResult extends Object?>(TResult Function( _GatewaySession value)  $default,){
final _that = this;
switch (_that) {
case _GatewaySession():
return $default(_that);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `map` that fallback to returning `null`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>(TResult? Function( _GatewaySession value)?  $default,){
final _that = this;
switch (_that) {
case _GatewaySession() when $default != null:
return $default(_that);case _:
  return null;

}
}
/// A variant of `when` that fallback to an `orElse` callback.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>(TResult Function( String session,  int exp,  bool noRole,  List<String> groups)?  $default,{required TResult orElse(),}) {final _that = this;
switch (_that) {
case _GatewaySession() when $default != null:
return $default(_that.session,_that.exp,_that.noRole,_that.groups);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// As opposed to `map`, this offers destructuring.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case Subclass2(:final field2):
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult when<TResult extends Object?>(TResult Function( String session,  int exp,  bool noRole,  List<String> groups)  $default,) {final _that = this;
switch (_that) {
case _GatewaySession():
return $default(_that.session,_that.exp,_that.noRole,_that.groups);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `when` that fallback to returning `null`
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>(TResult? Function( String session,  int exp,  bool noRole,  List<String> groups)?  $default,) {final _that = this;
switch (_that) {
case _GatewaySession() when $default != null:
return $default(_that.session,_that.exp,_that.noRole,_that.groups);case _:
  return null;

}
}

}

/// @nodoc


class _GatewaySession extends GatewaySession {
  const _GatewaySession({required this.session, this.exp = 0, this.noRole = false,  List<String> groups = const <String>[]}): _groups = groups,super._();
  

@override final  String session;
/// Seconds since the Unix epoch; 0 when the gateway did not say.
@override@JsonKey() final  int exp;
/// `code: "no_role"` (ADR 0060 §3.3): a company account signed in with
/// no role. The session reaches `/api/me`, the access request and the
/// sign-out, nothing else.
@override@JsonKey() final  bool noRole;
/// The groups the IdP or the directory sent, with [noRole].
 final  List<String> _groups;
/// The groups the IdP or the directory sent, with [noRole].
@override@JsonKey() List<String> get groups {
  if (_groups is EqualUnmodifiableListView) return _groups;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_groups);
}


/// Create a copy of GatewaySession
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$GatewaySessionCopyWith<_GatewaySession> get copyWith => __$GatewaySessionCopyWithImpl<_GatewaySession>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _GatewaySession&&(identical(other.session, session) || other.session == session)&&(identical(other.exp, exp) || other.exp == exp)&&(identical(other.noRole, noRole) || other.noRole == noRole)&&const DeepCollectionEquality().equals(other.groups, _groups));
}


@override
int get hashCode {
    return Object.hash(runtimeType,session,exp,noRole,const DeepCollectionEquality().hash(_groups));
}



}

/// @nodoc
abstract mixin class _$GatewaySessionCopyWith<$Res> implements $GatewaySessionCopyWith<$Res> {
  factory _$GatewaySessionCopyWith(_GatewaySession value, $Res Function(_GatewaySession) _then) = __$GatewaySessionCopyWithImpl;
@override @useResult
$Res call({
 String session, int exp, bool noRole, List<String> groups
});




}
/// @nodoc
class __$GatewaySessionCopyWithImpl<$Res>
    implements _$GatewaySessionCopyWith<$Res> {
  __$GatewaySessionCopyWithImpl(this._self, this._then);

  final _GatewaySession _self;
  final $Res Function(_GatewaySession) _then;

/// Create a copy of GatewaySession
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? session = null,Object? exp = null,Object? noRole = null,Object? groups = null,}) {
  return _then(_GatewaySession(
session: null == session ? _self.session : session // ignore: cast_nullable_to_non_nullable
as String,exp: null == exp ? _self.exp : exp // ignore: cast_nullable_to_non_nullable
as int,noRole: null == noRole ? _self.noRole : noRole // ignore: cast_nullable_to_non_nullable
as bool,groups: null == groups ? _self._groups : groups // ignore: cast_nullable_to_non_nullable
as List<String>,
  ));
}


}

// dart format on
