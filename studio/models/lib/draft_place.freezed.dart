// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'draft_place.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$DraftPlace {

/// `https://host:port` of the gateway.
 String get gateway;/// The site's root, `wy/<site>`.
 String get root;
/// Create a copy of DraftPlace
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$DraftPlaceCopyWith<DraftPlace> get copyWith => _$DraftPlaceCopyWithImpl<DraftPlace>(this as DraftPlace, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as DraftPlace;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is DraftPlace&&(identical(other.gateway, _this.gateway) || other.gateway == _this.gateway)&&(identical(other.root, _this.root) || other.root == _this.root));
}


@override
int get hashCode {
  final _this = this as DraftPlace;
  return Object.hash(runtimeType,_this.gateway,_this.root);
}

@override
String toString() {
  final _this = this as DraftPlace;
  return 'DraftPlace(gateway: ${_this.gateway}, root: ${_this.root})';
}


}

/// @nodoc
abstract mixin class $DraftPlaceCopyWith<$Res>  {
  factory $DraftPlaceCopyWith(DraftPlace value, $Res Function(DraftPlace) _then) = _$DraftPlaceCopyWithImpl;
@useResult
$Res call({
 String gateway, String root
});




}
/// @nodoc
class _$DraftPlaceCopyWithImpl<$Res>
    implements $DraftPlaceCopyWith<$Res> {
  _$DraftPlaceCopyWithImpl(this._self, this._then);

  final DraftPlace _self;
  final $Res Function(DraftPlace) _then;

/// Create a copy of DraftPlace
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? gateway = null,Object? root = null,}) {
  return _then(DraftPlace(
gateway: null == gateway ? _self.gateway : gateway // ignore: cast_nullable_to_non_nullable
as String,root: null == root ? _self.root : root // ignore: cast_nullable_to_non_nullable
as String,
  ));
}

}



/// @nodoc


class _DraftPlace implements DraftPlace {
  const _DraftPlace({required this.gateway, required this.root});
  

/// `https://host:port` of the gateway.
@override final  String gateway;
/// The site's root, `wy/<site>`.
@override final  String root;

/// Create a copy of DraftPlace
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$DraftPlaceCopyWith<_DraftPlace> get copyWith => __$DraftPlaceCopyWithImpl<_DraftPlace>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _DraftPlace&&(identical(other.gateway, gateway) || other.gateway == gateway)&&(identical(other.root, root) || other.root == root));
}


@override
int get hashCode {
    return Object.hash(runtimeType,gateway,root);
}

@override
String toString() {
    return 'DraftPlace(gateway: $gateway, root: $root)';
}


}

/// @nodoc
abstract mixin class _$DraftPlaceCopyWith<$Res> implements $DraftPlaceCopyWith<$Res> {
  factory _$DraftPlaceCopyWith(_DraftPlace value, $Res Function(_DraftPlace) _then) = __$DraftPlaceCopyWithImpl;
@override @useResult
$Res call({
 String gateway, String root
});




}
/// @nodoc
class __$DraftPlaceCopyWithImpl<$Res>
    implements _$DraftPlaceCopyWith<$Res> {
  __$DraftPlaceCopyWithImpl(this._self, this._then);

  final _DraftPlace _self;
  final $Res Function(_DraftPlace) _then;

/// Create a copy of DraftPlace
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? gateway = null,Object? root = null,}) {
  return _then(_DraftPlace(
gateway: null == gateway ? _self.gateway : gateway // ignore: cast_nullable_to_non_nullable
as String,root: null == root ? _self.root : root // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

// dart format on
