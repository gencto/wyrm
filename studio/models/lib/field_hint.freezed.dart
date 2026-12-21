// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'field_hint.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$FieldHint {

 HintEditor get editor;/// The input port (or the `node_ref` parameter) whose table gives the
/// columns.
 String? get of;/// The type of the blocks a [HintEditor.nodeRef] may name.
 String? get ofType;
/// Create a copy of FieldHint
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$FieldHintCopyWith<FieldHint> get copyWith => _$FieldHintCopyWithImpl<FieldHint>(this as FieldHint, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as FieldHint;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is FieldHint&&(identical(other.editor, _this.editor) || other.editor == _this.editor)&&(identical(other.of, _this.of) || other.of == _this.of)&&(identical(other.ofType, _this.ofType) || other.ofType == _this.ofType));
}


@override
int get hashCode {
  final _this = this as FieldHint;
  return Object.hash(runtimeType,_this.editor,_this.of,_this.ofType);
}

@override
String toString() {
  final _this = this as FieldHint;
  return 'FieldHint(editor: ${_this.editor}, of: ${_this.of}, ofType: ${_this.ofType})';
}


}

/// @nodoc
abstract mixin class $FieldHintCopyWith<$Res>  {
  factory $FieldHintCopyWith(FieldHint value, $Res Function(FieldHint) _then) = _$FieldHintCopyWithImpl;
@useResult
$Res call({
 HintEditor editor, String? of, String? ofType
});




}
/// @nodoc
class _$FieldHintCopyWithImpl<$Res>
    implements $FieldHintCopyWith<$Res> {
  _$FieldHintCopyWithImpl(this._self, this._then);

  final FieldHint _self;
  final $Res Function(FieldHint) _then;

/// Create a copy of FieldHint
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? editor = null,Object? of = freezed,Object? ofType = freezed,}) {
  return _then(FieldHint(
editor: null == editor ? _self.editor : editor // ignore: cast_nullable_to_non_nullable
as HintEditor,of: freezed == of ? _self.of : of // ignore: cast_nullable_to_non_nullable
as String?,ofType: freezed == ofType ? _self.ofType : ofType // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}

}



/// @nodoc


class _FieldHint implements FieldHint {
  const _FieldHint({required this.editor, this.of, this.ofType});
  

@override final  HintEditor editor;
/// The input port (or the `node_ref` parameter) whose table gives the
/// columns.
@override final  String? of;
/// The type of the blocks a [HintEditor.nodeRef] may name.
@override final  String? ofType;

/// Create a copy of FieldHint
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$FieldHintCopyWith<_FieldHint> get copyWith => __$FieldHintCopyWithImpl<_FieldHint>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _FieldHint&&(identical(other.editor, editor) || other.editor == editor)&&(identical(other.of, of) || other.of == of)&&(identical(other.ofType, ofType) || other.ofType == ofType));
}


@override
int get hashCode {
    return Object.hash(runtimeType,editor,of,ofType);
}

@override
String toString() {
    return 'FieldHint(editor: $editor, of: $of, ofType: $ofType)';
}


}

/// @nodoc
abstract mixin class _$FieldHintCopyWith<$Res> implements $FieldHintCopyWith<$Res> {
  factory _$FieldHintCopyWith(_FieldHint value, $Res Function(_FieldHint) _then) = __$FieldHintCopyWithImpl;
@override @useResult
$Res call({
 HintEditor editor, String? of, String? ofType
});




}
/// @nodoc
class __$FieldHintCopyWithImpl<$Res>
    implements _$FieldHintCopyWith<$Res> {
  __$FieldHintCopyWithImpl(this._self, this._then);

  final _FieldHint _self;
  final $Res Function(_FieldHint) _then;

/// Create a copy of FieldHint
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? editor = null,Object? of = freezed,Object? ofType = freezed,}) {
  return _then(_FieldHint(
editor: null == editor ? _self.editor : editor // ignore: cast_nullable_to_non_nullable
as HintEditor,of: freezed == of ? _self.of : of // ignore: cast_nullable_to_non_nullable
as String?,ofType: freezed == ofType ? _self.ofType : ofType // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}


}

// dart format on
