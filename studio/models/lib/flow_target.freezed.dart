// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'flow_target.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$FlowTarget {

 String get key; Perm get level;
/// Create a copy of FlowTarget
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$FlowTargetCopyWith<FlowTarget> get copyWith => _$FlowTargetCopyWithImpl<FlowTarget>(this as FlowTarget, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as FlowTarget;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is FlowTarget&&(identical(other.key, _this.key) || other.key == _this.key)&&(identical(other.level, _this.level) || other.level == _this.level));
}


@override
int get hashCode {
  final _this = this as FlowTarget;
  return Object.hash(runtimeType,_this.key,_this.level);
}

@override
String toString() {
  final _this = this as FlowTarget;
  return 'FlowTarget(key: ${_this.key}, level: ${_this.level})';
}


}

/// @nodoc
abstract mixin class $FlowTargetCopyWith<$Res>  {
  factory $FlowTargetCopyWith(FlowTarget value, $Res Function(FlowTarget) _then) = _$FlowTargetCopyWithImpl;
@useResult
$Res call({
 String key, Perm level
});




}
/// @nodoc
class _$FlowTargetCopyWithImpl<$Res>
    implements $FlowTargetCopyWith<$Res> {
  _$FlowTargetCopyWithImpl(this._self, this._then);

  final FlowTarget _self;
  final $Res Function(FlowTarget) _then;

/// Create a copy of FlowTarget
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? key = null,Object? level = null,}) {
  return _then(FlowTarget(
key: null == key ? _self.key : key // ignore: cast_nullable_to_non_nullable
as String,level: null == level ? _self.level : level // ignore: cast_nullable_to_non_nullable
as Perm,
  ));
}

}



/// @nodoc


class _FlowTarget implements FlowTarget {
  const _FlowTarget({required this.key, required this.level});
  

@override final  String key;
@override final  Perm level;

/// Create a copy of FlowTarget
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$FlowTargetCopyWith<_FlowTarget> get copyWith => __$FlowTargetCopyWithImpl<_FlowTarget>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _FlowTarget&&(identical(other.key, key) || other.key == key)&&(identical(other.level, level) || other.level == level));
}


@override
int get hashCode {
    return Object.hash(runtimeType,key,level);
}

@override
String toString() {
    return 'FlowTarget(key: $key, level: $level)';
}


}

/// @nodoc
abstract mixin class _$FlowTargetCopyWith<$Res> implements $FlowTargetCopyWith<$Res> {
  factory _$FlowTargetCopyWith(_FlowTarget value, $Res Function(_FlowTarget) _then) = __$FlowTargetCopyWithImpl;
@override @useResult
$Res call({
 String key, Perm level
});




}
/// @nodoc
class __$FlowTargetCopyWithImpl<$Res>
    implements _$FlowTargetCopyWith<$Res> {
  __$FlowTargetCopyWithImpl(this._self, this._then);

  final _FlowTarget _self;
  final $Res Function(_FlowTarget) _then;

/// Create a copy of FlowTarget
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? key = null,Object? level = null,}) {
  return _then(_FlowTarget(
key: null == key ? _self.key : key // ignore: cast_nullable_to_non_nullable
as String,level: null == level ? _self.level : level // ignore: cast_nullable_to_non_nullable
as Perm,
  ));
}


}

// dart format on
