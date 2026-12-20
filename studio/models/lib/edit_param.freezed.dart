// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'edit_param.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$EditParam {

 ParamSpec get spec; PointParam? get param;
/// Create a copy of EditParam
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$EditParamCopyWith<EditParam> get copyWith => _$EditParamCopyWithImpl<EditParam>(this as EditParam, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as EditParam;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is EditParam&&(identical(other.spec, _this.spec) || other.spec == _this.spec)&&(identical(other.param, _this.param) || other.param == _this.param));
}


@override
int get hashCode {
  final _this = this as EditParam;
  return Object.hash(runtimeType,_this.spec,_this.param);
}

@override
String toString() {
  final _this = this as EditParam;
  return 'EditParam(spec: ${_this.spec}, param: ${_this.param})';
}


}

/// @nodoc
abstract mixin class $EditParamCopyWith<$Res>  {
  factory $EditParamCopyWith(EditParam value, $Res Function(EditParam) _then) = _$EditParamCopyWithImpl;
@useResult
$Res call({
 ParamSpec spec, PointParam? param
});


$ParamSpecCopyWith<$Res> get spec;

}
/// @nodoc
class _$EditParamCopyWithImpl<$Res>
    implements $EditParamCopyWith<$Res> {
  _$EditParamCopyWithImpl(this._self, this._then);

  final EditParam _self;
  final $Res Function(EditParam) _then;

/// Create a copy of EditParam
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? spec = null,Object? param = freezed,}) {
  return _then(EditParam(
spec: null == spec ? _self.spec : spec // ignore: cast_nullable_to_non_nullable
as ParamSpec,param: freezed == param ? _self.param : param // ignore: cast_nullable_to_non_nullable
as PointParam?,
  ));
}
/// Create a copy of EditParam
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$ParamSpecCopyWith<$Res> get spec {
  
  return $ParamSpecCopyWith<$Res>(_self.spec, (value) {
    return _then(_self.copyWith(spec: value));
  });
}
}



/// @nodoc


class _EditParam implements EditParam {
  const _EditParam({required this.spec, this.param});
  

@override final  ParamSpec spec;
@override final  PointParam? param;

/// Create a copy of EditParam
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$EditParamCopyWith<_EditParam> get copyWith => __$EditParamCopyWithImpl<_EditParam>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _EditParam&&(identical(other.spec, spec) || other.spec == spec)&&(identical(other.param, param) || other.param == param));
}


@override
int get hashCode {
    return Object.hash(runtimeType,spec,param);
}

@override
String toString() {
    return 'EditParam(spec: $spec, param: $param)';
}


}

/// @nodoc
abstract mixin class _$EditParamCopyWith<$Res> implements $EditParamCopyWith<$Res> {
  factory _$EditParamCopyWith(_EditParam value, $Res Function(_EditParam) _then) = __$EditParamCopyWithImpl;
@override @useResult
$Res call({
 ParamSpec spec, PointParam? param
});


@override $ParamSpecCopyWith<$Res> get spec;

}
/// @nodoc
class __$EditParamCopyWithImpl<$Res>
    implements _$EditParamCopyWith<$Res> {
  __$EditParamCopyWithImpl(this._self, this._then);

  final _EditParam _self;
  final $Res Function(_EditParam) _then;

/// Create a copy of EditParam
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? spec = null,Object? param = freezed,}) {
  return _then(_EditParam(
spec: null == spec ? _self.spec : spec // ignore: cast_nullable_to_non_nullable
as ParamSpec,param: freezed == param ? _self.param : param // ignore: cast_nullable_to_non_nullable
as PointParam?,
  ));
}

/// Create a copy of EditParam
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$ParamSpecCopyWith<$Res> get spec {
  
  return $ParamSpecCopyWith<$Res>(_self.spec, (value) {
    return _then(_self.copyWith(spec: value));
  });
}
}

// dart format on
