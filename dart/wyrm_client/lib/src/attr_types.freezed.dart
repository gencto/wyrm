// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'attr_types.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$AttrRow {

 String get name;/// OIDC: a top-level claim name. LDAP: an attribute description.
 String get from; AttrType get type;/// OIDC only: one key inside a claim that is an object.
 String? get field; AttrTransform? get transform;
/// Create a copy of AttrRow
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$AttrRowCopyWith<AttrRow> get copyWith => _$AttrRowCopyWithImpl<AttrRow>(this as AttrRow, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as AttrRow;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is AttrRow&&(identical(other.name, _this.name) || other.name == _this.name)&&(identical(other.from, _this.from) || other.from == _this.from)&&(identical(other.type, _this.type) || other.type == _this.type)&&(identical(other.field, _this.field) || other.field == _this.field)&&(identical(other.transform, _this.transform) || other.transform == _this.transform));
}


@override
int get hashCode {
  final _this = this as AttrRow;
  return Object.hash(runtimeType,_this.name,_this.from,_this.type,_this.field,_this.transform);
}

@override
String toString() {
  final _this = this as AttrRow;
  return 'AttrRow(name: ${_this.name}, from: ${_this.from}, type: ${_this.type}, field: ${_this.field}, transform: ${_this.transform})';
}


}

/// @nodoc
abstract mixin class $AttrRowCopyWith<$Res>  {
  factory $AttrRowCopyWith(AttrRow value, $Res Function(AttrRow) _then) = _$AttrRowCopyWithImpl;
@useResult
$Res call({
 String name, String from, AttrType type, String? field, AttrTransform? transform
});




}
/// @nodoc
class _$AttrRowCopyWithImpl<$Res>
    implements $AttrRowCopyWith<$Res> {
  _$AttrRowCopyWithImpl(this._self, this._then);

  final AttrRow _self;
  final $Res Function(AttrRow) _then;

/// Create a copy of AttrRow
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? name = null,Object? from = null,Object? type = null,Object? field = freezed,Object? transform = freezed,}) {
  return _then(AttrRow(
name: null == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String,from: null == from ? _self.from : from // ignore: cast_nullable_to_non_nullable
as String,type: null == type ? _self.type : type // ignore: cast_nullable_to_non_nullable
as AttrType,field: freezed == field ? _self.field : field // ignore: cast_nullable_to_non_nullable
as String?,transform: freezed == transform ? _self.transform : transform // ignore: cast_nullable_to_non_nullable
as AttrTransform?,
  ));
}

}


/// Adds pattern-matching-related methods to [AttrRow].
extension AttrRowPatterns on AttrRow {
/// A variant of `map` that fallback to returning `orElse`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeMap<TResult extends Object?>(TResult Function( _AttrRow value)?  $default,{required TResult orElse(),}){
final _that = this;
switch (_that) {
case _AttrRow() when $default != null:
return $default(_that);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// Callbacks receives the raw object, upcasted.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case final Subclass2 value:
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult map<TResult extends Object?>(TResult Function( _AttrRow value)  $default,){
final _that = this;
switch (_that) {
case _AttrRow():
return $default(_that);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `map` that fallback to returning `null`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>(TResult? Function( _AttrRow value)?  $default,){
final _that = this;
switch (_that) {
case _AttrRow() when $default != null:
return $default(_that);case _:
  return null;

}
}
/// A variant of `when` that fallback to an `orElse` callback.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>(TResult Function( String name,  String from,  AttrType type,  String? field,  AttrTransform? transform)?  $default,{required TResult orElse(),}) {final _that = this;
switch (_that) {
case _AttrRow() when $default != null:
return $default(_that.name,_that.from,_that.type,_that.field,_that.transform);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// As opposed to `map`, this offers destructuring.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case Subclass2(:final field2):
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult when<TResult extends Object?>(TResult Function( String name,  String from,  AttrType type,  String? field,  AttrTransform? transform)  $default,) {final _that = this;
switch (_that) {
case _AttrRow():
return $default(_that.name,_that.from,_that.type,_that.field,_that.transform);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `when` that fallback to returning `null`
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>(TResult? Function( String name,  String from,  AttrType type,  String? field,  AttrTransform? transform)?  $default,) {final _that = this;
switch (_that) {
case _AttrRow() when $default != null:
return $default(_that.name,_that.from,_that.type,_that.field,_that.transform);case _:
  return null;

}
}

}

/// @nodoc


class _AttrRow extends AttrRow {
  const _AttrRow({required this.name, required this.from, this.type = AttrType.text, this.field, this.transform}): super._();
  

@override final  String name;
/// OIDC: a top-level claim name. LDAP: an attribute description.
@override final  String from;
@override@JsonKey() final  AttrType type;
/// OIDC only: one key inside a claim that is an object.
@override final  String? field;
@override final  AttrTransform? transform;

/// Create a copy of AttrRow
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$AttrRowCopyWith<_AttrRow> get copyWith => __$AttrRowCopyWithImpl<_AttrRow>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _AttrRow&&(identical(other.name, name) || other.name == name)&&(identical(other.from, from) || other.from == from)&&(identical(other.type, type) || other.type == type)&&(identical(other.field, field) || other.field == field)&&(identical(other.transform, transform) || other.transform == transform));
}


@override
int get hashCode {
    return Object.hash(runtimeType,name,from,type,field,transform);
}

@override
String toString() {
    return 'AttrRow(name: $name, from: $from, type: $type, field: $field, transform: $transform)';
}


}

/// @nodoc
abstract mixin class _$AttrRowCopyWith<$Res> implements $AttrRowCopyWith<$Res> {
  factory _$AttrRowCopyWith(_AttrRow value, $Res Function(_AttrRow) _then) = __$AttrRowCopyWithImpl;
@override @useResult
$Res call({
 String name, String from, AttrType type, String? field, AttrTransform? transform
});




}
/// @nodoc
class __$AttrRowCopyWithImpl<$Res>
    implements _$AttrRowCopyWith<$Res> {
  __$AttrRowCopyWithImpl(this._self, this._then);

  final _AttrRow _self;
  final $Res Function(_AttrRow) _then;

/// Create a copy of AttrRow
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? name = null,Object? from = null,Object? type = null,Object? field = freezed,Object? transform = freezed,}) {
  return _then(_AttrRow(
name: null == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String,from: null == from ? _self.from : from // ignore: cast_nullable_to_non_nullable
as String,type: null == type ? _self.type : type // ignore: cast_nullable_to_non_nullable
as AttrType,field: freezed == field ? _self.field : field // ignore: cast_nullable_to_non_nullable
as String?,transform: freezed == transform ? _self.transform : transform // ignore: cast_nullable_to_non_nullable
as AttrTransform?,
  ));
}


}

/// @nodoc
mixin _$AttrMapping {

 List<AttrRow> get rows; AttrSource get from;/// OIDC: the hosts a picture URL may be fetched from; none = no fetch.
 List<String> get pictureHosts;
/// Create a copy of AttrMapping
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$AttrMappingCopyWith<AttrMapping> get copyWith => _$AttrMappingCopyWithImpl<AttrMapping>(this as AttrMapping, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as AttrMapping;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is AttrMapping&&const DeepCollectionEquality().equals(other.rows, _this.rows)&&(identical(other.from, _this.from) || other.from == _this.from)&&const DeepCollectionEquality().equals(other.pictureHosts, _this.pictureHosts));
}


@override
int get hashCode {
  final _this = this as AttrMapping;
  return Object.hash(runtimeType,const DeepCollectionEquality().hash(_this.rows),_this.from,const DeepCollectionEquality().hash(_this.pictureHosts));
}

@override
String toString() {
  final _this = this as AttrMapping;
  return 'AttrMapping(rows: ${_this.rows}, from: ${_this.from}, pictureHosts: ${_this.pictureHosts})';
}


}

/// @nodoc
abstract mixin class $AttrMappingCopyWith<$Res>  {
  factory $AttrMappingCopyWith(AttrMapping value, $Res Function(AttrMapping) _then) = _$AttrMappingCopyWithImpl;
@useResult
$Res call({
 List<AttrRow> rows, AttrSource from, List<String> pictureHosts
});




}
/// @nodoc
class _$AttrMappingCopyWithImpl<$Res>
    implements $AttrMappingCopyWith<$Res> {
  _$AttrMappingCopyWithImpl(this._self, this._then);

  final AttrMapping _self;
  final $Res Function(AttrMapping) _then;

/// Create a copy of AttrMapping
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? rows = null,Object? from = null,Object? pictureHosts = null,}) {
  return _then(AttrMapping(
rows: null == rows ? _self.rows : rows // ignore: cast_nullable_to_non_nullable
as List<AttrRow>,from: null == from ? _self.from : from // ignore: cast_nullable_to_non_nullable
as AttrSource,pictureHosts: null == pictureHosts ? _self.pictureHosts : pictureHosts // ignore: cast_nullable_to_non_nullable
as List<String>,
  ));
}

}


/// Adds pattern-matching-related methods to [AttrMapping].
extension AttrMappingPatterns on AttrMapping {
/// A variant of `map` that fallback to returning `orElse`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeMap<TResult extends Object?>(TResult Function( _AttrMapping value)?  $default,{required TResult orElse(),}){
final _that = this;
switch (_that) {
case _AttrMapping() when $default != null:
return $default(_that);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// Callbacks receives the raw object, upcasted.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case final Subclass2 value:
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult map<TResult extends Object?>(TResult Function( _AttrMapping value)  $default,){
final _that = this;
switch (_that) {
case _AttrMapping():
return $default(_that);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `map` that fallback to returning `null`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>(TResult? Function( _AttrMapping value)?  $default,){
final _that = this;
switch (_that) {
case _AttrMapping() when $default != null:
return $default(_that);case _:
  return null;

}
}
/// A variant of `when` that fallback to an `orElse` callback.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>(TResult Function( List<AttrRow> rows,  AttrSource from,  List<String> pictureHosts)?  $default,{required TResult orElse(),}) {final _that = this;
switch (_that) {
case _AttrMapping() when $default != null:
return $default(_that.rows,_that.from,_that.pictureHosts);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// As opposed to `map`, this offers destructuring.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case Subclass2(:final field2):
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult when<TResult extends Object?>(TResult Function( List<AttrRow> rows,  AttrSource from,  List<String> pictureHosts)  $default,) {final _that = this;
switch (_that) {
case _AttrMapping():
return $default(_that.rows,_that.from,_that.pictureHosts);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `when` that fallback to returning `null`
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>(TResult? Function( List<AttrRow> rows,  AttrSource from,  List<String> pictureHosts)?  $default,) {final _that = this;
switch (_that) {
case _AttrMapping() when $default != null:
return $default(_that.rows,_that.from,_that.pictureHosts);case _:
  return null;

}
}

}

/// @nodoc


class _AttrMapping extends AttrMapping {
  const _AttrMapping({ List<AttrRow> rows = const <AttrRow>[], this.from = AttrSource.idToken,  List<String> pictureHosts = const <String>[]}): _rows = rows,_pictureHosts = pictureHosts,super._();
  

 final  List<AttrRow> _rows;
@override@JsonKey() List<AttrRow> get rows {
  if (_rows is EqualUnmodifiableListView) return _rows;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_rows);
}

@override@JsonKey() final  AttrSource from;
/// OIDC: the hosts a picture URL may be fetched from; none = no fetch.
 final  List<String> _pictureHosts;
/// OIDC: the hosts a picture URL may be fetched from; none = no fetch.
@override@JsonKey() List<String> get pictureHosts {
  if (_pictureHosts is EqualUnmodifiableListView) return _pictureHosts;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_pictureHosts);
}


/// Create a copy of AttrMapping
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$AttrMappingCopyWith<_AttrMapping> get copyWith => __$AttrMappingCopyWithImpl<_AttrMapping>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _AttrMapping&&const DeepCollectionEquality().equals(other.rows, _rows)&&(identical(other.from, from) || other.from == from)&&const DeepCollectionEquality().equals(other.pictureHosts, _pictureHosts));
}


@override
int get hashCode {
    return Object.hash(runtimeType,const DeepCollectionEquality().hash(_rows),from,const DeepCollectionEquality().hash(_pictureHosts));
}

@override
String toString() {
    return 'AttrMapping(rows: $rows, from: $from, pictureHosts: $pictureHosts)';
}


}

/// @nodoc
abstract mixin class _$AttrMappingCopyWith<$Res> implements $AttrMappingCopyWith<$Res> {
  factory _$AttrMappingCopyWith(_AttrMapping value, $Res Function(_AttrMapping) _then) = __$AttrMappingCopyWithImpl;
@override @useResult
$Res call({
 List<AttrRow> rows, AttrSource from, List<String> pictureHosts
});




}
/// @nodoc
class __$AttrMappingCopyWithImpl<$Res>
    implements _$AttrMappingCopyWith<$Res> {
  __$AttrMappingCopyWithImpl(this._self, this._then);

  final _AttrMapping _self;
  final $Res Function(_AttrMapping) _then;

/// Create a copy of AttrMapping
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? rows = null,Object? from = null,Object? pictureHosts = null,}) {
  return _then(_AttrMapping(
rows: null == rows ? _self._rows : rows // ignore: cast_nullable_to_non_nullable
as List<AttrRow>,from: null == from ? _self.from : from // ignore: cast_nullable_to_non_nullable
as AttrSource,pictureHosts: null == pictureHosts ? _self._pictureHosts : pictureHosts // ignore: cast_nullable_to_non_nullable
as List<String>,
  ));
}


}

/// @nodoc
mixin _$IdentityAttr {





@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is IdentityAttr);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'IdentityAttr()';
}


}

/// @nodoc
class $IdentityAttrCopyWith<$Res>  {
$IdentityAttrCopyWith(IdentityAttr _, $Res Function(IdentityAttr) __);
}


/// Adds pattern-matching-related methods to [IdentityAttr].
extension IdentityAttrPatterns on IdentityAttr {
/// A variant of `map` that fallback to returning `orElse`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( IdentityText value)?  text,TResult Function( IdentityList value)?  list,TResult Function( IdentityFlag value)?  flag,TResult Function( IdentityNumber value)?  number,TResult Function( IdentityImage value)?  image,required TResult orElse(),}){
final _that = this;
switch (_that) {
case IdentityText() when text != null:
return text(_that);case IdentityList() when list != null:
return list(_that);case IdentityFlag() when flag != null:
return flag(_that);case IdentityNumber() when number != null:
return number(_that);case IdentityImage() when image != null:
return image(_that);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// Callbacks receives the raw object, upcasted.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case final Subclass2 value:
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( IdentityText value)  text,required TResult Function( IdentityList value)  list,required TResult Function( IdentityFlag value)  flag,required TResult Function( IdentityNumber value)  number,required TResult Function( IdentityImage value)  image,}){
final _that = this;
switch (_that) {
case IdentityText():
return text(_that);case IdentityList():
return list(_that);case IdentityFlag():
return flag(_that);case IdentityNumber():
return number(_that);case IdentityImage():
return image(_that);}
}
/// A variant of `map` that fallback to returning `null`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( IdentityText value)?  text,TResult? Function( IdentityList value)?  list,TResult? Function( IdentityFlag value)?  flag,TResult? Function( IdentityNumber value)?  number,TResult? Function( IdentityImage value)?  image,}){
final _that = this;
switch (_that) {
case IdentityText() when text != null:
return text(_that);case IdentityList() when list != null:
return list(_that);case IdentityFlag() when flag != null:
return flag(_that);case IdentityNumber() when number != null:
return number(_that);case IdentityImage() when image != null:
return image(_that);case _:
  return null;

}
}
/// A variant of `when` that fallback to an `orElse` callback.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function( String text)?  text,TResult Function( List<String> items)?  list,TResult Function( bool flag)?  flag,TResult Function( num number)?  number,TResult Function( String media,  Uint8List bytes)?  image,required TResult orElse(),}) {final _that = this;
switch (_that) {
case IdentityText() when text != null:
return text(_that.text);case IdentityList() when list != null:
return list(_that.items);case IdentityFlag() when flag != null:
return flag(_that.flag);case IdentityNumber() when number != null:
return number(_that.number);case IdentityImage() when image != null:
return image(_that.media,_that.bytes);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// As opposed to `map`, this offers destructuring.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case Subclass2(:final field2):
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function( String text)  text,required TResult Function( List<String> items)  list,required TResult Function( bool flag)  flag,required TResult Function( num number)  number,required TResult Function( String media,  Uint8List bytes)  image,}) {final _that = this;
switch (_that) {
case IdentityText():
return text(_that.text);case IdentityList():
return list(_that.items);case IdentityFlag():
return flag(_that.flag);case IdentityNumber():
return number(_that.number);case IdentityImage():
return image(_that.media,_that.bytes);}
}
/// A variant of `when` that fallback to returning `null`
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function( String text)?  text,TResult? Function( List<String> items)?  list,TResult? Function( bool flag)?  flag,TResult? Function( num number)?  number,TResult? Function( String media,  Uint8List bytes)?  image,}) {final _that = this;
switch (_that) {
case IdentityText() when text != null:
return text(_that.text);case IdentityList() when list != null:
return list(_that.items);case IdentityFlag() when flag != null:
return flag(_that.flag);case IdentityNumber() when number != null:
return number(_that.number);case IdentityImage() when image != null:
return image(_that.media,_that.bytes);case _:
  return null;

}
}

}

/// @nodoc


class IdentityText extends IdentityAttr {
  const IdentityText(this.text): super._();
  

 final  String text;

/// Create a copy of IdentityAttr
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$IdentityTextCopyWith<IdentityText> get copyWith => _$IdentityTextCopyWithImpl<IdentityText>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is IdentityText&&(identical(other.text, text) || other.text == text));
}


@override
int get hashCode {
    return Object.hash(runtimeType,text);
}

@override
String toString() {
    return 'IdentityAttr.text(text: $text)';
}


}

/// @nodoc
abstract mixin class $IdentityTextCopyWith<$Res> implements $IdentityAttrCopyWith<$Res> {
  factory $IdentityTextCopyWith(IdentityText value, $Res Function(IdentityText) _then) = _$IdentityTextCopyWithImpl;
@useResult
$Res call({
 String text
});




}
/// @nodoc
class _$IdentityTextCopyWithImpl<$Res>
    implements $IdentityTextCopyWith<$Res> {
  _$IdentityTextCopyWithImpl(this._self, this._then);

  final IdentityText _self;
  final $Res Function(IdentityText) _then;

/// Create a copy of IdentityAttr
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? text = null,}) {
  return _then(IdentityText(
null == text ? _self.text : text // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class IdentityList extends IdentityAttr {
  const IdentityList( List<String> items): _items = items,super._();
  

 final  List<String> _items;
 List<String> get items {
  if (_items is EqualUnmodifiableListView) return _items;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_items);
}


/// Create a copy of IdentityAttr
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$IdentityListCopyWith<IdentityList> get copyWith => _$IdentityListCopyWithImpl<IdentityList>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is IdentityList&&const DeepCollectionEquality().equals(other.items, _items));
}


@override
int get hashCode {
    return Object.hash(runtimeType,const DeepCollectionEquality().hash(_items));
}

@override
String toString() {
    return 'IdentityAttr.list(items: $items)';
}


}

/// @nodoc
abstract mixin class $IdentityListCopyWith<$Res> implements $IdentityAttrCopyWith<$Res> {
  factory $IdentityListCopyWith(IdentityList value, $Res Function(IdentityList) _then) = _$IdentityListCopyWithImpl;
@useResult
$Res call({
 List<String> items
});




}
/// @nodoc
class _$IdentityListCopyWithImpl<$Res>
    implements $IdentityListCopyWith<$Res> {
  _$IdentityListCopyWithImpl(this._self, this._then);

  final IdentityList _self;
  final $Res Function(IdentityList) _then;

/// Create a copy of IdentityAttr
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? items = null,}) {
  return _then(IdentityList(
null == items ? _self._items : items // ignore: cast_nullable_to_non_nullable
as List<String>,
  ));
}


}

/// @nodoc


class IdentityFlag extends IdentityAttr {
  const IdentityFlag(this.flag): super._();
  

 final  bool flag;

/// Create a copy of IdentityAttr
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$IdentityFlagCopyWith<IdentityFlag> get copyWith => _$IdentityFlagCopyWithImpl<IdentityFlag>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is IdentityFlag&&(identical(other.flag, flag) || other.flag == flag));
}


@override
int get hashCode {
    return Object.hash(runtimeType,flag);
}

@override
String toString() {
    return 'IdentityAttr.flag(flag: $flag)';
}


}

/// @nodoc
abstract mixin class $IdentityFlagCopyWith<$Res> implements $IdentityAttrCopyWith<$Res> {
  factory $IdentityFlagCopyWith(IdentityFlag value, $Res Function(IdentityFlag) _then) = _$IdentityFlagCopyWithImpl;
@useResult
$Res call({
 bool flag
});




}
/// @nodoc
class _$IdentityFlagCopyWithImpl<$Res>
    implements $IdentityFlagCopyWith<$Res> {
  _$IdentityFlagCopyWithImpl(this._self, this._then);

  final IdentityFlag _self;
  final $Res Function(IdentityFlag) _then;

/// Create a copy of IdentityAttr
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? flag = null,}) {
  return _then(IdentityFlag(
null == flag ? _self.flag : flag // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}


}

/// @nodoc


class IdentityNumber extends IdentityAttr {
  const IdentityNumber(this.number): super._();
  

 final  num number;

/// Create a copy of IdentityAttr
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$IdentityNumberCopyWith<IdentityNumber> get copyWith => _$IdentityNumberCopyWithImpl<IdentityNumber>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is IdentityNumber&&(identical(other.number, number) || other.number == number));
}


@override
int get hashCode {
    return Object.hash(runtimeType,number);
}

@override
String toString() {
    return 'IdentityAttr.number(number: $number)';
}


}

/// @nodoc
abstract mixin class $IdentityNumberCopyWith<$Res> implements $IdentityAttrCopyWith<$Res> {
  factory $IdentityNumberCopyWith(IdentityNumber value, $Res Function(IdentityNumber) _then) = _$IdentityNumberCopyWithImpl;
@useResult
$Res call({
 num number
});




}
/// @nodoc
class _$IdentityNumberCopyWithImpl<$Res>
    implements $IdentityNumberCopyWith<$Res> {
  _$IdentityNumberCopyWithImpl(this._self, this._then);

  final IdentityNumber _self;
  final $Res Function(IdentityNumber) _then;

/// Create a copy of IdentityAttr
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? number = null,}) {
  return _then(IdentityNumber(
null == number ? _self.number : number // ignore: cast_nullable_to_non_nullable
as num,
  ));
}


}

/// @nodoc


class IdentityImage extends IdentityAttr {
  const IdentityImage(this.media, this.bytes): super._();
  

 final  String media;
 final  Uint8List bytes;

/// Create a copy of IdentityAttr
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$IdentityImageCopyWith<IdentityImage> get copyWith => _$IdentityImageCopyWithImpl<IdentityImage>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is IdentityImage&&(identical(other.media, media) || other.media == media)&&const DeepCollectionEquality().equals(other.bytes, bytes));
}


@override
int get hashCode {
    return Object.hash(runtimeType,media,const DeepCollectionEquality().hash(bytes));
}

@override
String toString() {
    return 'IdentityAttr.image(media: $media, bytes: $bytes)';
}


}

/// @nodoc
abstract mixin class $IdentityImageCopyWith<$Res> implements $IdentityAttrCopyWith<$Res> {
  factory $IdentityImageCopyWith(IdentityImage value, $Res Function(IdentityImage) _then) = _$IdentityImageCopyWithImpl;
@useResult
$Res call({
 String media, Uint8List bytes
});




}
/// @nodoc
class _$IdentityImageCopyWithImpl<$Res>
    implements $IdentityImageCopyWith<$Res> {
  _$IdentityImageCopyWithImpl(this._self, this._then);

  final IdentityImage _self;
  final $Res Function(IdentityImage) _then;

/// Create a copy of IdentityAttr
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? media = null,Object? bytes = null,}) {
  return _then(IdentityImage(
null == media ? _self.media : media // ignore: cast_nullable_to_non_nullable
as String,null == bytes ? _self.bytes : bytes // ignore: cast_nullable_to_non_nullable
as Uint8List,
  ));
}


}

/// @nodoc
mixin _$AttrRead {

 String get name; String get from; IdentityAttr? get value;/// The reason there is no value; null when there is one, or for a
/// reason this client does not know ([problemName] has it).
 AttrProblem? get problem; String get problemName;/// Values a list left out.
 int get cut;
/// Create a copy of AttrRead
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$AttrReadCopyWith<AttrRead> get copyWith => _$AttrReadCopyWithImpl<AttrRead>(this as AttrRead, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as AttrRead;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is AttrRead&&(identical(other.name, _this.name) || other.name == _this.name)&&(identical(other.from, _this.from) || other.from == _this.from)&&(identical(other.value, _this.value) || other.value == _this.value)&&(identical(other.problem, _this.problem) || other.problem == _this.problem)&&(identical(other.problemName, _this.problemName) || other.problemName == _this.problemName)&&(identical(other.cut, _this.cut) || other.cut == _this.cut));
}


@override
int get hashCode {
  final _this = this as AttrRead;
  return Object.hash(runtimeType,_this.name,_this.from,_this.value,_this.problem,_this.problemName,_this.cut);
}

@override
String toString() {
  final _this = this as AttrRead;
  return 'AttrRead(name: ${_this.name}, from: ${_this.from}, value: ${_this.value}, problem: ${_this.problem}, problemName: ${_this.problemName}, cut: ${_this.cut})';
}


}

/// @nodoc
abstract mixin class $AttrReadCopyWith<$Res>  {
  factory $AttrReadCopyWith(AttrRead value, $Res Function(AttrRead) _then) = _$AttrReadCopyWithImpl;
@useResult
$Res call({
 String name, String from, IdentityAttr? value, AttrProblem? problem, String problemName, int cut
});


$IdentityAttrCopyWith<$Res>? get value;

}
/// @nodoc
class _$AttrReadCopyWithImpl<$Res>
    implements $AttrReadCopyWith<$Res> {
  _$AttrReadCopyWithImpl(this._self, this._then);

  final AttrRead _self;
  final $Res Function(AttrRead) _then;

/// Create a copy of AttrRead
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? name = null,Object? from = null,Object? value = freezed,Object? problem = freezed,Object? problemName = null,Object? cut = null,}) {
  return _then(AttrRead(
name: null == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String,from: null == from ? _self.from : from // ignore: cast_nullable_to_non_nullable
as String,value: freezed == value ? _self.value : value // ignore: cast_nullable_to_non_nullable
as IdentityAttr?,problem: freezed == problem ? _self.problem : problem // ignore: cast_nullable_to_non_nullable
as AttrProblem?,problemName: null == problemName ? _self.problemName : problemName // ignore: cast_nullable_to_non_nullable
as String,cut: null == cut ? _self.cut : cut // ignore: cast_nullable_to_non_nullable
as int,
  ));
}
/// Create a copy of AttrRead
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$IdentityAttrCopyWith<$Res>? get value {
    if (_self.value == null) {
    return null;
  }

  return $IdentityAttrCopyWith<$Res>(_self.value!, (value) {
    return _then(_self.copyWith(value: value));
  });
}
}


/// Adds pattern-matching-related methods to [AttrRead].
extension AttrReadPatterns on AttrRead {
/// A variant of `map` that fallback to returning `orElse`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeMap<TResult extends Object?>(TResult Function( _AttrRead value)?  $default,{required TResult orElse(),}){
final _that = this;
switch (_that) {
case _AttrRead() when $default != null:
return $default(_that);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// Callbacks receives the raw object, upcasted.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case final Subclass2 value:
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult map<TResult extends Object?>(TResult Function( _AttrRead value)  $default,){
final _that = this;
switch (_that) {
case _AttrRead():
return $default(_that);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `map` that fallback to returning `null`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>(TResult? Function( _AttrRead value)?  $default,){
final _that = this;
switch (_that) {
case _AttrRead() when $default != null:
return $default(_that);case _:
  return null;

}
}
/// A variant of `when` that fallback to an `orElse` callback.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>(TResult Function( String name,  String from,  IdentityAttr? value,  AttrProblem? problem,  String problemName,  int cut)?  $default,{required TResult orElse(),}) {final _that = this;
switch (_that) {
case _AttrRead() when $default != null:
return $default(_that.name,_that.from,_that.value,_that.problem,_that.problemName,_that.cut);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// As opposed to `map`, this offers destructuring.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case Subclass2(:final field2):
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult when<TResult extends Object?>(TResult Function( String name,  String from,  IdentityAttr? value,  AttrProblem? problem,  String problemName,  int cut)  $default,) {final _that = this;
switch (_that) {
case _AttrRead():
return $default(_that.name,_that.from,_that.value,_that.problem,_that.problemName,_that.cut);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `when` that fallback to returning `null`
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>(TResult? Function( String name,  String from,  IdentityAttr? value,  AttrProblem? problem,  String problemName,  int cut)?  $default,) {final _that = this;
switch (_that) {
case _AttrRead() when $default != null:
return $default(_that.name,_that.from,_that.value,_that.problem,_that.problemName,_that.cut);case _:
  return null;

}
}

}

/// @nodoc


class _AttrRead extends AttrRead {
  const _AttrRead({required this.name, required this.from, this.value, this.problem, this.problemName = '', this.cut = 0}): super._();
  

@override final  String name;
@override final  String from;
@override final  IdentityAttr? value;
/// The reason there is no value; null when there is one, or for a
/// reason this client does not know ([problemName] has it).
@override final  AttrProblem? problem;
@override@JsonKey() final  String problemName;
/// Values a list left out.
@override@JsonKey() final  int cut;

/// Create a copy of AttrRead
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$AttrReadCopyWith<_AttrRead> get copyWith => __$AttrReadCopyWithImpl<_AttrRead>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _AttrRead&&(identical(other.name, name) || other.name == name)&&(identical(other.from, from) || other.from == from)&&(identical(other.value, value) || other.value == value)&&(identical(other.problem, problem) || other.problem == problem)&&(identical(other.problemName, problemName) || other.problemName == problemName)&&(identical(other.cut, cut) || other.cut == cut));
}


@override
int get hashCode {
    return Object.hash(runtimeType,name,from,value,problem,problemName,cut);
}

@override
String toString() {
    return 'AttrRead(name: $name, from: $from, value: $value, problem: $problem, problemName: $problemName, cut: $cut)';
}


}

/// @nodoc
abstract mixin class _$AttrReadCopyWith<$Res> implements $AttrReadCopyWith<$Res> {
  factory _$AttrReadCopyWith(_AttrRead value, $Res Function(_AttrRead) _then) = __$AttrReadCopyWithImpl;
@override @useResult
$Res call({
 String name, String from, IdentityAttr? value, AttrProblem? problem, String problemName, int cut
});


@override $IdentityAttrCopyWith<$Res>? get value;

}
/// @nodoc
class __$AttrReadCopyWithImpl<$Res>
    implements _$AttrReadCopyWith<$Res> {
  __$AttrReadCopyWithImpl(this._self, this._then);

  final _AttrRead _self;
  final $Res Function(_AttrRead) _then;

/// Create a copy of AttrRead
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? name = null,Object? from = null,Object? value = freezed,Object? problem = freezed,Object? problemName = null,Object? cut = null,}) {
  return _then(_AttrRead(
name: null == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String,from: null == from ? _self.from : from // ignore: cast_nullable_to_non_nullable
as String,value: freezed == value ? _self.value : value // ignore: cast_nullable_to_non_nullable
as IdentityAttr?,problem: freezed == problem ? _self.problem : problem // ignore: cast_nullable_to_non_nullable
as AttrProblem?,problemName: null == problemName ? _self.problemName : problemName // ignore: cast_nullable_to_non_nullable
as String,cut: null == cut ? _self.cut : cut // ignore: cast_nullable_to_non_nullable
as int,
  ));
}

/// Create a copy of AttrRead
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$IdentityAttrCopyWith<$Res>? get value {
    if (_self.value == null) {
    return null;
  }

  return $IdentityAttrCopyWith<$Res>(_self.value!, (value) {
    return _then(_self.copyWith(value: value));
  });
}
}

// dart format on
