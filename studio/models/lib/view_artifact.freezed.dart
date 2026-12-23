// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'view_artifact.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$ViewArtifact {

/// The name of its file among the project's files.
 String get file;/// The key patterns it may read (Zenoh wildcards).
 IList<String> get reads;/// The key patterns it may set, or run actions of.
 IList<String> get writes;/// The stored DQL queries it may read, as `dql:<name>`.
 IList<String> get queries;/// *Allow setting values* was given for the file whose SHA-256 this is
/// (hex); null: to nobody. It holds for those bytes only: under other
/// bytes every write is refused and nobody is asked.
 String? get allowWrites;
/// Create a copy of ViewArtifact
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ViewArtifactCopyWith<ViewArtifact> get copyWith => _$ViewArtifactCopyWithImpl<ViewArtifact>(this as ViewArtifact, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as ViewArtifact;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is ViewArtifact&&(identical(other.file, _this.file) || other.file == _this.file)&&const DeepCollectionEquality().equals(other.reads, _this.reads)&&const DeepCollectionEquality().equals(other.writes, _this.writes)&&const DeepCollectionEquality().equals(other.queries, _this.queries)&&(identical(other.allowWrites, _this.allowWrites) || other.allowWrites == _this.allowWrites));
}


@override
int get hashCode {
  final _this = this as ViewArtifact;
  return Object.hash(runtimeType,_this.file,const DeepCollectionEquality().hash(_this.reads),const DeepCollectionEquality().hash(_this.writes),const DeepCollectionEquality().hash(_this.queries),_this.allowWrites);
}

@override
String toString() {
  final _this = this as ViewArtifact;
  return 'ViewArtifact(file: ${_this.file}, reads: ${_this.reads}, writes: ${_this.writes}, queries: ${_this.queries}, allowWrites: ${_this.allowWrites})';
}


}

/// @nodoc
abstract mixin class $ViewArtifactCopyWith<$Res>  {
  factory $ViewArtifactCopyWith(ViewArtifact value, $Res Function(ViewArtifact) _then) = _$ViewArtifactCopyWithImpl;
@useResult
$Res call({
 String file, IList<String> reads, IList<String> writes, IList<String> queries, String? allowWrites
});




}
/// @nodoc
class _$ViewArtifactCopyWithImpl<$Res>
    implements $ViewArtifactCopyWith<$Res> {
  _$ViewArtifactCopyWithImpl(this._self, this._then);

  final ViewArtifact _self;
  final $Res Function(ViewArtifact) _then;

/// Create a copy of ViewArtifact
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? file = null,Object? reads = null,Object? writes = null,Object? queries = null,Object? allowWrites = freezed,}) {
  return _then(ViewArtifact(
file: null == file ? _self.file : file // ignore: cast_nullable_to_non_nullable
as String,reads: null == reads ? _self.reads : reads // ignore: cast_nullable_to_non_nullable
as IList<String>,writes: null == writes ? _self.writes : writes // ignore: cast_nullable_to_non_nullable
as IList<String>,queries: null == queries ? _self.queries : queries // ignore: cast_nullable_to_non_nullable
as IList<String>,allowWrites: freezed == allowWrites ? _self.allowWrites : allowWrites // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}

}



/// @nodoc


class _ViewArtifact implements ViewArtifact {
  const _ViewArtifact({required this.file, this.reads = const IListConst([]), this.writes = const IListConst([]), this.queries = const IListConst([]), this.allowWrites});
  

/// The name of its file among the project's files.
@override final  String file;
/// The key patterns it may read (Zenoh wildcards).
@override@JsonKey() final  IList<String> reads;
/// The key patterns it may set, or run actions of.
@override@JsonKey() final  IList<String> writes;
/// The stored DQL queries it may read, as `dql:<name>`.
@override@JsonKey() final  IList<String> queries;
/// *Allow setting values* was given for the file whose SHA-256 this is
/// (hex); null: to nobody. It holds for those bytes only: under other
/// bytes every write is refused and nobody is asked.
@override final  String? allowWrites;

/// Create a copy of ViewArtifact
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$ViewArtifactCopyWith<_ViewArtifact> get copyWith => __$ViewArtifactCopyWithImpl<_ViewArtifact>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _ViewArtifact&&(identical(other.file, file) || other.file == file)&&const DeepCollectionEquality().equals(other.reads, reads)&&const DeepCollectionEquality().equals(other.writes, writes)&&const DeepCollectionEquality().equals(other.queries, queries)&&(identical(other.allowWrites, allowWrites) || other.allowWrites == allowWrites));
}


@override
int get hashCode {
    return Object.hash(runtimeType,file,const DeepCollectionEquality().hash(reads),const DeepCollectionEquality().hash(writes),const DeepCollectionEquality().hash(queries),allowWrites);
}

@override
String toString() {
    return 'ViewArtifact(file: $file, reads: $reads, writes: $writes, queries: $queries, allowWrites: $allowWrites)';
}


}

/// @nodoc
abstract mixin class _$ViewArtifactCopyWith<$Res> implements $ViewArtifactCopyWith<$Res> {
  factory _$ViewArtifactCopyWith(_ViewArtifact value, $Res Function(_ViewArtifact) _then) = __$ViewArtifactCopyWithImpl;
@override @useResult
$Res call({
 String file, IList<String> reads, IList<String> writes, IList<String> queries, String? allowWrites
});




}
/// @nodoc
class __$ViewArtifactCopyWithImpl<$Res>
    implements _$ViewArtifactCopyWith<$Res> {
  __$ViewArtifactCopyWithImpl(this._self, this._then);

  final _ViewArtifact _self;
  final $Res Function(_ViewArtifact) _then;

/// Create a copy of ViewArtifact
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? file = null,Object? reads = null,Object? writes = null,Object? queries = null,Object? allowWrites = freezed,}) {
  return _then(_ViewArtifact(
file: null == file ? _self.file : file // ignore: cast_nullable_to_non_nullable
as String,reads: null == reads ? _self.reads : reads // ignore: cast_nullable_to_non_nullable
as IList<String>,writes: null == writes ? _self.writes : writes // ignore: cast_nullable_to_non_nullable
as IList<String>,queries: null == queries ? _self.queries : queries // ignore: cast_nullable_to_non_nullable
as IList<String>,allowWrites: freezed == allowWrites ? _self.allowWrites : allowWrites // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}


}

// dart format on
