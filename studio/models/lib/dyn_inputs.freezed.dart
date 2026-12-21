// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'dyn_inputs.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$DynInputs {

 String get param; String get prefix;/// The parameter is a map and its keys name the ports (`args` →
/// `arg.<name>`, `cells` → `cell.<column>`).
 bool get keys;/// The parameter is a list and its entries' numbers name the ports
/// (`conditions` → `value.<n>`, a group's entries counted in place).
 bool get index;
/// Create a copy of DynInputs
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$DynInputsCopyWith<DynInputs> get copyWith => _$DynInputsCopyWithImpl<DynInputs>(this as DynInputs, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as DynInputs;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is DynInputs&&(identical(other.param, _this.param) || other.param == _this.param)&&(identical(other.prefix, _this.prefix) || other.prefix == _this.prefix)&&(identical(other.keys, _this.keys) || other.keys == _this.keys)&&(identical(other.index, _this.index) || other.index == _this.index));
}


@override
int get hashCode {
  final _this = this as DynInputs;
  return Object.hash(runtimeType,_this.param,_this.prefix,_this.keys,_this.index);
}

@override
String toString() {
  final _this = this as DynInputs;
  return 'DynInputs(param: ${_this.param}, prefix: ${_this.prefix}, keys: ${_this.keys}, index: ${_this.index})';
}


}

/// @nodoc
abstract mixin class $DynInputsCopyWith<$Res>  {
  factory $DynInputsCopyWith(DynInputs value, $Res Function(DynInputs) _then) = _$DynInputsCopyWithImpl;
@useResult
$Res call({
 String param, String prefix, bool keys, bool index
});




}
/// @nodoc
class _$DynInputsCopyWithImpl<$Res>
    implements $DynInputsCopyWith<$Res> {
  _$DynInputsCopyWithImpl(this._self, this._then);

  final DynInputs _self;
  final $Res Function(DynInputs) _then;

/// Create a copy of DynInputs
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? param = null,Object? prefix = null,Object? keys = null,Object? index = null,}) {
  return _then(DynInputs(
param: null == param ? _self.param : param // ignore: cast_nullable_to_non_nullable
as String,prefix: null == prefix ? _self.prefix : prefix // ignore: cast_nullable_to_non_nullable
as String,keys: null == keys ? _self.keys : keys // ignore: cast_nullable_to_non_nullable
as bool,index: null == index ? _self.index : index // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}

}



/// @nodoc


class _DynInputs implements DynInputs {
  const _DynInputs({required this.param, this.prefix = '', this.keys = false, this.index = false});
  

@override final  String param;
@override@JsonKey() final  String prefix;
/// The parameter is a map and its keys name the ports (`args` →
/// `arg.<name>`, `cells` → `cell.<column>`).
@override@JsonKey() final  bool keys;
/// The parameter is a list and its entries' numbers name the ports
/// (`conditions` → `value.<n>`, a group's entries counted in place).
@override@JsonKey() final  bool index;

/// Create a copy of DynInputs
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$DynInputsCopyWith<_DynInputs> get copyWith => __$DynInputsCopyWithImpl<_DynInputs>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _DynInputs&&(identical(other.param, param) || other.param == param)&&(identical(other.prefix, prefix) || other.prefix == prefix)&&(identical(other.keys, keys) || other.keys == keys)&&(identical(other.index, index) || other.index == index));
}


@override
int get hashCode {
    return Object.hash(runtimeType,param,prefix,keys,index);
}

@override
String toString() {
    return 'DynInputs(param: $param, prefix: $prefix, keys: $keys, index: $index)';
}


}

/// @nodoc
abstract mixin class _$DynInputsCopyWith<$Res> implements $DynInputsCopyWith<$Res> {
  factory _$DynInputsCopyWith(_DynInputs value, $Res Function(_DynInputs) _then) = __$DynInputsCopyWithImpl;
@override @useResult
$Res call({
 String param, String prefix, bool keys, bool index
});




}
/// @nodoc
class __$DynInputsCopyWithImpl<$Res>
    implements _$DynInputsCopyWith<$Res> {
  __$DynInputsCopyWithImpl(this._self, this._then);

  final _DynInputs _self;
  final $Res Function(_DynInputs) _then;

/// Create a copy of DynInputs
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? param = null,Object? prefix = null,Object? keys = null,Object? index = null,}) {
  return _then(_DynInputs(
param: null == param ? _self.param : param // ignore: cast_nullable_to_non_nullable
as String,prefix: null == prefix ? _self.prefix : prefix // ignore: cast_nullable_to_non_nullable
as String,keys: null == keys ? _self.keys : keys // ignore: cast_nullable_to_non_nullable
as bool,index: null == index ? _self.index : index // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}


}

// dart format on
