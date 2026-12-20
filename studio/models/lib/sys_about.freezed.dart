// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'sys_about.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$SysAbout {

 String? get description; String? get unit;
/// Create a copy of SysAbout
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$SysAboutCopyWith<SysAbout> get copyWith => _$SysAboutCopyWithImpl<SysAbout>(this as SysAbout, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as SysAbout;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is SysAbout&&(identical(other.description, _this.description) || other.description == _this.description)&&(identical(other.unit, _this.unit) || other.unit == _this.unit));
}


@override
int get hashCode {
  final _this = this as SysAbout;
  return Object.hash(runtimeType,_this.description,_this.unit);
}

@override
String toString() {
  final _this = this as SysAbout;
  return 'SysAbout(description: ${_this.description}, unit: ${_this.unit})';
}


}

/// @nodoc
abstract mixin class $SysAboutCopyWith<$Res>  {
  factory $SysAboutCopyWith(SysAbout value, $Res Function(SysAbout) _then) = _$SysAboutCopyWithImpl;
@useResult
$Res call({
 String? description, String? unit
});




}
/// @nodoc
class _$SysAboutCopyWithImpl<$Res>
    implements $SysAboutCopyWith<$Res> {
  _$SysAboutCopyWithImpl(this._self, this._then);

  final SysAbout _self;
  final $Res Function(SysAbout) _then;

/// Create a copy of SysAbout
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? description = freezed,Object? unit = freezed,}) {
  return _then(SysAbout(
description: freezed == description ? _self.description : description // ignore: cast_nullable_to_non_nullable
as String?,unit: freezed == unit ? _self.unit : unit // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}

}



/// @nodoc


class _SysAbout implements SysAbout {
  const _SysAbout({this.description, this.unit});
  

@override final  String? description;
@override final  String? unit;

/// Create a copy of SysAbout
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$SysAboutCopyWith<_SysAbout> get copyWith => __$SysAboutCopyWithImpl<_SysAbout>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _SysAbout&&(identical(other.description, description) || other.description == description)&&(identical(other.unit, unit) || other.unit == unit));
}


@override
int get hashCode {
    return Object.hash(runtimeType,description,unit);
}

@override
String toString() {
    return 'SysAbout(description: $description, unit: $unit)';
}


}

/// @nodoc
abstract mixin class _$SysAboutCopyWith<$Res> implements $SysAboutCopyWith<$Res> {
  factory _$SysAboutCopyWith(_SysAbout value, $Res Function(_SysAbout) _then) = __$SysAboutCopyWithImpl;
@override @useResult
$Res call({
 String? description, String? unit
});




}
/// @nodoc
class __$SysAboutCopyWithImpl<$Res>
    implements _$SysAboutCopyWith<$Res> {
  __$SysAboutCopyWithImpl(this._self, this._then);

  final _SysAbout _self;
  final $Res Function(_SysAbout) _then;

/// Create a copy of SysAbout
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? description = freezed,Object? unit = freezed,}) {
  return _then(_SysAbout(
description: freezed == description ? _self.description : description // ignore: cast_nullable_to_non_nullable
as String?,unit: freezed == unit ? _self.unit : unit // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}


}

// dart format on
