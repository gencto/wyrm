// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'view_project_content.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$ViewProjectContent {

/// The manifest's `id`.
 String get id;/// The manifest's `title`.
 String get title;/// The file name of the manifest among [docs].
 String get manifest;/// File name → its text: the manifest and every page's JSONL.
 IMap<String, String> get docs;
/// Create a copy of ViewProjectContent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ViewProjectContentCopyWith<ViewProjectContent> get copyWith => _$ViewProjectContentCopyWithImpl<ViewProjectContent>(this as ViewProjectContent, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as ViewProjectContent;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is ViewProjectContent&&(identical(other.id, _this.id) || other.id == _this.id)&&(identical(other.title, _this.title) || other.title == _this.title)&&(identical(other.manifest, _this.manifest) || other.manifest == _this.manifest)&&(identical(other.docs, _this.docs) || other.docs == _this.docs));
}


@override
int get hashCode {
  final _this = this as ViewProjectContent;
  return Object.hash(runtimeType,_this.id,_this.title,_this.manifest,_this.docs);
}

@override
String toString() {
  final _this = this as ViewProjectContent;
  return 'ViewProjectContent(id: ${_this.id}, title: ${_this.title}, manifest: ${_this.manifest}, docs: ${_this.docs})';
}


}

/// @nodoc
abstract mixin class $ViewProjectContentCopyWith<$Res>  {
  factory $ViewProjectContentCopyWith(ViewProjectContent value, $Res Function(ViewProjectContent) _then) = _$ViewProjectContentCopyWithImpl;
@useResult
$Res call({
 String id, String title, String manifest, IMap<String, String> docs
});




}
/// @nodoc
class _$ViewProjectContentCopyWithImpl<$Res>
    implements $ViewProjectContentCopyWith<$Res> {
  _$ViewProjectContentCopyWithImpl(this._self, this._then);

  final ViewProjectContent _self;
  final $Res Function(ViewProjectContent) _then;

/// Create a copy of ViewProjectContent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? id = null,Object? title = null,Object? manifest = null,Object? docs = null,}) {
  return _then(ViewProjectContent(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as String,title: null == title ? _self.title : title // ignore: cast_nullable_to_non_nullable
as String,manifest: null == manifest ? _self.manifest : manifest // ignore: cast_nullable_to_non_nullable
as String,docs: null == docs ? _self.docs : docs // ignore: cast_nullable_to_non_nullable
as IMap<String, String>,
  ));
}

}



/// @nodoc


class _ViewProjectContent implements ViewProjectContent {
  const _ViewProjectContent({required this.id, required this.title, required this.manifest, required this.docs});
  

/// The manifest's `id`.
@override final  String id;
/// The manifest's `title`.
@override final  String title;
/// The file name of the manifest among [docs].
@override final  String manifest;
/// File name → its text: the manifest and every page's JSONL.
@override final  IMap<String, String> docs;

/// Create a copy of ViewProjectContent
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$ViewProjectContentCopyWith<_ViewProjectContent> get copyWith => __$ViewProjectContentCopyWithImpl<_ViewProjectContent>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _ViewProjectContent&&(identical(other.id, id) || other.id == id)&&(identical(other.title, title) || other.title == title)&&(identical(other.manifest, manifest) || other.manifest == manifest)&&(identical(other.docs, docs) || other.docs == docs));
}


@override
int get hashCode {
    return Object.hash(runtimeType,id,title,manifest,docs);
}

@override
String toString() {
    return 'ViewProjectContent(id: $id, title: $title, manifest: $manifest, docs: $docs)';
}


}

/// @nodoc
abstract mixin class _$ViewProjectContentCopyWith<$Res> implements $ViewProjectContentCopyWith<$Res> {
  factory _$ViewProjectContentCopyWith(_ViewProjectContent value, $Res Function(_ViewProjectContent) _then) = __$ViewProjectContentCopyWithImpl;
@override @useResult
$Res call({
 String id, String title, String manifest, IMap<String, String> docs
});




}
/// @nodoc
class __$ViewProjectContentCopyWithImpl<$Res>
    implements _$ViewProjectContentCopyWith<$Res> {
  __$ViewProjectContentCopyWithImpl(this._self, this._then);

  final _ViewProjectContent _self;
  final $Res Function(_ViewProjectContent) _then;

/// Create a copy of ViewProjectContent
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? id = null,Object? title = null,Object? manifest = null,Object? docs = null,}) {
  return _then(_ViewProjectContent(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as String,title: null == title ? _self.title : title // ignore: cast_nullable_to_non_nullable
as String,manifest: null == manifest ? _self.manifest : manifest // ignore: cast_nullable_to_non_nullable
as String,docs: null == docs ? _self.docs : docs // ignore: cast_nullable_to_non_nullable
as IMap<String, String>,
  ));
}


}

// dart format on
