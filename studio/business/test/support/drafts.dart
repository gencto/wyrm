// Drafts of the inbox (ADR 0058) for the tests.
import 'dart:convert';

import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/drafts/actions/take_draft_action.dart';
import 'package:business/redux/login/actions/log_in_action.dart';
import 'package:business/redux/login/actions/set_gateway_action.dart';
import 'package:business/redux/login/actions/set_password_action.dart';
import 'package:business/redux/login/actions/set_user_action.dart';
import 'package:business/wyrm/drafts/draft_answer.dart';
import 'package:models/draft_source.dart';

const chatSource = DraftSource.chat(link: 'agent', task: 't1');

/// The parts these tests draw.
const Map<String, Object> smallCatalog = {
  'Text': {
    'type': 'object',
    'properties': {
      'text': <String, Object?>{
        'properties': {'path': <String, Object?>{}},
      },
    },
  },
  'Column': {
    'type': 'object',
    'properties': {
      'children': <String, Object?>{},
    },
  },
};

/// A page of the parts [parts], as a change of a draft names it.
List<Object?> pageDoc(List<Map<String, Object?>> parts) => [
  {
    'version': 'v0.9.1',
    'createSurface': {'surfaceId': 's', 'catalogId': 'wyrm:views/0.1'},
  },
  {
    'version': 'v0.9.1',
    'updateComponents': {'surfaceId': 's', 'components': parts},
  },
];

List<Object?> textDoc(Object text) => pageDoc([
  {
    'id': 'root',
    'component': 'Column',
    'children': ['title'],
  },
  {'id': 'title', 'component': 'Text', 'text': text},
]);

String draftJson(
  List<Map<String, Object?>> changes, {
  String? project = 'pump-station',
  String title = 'Bigger numbers',
}) => jsonEncode({'title': title, 'project': ?project, 'changes': changes});

Map<String, Object?> pageChange(
  Object text, {
  String? base,
  String page = 'overview',
  String title = 'Overview',
}) => {
  'kind': 'page',
  'page': page,
  'base': base,
  'title': title,
  'doc': textDoc(text),
};

Future<DraftAnswer> take(
  Store<AppState> store,
  String text, [
  DraftSource source = chatSource,
]) async {
  final action = TakeDraftAction(text, source: source);
  await store.dispatchAndWait(action);
  return action.answer;
}

Future<void> logIn(Store<AppState> s) async {
  await s.dispatchAndWait(SetGatewayAction('http://g'));
  await s.dispatchAndWait(SetUserAction('admin'));
  await s.dispatchAndWait(SetPasswordAction('pw'));
  await s.dispatchAndWait(LogInAction());
}
