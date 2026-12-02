// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'view_project_entry.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$ViewProjectEntry {

/// The manifest's `id`.
 String get id;/// The manifest's `title`.
 String get title;/// When Studio first kept it (UTC). Saving it again keeps this.
 DateTime get created;
/// Create a copy of ViewProjectEntry
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ViewProjectEntryCopyWith<ViewProjectEntry> get copyWith => _$ViewProjectEntryCopyWithImpl<ViewProjectEntry>(this as ViewProjectEntry, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as ViewProjectEntry;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is ViewProjectEntry&&(identical(other.id, _this.id) || other.id == _this.id)&&(identical(other.title, _this.title) || other.title == _this.title)&&(identical(other.created, _this.created) || other.created == _this.created));
}


@override
int get hashCode {
  final _this = this as ViewProjectEntry;
  return Object.hash(runtimeType,_this.id,_this.title,_this.created);
}

@override
String toString() {
  final _this = this as ViewProjectEntry;
  return 'ViewProjectEntry(id: ${_this.id}, title: ${_this.title}, created: ${_this.created})';
}


}

/// @nodoc
abstract mixin class $ViewProjectEntryCopyWith<$Res>  {
  factory $ViewProjectEntryCopyWith(ViewProjectEntry value, $Res Function(ViewProjectEntry) _then) = _$ViewProjectEntryCopyWithImpl;
@useResult
$Res call({
 String id, String title, DateTime created
});




}
/// @nodoc
class _$ViewProjectEntryCopyWithImpl<$Res>
    implements $ViewProjectEntryCopyWith<$Res> {
  _$ViewProjectEntryCopyWithImpl(this._self, this._then);

  final ViewProjectEntry _self;
  final $Res Function(ViewProjectEntry) _then;

/// Create a copy of ViewProjectEntry
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? id = null,Object? title = null,Object? created = null,}) {
  return _then(ViewProjectEntry(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as String,title: null == title ? _self.title : title // ignore: cast_nullable_to_non_nullable
as String,created: null == created ? _self.created : created // ignore: cast_nullable_to_non_nullable
as DateTime,
  ));
}

}



/// @nodoc


class _ViewProjectEntry implements ViewProjectEntry {
  const _ViewProjectEntry({required this.id, required this.title, required this.created});
  

/// The manifest's `id`.
@override final  String id;
/// The manifest's `title`.
@override final  String title;
/// When Studio first kept it (UTC). Saving it again keeps this.
@override final  DateTime created;

/// Create a copy of ViewProjectEntry
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$ViewProjectEntryCopyWith<_ViewProjectEntry> get copyWith => __$ViewProjectEntryCopyWithImpl<_ViewProjectEntry>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _ViewProjectEntry&&(identical(other.id, id) || other.id == id)&&(identical(other.title, title) || other.title == title)&&(identical(other.created, created) || other.created == created));
}


@override
int get hashCode {
    return Object.hash(runtimeType,id,title,created);
}

@override
String toString() {
    return 'ViewProjectEntry(id: $id, title: $title, created: $created)';
}


}

/// @nodoc
abstract mixin class _$ViewProjectEntryCopyWith<$Res> implements $ViewProjectEntryCopyWith<$Res> {
  factory _$ViewProjectEntryCopyWith(_ViewProjectEntry value, $Res Function(_ViewProjectEntry) _then) = __$ViewProjectEntryCopyWithImpl;
@override @useResult
$Res call({
 String id, String title, DateTime created
});




}
/// @nodoc
class __$ViewProjectEntryCopyWithImpl<$Res>
    implements _$ViewProjectEntryCopyWith<$Res> {
  __$ViewProjectEntryCopyWithImpl(this._self, this._then);

  final _ViewProjectEntry _self;
  final $Res Function(_ViewProjectEntry) _then;

/// Create a copy of ViewProjectEntry
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? id = null,Object? title = null,Object? created = null,}) {
  return _then(_ViewProjectEntry(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as String,title: null == title ? _self.title : title // ignore: cast_nullable_to_non_nullable
as String,created: null == created ? _self.created : created // ignore: cast_nullable_to_non_nullable
as DateTime,
  ));
}


}

// dart format on
