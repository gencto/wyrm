// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'draft_labels.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$DraftLabels {

 String get title; String get description; IList<String> get tags;/// The style guide's id; null: Studio's.
 String? get style;
/// Create a copy of DraftLabels
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$DraftLabelsCopyWith<DraftLabels> get copyWith => _$DraftLabelsCopyWithImpl<DraftLabels>(this as DraftLabels, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as DraftLabels;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is DraftLabels&&(identical(other.title, _this.title) || other.title == _this.title)&&(identical(other.description, _this.description) || other.description == _this.description)&&const DeepCollectionEquality().equals(other.tags, _this.tags)&&(identical(other.style, _this.style) || other.style == _this.style));
}


@override
int get hashCode {
  final _this = this as DraftLabels;
  return Object.hash(runtimeType,_this.title,_this.description,const DeepCollectionEquality().hash(_this.tags),_this.style);
}

@override
String toString() {
  final _this = this as DraftLabels;
  return 'DraftLabels(title: ${_this.title}, description: ${_this.description}, tags: ${_this.tags}, style: ${_this.style})';
}


}

/// @nodoc
abstract mixin class $DraftLabelsCopyWith<$Res>  {
  factory $DraftLabelsCopyWith(DraftLabels value, $Res Function(DraftLabels) _then) = _$DraftLabelsCopyWithImpl;
@useResult
$Res call({
 String title, String description, IList<String> tags, String? style
});




}
/// @nodoc
class _$DraftLabelsCopyWithImpl<$Res>
    implements $DraftLabelsCopyWith<$Res> {
  _$DraftLabelsCopyWithImpl(this._self, this._then);

  final DraftLabels _self;
  final $Res Function(DraftLabels) _then;

/// Create a copy of DraftLabels
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? title = null,Object? description = null,Object? tags = null,Object? style = freezed,}) {
  return _then(DraftLabels(
title: null == title ? _self.title : title // ignore: cast_nullable_to_non_nullable
as String,description: null == description ? _self.description : description // ignore: cast_nullable_to_non_nullable
as String,tags: null == tags ? _self.tags : tags // ignore: cast_nullable_to_non_nullable
as IList<String>,style: freezed == style ? _self.style : style // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}

}



/// @nodoc


class _DraftLabels implements DraftLabels {
  const _DraftLabels({required this.title, this.description = '', this.tags = const IListConst([]), this.style});
  

@override final  String title;
@override@JsonKey() final  String description;
@override@JsonKey() final  IList<String> tags;
/// The style guide's id; null: Studio's.
@override final  String? style;

/// Create a copy of DraftLabels
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$DraftLabelsCopyWith<_DraftLabels> get copyWith => __$DraftLabelsCopyWithImpl<_DraftLabels>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _DraftLabels&&(identical(other.title, title) || other.title == title)&&(identical(other.description, description) || other.description == description)&&const DeepCollectionEquality().equals(other.tags, tags)&&(identical(other.style, style) || other.style == style));
}


@override
int get hashCode {
    return Object.hash(runtimeType,title,description,const DeepCollectionEquality().hash(tags),style);
}

@override
String toString() {
    return 'DraftLabels(title: $title, description: $description, tags: $tags, style: $style)';
}


}

/// @nodoc
abstract mixin class _$DraftLabelsCopyWith<$Res> implements $DraftLabelsCopyWith<$Res> {
  factory _$DraftLabelsCopyWith(_DraftLabels value, $Res Function(_DraftLabels) _then) = __$DraftLabelsCopyWithImpl;
@override @useResult
$Res call({
 String title, String description, IList<String> tags, String? style
});




}
/// @nodoc
class __$DraftLabelsCopyWithImpl<$Res>
    implements _$DraftLabelsCopyWith<$Res> {
  __$DraftLabelsCopyWithImpl(this._self, this._then);

  final _DraftLabels _self;
  final $Res Function(_DraftLabels) _then;

/// Create a copy of DraftLabels
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? title = null,Object? description = null,Object? tags = null,Object? style = freezed,}) {
  return _then(_DraftLabels(
title: null == title ? _self.title : title // ignore: cast_nullable_to_non_nullable
as String,description: null == description ? _self.description : description // ignore: cast_nullable_to_non_nullable
as String,tags: null == tags ? _self.tags : tags // ignore: cast_nullable_to_non_nullable
as IList<String>,style: freezed == style ? _self.style : style // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}


}

// dart format on
