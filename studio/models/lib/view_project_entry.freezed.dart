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
 String get id;/// The manifest's `title`: the project's name.
 String get title;/// When Studio first kept it (UTC). Saving it again keeps this.
 DateTime get created;/// Free labels the list filters by.
 IList<String> get tags; String get description;/// The style guide the project names; null: Studio's.
 String? get style;/// The company groups whose people may open the published project
/// (docs/design/specs/views-builder.md, "Who may open"); empty:
/// everyone who may use the viewer. Admins always may.
 IList<String> get groups;/// The gateway roles a project kept before groups named (its old
/// `access`): while there are any, only admins open it, until its
/// details are saved with groups (or none, for everyone).
 IList<String> get legacyRoles;/// The titles of the draft's pages, in the manifest's order.
 IList<String> get pages;/// When the draft was saved last (null: at [created]) and by whom.
 DateTime? get changed; String get changedBy;/// The published versions, the first one first.
 IList<ViewVersionEntry> get versions;/// The draft differs from the last version (false with no version).
 bool get draftChanged;/// The project may set values and run actions; off: it only shows.
 bool get writes;/// Its HTML pages (ADR 0058) are drawn in a browser too (on unless a
/// person turns it off, owner 2026-12-24); off: only in Studio.
 bool get artifactsInBrowser;/// The publication was taken back: the versions stay, no viewer opens
/// them until it is published again.
 bool get withdrawn;
/// Create a copy of ViewProjectEntry
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ViewProjectEntryCopyWith<ViewProjectEntry> get copyWith => _$ViewProjectEntryCopyWithImpl<ViewProjectEntry>(this as ViewProjectEntry, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as ViewProjectEntry;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is ViewProjectEntry&&(identical(other.id, _this.id) || other.id == _this.id)&&(identical(other.title, _this.title) || other.title == _this.title)&&(identical(other.created, _this.created) || other.created == _this.created)&&const DeepCollectionEquality().equals(other.tags, _this.tags)&&(identical(other.description, _this.description) || other.description == _this.description)&&(identical(other.style, _this.style) || other.style == _this.style)&&const DeepCollectionEquality().equals(other.groups, _this.groups)&&const DeepCollectionEquality().equals(other.legacyRoles, _this.legacyRoles)&&const DeepCollectionEquality().equals(other.pages, _this.pages)&&(identical(other.changed, _this.changed) || other.changed == _this.changed)&&(identical(other.changedBy, _this.changedBy) || other.changedBy == _this.changedBy)&&const DeepCollectionEquality().equals(other.versions, _this.versions)&&(identical(other.draftChanged, _this.draftChanged) || other.draftChanged == _this.draftChanged)&&(identical(other.writes, _this.writes) || other.writes == _this.writes)&&(identical(other.artifactsInBrowser, _this.artifactsInBrowser) || other.artifactsInBrowser == _this.artifactsInBrowser)&&(identical(other.withdrawn, _this.withdrawn) || other.withdrawn == _this.withdrawn));
}


@override
int get hashCode {
  final _this = this as ViewProjectEntry;
  return Object.hash(runtimeType,_this.id,_this.title,_this.created,const DeepCollectionEquality().hash(_this.tags),_this.description,_this.style,const DeepCollectionEquality().hash(_this.groups),const DeepCollectionEquality().hash(_this.legacyRoles),const DeepCollectionEquality().hash(_this.pages),_this.changed,_this.changedBy,const DeepCollectionEquality().hash(_this.versions),_this.draftChanged,_this.writes,_this.artifactsInBrowser,_this.withdrawn);
}

@override
String toString() {
  final _this = this as ViewProjectEntry;
  return 'ViewProjectEntry(id: ${_this.id}, title: ${_this.title}, created: ${_this.created}, tags: ${_this.tags}, description: ${_this.description}, style: ${_this.style}, groups: ${_this.groups}, legacyRoles: ${_this.legacyRoles}, pages: ${_this.pages}, changed: ${_this.changed}, changedBy: ${_this.changedBy}, versions: ${_this.versions}, draftChanged: ${_this.draftChanged}, writes: ${_this.writes}, artifactsInBrowser: ${_this.artifactsInBrowser}, withdrawn: ${_this.withdrawn})';
}


}

/// @nodoc
abstract mixin class $ViewProjectEntryCopyWith<$Res>  {
  factory $ViewProjectEntryCopyWith(ViewProjectEntry value, $Res Function(ViewProjectEntry) _then) = _$ViewProjectEntryCopyWithImpl;
@useResult
$Res call({
 String id, String title, DateTime created, IList<String> tags, String description, String? style, IList<String> groups, IList<String> legacyRoles, IList<String> pages, DateTime? changed, String changedBy, IList<ViewVersionEntry> versions, bool draftChanged, bool writes, bool artifactsInBrowser, bool withdrawn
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
@pragma('vm:prefer-inline') @override $Res call({Object? id = null,Object? title = null,Object? created = null,Object? tags = null,Object? description = null,Object? style = freezed,Object? groups = null,Object? legacyRoles = null,Object? pages = null,Object? changed = freezed,Object? changedBy = null,Object? versions = null,Object? draftChanged = null,Object? writes = null,Object? artifactsInBrowser = null,Object? withdrawn = null,}) {
  return _then(ViewProjectEntry(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as String,title: null == title ? _self.title : title // ignore: cast_nullable_to_non_nullable
as String,created: null == created ? _self.created : created // ignore: cast_nullable_to_non_nullable
as DateTime,tags: null == tags ? _self.tags : tags // ignore: cast_nullable_to_non_nullable
as IList<String>,description: null == description ? _self.description : description // ignore: cast_nullable_to_non_nullable
as String,style: freezed == style ? _self.style : style // ignore: cast_nullable_to_non_nullable
as String?,groups: null == groups ? _self.groups : groups // ignore: cast_nullable_to_non_nullable
as IList<String>,legacyRoles: null == legacyRoles ? _self.legacyRoles : legacyRoles // ignore: cast_nullable_to_non_nullable
as IList<String>,pages: null == pages ? _self.pages : pages // ignore: cast_nullable_to_non_nullable
as IList<String>,changed: freezed == changed ? _self.changed : changed // ignore: cast_nullable_to_non_nullable
as DateTime?,changedBy: null == changedBy ? _self.changedBy : changedBy // ignore: cast_nullable_to_non_nullable
as String,versions: null == versions ? _self.versions : versions // ignore: cast_nullable_to_non_nullable
as IList<ViewVersionEntry>,draftChanged: null == draftChanged ? _self.draftChanged : draftChanged // ignore: cast_nullable_to_non_nullable
as bool,writes: null == writes ? _self.writes : writes // ignore: cast_nullable_to_non_nullable
as bool,artifactsInBrowser: null == artifactsInBrowser ? _self.artifactsInBrowser : artifactsInBrowser // ignore: cast_nullable_to_non_nullable
as bool,withdrawn: null == withdrawn ? _self.withdrawn : withdrawn // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}

}



/// @nodoc


class _ViewProjectEntry extends ViewProjectEntry {
  const _ViewProjectEntry({required this.id, required this.title, required this.created, this.tags = const IListConst([]), this.description = '', this.style, this.groups = const IListConst([]), this.legacyRoles = const IListConst([]), this.pages = const IListConst([]), this.changed, this.changedBy = '', this.versions = const IListConst([]), this.draftChanged = false, this.writes = false, this.artifactsInBrowser = artifactsInBrowserDefault, this.withdrawn = false}): super._();
  

/// The manifest's `id`.
@override final  String id;
/// The manifest's `title`: the project's name.
@override final  String title;
/// When Studio first kept it (UTC). Saving it again keeps this.
@override final  DateTime created;
/// Free labels the list filters by.
@override@JsonKey() final  IList<String> tags;
@override@JsonKey() final  String description;
/// The style guide the project names; null: Studio's.
@override final  String? style;
/// The company groups whose people may open the published project
/// (docs/design/specs/views-builder.md, "Who may open"); empty:
/// everyone who may use the viewer. Admins always may.
@override@JsonKey() final  IList<String> groups;
/// The gateway roles a project kept before groups named (its old
/// `access`): while there are any, only admins open it, until its
/// details are saved with groups (or none, for everyone).
@override@JsonKey() final  IList<String> legacyRoles;
/// The titles of the draft's pages, in the manifest's order.
@override@JsonKey() final  IList<String> pages;
/// When the draft was saved last (null: at [created]) and by whom.
@override final  DateTime? changed;
@override@JsonKey() final  String changedBy;
/// The published versions, the first one first.
@override@JsonKey() final  IList<ViewVersionEntry> versions;
/// The draft differs from the last version (false with no version).
@override@JsonKey() final  bool draftChanged;
/// The project may set values and run actions; off: it only shows.
@override@JsonKey() final  bool writes;
/// Its HTML pages (ADR 0058) are drawn in a browser too (on unless a
/// person turns it off, owner 2026-12-24); off: only in Studio.
@override@JsonKey() final  bool artifactsInBrowser;
/// The publication was taken back: the versions stay, no viewer opens
/// them until it is published again.
@override@JsonKey() final  bool withdrawn;

/// Create a copy of ViewProjectEntry
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$ViewProjectEntryCopyWith<_ViewProjectEntry> get copyWith => __$ViewProjectEntryCopyWithImpl<_ViewProjectEntry>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _ViewProjectEntry&&(identical(other.id, id) || other.id == id)&&(identical(other.title, title) || other.title == title)&&(identical(other.created, created) || other.created == created)&&const DeepCollectionEquality().equals(other.tags, tags)&&(identical(other.description, description) || other.description == description)&&(identical(other.style, style) || other.style == style)&&const DeepCollectionEquality().equals(other.groups, groups)&&const DeepCollectionEquality().equals(other.legacyRoles, legacyRoles)&&const DeepCollectionEquality().equals(other.pages, pages)&&(identical(other.changed, changed) || other.changed == changed)&&(identical(other.changedBy, changedBy) || other.changedBy == changedBy)&&const DeepCollectionEquality().equals(other.versions, versions)&&(identical(other.draftChanged, draftChanged) || other.draftChanged == draftChanged)&&(identical(other.writes, writes) || other.writes == writes)&&(identical(other.artifactsInBrowser, artifactsInBrowser) || other.artifactsInBrowser == artifactsInBrowser)&&(identical(other.withdrawn, withdrawn) || other.withdrawn == withdrawn));
}


@override
int get hashCode {
    return Object.hash(runtimeType,id,title,created,const DeepCollectionEquality().hash(tags),description,style,const DeepCollectionEquality().hash(groups),const DeepCollectionEquality().hash(legacyRoles),const DeepCollectionEquality().hash(pages),changed,changedBy,const DeepCollectionEquality().hash(versions),draftChanged,writes,artifactsInBrowser,withdrawn);
}

@override
String toString() {
    return 'ViewProjectEntry(id: $id, title: $title, created: $created, tags: $tags, description: $description, style: $style, groups: $groups, legacyRoles: $legacyRoles, pages: $pages, changed: $changed, changedBy: $changedBy, versions: $versions, draftChanged: $draftChanged, writes: $writes, artifactsInBrowser: $artifactsInBrowser, withdrawn: $withdrawn)';
}


}

/// @nodoc
abstract mixin class _$ViewProjectEntryCopyWith<$Res> implements $ViewProjectEntryCopyWith<$Res> {
  factory _$ViewProjectEntryCopyWith(_ViewProjectEntry value, $Res Function(_ViewProjectEntry) _then) = __$ViewProjectEntryCopyWithImpl;
@override @useResult
$Res call({
 String id, String title, DateTime created, IList<String> tags, String description, String? style, IList<String> groups, IList<String> legacyRoles, IList<String> pages, DateTime? changed, String changedBy, IList<ViewVersionEntry> versions, bool draftChanged, bool writes, bool artifactsInBrowser, bool withdrawn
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
@override @pragma('vm:prefer-inline') $Res call({Object? id = null,Object? title = null,Object? created = null,Object? tags = null,Object? description = null,Object? style = freezed,Object? groups = null,Object? legacyRoles = null,Object? pages = null,Object? changed = freezed,Object? changedBy = null,Object? versions = null,Object? draftChanged = null,Object? writes = null,Object? artifactsInBrowser = null,Object? withdrawn = null,}) {
  return _then(_ViewProjectEntry(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as String,title: null == title ? _self.title : title // ignore: cast_nullable_to_non_nullable
as String,created: null == created ? _self.created : created // ignore: cast_nullable_to_non_nullable
as DateTime,tags: null == tags ? _self.tags : tags // ignore: cast_nullable_to_non_nullable
as IList<String>,description: null == description ? _self.description : description // ignore: cast_nullable_to_non_nullable
as String,style: freezed == style ? _self.style : style // ignore: cast_nullable_to_non_nullable
as String?,groups: null == groups ? _self.groups : groups // ignore: cast_nullable_to_non_nullable
as IList<String>,legacyRoles: null == legacyRoles ? _self.legacyRoles : legacyRoles // ignore: cast_nullable_to_non_nullable
as IList<String>,pages: null == pages ? _self.pages : pages // ignore: cast_nullable_to_non_nullable
as IList<String>,changed: freezed == changed ? _self.changed : changed // ignore: cast_nullable_to_non_nullable
as DateTime?,changedBy: null == changedBy ? _self.changedBy : changedBy // ignore: cast_nullable_to_non_nullable
as String,versions: null == versions ? _self.versions : versions // ignore: cast_nullable_to_non_nullable
as IList<ViewVersionEntry>,draftChanged: null == draftChanged ? _self.draftChanged : draftChanged // ignore: cast_nullable_to_non_nullable
as bool,writes: null == writes ? _self.writes : writes // ignore: cast_nullable_to_non_nullable
as bool,artifactsInBrowser: null == artifactsInBrowser ? _self.artifactsInBrowser : artifactsInBrowser // ignore: cast_nullable_to_non_nullable
as bool,withdrawn: null == withdrawn ? _self.withdrawn : withdrawn // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}


}

// dart format on
