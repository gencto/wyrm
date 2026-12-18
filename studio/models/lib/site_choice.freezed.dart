// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'site_choice.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$SiteChoice {

 String get site; SiteRelation get relation;/// The site it is reached through, when not directly.
 String? get via;/// The site whose `downstream` lists it: the broker right above it, on
/// the way from the site logged into. Null for that site and for a site
/// above it.
 String? get parent;/// The name of its node in `wy/<parent>/downstream`, when it has one:
/// the point `connected` below that node says whether the broker
/// answers. The node's name is not always the site's (`attr.site`).
 String? get node;
/// Create a copy of SiteChoice
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$SiteChoiceCopyWith<SiteChoice> get copyWith => _$SiteChoiceCopyWithImpl<SiteChoice>(this as SiteChoice, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as SiteChoice;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is SiteChoice&&(identical(other.site, _this.site) || other.site == _this.site)&&(identical(other.relation, _this.relation) || other.relation == _this.relation)&&(identical(other.via, _this.via) || other.via == _this.via)&&(identical(other.parent, _this.parent) || other.parent == _this.parent)&&(identical(other.node, _this.node) || other.node == _this.node));
}


@override
int get hashCode {
  final _this = this as SiteChoice;
  return Object.hash(runtimeType,_this.site,_this.relation,_this.via,_this.parent,_this.node);
}

@override
String toString() {
  final _this = this as SiteChoice;
  return 'SiteChoice(site: ${_this.site}, relation: ${_this.relation}, via: ${_this.via}, parent: ${_this.parent}, node: ${_this.node})';
}


}

/// @nodoc
abstract mixin class $SiteChoiceCopyWith<$Res>  {
  factory $SiteChoiceCopyWith(SiteChoice value, $Res Function(SiteChoice) _then) = _$SiteChoiceCopyWithImpl;
@useResult
$Res call({
 String site, SiteRelation relation, String? via, String? parent, String? node
});




}
/// @nodoc
class _$SiteChoiceCopyWithImpl<$Res>
    implements $SiteChoiceCopyWith<$Res> {
  _$SiteChoiceCopyWithImpl(this._self, this._then);

  final SiteChoice _self;
  final $Res Function(SiteChoice) _then;

/// Create a copy of SiteChoice
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? site = null,Object? relation = null,Object? via = freezed,Object? parent = freezed,Object? node = freezed,}) {
  return _then(SiteChoice(
site: null == site ? _self.site : site // ignore: cast_nullable_to_non_nullable
as String,relation: null == relation ? _self.relation : relation // ignore: cast_nullable_to_non_nullable
as SiteRelation,via: freezed == via ? _self.via : via // ignore: cast_nullable_to_non_nullable
as String?,parent: freezed == parent ? _self.parent : parent // ignore: cast_nullable_to_non_nullable
as String?,node: freezed == node ? _self.node : node // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}

}



/// @nodoc


class _SiteChoice implements SiteChoice {
  const _SiteChoice({required this.site, this.relation = SiteRelation.self, this.via, this.parent, this.node});
  

@override final  String site;
@override@JsonKey() final  SiteRelation relation;
/// The site it is reached through, when not directly.
@override final  String? via;
/// The site whose `downstream` lists it: the broker right above it, on
/// the way from the site logged into. Null for that site and for a site
/// above it.
@override final  String? parent;
/// The name of its node in `wy/<parent>/downstream`, when it has one:
/// the point `connected` below that node says whether the broker
/// answers. The node's name is not always the site's (`attr.site`).
@override final  String? node;

/// Create a copy of SiteChoice
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$SiteChoiceCopyWith<_SiteChoice> get copyWith => __$SiteChoiceCopyWithImpl<_SiteChoice>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _SiteChoice&&(identical(other.site, site) || other.site == site)&&(identical(other.relation, relation) || other.relation == relation)&&(identical(other.via, via) || other.via == via)&&(identical(other.parent, parent) || other.parent == parent)&&(identical(other.node, node) || other.node == node));
}


@override
int get hashCode {
    return Object.hash(runtimeType,site,relation,via,parent,node);
}

@override
String toString() {
    return 'SiteChoice(site: $site, relation: $relation, via: $via, parent: $parent, node: $node)';
}


}

/// @nodoc
abstract mixin class _$SiteChoiceCopyWith<$Res> implements $SiteChoiceCopyWith<$Res> {
  factory _$SiteChoiceCopyWith(_SiteChoice value, $Res Function(_SiteChoice) _then) = __$SiteChoiceCopyWithImpl;
@override @useResult
$Res call({
 String site, SiteRelation relation, String? via, String? parent, String? node
});




}
/// @nodoc
class __$SiteChoiceCopyWithImpl<$Res>
    implements _$SiteChoiceCopyWith<$Res> {
  __$SiteChoiceCopyWithImpl(this._self, this._then);

  final _SiteChoice _self;
  final $Res Function(_SiteChoice) _then;

/// Create a copy of SiteChoice
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? site = null,Object? relation = null,Object? via = freezed,Object? parent = freezed,Object? node = freezed,}) {
  return _then(_SiteChoice(
site: null == site ? _self.site : site // ignore: cast_nullable_to_non_nullable
as String,relation: null == relation ? _self.relation : relation // ignore: cast_nullable_to_non_nullable
as SiteRelation,via: freezed == via ? _self.via : via // ignore: cast_nullable_to_non_nullable
as String?,parent: freezed == parent ? _self.parent : parent // ignore: cast_nullable_to_non_nullable
as String?,node: freezed == node ? _self.node : node // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}


}

// dart format on
