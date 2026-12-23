// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'draft.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$Draft {

/// A few words, as on a card.
 String get title;/// The changes, in the author's order.
 IList<DraftChange> get changes;/// Why, in a sentence.
 String? get why;/// The project the changes are of; null when the draft is a flow.
 String? get project;
/// Create a copy of Draft
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$DraftCopyWith<Draft> get copyWith => _$DraftCopyWithImpl<Draft>(this as Draft, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as Draft;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is Draft&&(identical(other.title, _this.title) || other.title == _this.title)&&const DeepCollectionEquality().equals(other.changes, _this.changes)&&(identical(other.why, _this.why) || other.why == _this.why)&&(identical(other.project, _this.project) || other.project == _this.project));
}


@override
int get hashCode {
  final _this = this as Draft;
  return Object.hash(runtimeType,_this.title,const DeepCollectionEquality().hash(_this.changes),_this.why,_this.project);
}

@override
String toString() {
  final _this = this as Draft;
  return 'Draft(title: ${_this.title}, changes: ${_this.changes}, why: ${_this.why}, project: ${_this.project})';
}


}

/// @nodoc
abstract mixin class $DraftCopyWith<$Res>  {
  factory $DraftCopyWith(Draft value, $Res Function(Draft) _then) = _$DraftCopyWithImpl;
@useResult
$Res call({
 String title, IList<DraftChange> changes, String? why, String? project
});




}
/// @nodoc
class _$DraftCopyWithImpl<$Res>
    implements $DraftCopyWith<$Res> {
  _$DraftCopyWithImpl(this._self, this._then);

  final Draft _self;
  final $Res Function(Draft) _then;

/// Create a copy of Draft
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? title = null,Object? changes = null,Object? why = freezed,Object? project = freezed,}) {
  return _then(Draft(
title: null == title ? _self.title : title // ignore: cast_nullable_to_non_nullable
as String,changes: null == changes ? _self.changes : changes // ignore: cast_nullable_to_non_nullable
as IList<DraftChange>,why: freezed == why ? _self.why : why // ignore: cast_nullable_to_non_nullable
as String?,project: freezed == project ? _self.project : project // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}

}



/// @nodoc


class _Draft implements Draft {
  const _Draft({required this.title, required this.changes, this.why, this.project});
  

/// A few words, as on a card.
@override final  String title;
/// The changes, in the author's order.
@override final  IList<DraftChange> changes;
/// Why, in a sentence.
@override final  String? why;
/// The project the changes are of; null when the draft is a flow.
@override final  String? project;

/// Create a copy of Draft
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$DraftCopyWith<_Draft> get copyWith => __$DraftCopyWithImpl<_Draft>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _Draft&&(identical(other.title, title) || other.title == title)&&const DeepCollectionEquality().equals(other.changes, changes)&&(identical(other.why, why) || other.why == why)&&(identical(other.project, project) || other.project == project));
}


@override
int get hashCode {
    return Object.hash(runtimeType,title,const DeepCollectionEquality().hash(changes),why,project);
}

@override
String toString() {
    return 'Draft(title: $title, changes: $changes, why: $why, project: $project)';
}


}

/// @nodoc
abstract mixin class _$DraftCopyWith<$Res> implements $DraftCopyWith<$Res> {
  factory _$DraftCopyWith(_Draft value, $Res Function(_Draft) _then) = __$DraftCopyWithImpl;
@override @useResult
$Res call({
 String title, IList<DraftChange> changes, String? why, String? project
});




}
/// @nodoc
class __$DraftCopyWithImpl<$Res>
    implements _$DraftCopyWith<$Res> {
  __$DraftCopyWithImpl(this._self, this._then);

  final _Draft _self;
  final $Res Function(_Draft) _then;

/// Create a copy of Draft
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? title = null,Object? changes = null,Object? why = freezed,Object? project = freezed,}) {
  return _then(_Draft(
title: null == title ? _self.title : title // ignore: cast_nullable_to_non_nullable
as String,changes: null == changes ? _self.changes : changes // ignore: cast_nullable_to_non_nullable
as IList<DraftChange>,why: freezed == why ? _self.why : why // ignore: cast_nullable_to_non_nullable
as String?,project: freezed == project ? _self.project : project // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}


}

// dart format on
