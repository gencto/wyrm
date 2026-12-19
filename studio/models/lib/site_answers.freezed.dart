// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'site_answers.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$SiteAnswers {

 String get site;/// When it was kept.
 DateTime get savedAt;/// The values under `wy/<site>/`, each with its time and quality.
 IMap<String, LiveValue> get values;/// The tree's rows (`nodes.table`), their order (`nodes.view`) and the
/// branches open (`nodes.expanded`).
 IMap<String, NodeInfo> get rows; IList<String> get order; ISet<String> get expanded;/// Links (`links.table`, `links.view`, `links.directions`): kept in
/// memory only, not on disk.
 IMap<String, LinkInfo> get links; IList<String> get linkOrder; IMap<String, LinkDirection> get directions;
/// Create a copy of SiteAnswers
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$SiteAnswersCopyWith<SiteAnswers> get copyWith => _$SiteAnswersCopyWithImpl<SiteAnswers>(this as SiteAnswers, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as SiteAnswers;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is SiteAnswers&&(identical(other.site, _this.site) || other.site == _this.site)&&(identical(other.savedAt, _this.savedAt) || other.savedAt == _this.savedAt)&&(identical(other.values, _this.values) || other.values == _this.values)&&(identical(other.rows, _this.rows) || other.rows == _this.rows)&&const DeepCollectionEquality().equals(other.order, _this.order)&&const DeepCollectionEquality().equals(other.expanded, _this.expanded)&&(identical(other.links, _this.links) || other.links == _this.links)&&const DeepCollectionEquality().equals(other.linkOrder, _this.linkOrder)&&(identical(other.directions, _this.directions) || other.directions == _this.directions));
}


@override
int get hashCode {
  final _this = this as SiteAnswers;
  return Object.hash(runtimeType,_this.site,_this.savedAt,_this.values,_this.rows,const DeepCollectionEquality().hash(_this.order),const DeepCollectionEquality().hash(_this.expanded),_this.links,const DeepCollectionEquality().hash(_this.linkOrder),_this.directions);
}

@override
String toString() {
  final _this = this as SiteAnswers;
  return 'SiteAnswers(site: ${_this.site}, savedAt: ${_this.savedAt}, values: ${_this.values}, rows: ${_this.rows}, order: ${_this.order}, expanded: ${_this.expanded}, links: ${_this.links}, linkOrder: ${_this.linkOrder}, directions: ${_this.directions})';
}


}

/// @nodoc
abstract mixin class $SiteAnswersCopyWith<$Res>  {
  factory $SiteAnswersCopyWith(SiteAnswers value, $Res Function(SiteAnswers) _then) = _$SiteAnswersCopyWithImpl;
@useResult
$Res call({
 String site, DateTime savedAt, IMap<String, LiveValue> values, IMap<String, NodeInfo> rows, IList<String> order, ISet<String> expanded, IMap<String, LinkInfo> links, IList<String> linkOrder, IMap<String, LinkDirection> directions
});




}
/// @nodoc
class _$SiteAnswersCopyWithImpl<$Res>
    implements $SiteAnswersCopyWith<$Res> {
  _$SiteAnswersCopyWithImpl(this._self, this._then);

  final SiteAnswers _self;
  final $Res Function(SiteAnswers) _then;

/// Create a copy of SiteAnswers
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? site = null,Object? savedAt = null,Object? values = null,Object? rows = null,Object? order = null,Object? expanded = null,Object? links = null,Object? linkOrder = null,Object? directions = null,}) {
  return _then(SiteAnswers(
site: null == site ? _self.site : site // ignore: cast_nullable_to_non_nullable
as String,savedAt: null == savedAt ? _self.savedAt : savedAt // ignore: cast_nullable_to_non_nullable
as DateTime,values: null == values ? _self.values : values // ignore: cast_nullable_to_non_nullable
as IMap<String, LiveValue>,rows: null == rows ? _self.rows : rows // ignore: cast_nullable_to_non_nullable
as IMap<String, NodeInfo>,order: null == order ? _self.order : order // ignore: cast_nullable_to_non_nullable
as IList<String>,expanded: null == expanded ? _self.expanded : expanded // ignore: cast_nullable_to_non_nullable
as ISet<String>,links: null == links ? _self.links : links // ignore: cast_nullable_to_non_nullable
as IMap<String, LinkInfo>,linkOrder: null == linkOrder ? _self.linkOrder : linkOrder // ignore: cast_nullable_to_non_nullable
as IList<String>,directions: null == directions ? _self.directions : directions // ignore: cast_nullable_to_non_nullable
as IMap<String, LinkDirection>,
  ));
}

}



/// @nodoc


class _SiteAnswers implements SiteAnswers {
  const _SiteAnswers({required this.site, required this.savedAt, this.values = const IMapConst({}), this.rows = const IMapConst({}), this.order = const IListConst([]), this.expanded = const ISetConst({}), this.links = const IMapConst({}), this.linkOrder = const IListConst([]), this.directions = const IMapConst({})});
  

@override final  String site;
/// When it was kept.
@override final  DateTime savedAt;
/// The values under `wy/<site>/`, each with its time and quality.
@override@JsonKey() final  IMap<String, LiveValue> values;
/// The tree's rows (`nodes.table`), their order (`nodes.view`) and the
/// branches open (`nodes.expanded`).
@override@JsonKey() final  IMap<String, NodeInfo> rows;
@override@JsonKey() final  IList<String> order;
@override@JsonKey() final  ISet<String> expanded;
/// Links (`links.table`, `links.view`, `links.directions`): kept in
/// memory only, not on disk.
@override@JsonKey() final  IMap<String, LinkInfo> links;
@override@JsonKey() final  IList<String> linkOrder;
@override@JsonKey() final  IMap<String, LinkDirection> directions;

/// Create a copy of SiteAnswers
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$SiteAnswersCopyWith<_SiteAnswers> get copyWith => __$SiteAnswersCopyWithImpl<_SiteAnswers>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _SiteAnswers&&(identical(other.site, site) || other.site == site)&&(identical(other.savedAt, savedAt) || other.savedAt == savedAt)&&(identical(other.values, values) || other.values == values)&&(identical(other.rows, rows) || other.rows == rows)&&const DeepCollectionEquality().equals(other.order, order)&&const DeepCollectionEquality().equals(other.expanded, expanded)&&(identical(other.links, links) || other.links == links)&&const DeepCollectionEquality().equals(other.linkOrder, linkOrder)&&(identical(other.directions, directions) || other.directions == directions));
}


@override
int get hashCode {
    return Object.hash(runtimeType,site,savedAt,values,rows,const DeepCollectionEquality().hash(order),const DeepCollectionEquality().hash(expanded),links,const DeepCollectionEquality().hash(linkOrder),directions);
}

@override
String toString() {
    return 'SiteAnswers(site: $site, savedAt: $savedAt, values: $values, rows: $rows, order: $order, expanded: $expanded, links: $links, linkOrder: $linkOrder, directions: $directions)';
}


}

/// @nodoc
abstract mixin class _$SiteAnswersCopyWith<$Res> implements $SiteAnswersCopyWith<$Res> {
  factory _$SiteAnswersCopyWith(_SiteAnswers value, $Res Function(_SiteAnswers) _then) = __$SiteAnswersCopyWithImpl;
@override @useResult
$Res call({
 String site, DateTime savedAt, IMap<String, LiveValue> values, IMap<String, NodeInfo> rows, IList<String> order, ISet<String> expanded, IMap<String, LinkInfo> links, IList<String> linkOrder, IMap<String, LinkDirection> directions
});




}
/// @nodoc
class __$SiteAnswersCopyWithImpl<$Res>
    implements _$SiteAnswersCopyWith<$Res> {
  __$SiteAnswersCopyWithImpl(this._self, this._then);

  final _SiteAnswers _self;
  final $Res Function(_SiteAnswers) _then;

/// Create a copy of SiteAnswers
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? site = null,Object? savedAt = null,Object? values = null,Object? rows = null,Object? order = null,Object? expanded = null,Object? links = null,Object? linkOrder = null,Object? directions = null,}) {
  return _then(_SiteAnswers(
site: null == site ? _self.site : site // ignore: cast_nullable_to_non_nullable
as String,savedAt: null == savedAt ? _self.savedAt : savedAt // ignore: cast_nullable_to_non_nullable
as DateTime,values: null == values ? _self.values : values // ignore: cast_nullable_to_non_nullable
as IMap<String, LiveValue>,rows: null == rows ? _self.rows : rows // ignore: cast_nullable_to_non_nullable
as IMap<String, NodeInfo>,order: null == order ? _self.order : order // ignore: cast_nullable_to_non_nullable
as IList<String>,expanded: null == expanded ? _self.expanded : expanded // ignore: cast_nullable_to_non_nullable
as ISet<String>,links: null == links ? _self.links : links // ignore: cast_nullable_to_non_nullable
as IMap<String, LinkInfo>,linkOrder: null == linkOrder ? _self.linkOrder : linkOrder // ignore: cast_nullable_to_non_nullable
as IList<String>,directions: null == directions ? _self.directions : directions // ignore: cast_nullable_to_non_nullable
as IMap<String, LinkDirection>,
  ));
}


}

// dart format on
