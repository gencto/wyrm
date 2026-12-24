// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'view_project_meta.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$ViewProjectMeta {

/// The project's name.
 String get title;/// Free labels the list filters by.
 IList<String> get tags; String get description;/// The style guide the project names; null: Studio's.
 String? get style;/// The company groups whose people may open the published project;
/// empty: everyone who may use the viewer. Admins always may.
 IList<String> get groups;/// The project may set values and run actions; off: it only shows.
 bool get writes;/// Its HTML pages (ADR 0058) are drawn in a browser too (on unless a
/// person turns it off, owner 2026-12-24); off: only in Studio.
 bool get artifactsInBrowser;
/// Create a copy of ViewProjectMeta
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ViewProjectMetaCopyWith<ViewProjectMeta> get copyWith => _$ViewProjectMetaCopyWithImpl<ViewProjectMeta>(this as ViewProjectMeta, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as ViewProjectMeta;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is ViewProjectMeta&&(identical(other.title, _this.title) || other.title == _this.title)&&const DeepCollectionEquality().equals(other.tags, _this.tags)&&(identical(other.description, _this.description) || other.description == _this.description)&&(identical(other.style, _this.style) || other.style == _this.style)&&const DeepCollectionEquality().equals(other.groups, _this.groups)&&(identical(other.writes, _this.writes) || other.writes == _this.writes)&&(identical(other.artifactsInBrowser, _this.artifactsInBrowser) || other.artifactsInBrowser == _this.artifactsInBrowser));
}


@override
int get hashCode {
  final _this = this as ViewProjectMeta;
  return Object.hash(runtimeType,_this.title,const DeepCollectionEquality().hash(_this.tags),_this.description,_this.style,const DeepCollectionEquality().hash(_this.groups),_this.writes,_this.artifactsInBrowser);
}

@override
String toString() {
  final _this = this as ViewProjectMeta;
  return 'ViewProjectMeta(title: ${_this.title}, tags: ${_this.tags}, description: ${_this.description}, style: ${_this.style}, groups: ${_this.groups}, writes: ${_this.writes}, artifactsInBrowser: ${_this.artifactsInBrowser})';
}


}

/// @nodoc
abstract mixin class $ViewProjectMetaCopyWith<$Res>  {
  factory $ViewProjectMetaCopyWith(ViewProjectMeta value, $Res Function(ViewProjectMeta) _then) = _$ViewProjectMetaCopyWithImpl;
@useResult
$Res call({
 String title, IList<String> tags, String description, String? style, IList<String> groups, bool writes, bool artifactsInBrowser
});




}
/// @nodoc
class _$ViewProjectMetaCopyWithImpl<$Res>
    implements $ViewProjectMetaCopyWith<$Res> {
  _$ViewProjectMetaCopyWithImpl(this._self, this._then);

  final ViewProjectMeta _self;
  final $Res Function(ViewProjectMeta) _then;

/// Create a copy of ViewProjectMeta
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? title = null,Object? tags = null,Object? description = null,Object? style = freezed,Object? groups = null,Object? writes = null,Object? artifactsInBrowser = null,}) {
  return _then(ViewProjectMeta(
title: null == title ? _self.title : title // ignore: cast_nullable_to_non_nullable
as String,tags: null == tags ? _self.tags : tags // ignore: cast_nullable_to_non_nullable
as IList<String>,description: null == description ? _self.description : description // ignore: cast_nullable_to_non_nullable
as String,style: freezed == style ? _self.style : style // ignore: cast_nullable_to_non_nullable
as String?,groups: null == groups ? _self.groups : groups // ignore: cast_nullable_to_non_nullable
as IList<String>,writes: null == writes ? _self.writes : writes // ignore: cast_nullable_to_non_nullable
as bool,artifactsInBrowser: null == artifactsInBrowser ? _self.artifactsInBrowser : artifactsInBrowser // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}

}



/// @nodoc


class _ViewProjectMeta implements ViewProjectMeta {
  const _ViewProjectMeta({required this.title, this.tags = const IListConst([]), this.description = '', this.style, this.groups = const IListConst([]), this.writes = false, this.artifactsInBrowser = artifactsInBrowserDefault});
  

/// The project's name.
@override final  String title;
/// Free labels the list filters by.
@override@JsonKey() final  IList<String> tags;
@override@JsonKey() final  String description;
/// The style guide the project names; null: Studio's.
@override final  String? style;
/// The company groups whose people may open the published project;
/// empty: everyone who may use the viewer. Admins always may.
@override@JsonKey() final  IList<String> groups;
/// The project may set values and run actions; off: it only shows.
@override@JsonKey() final  bool writes;
/// Its HTML pages (ADR 0058) are drawn in a browser too (on unless a
/// person turns it off, owner 2026-12-24); off: only in Studio.
@override@JsonKey() final  bool artifactsInBrowser;

/// Create a copy of ViewProjectMeta
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$ViewProjectMetaCopyWith<_ViewProjectMeta> get copyWith => __$ViewProjectMetaCopyWithImpl<_ViewProjectMeta>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _ViewProjectMeta&&(identical(other.title, title) || other.title == title)&&const DeepCollectionEquality().equals(other.tags, tags)&&(identical(other.description, description) || other.description == description)&&(identical(other.style, style) || other.style == style)&&const DeepCollectionEquality().equals(other.groups, groups)&&(identical(other.writes, writes) || other.writes == writes)&&(identical(other.artifactsInBrowser, artifactsInBrowser) || other.artifactsInBrowser == artifactsInBrowser));
}


@override
int get hashCode {
    return Object.hash(runtimeType,title,const DeepCollectionEquality().hash(tags),description,style,const DeepCollectionEquality().hash(groups),writes,artifactsInBrowser);
}

@override
String toString() {
    return 'ViewProjectMeta(title: $title, tags: $tags, description: $description, style: $style, groups: $groups, writes: $writes, artifactsInBrowser: $artifactsInBrowser)';
}


}

/// @nodoc
abstract mixin class _$ViewProjectMetaCopyWith<$Res> implements $ViewProjectMetaCopyWith<$Res> {
  factory _$ViewProjectMetaCopyWith(_ViewProjectMeta value, $Res Function(_ViewProjectMeta) _then) = __$ViewProjectMetaCopyWithImpl;
@override @useResult
$Res call({
 String title, IList<String> tags, String description, String? style, IList<String> groups, bool writes, bool artifactsInBrowser
});




}
/// @nodoc
class __$ViewProjectMetaCopyWithImpl<$Res>
    implements _$ViewProjectMetaCopyWith<$Res> {
  __$ViewProjectMetaCopyWithImpl(this._self, this._then);

  final _ViewProjectMeta _self;
  final $Res Function(_ViewProjectMeta) _then;

/// Create a copy of ViewProjectMeta
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? title = null,Object? tags = null,Object? description = null,Object? style = freezed,Object? groups = null,Object? writes = null,Object? artifactsInBrowser = null,}) {
  return _then(_ViewProjectMeta(
title: null == title ? _self.title : title // ignore: cast_nullable_to_non_nullable
as String,tags: null == tags ? _self.tags : tags // ignore: cast_nullable_to_non_nullable
as IList<String>,description: null == description ? _self.description : description // ignore: cast_nullable_to_non_nullable
as String,style: freezed == style ? _self.style : style // ignore: cast_nullable_to_non_nullable
as String?,groups: null == groups ? _self.groups : groups // ignore: cast_nullable_to_non_nullable
as IList<String>,writes: null == writes ? _self.writes : writes // ignore: cast_nullable_to_non_nullable
as bool,artifactsInBrowser: null == artifactsInBrowser ? _self.artifactsInBrowser : artifactsInBrowser // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}


}

// dart format on
