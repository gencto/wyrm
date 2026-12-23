// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'draft_fault.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$DraftFault {

/// [ViewCheckLevel.bad]: the draft cannot be accepted.
 ViewCheckLevel get level; String get text;/// The change it is in, from 0; null: the draft as a whole.
 int? get change;/// The field of the draft (`changes[0].base`), when it did not read.
 String? get at;/// The part of the page and the key it is about, if any.
 String? get part; String? get key;
/// Create a copy of DraftFault
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$DraftFaultCopyWith<DraftFault> get copyWith => _$DraftFaultCopyWithImpl<DraftFault>(this as DraftFault, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as DraftFault;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is DraftFault&&(identical(other.level, _this.level) || other.level == _this.level)&&(identical(other.text, _this.text) || other.text == _this.text)&&(identical(other.change, _this.change) || other.change == _this.change)&&(identical(other.at, _this.at) || other.at == _this.at)&&(identical(other.part, _this.part) || other.part == _this.part)&&(identical(other.key, _this.key) || other.key == _this.key));
}


@override
int get hashCode {
  final _this = this as DraftFault;
  return Object.hash(runtimeType,_this.level,_this.text,_this.change,_this.at,_this.part,_this.key);
}

@override
String toString() {
  final _this = this as DraftFault;
  return 'DraftFault(level: ${_this.level}, text: ${_this.text}, change: ${_this.change}, at: ${_this.at}, part: ${_this.part}, key: ${_this.key})';
}


}

/// @nodoc
abstract mixin class $DraftFaultCopyWith<$Res>  {
  factory $DraftFaultCopyWith(DraftFault value, $Res Function(DraftFault) _then) = _$DraftFaultCopyWithImpl;
@useResult
$Res call({
 ViewCheckLevel level, String text, int? change, String? at, String? part, String? key
});




}
/// @nodoc
class _$DraftFaultCopyWithImpl<$Res>
    implements $DraftFaultCopyWith<$Res> {
  _$DraftFaultCopyWithImpl(this._self, this._then);

  final DraftFault _self;
  final $Res Function(DraftFault) _then;

/// Create a copy of DraftFault
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? level = null,Object? text = null,Object? change = freezed,Object? at = freezed,Object? part = freezed,Object? key = freezed,}) {
  return _then(DraftFault(
level: null == level ? _self.level : level // ignore: cast_nullable_to_non_nullable
as ViewCheckLevel,text: null == text ? _self.text : text // ignore: cast_nullable_to_non_nullable
as String,change: freezed == change ? _self.change : change // ignore: cast_nullable_to_non_nullable
as int?,at: freezed == at ? _self.at : at // ignore: cast_nullable_to_non_nullable
as String?,part: freezed == part ? _self.part : part // ignore: cast_nullable_to_non_nullable
as String?,key: freezed == key ? _self.key : key // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}

}



/// @nodoc


class _DraftFault implements DraftFault {
  const _DraftFault({required this.level, required this.text, this.change, this.at, this.part, this.key});
  

/// [ViewCheckLevel.bad]: the draft cannot be accepted.
@override final  ViewCheckLevel level;
@override final  String text;
/// The change it is in, from 0; null: the draft as a whole.
@override final  int? change;
/// The field of the draft (`changes[0].base`), when it did not read.
@override final  String? at;
/// The part of the page and the key it is about, if any.
@override final  String? part;
@override final  String? key;

/// Create a copy of DraftFault
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$DraftFaultCopyWith<_DraftFault> get copyWith => __$DraftFaultCopyWithImpl<_DraftFault>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _DraftFault&&(identical(other.level, level) || other.level == level)&&(identical(other.text, text) || other.text == text)&&(identical(other.change, change) || other.change == change)&&(identical(other.at, at) || other.at == at)&&(identical(other.part, part) || other.part == part)&&(identical(other.key, key) || other.key == key));
}


@override
int get hashCode {
    return Object.hash(runtimeType,level,text,change,at,part,key);
}

@override
String toString() {
    return 'DraftFault(level: $level, text: $text, change: $change, at: $at, part: $part, key: $key)';
}


}

/// @nodoc
abstract mixin class _$DraftFaultCopyWith<$Res> implements $DraftFaultCopyWith<$Res> {
  factory _$DraftFaultCopyWith(_DraftFault value, $Res Function(_DraftFault) _then) = __$DraftFaultCopyWithImpl;
@override @useResult
$Res call({
 ViewCheckLevel level, String text, int? change, String? at, String? part, String? key
});




}
/// @nodoc
class __$DraftFaultCopyWithImpl<$Res>
    implements _$DraftFaultCopyWith<$Res> {
  __$DraftFaultCopyWithImpl(this._self, this._then);

  final _DraftFault _self;
  final $Res Function(_DraftFault) _then;

/// Create a copy of DraftFault
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? level = null,Object? text = null,Object? change = freezed,Object? at = freezed,Object? part = freezed,Object? key = freezed,}) {
  return _then(_DraftFault(
level: null == level ? _self.level : level // ignore: cast_nullable_to_non_nullable
as ViewCheckLevel,text: null == text ? _self.text : text // ignore: cast_nullable_to_non_nullable
as String,change: freezed == change ? _self.change : change // ignore: cast_nullable_to_non_nullable
as int?,at: freezed == at ? _self.at : at // ignore: cast_nullable_to_non_nullable
as String?,part: freezed == part ? _self.part : part // ignore: cast_nullable_to_non_nullable
as String?,key: freezed == key ? _self.key : key // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}


}

// dart format on
