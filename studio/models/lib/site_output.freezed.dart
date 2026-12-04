// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'site_output.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$SiteOutput {

 OutputRow get row;/// The target under the link (`downstream/uplink/<target>`); null for
/// the link itself.
 String? get target;
/// Create a copy of SiteOutput
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$SiteOutputCopyWith<SiteOutput> get copyWith => _$SiteOutputCopyWithImpl<SiteOutput>(this as SiteOutput, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as SiteOutput;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is SiteOutput&&(identical(other.row, _this.row) || other.row == _this.row)&&(identical(other.target, _this.target) || other.target == _this.target));
}


@override
int get hashCode {
  final _this = this as SiteOutput;
  return Object.hash(runtimeType,_this.row,_this.target);
}

@override
String toString() {
  final _this = this as SiteOutput;
  return 'SiteOutput(row: ${_this.row}, target: ${_this.target})';
}


}

/// @nodoc
abstract mixin class $SiteOutputCopyWith<$Res>  {
  factory $SiteOutputCopyWith(SiteOutput value, $Res Function(SiteOutput) _then) = _$SiteOutputCopyWithImpl;
@useResult
$Res call({
 OutputRow row, String? target
});


$OutputRowCopyWith<$Res> get row;

}
/// @nodoc
class _$SiteOutputCopyWithImpl<$Res>
    implements $SiteOutputCopyWith<$Res> {
  _$SiteOutputCopyWithImpl(this._self, this._then);

  final SiteOutput _self;
  final $Res Function(SiteOutput) _then;

/// Create a copy of SiteOutput
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? row = null,Object? target = freezed,}) {
  return _then(SiteOutput(
row: null == row ? _self.row : row // ignore: cast_nullable_to_non_nullable
as OutputRow,target: freezed == target ? _self.target : target // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}
/// Create a copy of SiteOutput
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$OutputRowCopyWith<$Res> get row {
  
  return $OutputRowCopyWith<$Res>(_self.row, (value) {
    return _then(_self.copyWith(row: value));
  });
}
}



/// @nodoc


class _SiteOutput extends SiteOutput {
  const _SiteOutput({required this.row, this.target}): super._();
  

@override final  OutputRow row;
/// The target under the link (`downstream/uplink/<target>`); null for
/// the link itself.
@override final  String? target;

/// Create a copy of SiteOutput
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$SiteOutputCopyWith<_SiteOutput> get copyWith => __$SiteOutputCopyWithImpl<_SiteOutput>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _SiteOutput&&(identical(other.row, row) || other.row == row)&&(identical(other.target, target) || other.target == target));
}


@override
int get hashCode {
    return Object.hash(runtimeType,row,target);
}

@override
String toString() {
    return 'SiteOutput(row: $row, target: $target)';
}


}

/// @nodoc
abstract mixin class _$SiteOutputCopyWith<$Res> implements $SiteOutputCopyWith<$Res> {
  factory _$SiteOutputCopyWith(_SiteOutput value, $Res Function(_SiteOutput) _then) = __$SiteOutputCopyWithImpl;
@override @useResult
$Res call({
 OutputRow row, String? target
});


@override $OutputRowCopyWith<$Res> get row;

}
/// @nodoc
class __$SiteOutputCopyWithImpl<$Res>
    implements _$SiteOutputCopyWith<$Res> {
  __$SiteOutputCopyWithImpl(this._self, this._then);

  final _SiteOutput _self;
  final $Res Function(_SiteOutput) _then;

/// Create a copy of SiteOutput
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? row = null,Object? target = freezed,}) {
  return _then(_SiteOutput(
row: null == row ? _self.row : row // ignore: cast_nullable_to_non_nullable
as OutputRow,target: freezed == target ? _self.target : target // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}

/// Create a copy of SiteOutput
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$OutputRowCopyWith<$Res> get row {
  
  return $OutputRowCopyWith<$Res>(_self.row, (value) {
    return _then(_self.copyWith(row: value));
  });
}
}

// dart format on
