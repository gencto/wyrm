// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'answer_book.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$AnswerBook {

 IList<SiteChoice> get choices; IMap<String, SiteAnswers> get sites;
/// Create a copy of AnswerBook
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$AnswerBookCopyWith<AnswerBook> get copyWith => _$AnswerBookCopyWithImpl<AnswerBook>(this as AnswerBook, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as AnswerBook;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is AnswerBook&&const DeepCollectionEquality().equals(other.choices, _this.choices)&&(identical(other.sites, _this.sites) || other.sites == _this.sites));
}


@override
int get hashCode {
  final _this = this as AnswerBook;
  return Object.hash(runtimeType,const DeepCollectionEquality().hash(_this.choices),_this.sites);
}

@override
String toString() {
  final _this = this as AnswerBook;
  return 'AnswerBook(choices: ${_this.choices}, sites: ${_this.sites})';
}


}

/// @nodoc
abstract mixin class $AnswerBookCopyWith<$Res>  {
  factory $AnswerBookCopyWith(AnswerBook value, $Res Function(AnswerBook) _then) = _$AnswerBookCopyWithImpl;
@useResult
$Res call({
 IList<SiteChoice> choices, IMap<String, SiteAnswers> sites
});




}
/// @nodoc
class _$AnswerBookCopyWithImpl<$Res>
    implements $AnswerBookCopyWith<$Res> {
  _$AnswerBookCopyWithImpl(this._self, this._then);

  final AnswerBook _self;
  final $Res Function(AnswerBook) _then;

/// Create a copy of AnswerBook
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? choices = null,Object? sites = null,}) {
  return _then(AnswerBook(
choices: null == choices ? _self.choices : choices // ignore: cast_nullable_to_non_nullable
as IList<SiteChoice>,sites: null == sites ? _self.sites : sites // ignore: cast_nullable_to_non_nullable
as IMap<String, SiteAnswers>,
  ));
}

}



/// @nodoc


class _AnswerBook implements AnswerBook {
  const _AnswerBook({this.choices = const IListConst([]), this.sites = const IMapConst({})});
  

@override@JsonKey() final  IList<SiteChoice> choices;
@override@JsonKey() final  IMap<String, SiteAnswers> sites;

/// Create a copy of AnswerBook
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$AnswerBookCopyWith<_AnswerBook> get copyWith => __$AnswerBookCopyWithImpl<_AnswerBook>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _AnswerBook&&const DeepCollectionEquality().equals(other.choices, choices)&&(identical(other.sites, sites) || other.sites == sites));
}


@override
int get hashCode {
    return Object.hash(runtimeType,const DeepCollectionEquality().hash(choices),sites);
}

@override
String toString() {
    return 'AnswerBook(choices: $choices, sites: $sites)';
}


}

/// @nodoc
abstract mixin class _$AnswerBookCopyWith<$Res> implements $AnswerBookCopyWith<$Res> {
  factory _$AnswerBookCopyWith(_AnswerBook value, $Res Function(_AnswerBook) _then) = __$AnswerBookCopyWithImpl;
@override @useResult
$Res call({
 IList<SiteChoice> choices, IMap<String, SiteAnswers> sites
});




}
/// @nodoc
class __$AnswerBookCopyWithImpl<$Res>
    implements _$AnswerBookCopyWith<$Res> {
  __$AnswerBookCopyWithImpl(this._self, this._then);

  final _AnswerBook _self;
  final $Res Function(_AnswerBook) _then;

/// Create a copy of AnswerBook
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? choices = null,Object? sites = null,}) {
  return _then(_AnswerBook(
choices: null == choices ? _self.choices : choices // ignore: cast_nullable_to_non_nullable
as IList<SiteChoice>,sites: null == sites ? _self.sites : sites // ignore: cast_nullable_to_non_nullable
as IMap<String, SiteAnswers>,
  ));
}


}

// dart format on
