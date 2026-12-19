// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'view_version_entry.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$ViewVersionEntry {

/// 1, 2, …: it grows by one with each publish.
 int get number;/// Who published it (the gateway user's name).
 String get who;/// When (UTC).
 DateTime get published;
/// Create a copy of ViewVersionEntry
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ViewVersionEntryCopyWith<ViewVersionEntry> get copyWith => _$ViewVersionEntryCopyWithImpl<ViewVersionEntry>(this as ViewVersionEntry, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as ViewVersionEntry;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is ViewVersionEntry&&(identical(other.number, _this.number) || other.number == _this.number)&&(identical(other.who, _this.who) || other.who == _this.who)&&(identical(other.published, _this.published) || other.published == _this.published));
}


@override
int get hashCode {
  final _this = this as ViewVersionEntry;
  return Object.hash(runtimeType,_this.number,_this.who,_this.published);
}

@override
String toString() {
  final _this = this as ViewVersionEntry;
  return 'ViewVersionEntry(number: ${_this.number}, who: ${_this.who}, published: ${_this.published})';
}


}

/// @nodoc
abstract mixin class $ViewVersionEntryCopyWith<$Res>  {
  factory $ViewVersionEntryCopyWith(ViewVersionEntry value, $Res Function(ViewVersionEntry) _then) = _$ViewVersionEntryCopyWithImpl;
@useResult
$Res call({
 int number, String who, DateTime published
});




}
/// @nodoc
class _$ViewVersionEntryCopyWithImpl<$Res>
    implements $ViewVersionEntryCopyWith<$Res> {
  _$ViewVersionEntryCopyWithImpl(this._self, this._then);

  final ViewVersionEntry _self;
  final $Res Function(ViewVersionEntry) _then;

/// Create a copy of ViewVersionEntry
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? number = null,Object? who = null,Object? published = null,}) {
  return _then(ViewVersionEntry(
number: null == number ? _self.number : number // ignore: cast_nullable_to_non_nullable
as int,who: null == who ? _self.who : who // ignore: cast_nullable_to_non_nullable
as String,published: null == published ? _self.published : published // ignore: cast_nullable_to_non_nullable
as DateTime,
  ));
}

}



/// @nodoc


class _ViewVersionEntry implements ViewVersionEntry {
  const _ViewVersionEntry({required this.number, required this.who, required this.published});
  

/// 1, 2, …: it grows by one with each publish.
@override final  int number;
/// Who published it (the gateway user's name).
@override final  String who;
/// When (UTC).
@override final  DateTime published;

/// Create a copy of ViewVersionEntry
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$ViewVersionEntryCopyWith<_ViewVersionEntry> get copyWith => __$ViewVersionEntryCopyWithImpl<_ViewVersionEntry>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _ViewVersionEntry&&(identical(other.number, number) || other.number == number)&&(identical(other.who, who) || other.who == who)&&(identical(other.published, published) || other.published == published));
}


@override
int get hashCode {
    return Object.hash(runtimeType,number,who,published);
}

@override
String toString() {
    return 'ViewVersionEntry(number: $number, who: $who, published: $published)';
}


}

/// @nodoc
abstract mixin class _$ViewVersionEntryCopyWith<$Res> implements $ViewVersionEntryCopyWith<$Res> {
  factory _$ViewVersionEntryCopyWith(_ViewVersionEntry value, $Res Function(_ViewVersionEntry) _then) = __$ViewVersionEntryCopyWithImpl;
@override @useResult
$Res call({
 int number, String who, DateTime published
});




}
/// @nodoc
class __$ViewVersionEntryCopyWithImpl<$Res>
    implements _$ViewVersionEntryCopyWith<$Res> {
  __$ViewVersionEntryCopyWithImpl(this._self, this._then);

  final _ViewVersionEntry _self;
  final $Res Function(_ViewVersionEntry) _then;

/// Create a copy of ViewVersionEntry
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? number = null,Object? who = null,Object? published = null,}) {
  return _then(_ViewVersionEntry(
number: null == number ? _self.number : number // ignore: cast_nullable_to_non_nullable
as int,who: null == who ? _self.who : who // ignore: cast_nullable_to_non_nullable
as String,published: null == published ? _self.published : published // ignore: cast_nullable_to_non_nullable
as DateTime,
  ));
}


}

// dart format on
