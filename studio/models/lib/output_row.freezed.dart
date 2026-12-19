// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'output_row.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$OutputRow {

/// The link id: its tree is `downstream/<link>`.
 String get link;/// Its driver (`pkg:<name>` for a package).
 String get driver;/// The broker's title of it; empty when it has none (`ui` then names
/// the output by its link).
 String get title;/// Its category; null when the broker named none.
 CatalogCategory? get category;/// `out` or `both`.
 LinkDirection get direction;
/// Create a copy of OutputRow
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$OutputRowCopyWith<OutputRow> get copyWith => _$OutputRowCopyWithImpl<OutputRow>(this as OutputRow, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as OutputRow;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is OutputRow&&(identical(other.link, _this.link) || other.link == _this.link)&&(identical(other.driver, _this.driver) || other.driver == _this.driver)&&(identical(other.title, _this.title) || other.title == _this.title)&&(identical(other.category, _this.category) || other.category == _this.category)&&(identical(other.direction, _this.direction) || other.direction == _this.direction));
}


@override
int get hashCode {
  final _this = this as OutputRow;
  return Object.hash(runtimeType,_this.link,_this.driver,_this.title,_this.category,_this.direction);
}

@override
String toString() {
  final _this = this as OutputRow;
  return 'OutputRow(link: ${_this.link}, driver: ${_this.driver}, title: ${_this.title}, category: ${_this.category}, direction: ${_this.direction})';
}


}

/// @nodoc
abstract mixin class $OutputRowCopyWith<$Res>  {
  factory $OutputRowCopyWith(OutputRow value, $Res Function(OutputRow) _then) = _$OutputRowCopyWithImpl;
@useResult
$Res call({
 String link, String driver, String title, CatalogCategory? category, LinkDirection direction
});


$CatalogCategoryCopyWith<$Res>? get category;

}
/// @nodoc
class _$OutputRowCopyWithImpl<$Res>
    implements $OutputRowCopyWith<$Res> {
  _$OutputRowCopyWithImpl(this._self, this._then);

  final OutputRow _self;
  final $Res Function(OutputRow) _then;

/// Create a copy of OutputRow
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? link = null,Object? driver = null,Object? title = null,Object? category = freezed,Object? direction = null,}) {
  return _then(OutputRow(
link: null == link ? _self.link : link // ignore: cast_nullable_to_non_nullable
as String,driver: null == driver ? _self.driver : driver // ignore: cast_nullable_to_non_nullable
as String,title: null == title ? _self.title : title // ignore: cast_nullable_to_non_nullable
as String,category: freezed == category ? _self.category : category // ignore: cast_nullable_to_non_nullable
as CatalogCategory?,direction: null == direction ? _self.direction : direction // ignore: cast_nullable_to_non_nullable
as LinkDirection,
  ));
}
/// Create a copy of OutputRow
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$CatalogCategoryCopyWith<$Res>? get category {
    if (_self.category == null) {
    return null;
  }

  return $CatalogCategoryCopyWith<$Res>(_self.category!, (value) {
    return _then(_self.copyWith(category: value));
  });
}
}



/// @nodoc


class _OutputRow implements OutputRow {
  const _OutputRow({required this.link, this.driver = '', this.title = '', this.category, this.direction = LinkDirection.out});
  

/// The link id: its tree is `downstream/<link>`.
@override final  String link;
/// Its driver (`pkg:<name>` for a package).
@override@JsonKey() final  String driver;
/// The broker's title of it; empty when it has none (`ui` then names
/// the output by its link).
@override@JsonKey() final  String title;
/// Its category; null when the broker named none.
@override final  CatalogCategory? category;
/// `out` or `both`.
@override@JsonKey() final  LinkDirection direction;

/// Create a copy of OutputRow
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$OutputRowCopyWith<_OutputRow> get copyWith => __$OutputRowCopyWithImpl<_OutputRow>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _OutputRow&&(identical(other.link, link) || other.link == link)&&(identical(other.driver, driver) || other.driver == driver)&&(identical(other.title, title) || other.title == title)&&(identical(other.category, category) || other.category == category)&&(identical(other.direction, direction) || other.direction == direction));
}


@override
int get hashCode {
    return Object.hash(runtimeType,link,driver,title,category,direction);
}

@override
String toString() {
    return 'OutputRow(link: $link, driver: $driver, title: $title, category: $category, direction: $direction)';
}


}

/// @nodoc
abstract mixin class _$OutputRowCopyWith<$Res> implements $OutputRowCopyWith<$Res> {
  factory _$OutputRowCopyWith(_OutputRow value, $Res Function(_OutputRow) _then) = __$OutputRowCopyWithImpl;
@override @useResult
$Res call({
 String link, String driver, String title, CatalogCategory? category, LinkDirection direction
});


@override $CatalogCategoryCopyWith<$Res>? get category;

}
/// @nodoc
class __$OutputRowCopyWithImpl<$Res>
    implements _$OutputRowCopyWith<$Res> {
  __$OutputRowCopyWithImpl(this._self, this._then);

  final _OutputRow _self;
  final $Res Function(_OutputRow) _then;

/// Create a copy of OutputRow
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? link = null,Object? driver = null,Object? title = null,Object? category = freezed,Object? direction = null,}) {
  return _then(_OutputRow(
link: null == link ? _self.link : link // ignore: cast_nullable_to_non_nullable
as String,driver: null == driver ? _self.driver : driver // ignore: cast_nullable_to_non_nullable
as String,title: null == title ? _self.title : title // ignore: cast_nullable_to_non_nullable
as String,category: freezed == category ? _self.category : category // ignore: cast_nullable_to_non_nullable
as CatalogCategory?,direction: null == direction ? _self.direction : direction // ignore: cast_nullable_to_non_nullable
as LinkDirection,
  ));
}

/// Create a copy of OutputRow
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$CatalogCategoryCopyWith<$Res>? get category {
    if (_self.category == null) {
    return null;
  }

  return $CatalogCategoryCopyWith<$Res>(_self.category!, (value) {
    return _then(_self.copyWith(category: value));
  });
}
}

// dart format on
