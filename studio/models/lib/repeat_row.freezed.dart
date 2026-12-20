// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'repeat_row.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$RepeatRow {

 int get row; String get step; String? get label;
/// Create a copy of RepeatRow
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$RepeatRowCopyWith<RepeatRow> get copyWith => _$RepeatRowCopyWithImpl<RepeatRow>(this as RepeatRow, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as RepeatRow;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is RepeatRow&&(identical(other.row, _this.row) || other.row == _this.row)&&(identical(other.step, _this.step) || other.step == _this.step)&&(identical(other.label, _this.label) || other.label == _this.label));
}


@override
int get hashCode {
  final _this = this as RepeatRow;
  return Object.hash(runtimeType,_this.row,_this.step,_this.label);
}

@override
String toString() {
  final _this = this as RepeatRow;
  return 'RepeatRow(row: ${_this.row}, step: ${_this.step}, label: ${_this.label})';
}


}

/// @nodoc
abstract mixin class $RepeatRowCopyWith<$Res>  {
  factory $RepeatRowCopyWith(RepeatRow value, $Res Function(RepeatRow) _then) = _$RepeatRowCopyWithImpl;
@useResult
$Res call({
 int row, String step, String? label
});




}
/// @nodoc
class _$RepeatRowCopyWithImpl<$Res>
    implements $RepeatRowCopyWith<$Res> {
  _$RepeatRowCopyWithImpl(this._self, this._then);

  final RepeatRow _self;
  final $Res Function(RepeatRow) _then;

/// Create a copy of RepeatRow
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? row = null,Object? step = null,Object? label = freezed,}) {
  return _then(RepeatRow(
row: null == row ? _self.row : row // ignore: cast_nullable_to_non_nullable
as int,step: null == step ? _self.step : step // ignore: cast_nullable_to_non_nullable
as String,label: freezed == label ? _self.label : label // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}

}



/// @nodoc


class _RepeatRow implements RepeatRow {
  const _RepeatRow({required this.row, required this.step, this.label});
  

@override final  int row;
@override final  String step;
@override final  String? label;

/// Create a copy of RepeatRow
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$RepeatRowCopyWith<_RepeatRow> get copyWith => __$RepeatRowCopyWithImpl<_RepeatRow>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _RepeatRow&&(identical(other.row, row) || other.row == row)&&(identical(other.step, step) || other.step == step)&&(identical(other.label, label) || other.label == label));
}


@override
int get hashCode {
    return Object.hash(runtimeType,row,step,label);
}

@override
String toString() {
    return 'RepeatRow(row: $row, step: $step, label: $label)';
}


}

/// @nodoc
abstract mixin class _$RepeatRowCopyWith<$Res> implements $RepeatRowCopyWith<$Res> {
  factory _$RepeatRowCopyWith(_RepeatRow value, $Res Function(_RepeatRow) _then) = __$RepeatRowCopyWithImpl;
@override @useResult
$Res call({
 int row, String step, String? label
});




}
/// @nodoc
class __$RepeatRowCopyWithImpl<$Res>
    implements _$RepeatRowCopyWith<$Res> {
  __$RepeatRowCopyWithImpl(this._self, this._then);

  final _RepeatRow _self;
  final $Res Function(_RepeatRow) _then;

/// Create a copy of RepeatRow
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? row = null,Object? step = null,Object? label = freezed,}) {
  return _then(_RepeatRow(
row: null == row ? _self.row : row // ignore: cast_nullable_to_non_nullable
as int,step: null == step ? _self.step : step // ignore: cast_nullable_to_non_nullable
as String,label: freezed == label ? _self.label : label // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}


}

// dart format on
