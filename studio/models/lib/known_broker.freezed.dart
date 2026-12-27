// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'known_broker.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$KnownBroker {

/// The site the gateway serves.
 String get site;/// `https://<name>` of the same gateway from the internet (ADR 0080),
/// as a session on it said; null without a tunnel.
 String? get tunnel;/// [tunnel] is this broker for certain: a session of the main gateway
/// was good there too. Until then it is only one more way to this
/// broker, and what Studio keeps under that address stays its own.
 bool get proven;/// When a log-in last succeeded, seconds since the Unix epoch.
 int get at;
/// Create a copy of KnownBroker
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$KnownBrokerCopyWith<KnownBroker> get copyWith => _$KnownBrokerCopyWithImpl<KnownBroker>(this as KnownBroker, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as KnownBroker;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is KnownBroker&&(identical(other.site, _this.site) || other.site == _this.site)&&(identical(other.tunnel, _this.tunnel) || other.tunnel == _this.tunnel)&&(identical(other.proven, _this.proven) || other.proven == _this.proven)&&(identical(other.at, _this.at) || other.at == _this.at));
}


@override
int get hashCode {
  final _this = this as KnownBroker;
  return Object.hash(runtimeType,_this.site,_this.tunnel,_this.proven,_this.at);
}

@override
String toString() {
  final _this = this as KnownBroker;
  return 'KnownBroker(site: ${_this.site}, tunnel: ${_this.tunnel}, proven: ${_this.proven}, at: ${_this.at})';
}


}

/// @nodoc
abstract mixin class $KnownBrokerCopyWith<$Res>  {
  factory $KnownBrokerCopyWith(KnownBroker value, $Res Function(KnownBroker) _then) = _$KnownBrokerCopyWithImpl;
@useResult
$Res call({
 String site, String? tunnel, bool proven, int at
});




}
/// @nodoc
class _$KnownBrokerCopyWithImpl<$Res>
    implements $KnownBrokerCopyWith<$Res> {
  _$KnownBrokerCopyWithImpl(this._self, this._then);

  final KnownBroker _self;
  final $Res Function(KnownBroker) _then;

/// Create a copy of KnownBroker
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? site = null,Object? tunnel = freezed,Object? proven = null,Object? at = null,}) {
  return _then(KnownBroker(
site: null == site ? _self.site : site // ignore: cast_nullable_to_non_nullable
as String,tunnel: freezed == tunnel ? _self.tunnel : tunnel // ignore: cast_nullable_to_non_nullable
as String?,proven: null == proven ? _self.proven : proven // ignore: cast_nullable_to_non_nullable
as bool,at: null == at ? _self.at : at // ignore: cast_nullable_to_non_nullable
as int,
  ));
}

}



/// @nodoc


class _KnownBroker implements KnownBroker {
  const _KnownBroker({required this.site, this.tunnel, this.proven = false, this.at = 0});
  

/// The site the gateway serves.
@override final  String site;
/// `https://<name>` of the same gateway from the internet (ADR 0080),
/// as a session on it said; null without a tunnel.
@override final  String? tunnel;
/// [tunnel] is this broker for certain: a session of the main gateway
/// was good there too. Until then it is only one more way to this
/// broker, and what Studio keeps under that address stays its own.
@override@JsonKey() final  bool proven;
/// When a log-in last succeeded, seconds since the Unix epoch.
@override@JsonKey() final  int at;

/// Create a copy of KnownBroker
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$KnownBrokerCopyWith<_KnownBroker> get copyWith => __$KnownBrokerCopyWithImpl<_KnownBroker>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _KnownBroker&&(identical(other.site, site) || other.site == site)&&(identical(other.tunnel, tunnel) || other.tunnel == tunnel)&&(identical(other.proven, proven) || other.proven == proven)&&(identical(other.at, at) || other.at == at));
}


@override
int get hashCode {
    return Object.hash(runtimeType,site,tunnel,proven,at);
}

@override
String toString() {
    return 'KnownBroker(site: $site, tunnel: $tunnel, proven: $proven, at: $at)';
}


}

/// @nodoc
abstract mixin class _$KnownBrokerCopyWith<$Res> implements $KnownBrokerCopyWith<$Res> {
  factory _$KnownBrokerCopyWith(_KnownBroker value, $Res Function(_KnownBroker) _then) = __$KnownBrokerCopyWithImpl;
@override @useResult
$Res call({
 String site, String? tunnel, bool proven, int at
});




}
/// @nodoc
class __$KnownBrokerCopyWithImpl<$Res>
    implements _$KnownBrokerCopyWith<$Res> {
  __$KnownBrokerCopyWithImpl(this._self, this._then);

  final _KnownBroker _self;
  final $Res Function(_KnownBroker) _then;

/// Create a copy of KnownBroker
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? site = null,Object? tunnel = freezed,Object? proven = null,Object? at = null,}) {
  return _then(_KnownBroker(
site: null == site ? _self.site : site // ignore: cast_nullable_to_non_nullable
as String,tunnel: freezed == tunnel ? _self.tunnel : tunnel // ignore: cast_nullable_to_non_nullable
as String?,proven: null == proven ? _self.proven : proven // ignore: cast_nullable_to_non_nullable
as bool,at: null == at ? _self.at : at // ignore: cast_nullable_to_non_nullable
as int,
  ));
}


}

// dart format on
