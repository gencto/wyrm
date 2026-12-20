// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'output_tree.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$OutputTree {

/// The link: its tree is `downstream/<link>`.
 String get link;/// Its root offers `add_upstream` (a platform link, ADR 0074): the
/// folders under it are its upstreams.
 bool get adds;/// The upstreams of the link, by their nodes' names, in the tree's
/// order; empty for a link that has none or offers none.
 IList<String> get upstreams;/// What the link may reach outside its own branch
/// (`sys/links/<id>` `attr.grants`, ADR 0013), `{site}` as the broker
/// stores it; null when the reader may not see it (not read).
 IList<Grant>? get grants;
/// Create a copy of OutputTree
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$OutputTreeCopyWith<OutputTree> get copyWith => _$OutputTreeCopyWithImpl<OutputTree>(this as OutputTree, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as OutputTree;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is OutputTree&&(identical(other.link, _this.link) || other.link == _this.link)&&(identical(other.adds, _this.adds) || other.adds == _this.adds)&&const DeepCollectionEquality().equals(other.upstreams, _this.upstreams)&&const DeepCollectionEquality().equals(other.grants, _this.grants));
}


@override
int get hashCode {
  final _this = this as OutputTree;
  return Object.hash(runtimeType,_this.link,_this.adds,const DeepCollectionEquality().hash(_this.upstreams),const DeepCollectionEquality().hash(_this.grants));
}

@override
String toString() {
  final _this = this as OutputTree;
  return 'OutputTree(link: ${_this.link}, adds: ${_this.adds}, upstreams: ${_this.upstreams}, grants: ${_this.grants})';
}


}

/// @nodoc
abstract mixin class $OutputTreeCopyWith<$Res>  {
  factory $OutputTreeCopyWith(OutputTree value, $Res Function(OutputTree) _then) = _$OutputTreeCopyWithImpl;
@useResult
$Res call({
 String link, bool adds, IList<String> upstreams, IList<Grant>? grants
});




}
/// @nodoc
class _$OutputTreeCopyWithImpl<$Res>
    implements $OutputTreeCopyWith<$Res> {
  _$OutputTreeCopyWithImpl(this._self, this._then);

  final OutputTree _self;
  final $Res Function(OutputTree) _then;

/// Create a copy of OutputTree
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? link = null,Object? adds = null,Object? upstreams = null,Object? grants = freezed,}) {
  return _then(OutputTree(
link: null == link ? _self.link : link // ignore: cast_nullable_to_non_nullable
as String,adds: null == adds ? _self.adds : adds // ignore: cast_nullable_to_non_nullable
as bool,upstreams: null == upstreams ? _self.upstreams : upstreams // ignore: cast_nullable_to_non_nullable
as IList<String>,grants: freezed == grants ? _self.grants : grants // ignore: cast_nullable_to_non_nullable
as IList<Grant>?,
  ));
}

}



/// @nodoc


class _OutputTree implements OutputTree {
  const _OutputTree({required this.link, this.adds = false, this.upstreams = const IListConst([]), this.grants});
  

/// The link: its tree is `downstream/<link>`.
@override final  String link;
/// Its root offers `add_upstream` (a platform link, ADR 0074): the
/// folders under it are its upstreams.
@override@JsonKey() final  bool adds;
/// The upstreams of the link, by their nodes' names, in the tree's
/// order; empty for a link that has none or offers none.
@override@JsonKey() final  IList<String> upstreams;
/// What the link may reach outside its own branch
/// (`sys/links/<id>` `attr.grants`, ADR 0013), `{site}` as the broker
/// stores it; null when the reader may not see it (not read).
@override final  IList<Grant>? grants;

/// Create a copy of OutputTree
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$OutputTreeCopyWith<_OutputTree> get copyWith => __$OutputTreeCopyWithImpl<_OutputTree>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _OutputTree&&(identical(other.link, link) || other.link == link)&&(identical(other.adds, adds) || other.adds == adds)&&const DeepCollectionEquality().equals(other.upstreams, upstreams)&&const DeepCollectionEquality().equals(other.grants, grants));
}


@override
int get hashCode {
    return Object.hash(runtimeType,link,adds,const DeepCollectionEquality().hash(upstreams),const DeepCollectionEquality().hash(grants));
}

@override
String toString() {
    return 'OutputTree(link: $link, adds: $adds, upstreams: $upstreams, grants: $grants)';
}


}

/// @nodoc
abstract mixin class _$OutputTreeCopyWith<$Res> implements $OutputTreeCopyWith<$Res> {
  factory _$OutputTreeCopyWith(_OutputTree value, $Res Function(_OutputTree) _then) = __$OutputTreeCopyWithImpl;
@override @useResult
$Res call({
 String link, bool adds, IList<String> upstreams, IList<Grant>? grants
});




}
/// @nodoc
class __$OutputTreeCopyWithImpl<$Res>
    implements _$OutputTreeCopyWith<$Res> {
  __$OutputTreeCopyWithImpl(this._self, this._then);

  final _OutputTree _self;
  final $Res Function(_OutputTree) _then;

/// Create a copy of OutputTree
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? link = null,Object? adds = null,Object? upstreams = null,Object? grants = freezed,}) {
  return _then(_OutputTree(
link: null == link ? _self.link : link // ignore: cast_nullable_to_non_nullable
as String,adds: null == adds ? _self.adds : adds // ignore: cast_nullable_to_non_nullable
as bool,upstreams: null == upstreams ? _self.upstreams : upstreams // ignore: cast_nullable_to_non_nullable
as IList<String>,grants: freezed == grants ? _self.grants : grants // ignore: cast_nullable_to_non_nullable
as IList<Grant>?,
  ));
}


}

// dart format on
