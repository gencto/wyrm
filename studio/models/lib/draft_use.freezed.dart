// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'draft_use.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$DraftUse {

 DraftUseKind get kind;/// The key or the pattern, or the query as it is declared.
 String get key;/// The action, for [DraftUseKind.act].
 String? get action;/// The page it is on, or the block of the flow; null: the menu.
 String? get place;/// The HTML file that does it; null: Studio's own parts or a flow.
 String? get file;/// The flow that does it when it is not the draft's own: one that a
/// block of the draft's flow places on a site
/// (`wy/<site>/dataflows/<id>`), and [place] is the placing block, then
/// the block of that flow.
 String? get placed;/// An HTML file may do it only after a person allows it (its writes).
 bool get off;
/// Create a copy of DraftUse
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$DraftUseCopyWith<DraftUse> get copyWith => _$DraftUseCopyWithImpl<DraftUse>(this as DraftUse, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as DraftUse;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is DraftUse&&(identical(other.kind, _this.kind) || other.kind == _this.kind)&&(identical(other.key, _this.key) || other.key == _this.key)&&(identical(other.action, _this.action) || other.action == _this.action)&&(identical(other.place, _this.place) || other.place == _this.place)&&(identical(other.file, _this.file) || other.file == _this.file)&&(identical(other.placed, _this.placed) || other.placed == _this.placed)&&(identical(other.off, _this.off) || other.off == _this.off));
}


@override
int get hashCode {
  final _this = this as DraftUse;
  return Object.hash(runtimeType,_this.kind,_this.key,_this.action,_this.place,_this.file,_this.placed,_this.off);
}

@override
String toString() {
  final _this = this as DraftUse;
  return 'DraftUse(kind: ${_this.kind}, key: ${_this.key}, action: ${_this.action}, place: ${_this.place}, file: ${_this.file}, placed: ${_this.placed}, off: ${_this.off})';
}


}

/// @nodoc
abstract mixin class $DraftUseCopyWith<$Res>  {
  factory $DraftUseCopyWith(DraftUse value, $Res Function(DraftUse) _then) = _$DraftUseCopyWithImpl;
@useResult
$Res call({
 DraftUseKind kind, String key, String? action, String? place, String? file, String? placed, bool off
});




}
/// @nodoc
class _$DraftUseCopyWithImpl<$Res>
    implements $DraftUseCopyWith<$Res> {
  _$DraftUseCopyWithImpl(this._self, this._then);

  final DraftUse _self;
  final $Res Function(DraftUse) _then;

/// Create a copy of DraftUse
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? kind = null,Object? key = null,Object? action = freezed,Object? place = freezed,Object? file = freezed,Object? placed = freezed,Object? off = null,}) {
  return _then(DraftUse(
kind: null == kind ? _self.kind : kind // ignore: cast_nullable_to_non_nullable
as DraftUseKind,key: null == key ? _self.key : key // ignore: cast_nullable_to_non_nullable
as String,action: freezed == action ? _self.action : action // ignore: cast_nullable_to_non_nullable
as String?,place: freezed == place ? _self.place : place // ignore: cast_nullable_to_non_nullable
as String?,file: freezed == file ? _self.file : file // ignore: cast_nullable_to_non_nullable
as String?,placed: freezed == placed ? _self.placed : placed // ignore: cast_nullable_to_non_nullable
as String?,off: null == off ? _self.off : off // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}

}



/// @nodoc


class _DraftUse implements DraftUse {
  const _DraftUse({required this.kind, required this.key, this.action, this.place, this.file, this.placed, this.off = false});
  

@override final  DraftUseKind kind;
/// The key or the pattern, or the query as it is declared.
@override final  String key;
/// The action, for [DraftUseKind.act].
@override final  String? action;
/// The page it is on, or the block of the flow; null: the menu.
@override final  String? place;
/// The HTML file that does it; null: Studio's own parts or a flow.
@override final  String? file;
/// The flow that does it when it is not the draft's own: one that a
/// block of the draft's flow places on a site
/// (`wy/<site>/dataflows/<id>`), and [place] is the placing block, then
/// the block of that flow.
@override final  String? placed;
/// An HTML file may do it only after a person allows it (its writes).
@override@JsonKey() final  bool off;

/// Create a copy of DraftUse
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$DraftUseCopyWith<_DraftUse> get copyWith => __$DraftUseCopyWithImpl<_DraftUse>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _DraftUse&&(identical(other.kind, kind) || other.kind == kind)&&(identical(other.key, key) || other.key == key)&&(identical(other.action, action) || other.action == action)&&(identical(other.place, place) || other.place == place)&&(identical(other.file, file) || other.file == file)&&(identical(other.placed, placed) || other.placed == placed)&&(identical(other.off, off) || other.off == off));
}


@override
int get hashCode {
    return Object.hash(runtimeType,kind,key,action,place,file,placed,off);
}

@override
String toString() {
    return 'DraftUse(kind: $kind, key: $key, action: $action, place: $place, file: $file, placed: $placed, off: $off)';
}


}

/// @nodoc
abstract mixin class _$DraftUseCopyWith<$Res> implements $DraftUseCopyWith<$Res> {
  factory _$DraftUseCopyWith(_DraftUse value, $Res Function(_DraftUse) _then) = __$DraftUseCopyWithImpl;
@override @useResult
$Res call({
 DraftUseKind kind, String key, String? action, String? place, String? file, String? placed, bool off
});




}
/// @nodoc
class __$DraftUseCopyWithImpl<$Res>
    implements _$DraftUseCopyWith<$Res> {
  __$DraftUseCopyWithImpl(this._self, this._then);

  final _DraftUse _self;
  final $Res Function(_DraftUse) _then;

/// Create a copy of DraftUse
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? kind = null,Object? key = null,Object? action = freezed,Object? place = freezed,Object? file = freezed,Object? placed = freezed,Object? off = null,}) {
  return _then(_DraftUse(
kind: null == kind ? _self.kind : kind // ignore: cast_nullable_to_non_nullable
as DraftUseKind,key: null == key ? _self.key : key // ignore: cast_nullable_to_non_nullable
as String,action: freezed == action ? _self.action : action // ignore: cast_nullable_to_non_nullable
as String?,place: freezed == place ? _self.place : place // ignore: cast_nullable_to_non_nullable
as String?,file: freezed == file ? _self.file : file // ignore: cast_nullable_to_non_nullable
as String?,placed: freezed == placed ? _self.placed : placed // ignore: cast_nullable_to_non_nullable
as String?,off: null == off ? _self.off : off // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}


}

// dart format on
