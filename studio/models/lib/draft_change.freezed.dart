// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'draft_change.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$DraftChange {

/// The hash of the manifest.
 Object? get base;



@override
bool operator ==(Object other) {
  final _this = this as DraftChange;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is DraftChange&&const DeepCollectionEquality().equals(other.base, _this.base));
}


@override
int get hashCode {
  final _this = this as DraftChange;
  return Object.hash(runtimeType,const DeepCollectionEquality().hash(_this.base));
}

@override
String toString() {
  final _this = this as DraftChange;
  return 'DraftChange(base: ${_this.base})';
}


}

/// @nodoc
class $DraftChangeCopyWith<$Res>  {
$DraftChangeCopyWith(DraftChange _, $Res Function(DraftChange) __);
}



/// @nodoc


class ProjectDraftChange implements DraftChange {
  const ProjectDraftChange({this.base, this.title, this.description, this.tags, this.style, this.home, this.nav});
  

/// The hash of the manifest.
@override final  String? base;
 final  String? title;
 final  String? description;
 final  IList<String>? tags;
/// The style guide's id; empty: none.
 final  String? style;
/// The page shown first.
 final  String? home;
/// The menu, as the manifest writes it.
 final  JsonList? nav;

/// Create a copy of DraftChange
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ProjectDraftChangeCopyWith<ProjectDraftChange> get copyWith => _$ProjectDraftChangeCopyWithImpl<ProjectDraftChange>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ProjectDraftChange&&(identical(other.base, base) || other.base == base)&&(identical(other.title, title) || other.title == title)&&(identical(other.description, description) || other.description == description)&&const DeepCollectionEquality().equals(other.tags, tags)&&(identical(other.style, style) || other.style == style)&&(identical(other.home, home) || other.home == home)&&(identical(other.nav, nav) || other.nav == nav));
}


@override
int get hashCode {
    return Object.hash(runtimeType,base,title,description,const DeepCollectionEquality().hash(tags),style,home,nav);
}

@override
String toString() {
    return 'DraftChange.project(base: $base, title: $title, description: $description, tags: $tags, style: $style, home: $home, nav: $nav)';
}


}

/// @nodoc
abstract mixin class $ProjectDraftChangeCopyWith<$Res> implements $DraftChangeCopyWith<$Res> {
  factory $ProjectDraftChangeCopyWith(ProjectDraftChange value, $Res Function(ProjectDraftChange) _then) = _$ProjectDraftChangeCopyWithImpl;
@useResult
$Res call({
 String? base, String? title, String? description, IList<String>? tags, String? style, String? home, JsonList? nav
});




}
/// @nodoc
class _$ProjectDraftChangeCopyWithImpl<$Res>
    implements $ProjectDraftChangeCopyWith<$Res> {
  _$ProjectDraftChangeCopyWithImpl(this._self, this._then);

  final ProjectDraftChange _self;
  final $Res Function(ProjectDraftChange) _then;

/// Create a copy of DraftChange
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? base = freezed,Object? title = freezed,Object? description = freezed,Object? tags = freezed,Object? style = freezed,Object? home = freezed,Object? nav = freezed,}) {
  return _then(ProjectDraftChange(
base: freezed == base ? _self.base : base // ignore: cast_nullable_to_non_nullable
as String?,title: freezed == title ? _self.title : title // ignore: cast_nullable_to_non_nullable
as String?,description: freezed == description ? _self.description : description // ignore: cast_nullable_to_non_nullable
as String?,tags: freezed == tags ? _self.tags : tags // ignore: cast_nullable_to_non_nullable
as IList<String>?,style: freezed == style ? _self.style : style // ignore: cast_nullable_to_non_nullable
as String?,home: freezed == home ? _self.home : home // ignore: cast_nullable_to_non_nullable
as String?,nav: freezed == nav ? _self.nav : nav // ignore: cast_nullable_to_non_nullable
as JsonList?,
  ));
}


}

/// @nodoc


class PageDraftChange implements DraftChange {
  const PageDraftChange({required this.page, required this.title, required this.doc, this.base});
  

 final  String page;
 final  String title;
/// Its A2UI messages, one line each, as a project keeps them.
 final  String doc;
@override final  String? base;

/// Create a copy of DraftChange
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$PageDraftChangeCopyWith<PageDraftChange> get copyWith => _$PageDraftChangeCopyWithImpl<PageDraftChange>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PageDraftChange&&(identical(other.page, page) || other.page == page)&&(identical(other.title, title) || other.title == title)&&(identical(other.doc, doc) || other.doc == doc)&&(identical(other.base, base) || other.base == base));
}


@override
int get hashCode {
    return Object.hash(runtimeType,page,title,doc,base);
}

@override
String toString() {
    return 'DraftChange.page(page: $page, title: $title, doc: $doc, base: $base)';
}


}

/// @nodoc
abstract mixin class $PageDraftChangeCopyWith<$Res> implements $DraftChangeCopyWith<$Res> {
  factory $PageDraftChangeCopyWith(PageDraftChange value, $Res Function(PageDraftChange) _then) = _$PageDraftChangeCopyWithImpl;
@useResult
$Res call({
 String page, String title, String doc, String? base
});




}
/// @nodoc
class _$PageDraftChangeCopyWithImpl<$Res>
    implements $PageDraftChangeCopyWith<$Res> {
  _$PageDraftChangeCopyWithImpl(this._self, this._then);

  final PageDraftChange _self;
  final $Res Function(PageDraftChange) _then;

/// Create a copy of DraftChange
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? page = null,Object? title = null,Object? doc = null,Object? base = freezed,}) {
  return _then(PageDraftChange(
page: null == page ? _self.page : page // ignore: cast_nullable_to_non_nullable
as String,title: null == title ? _self.title : title // ignore: cast_nullable_to_non_nullable
as String,doc: null == doc ? _self.doc : doc // ignore: cast_nullable_to_non_nullable
as String,base: freezed == base ? _self.base : base // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}


}

/// @nodoc


class ArtifactDraftChange implements DraftChange {
  const ArtifactDraftChange({required this.file, required this.title, required this.html, required this.reads, this.writes = const IListConst([]), this.queries = const IListConst([]), this.base});
  

 final  String file;
 final  String title;
 final  String html;
/// The keys it reads, those it would write, and the DQL queries it asks.
 final  IList<String> reads;
@JsonKey() final  IList<String> writes;
@JsonKey() final  IList<String> queries;
@override final  String? base;

/// Create a copy of DraftChange
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ArtifactDraftChangeCopyWith<ArtifactDraftChange> get copyWith => _$ArtifactDraftChangeCopyWithImpl<ArtifactDraftChange>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ArtifactDraftChange&&(identical(other.file, file) || other.file == file)&&(identical(other.title, title) || other.title == title)&&(identical(other.html, html) || other.html == html)&&const DeepCollectionEquality().equals(other.reads, reads)&&const DeepCollectionEquality().equals(other.writes, writes)&&const DeepCollectionEquality().equals(other.queries, queries)&&(identical(other.base, base) || other.base == base));
}


@override
int get hashCode {
    return Object.hash(runtimeType,file,title,html,const DeepCollectionEquality().hash(reads),const DeepCollectionEquality().hash(writes),const DeepCollectionEquality().hash(queries),base);
}

@override
String toString() {
    return 'DraftChange.artifact(file: $file, title: $title, html: $html, reads: $reads, writes: $writes, queries: $queries, base: $base)';
}


}

/// @nodoc
abstract mixin class $ArtifactDraftChangeCopyWith<$Res> implements $DraftChangeCopyWith<$Res> {
  factory $ArtifactDraftChangeCopyWith(ArtifactDraftChange value, $Res Function(ArtifactDraftChange) _then) = _$ArtifactDraftChangeCopyWithImpl;
@useResult
$Res call({
 String file, String title, String html, IList<String> reads, IList<String> writes, IList<String> queries, String? base
});




}
/// @nodoc
class _$ArtifactDraftChangeCopyWithImpl<$Res>
    implements $ArtifactDraftChangeCopyWith<$Res> {
  _$ArtifactDraftChangeCopyWithImpl(this._self, this._then);

  final ArtifactDraftChange _self;
  final $Res Function(ArtifactDraftChange) _then;

/// Create a copy of DraftChange
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? file = null,Object? title = null,Object? html = null,Object? reads = null,Object? writes = null,Object? queries = null,Object? base = freezed,}) {
  return _then(ArtifactDraftChange(
file: null == file ? _self.file : file // ignore: cast_nullable_to_non_nullable
as String,title: null == title ? _self.title : title // ignore: cast_nullable_to_non_nullable
as String,html: null == html ? _self.html : html // ignore: cast_nullable_to_non_nullable
as String,reads: null == reads ? _self.reads : reads // ignore: cast_nullable_to_non_nullable
as IList<String>,writes: null == writes ? _self.writes : writes // ignore: cast_nullable_to_non_nullable
as IList<String>,queries: null == queries ? _self.queries : queries // ignore: cast_nullable_to_non_nullable
as IList<String>,base: freezed == base ? _self.base : base // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}


}

/// @nodoc


class FlowDraftChange implements DraftChange {
  const FlowDraftChange({required this.id, required this.def, this.base});
  

 final  String id;
 final  JsonMap def;
/// The version it was made from.
@override final  int? base;

/// Create a copy of DraftChange
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$FlowDraftChangeCopyWith<FlowDraftChange> get copyWith => _$FlowDraftChangeCopyWithImpl<FlowDraftChange>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is FlowDraftChange&&(identical(other.id, id) || other.id == id)&&(identical(other.def, def) || other.def == def)&&(identical(other.base, base) || other.base == base));
}


@override
int get hashCode {
    return Object.hash(runtimeType,id,def,base);
}

@override
String toString() {
    return 'DraftChange.flow(id: $id, def: $def, base: $base)';
}


}

/// @nodoc
abstract mixin class $FlowDraftChangeCopyWith<$Res> implements $DraftChangeCopyWith<$Res> {
  factory $FlowDraftChangeCopyWith(FlowDraftChange value, $Res Function(FlowDraftChange) _then) = _$FlowDraftChangeCopyWithImpl;
@useResult
$Res call({
 String id, JsonMap def, int? base
});




}
/// @nodoc
class _$FlowDraftChangeCopyWithImpl<$Res>
    implements $FlowDraftChangeCopyWith<$Res> {
  _$FlowDraftChangeCopyWithImpl(this._self, this._then);

  final FlowDraftChange _self;
  final $Res Function(FlowDraftChange) _then;

/// Create a copy of DraftChange
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? id = null,Object? def = null,Object? base = freezed,}) {
  return _then(FlowDraftChange(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as String,def: null == def ? _self.def : def // ignore: cast_nullable_to_non_nullable
as JsonMap,base: freezed == base ? _self.base : base // ignore: cast_nullable_to_non_nullable
as int?,
  ));
}


}

// dart format on
