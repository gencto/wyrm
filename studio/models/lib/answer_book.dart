import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';

import 'site_answers.dart';
import 'site_choice.dart';

part 'answer_book.freezed.dart';

/// The answers kept for one user on one gateway (docs/design/specs/offline.md
/// §3): the sites the switcher offered and what each site showed.
@freezed
abstract class AnswerBook with _$AnswerBook {
  const factory AnswerBook({
    @Default(IListConst([])) IList<SiteChoice> choices,
    @Default(IMapConst({})) IMap<String, SiteAnswers> sites,
  }) = _AnswerBook;
}
