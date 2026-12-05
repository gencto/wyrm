// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'view_editor_state.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$ViewEditorState {

/// The id of the project being edited; null: the editor is closed.
 String? get project;/// The file of its manifest among [docs].
 String? get manifest;/// The draft: file name → text (the manifest and every page).
 IMap<String, String> get docs;/// The id of the page on the stage.
 String? get page;/// The id of the part picked on the stage.
 String? get selected;/// The entry picked in *Menu*: `2` or `2/0` (`MenuPath`).
 String? get menuPicked;/// The drafts before each edit, the last one last; and those undone.
 IList<IMap<String, String>> get undo; IList<IMap<String, String>> get redo;/// The width the stage shows and a cell's width is set at.
 ViewCellWidth get width;
/// Create a copy of ViewEditorState
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ViewEditorStateCopyWith<ViewEditorState> get copyWith => _$ViewEditorStateCopyWithImpl<ViewEditorState>(this as ViewEditorState, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as ViewEditorState;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is ViewEditorState&&(identical(other.project, _this.project) || other.project == _this.project)&&(identical(other.manifest, _this.manifest) || other.manifest == _this.manifest)&&(identical(other.docs, _this.docs) || other.docs == _this.docs)&&(identical(other.page, _this.page) || other.page == _this.page)&&(identical(other.selected, _this.selected) || other.selected == _this.selected)&&(identical(other.menuPicked, _this.menuPicked) || other.menuPicked == _this.menuPicked)&&const DeepCollectionEquality().equals(other.undo, _this.undo)&&const DeepCollectionEquality().equals(other.redo, _this.redo)&&(identical(other.width, _this.width) || other.width == _this.width));
}


@override
int get hashCode {
  final _this = this as ViewEditorState;
  return Object.hash(runtimeType,_this.project,_this.manifest,_this.docs,_this.page,_this.selected,_this.menuPicked,const DeepCollectionEquality().hash(_this.undo),const DeepCollectionEquality().hash(_this.redo),_this.width);
}

@override
String toString() {
  final _this = this as ViewEditorState;
  return 'ViewEditorState(project: ${_this.project}, manifest: ${_this.manifest}, docs: ${_this.docs}, page: ${_this.page}, selected: ${_this.selected}, menuPicked: ${_this.menuPicked}, undo: ${_this.undo}, redo: ${_this.redo}, width: ${_this.width})';
}


}

/// @nodoc
abstract mixin class $ViewEditorStateCopyWith<$Res>  {
  factory $ViewEditorStateCopyWith(ViewEditorState value, $Res Function(ViewEditorState) _then) = _$ViewEditorStateCopyWithImpl;
@useResult
$Res call({
 String? project, String? manifest, IMap<String, String> docs, String? page, String? selected, String? menuPicked, IList<IMap<String, String>> undo, IList<IMap<String, String>> redo, ViewCellWidth width
});




}
/// @nodoc
class _$ViewEditorStateCopyWithImpl<$Res>
    implements $ViewEditorStateCopyWith<$Res> {
  _$ViewEditorStateCopyWithImpl(this._self, this._then);

  final ViewEditorState _self;
  final $Res Function(ViewEditorState) _then;

/// Create a copy of ViewEditorState
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? project = freezed,Object? manifest = freezed,Object? docs = null,Object? page = freezed,Object? selected = freezed,Object? menuPicked = freezed,Object? undo = null,Object? redo = null,Object? width = null,}) {
  return _then(ViewEditorState(
project: freezed == project ? _self.project : project // ignore: cast_nullable_to_non_nullable
as String?,manifest: freezed == manifest ? _self.manifest : manifest // ignore: cast_nullable_to_non_nullable
as String?,docs: null == docs ? _self.docs : docs // ignore: cast_nullable_to_non_nullable
as IMap<String, String>,page: freezed == page ? _self.page : page // ignore: cast_nullable_to_non_nullable
as String?,selected: freezed == selected ? _self.selected : selected // ignore: cast_nullable_to_non_nullable
as String?,menuPicked: freezed == menuPicked ? _self.menuPicked : menuPicked // ignore: cast_nullable_to_non_nullable
as String?,undo: null == undo ? _self.undo : undo // ignore: cast_nullable_to_non_nullable
as IList<IMap<String, String>>,redo: null == redo ? _self.redo : redo // ignore: cast_nullable_to_non_nullable
as IList<IMap<String, String>>,width: null == width ? _self.width : width // ignore: cast_nullable_to_non_nullable
as ViewCellWidth,
  ));
}

}



/// @nodoc


class _ViewEditorState implements ViewEditorState {
  const _ViewEditorState({this.project, this.manifest, this.docs = const IMapConst({}), this.page, this.selected, this.menuPicked, this.undo = const IListConst([]), this.redo = const IListConst([]), this.width = ViewCellWidth.desktop});
  

/// The id of the project being edited; null: the editor is closed.
@override final  String? project;
/// The file of its manifest among [docs].
@override final  String? manifest;
/// The draft: file name → text (the manifest and every page).
@override@JsonKey() final  IMap<String, String> docs;
/// The id of the page on the stage.
@override final  String? page;
/// The id of the part picked on the stage.
@override final  String? selected;
/// The entry picked in *Menu*: `2` or `2/0` (`MenuPath`).
@override final  String? menuPicked;
/// The drafts before each edit, the last one last; and those undone.
@override@JsonKey() final  IList<IMap<String, String>> undo;
@override@JsonKey() final  IList<IMap<String, String>> redo;
/// The width the stage shows and a cell's width is set at.
@override@JsonKey() final  ViewCellWidth width;

/// Create a copy of ViewEditorState
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$ViewEditorStateCopyWith<_ViewEditorState> get copyWith => __$ViewEditorStateCopyWithImpl<_ViewEditorState>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _ViewEditorState&&(identical(other.project, project) || other.project == project)&&(identical(other.manifest, manifest) || other.manifest == manifest)&&(identical(other.docs, docs) || other.docs == docs)&&(identical(other.page, page) || other.page == page)&&(identical(other.selected, selected) || other.selected == selected)&&(identical(other.menuPicked, menuPicked) || other.menuPicked == menuPicked)&&const DeepCollectionEquality().equals(other.undo, undo)&&const DeepCollectionEquality().equals(other.redo, redo)&&(identical(other.width, width) || other.width == width));
}


@override
int get hashCode {
    return Object.hash(runtimeType,project,manifest,docs,page,selected,menuPicked,const DeepCollectionEquality().hash(undo),const DeepCollectionEquality().hash(redo),width);
}

@override
String toString() {
    return 'ViewEditorState(project: $project, manifest: $manifest, docs: $docs, page: $page, selected: $selected, menuPicked: $menuPicked, undo: $undo, redo: $redo, width: $width)';
}


}

/// @nodoc
abstract mixin class _$ViewEditorStateCopyWith<$Res> implements $ViewEditorStateCopyWith<$Res> {
  factory _$ViewEditorStateCopyWith(_ViewEditorState value, $Res Function(_ViewEditorState) _then) = __$ViewEditorStateCopyWithImpl;
@override @useResult
$Res call({
 String? project, String? manifest, IMap<String, String> docs, String? page, String? selected, String? menuPicked, IList<IMap<String, String>> undo, IList<IMap<String, String>> redo, ViewCellWidth width
});




}
/// @nodoc
class __$ViewEditorStateCopyWithImpl<$Res>
    implements _$ViewEditorStateCopyWith<$Res> {
  __$ViewEditorStateCopyWithImpl(this._self, this._then);

  final _ViewEditorState _self;
  final $Res Function(_ViewEditorState) _then;

/// Create a copy of ViewEditorState
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? project = freezed,Object? manifest = freezed,Object? docs = null,Object? page = freezed,Object? selected = freezed,Object? menuPicked = freezed,Object? undo = null,Object? redo = null,Object? width = null,}) {
  return _then(_ViewEditorState(
project: freezed == project ? _self.project : project // ignore: cast_nullable_to_non_nullable
as String?,manifest: freezed == manifest ? _self.manifest : manifest // ignore: cast_nullable_to_non_nullable
as String?,docs: null == docs ? _self.docs : docs // ignore: cast_nullable_to_non_nullable
as IMap<String, String>,page: freezed == page ? _self.page : page // ignore: cast_nullable_to_non_nullable
as String?,selected: freezed == selected ? _self.selected : selected // ignore: cast_nullable_to_non_nullable
as String?,menuPicked: freezed == menuPicked ? _self.menuPicked : menuPicked // ignore: cast_nullable_to_non_nullable
as String?,undo: null == undo ? _self.undo : undo // ignore: cast_nullable_to_non_nullable
as IList<IMap<String, String>>,redo: null == redo ? _self.redo : redo // ignore: cast_nullable_to_non_nullable
as IList<IMap<String, String>>,width: null == width ? _self.width : width // ignore: cast_nullable_to_non_nullable
as ViewCellWidth,
  ));
}


}

// dart format on
