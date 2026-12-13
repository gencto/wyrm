// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'config_closed.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$ConfigClosed {

/// The broker that does not take them.
 String get site;/// The broker right above it, whose calls it drops.
 String get upstream;
/// Create a copy of ConfigClosed
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ConfigClosedCopyWith<ConfigClosed> get copyWith => _$ConfigClosedCopyWithImpl<ConfigClosed>(this as ConfigClosed, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as ConfigClosed;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is ConfigClosed&&(identical(other.site, _this.site) || other.site == _this.site)&&(identical(other.upstream, _this.upstream) || other.upstream == _this.upstream));
}


@override
int get hashCode {
  final _this = this as ConfigClosed;
  return Object.hash(runtimeType,_this.site,_this.upstream);
}

@override
String toString() {
  final _this = this as ConfigClosed;
  return 'ConfigClosed(site: ${_this.site}, upstream: ${_this.upstream})';
}


}

/// @nodoc
abstract mixin class $ConfigClosedCopyWith<$Res>  {
  factory $ConfigClosedCopyWith(ConfigClosed value, $Res Function(ConfigClosed) _then) = _$ConfigClosedCopyWithImpl;
@useResult
$Res call({
 String site, String upstream
});




}
/// @nodoc
class _$ConfigClosedCopyWithImpl<$Res>
    implements $ConfigClosedCopyWith<$Res> {
  _$ConfigClosedCopyWithImpl(this._self, this._then);

  final ConfigClosed _self;
  final $Res Function(ConfigClosed) _then;

/// Create a copy of ConfigClosed
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? site = null,Object? upstream = null,}) {
  return _then(ConfigClosed(
site: null == site ? _self.site : site // ignore: cast_nullable_to_non_nullable
as String,upstream: null == upstream ? _self.upstream : upstream // ignore: cast_nullable_to_non_nullable
as String,
  ));
}

}



/// @nodoc


class _ConfigClosed implements ConfigClosed {
  const _ConfigClosed({required this.site, required this.upstream});
  

/// The broker that does not take them.
@override final  String site;
/// The broker right above it, whose calls it drops.
@override final  String upstream;

/// Create a copy of ConfigClosed
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$ConfigClosedCopyWith<_ConfigClosed> get copyWith => __$ConfigClosedCopyWithImpl<_ConfigClosed>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _ConfigClosed&&(identical(other.site, site) || other.site == site)&&(identical(other.upstream, upstream) || other.upstream == upstream));
}


@override
int get hashCode {
    return Object.hash(runtimeType,site,upstream);
}

@override
String toString() {
    return 'ConfigClosed(site: $site, upstream: $upstream)';
}


}

/// @nodoc
abstract mixin class _$ConfigClosedCopyWith<$Res> implements $ConfigClosedCopyWith<$Res> {
  factory _$ConfigClosedCopyWith(_ConfigClosed value, $Res Function(_ConfigClosed) _then) = __$ConfigClosedCopyWithImpl;
@override @useResult
$Res call({
 String site, String upstream
});




}
/// @nodoc
class __$ConfigClosedCopyWithImpl<$Res>
    implements _$ConfigClosedCopyWith<$Res> {
  __$ConfigClosedCopyWithImpl(this._self, this._then);

  final _ConfigClosed _self;
  final $Res Function(_ConfigClosed) _then;

/// Create a copy of ConfigClosed
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? site = null,Object? upstream = null,}) {
  return _then(_ConfigClosed(
site: null == site ? _self.site : site // ignore: cast_nullable_to_non_nullable
as String,upstream: null == upstream ? _self.upstream : upstream // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

// dart format on
