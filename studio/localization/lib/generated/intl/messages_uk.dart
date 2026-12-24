// DO NOT EDIT. This is code generated via package:intl/generate_localized.dart
// This is a library that provides messages for a uk locale. All the
// messages from the main program should be duplicated here with the same
// function name.

// Ignore issues from commonly used lints in this file.
// ignore_for_file:unnecessary_brace_in_string_interps, unnecessary_new
// ignore_for_file:prefer_single_quotes,comment_references, directives_ordering
// ignore_for_file:annotate_overrides,prefer_generic_function_type_aliases
// ignore_for_file:unused_import, file_names, avoid_escaping_inner_quotes
// ignore_for_file:unnecessary_string_interpolations, unnecessary_string_escapes

import 'package:intl/intl.dart';
import 'package:intl/message_lookup_by_library.dart';

final messages = new MessageLookup();

typedef String MessageIfAbsent(String messageStr, List<dynamic> args);

class MessageLookup extends MessageLookupByLibrary {
  String get localeName => 'uk';

  static String m0(site) => "Доступ на ${site}";

  static String m1(version) => "Оновити до ${version}";

  static String m2(action) => "${action}: є відповідь";

  static String m3(action) =>
      "${action}: дія не вдалася; наступні зміни не застосовано.";

  static String m4(n) => "${n} вх.";

  static String m5(name) => "Дії вузла ${name}";

  static String m6(example) =>
      "Префікс ключа, під яким агент може пропонувати зміни, повністю: ${example}.";

  static String m7(n) => "${n} д тому";

  static String m8(n) => "${n} год тому";

  static String m9(n) => "${n} хв тому";

  static String m10(type) => "збій (${type})";

  static String m11(code) => "HTTP ${code}";

  static String m12(ms) => "${ms} мс";

  static String m13(after) => "з’єднання відхилено через ${after}";

  static String m14(path) => "Збережено ${path}";

  static String m15(s) => "${s} с";

  static String m16(path) => "не шлюз WYRM: поле ${path} не читається";

  static String m17(id) => "невідомо: потрібен config на sys/links/${id}";

  static String m18(count) =>
      "${Intl.plural(count, one: 'Застосувати ${count} зміну', few: 'Застосувати ${count} зміни', other: 'Застосувати ${count} змін')}";

  static String m19(n) =>
      "${Intl.plural(n, one: '${n} крок без позначки змінює щось і виконується власним ключем агента; його не можна пропустити. Щоб зупинити його, відхиліть план.', few: '${n} кроки без позначки змінюють щось і виконуються власним ключем агента; їх не можна пропустити. Щоб зупинити їх, відхиліть план.', other: '${n} кроків без позначки змінюють щось і виконуються власним ключем агента; їх не можна пропустити. Щоб зупинити їх, відхиліть план.')}";

  static String m20(n) =>
      "${Intl.plural(n, one: 'Схвалити ${n} зміну й запустити', few: 'Схвалити ${n} зміни й запустити', other: 'Схвалити ${n} змін і запустити')}";

  static String m21(site) =>
      "Це завдання на сайті ${site}. Цей шлюз підписує схвалення лише для завдань власного сайту. Схваліть його через шлюз сайту ${site}.";

  static String m22(why) => "Схвалення відхилено; завдання ще чекає. ${why}";

  static String m23(step) =>
      "аргументи кроку ${step} приховано: їхня схема невідома. Покажіть їх, потім схвалюйте.";

  static String m24(n) =>
      "Спершу покажіть аргументи кроку ${n}: його схема невідома, тому їх приховано.";

  static String m25(role) =>
      "Підписує один токен на кожен позначений крок з вашими правами (${role}). Непозначені кроки пропускаються.";

  static String m26(file, action, key, args) =>
      "Сторінка ${file} просить виконати ${action} на ${key} з ${args}.";

  static String m27(file, key, value) =>
      "Сторінка ${file} просить встановити ${key} у ${value}.";

  static String m28(file) => "HTML-сторінка ${file}";

  static String m29(count) => "Попросити адміністратора: ${count}";

  static String m30(n) => "просить приєднатися · ретранслює ${n}";

  static String m31(sites) => "просить ретранслювати: ${sites}";

  static String m32(kib) => "фото, ${kib} КіБ";

  static String m33(time) => "Прочитано ${time}. Зберігається лише в пам\'яті.";

  static String m34(from, time) =>
      "З ${from}, прочитано ${time}. Зберігається лише в пам\'яті.";

  static String m35(code) => "відмовлено (${code})";

  static String m36(id) =>
      "Лінк ${id} уже є на цьому брокері: його буде замінено на місці (той самий драйвер і режим), спершу створюється його точка відновлення.";

  static String m37(size, rights) => "Близько ${size} · ${rights}";

  static String m38(days) =>
      "Створюються під час роботи брокера і зберігаються на ньому ${Intl.plural(days, one: '${days} день', few: '${days} дні', many: '${days} днів', other: '${days} дня')}. Завантажте копію або надішліть у файлове сховище.";

  static String m39(name) => "Виберіть теку для ${name}";

  static String m40(link) => "Створити копію ${link}";

  static String m41(when) =>
      "Зберігається на брокері до ${when} (резервні копії).";

  static String m42(done, size) => "Завантаження: ${done} з ${size}";

  static String m43(what) => "Копію ${what} не створено";

  static String m44(site) =>
      "У ній ключі сайту: хто має файл і парольну фразу, той адміністратор ${site}.";

  static String m45(link) => "лінк ${link}";

  static String m46(n) => "Щонайменше ${n} символів";

  static String m47(what) => "Створення копії ${what}";

  static String m48(name) => "Видалити ${name}?";

  static String m49(percent) => "створюється · ${percent} %";

  static String m50(percent) => "надсилається · ${percent} %";

  static String m51(name) => "Збережено ${name}";

  static String m52(size, n) => "${size} · секцій: ${n}";

  static String m53(path) => "Збережено до ${path}; SHA-256 перевірено.";

  static String m54(site) =>
      "запечатано для ${site}: відкривається лише на брокері з його ключами";

  static String m55(error) => "Не надіслано: ${error}";

  static String m56(to) => "Надсилання до ${to}";

  static String m57(link) =>
      "Один файл .wyrm-link з усім, що потрібно ${link} для повернення тут або на іншому брокері.";

  static String m58(site) => "Резервна копія ${site}";

  static String m59(link) => "Резервна копія лінка ${link}";

  static String m60(days) =>
      "Зберігається в резервних копіях ${Intl.plural(days, one: '${days} день', few: '${days} дні', many: '${days} днів', other: '${days} дня')}.";

  static String m61(days) =>
      "Завантажується частинами, коли готова; також зберігається на брокері ${Intl.plural(days, one: '${days} день', few: '${days} дні', many: '${days} днів', other: '${days} дня')}.";

  static String m62(prop, part) => "Прив\'язати ${prop} елемента ${part}";

  static String m63(n) =>
      "${Intl.plural(n, one: '${n} блок', few: '${n} блоки', other: '${n} блоків')}";

  static String m64(brokers, devices) =>
      "${brokers} брокерів · ${devices} пристроїв";

  static String m65(driver) => "вбудований драйвер ${driver}";

  static String m66(version) => "Знову на ${version}";

  static String m67(tried, version) =>
      "${tried} не пройшла пробний старт. Наступний старт повернув ${version} і відновив площину керування з копії перед оновленням.";

  static String m68(version, latest) => "${version} · доступна ${latest}";

  static String m69(version) => "${version} · актуальна";

  static String m70(version) => "${version} · оновлення відкочено";

  static String m71(version) => "${version} на випробуванні";

  static String m72(version) =>
      "Якщо нова версія записує новішу SCHEMA, ${version} потім її не прочитає: відкат відновлює копію площини керування, зроблену перед оновленням, тож зміни після оновлення втрачаються.";

  static String m73(from, to) => "Зупинено на ${from}, запущено на ${to}";

  static String m74(version) => "${version} підготовлено";

  static String m75(back, all, seconds) => "${back} з ${all} за ${seconds} с";

  static String m76(time) =>
      "Studio втратила шлюз і пробує знову самостійно · ${time}";

  static String m77(version) => "Відкрити журнал ${version}";

  static String m78(site, version) => "${site} перезапускається на ${version}";

  static String m79(site, version) => "Відкотити ${site} до ${version}?";

  static String m80(when) => "можливий до ${when}";

  static String m81(site, version) => "${site} працює на ${version}";

  static String m82(version) =>
      "Оновлення підтверджено; ${version} і копія перед оновленням зберігаються для відкату.";

  static String m83(n) => "${n} с";

  static String m84(version) =>
      "Новий бінарник розміщується поруч із поточним; ${version} залишається на диску.";

  static String m85(version) =>
      "Брокер чисто зупиняється, і менеджер служб запускає ${version} (приблизно 5–15 с без брокера).";

  static String m86(version) =>
      "${version} працює на випробуванні: за 3 хв мають повернутися роутер, шлюз і його лінки.";

  static String m87(version) =>
      "Потім він підтверджує себе. Якщо ні, наступний старт повертає ${version} з копією з кроку 1.";

  static String m88(site, version) => "Оновити ${site} до wyrmd ${version}";

  static String m89(site) => "Введіть ${site} для підтвердження";

  static String m90(site) => "${site} оновлено";

  static String m91(site) => "Оновлення ${site}";

  static String m92(site) => "підписано CA · ${site} CA";

  static String m93(title) => "${title} (процес)";

  static String m94(n) =>
      "${Intl.plural(n, one: '${n} блок стає', few: '${n} блоки стають', other: '${n} блоків стають')} одним блоком цього флоу. Дроти, що перетинають його межу, стають його входами та виходами.";

  static String m95(field, names) => "${field} · ${names}";

  static String m96(count) => "ключів верхнього рівня: ${count}";

  static String m97(rev) => "ред. ${rev}";

  static String m98(rev, detail) => "ред. ${rev}: ${detail}";

  static String m99(n) =>
      "${Intl.plural(n, zero: 'нічого · його здогад', one: '${n} зміна · його здогад', few: '${n} зміни · його здогад', other: '${n} змін · його здогад')}";

  static String m100(count) => "ще ${count}";

  static String m101(name) => "Відкрити ${name}";

  static String m102(name) => "Відкрити потік ${name}";

  static String m103(name) => "Відкрити перегляд ${name}";

  static String m104(count) =>
      "${Intl.plural(count, zero: 'без дочірніх вузлів', one: '${count} дочірній вузол', few: '${count} дочірні вузли', other: '${count} дочірніх вузлів')}";

  static String m105(entry) => "файлу ${entry} немає в zip";

  static String m106(n) => "записів: ${n}";

  static String m107(hosts) => "немає файлу для ${hosts}";

  static String m108(what) => "${what} завантажує брокер";

  static String m109(kib) => "${kib} KiB";

  static String m110(kib, files) => "${kib} KiB, файлів: ${files}";

  static String m111(id, mode, driver, site, broker, created) =>
      "${id} · ${mode} · ${driver} · із ${site} (wyrmd ${broker}, ${created})";

  static String m112(field) => "немає ${field}";

  static String m113(fields) => "немає або хибні: ${fields}";

  static String m114(name, version) =>
      "${name} ${version}: назва — сегмент ключа, версія — 1–32 знаки з A–Z a–z 0–9 . _ - +";

  static String m115(host) => "немає файлу для ${host}";

  static String m116(file) => "у корені архіву немає ${file}";

  static String m117(file) => "${file} — не JSON";

  static String m118(file, at) => "${file} — не JSON (на знаку ${at})";

  static String m119(file) => "${file} — не об’єкт JSON";

  static String m120(mib) =>
      "${mib} MiB: Studio не читає; брокер перевірить після вивантаження. Назви лінк на наступному кроці";

  static String m121(entry) => "${entry} — не WebAssembly";

  static String m122(kind) =>
      "копія виду ${kind}: «Додати лінк» бере копію лінка (.wyrm-link); копію брокера відновлюють у Системі";

  static String m123(name, version) => "${name} ${version}, є у файлі";

  static String m124(name, version) =>
      "${name} ${version} немає у файлі: він має бути встановлений на брокері";

  static String m125(path) => "шлях не відносний: ${path}";

  static String m126(n) => "wyrm_link ${n}";

  static String m127(found, speak) =>
      "wyrm_link ${found}; брокери працюють з ${speak}";

  static String m128(site) =>
      "запечатано для ${site}: файл відкриється лише на брокері з ключами цього сайту";

  static String m129(name) => "символьне посилання: ${name}";

  static String m130(file) =>
      "${file} має глибшу вкладеність, ніж дозволено маніфесту";

  static String m131(file) =>
      "${file} має глибшу вкладеність, ніж дозволено профілю";

  static String m132(mib, limit) => "${mib} MiB; не більше ніж ${limit} MiB";

  static String m133(mib, limit) =>
      "${mib} MiB у zip; не більше ніж ${limit} MiB";

  static String m134(files, mib, maxFiles, maxMib) =>
      "файлів: ${files}, розпаковано ${mib} MiB; не більше ніж ${maxFiles} і ${maxMib} MiB";

  static String m135(field) => "${field} — поле, якого цей файл не має";

  static String m136(fields) => "невідомі поля: ${fields}";

  static String m137(field, found) =>
      "${field}: ${found} — назва, якої ця Studio не знає";

  static String m138(field) => "${field} має не ту форму, яку має в маніфесті";

  static String m139(field) => "${field} має не ту форму, яку має в профілі";

  static String m140(answer) => "з картки: ${answer}";

  static String m141(answer) => "своїми словами: ${answer}";

  static String m142(count, total) => "${count} з ${total} рядків";

  static String m143(n) => "Список бере щонайбільше ${n} елементів";

  static String m144(n) => "Щонайбільше ${n} умов";

  static String m145(op) => "${op} (не підходить цій колонці)";

  static String m146(port) =>
      "Порт ${port}: показати його на блоці. Дріт у нього замінює значення.";

  static String m147(site) =>
      "${site} під’єднується до нього; там авторизують ${site}.";

  static String m148(size) => "data_dir ${size}";

  static String m149(id) => "Відкликати допуск ${id}?";

  static String m150(flow) =>
      "Чернетка «${flow}» замінить версію, що працює зараз.";

  static String m151(who) => "розгорнув ${who}";

  static String m152(name) => "Забути ${name}?";

  static String m153(method, when) => "${method} · ${when}";

  static String m154(user) =>
      "${user} більше не зможе відмикати ним; лише вхід з паролем. Запис лишається як видалений вами, доки його не забудуть.";

  static String m155(name) => "Видалити ${name}?";

  static String m156(n, where) =>
      "${Intl.plural(n, one: '${n} gateway у ${where} · оголошено через DNS-SD', few: '${n} gateway у ${where} · оголошено через DNS-SD', other: '${n} gateway у ${where} · оголошено через DNS-SD')}";

  static String m157(where) => "Пошук у ${where}…";

  static String m158(where) => "За 8 с у ${where} не відповів жоден gateway";

  static String m159(n, range) =>
      "${Intl.plural(n, one: '${n} gateway у ${range} · знайдено перевіркою діапазону', few: '${n} gateway у ${range} · знайдено перевіркою діапазону', other: '${n} gateway у ${range} · знайдено перевіркою діапазону')}";

  static String m160(range, port) => "Перевірка ${range} на порту ${port}…";

  static String m161(steps) =>
      "Завдання виконано. Пропущені кроки: ${steps}. Попросіть їх окремим завданням; його план схвалюють окремо.";

  static String m162(device) =>
      "Працює на ${device}; брокер не може його запустити чи зупинити.";

  static String m163(flow) => "потоком, який він розміщує як ${flow}";

  static String m164(count) =>
      "${Intl.plural(count, one: '${count} зауваження', few: '${count} зауваження', other: '${count} зауважень')}";

  static String m165(name) => "Від ${name}";

  static String m166(size) =>
      "HTML-сторінка, ${size}. Показано її текст: сторінка чернетки не запускається.";

  static String m167(block) => "у блоці ${block}";

  static String m168(level) => "Найбільше, що може потік: ${level}";

  static String m169(level, was) =>
      "Найбільше, що може потік: ${level} (зараз: ${was})";

  static String m170(id, site) => "Потік даних ${id} на ${site}";

  static String m171(name) => "Проєкт ${name}";

  static String m172(page) => "на сторінці ${page}";

  static String m173(count) =>
      "${Intl.plural(count, one: 'Додано ${count} частину', few: 'Додано ${count} частини', other: 'Додано ${count} частин')}";

  static String m174(count) =>
      "${Intl.plural(count, one: 'Змінено ${count} частину', few: 'Змінено ${count} частини', other: 'Змінено ${count} частин')}";

  static String m175(count) =>
      "${Intl.plural(count, one: 'Вилучено ${count} частину', few: 'Вилучено ${count} частини', other: 'Вилучено ${count} частин')}";

  static String m176(text) => "Твоя відповідь: ${text}";

  static String m177(count) =>
      "${Intl.plural(count, zero: 'Переглянути чернетки', other: 'Переглянути чернетки (${count})')}";

  static String m178(count) =>
      "${Intl.plural(count, one: '${count} чернетка чекає', few: '${count} чернетки чекають', other: '${count} чернеток чекають')}";

  static String m179(n) =>
      "${Intl.plural(n, one: '${n} копія', few: '${n} копії', other: '${n} копій')}";

  static String m180(copy, item) => "${copy} · ${item}";

  static String m181(n) =>
      "${Intl.plural(n, one: 'Створюється на кожен елемент: ${n} копія', few: 'Створюється на кожен елемент: ${n} копії', other: 'Створюється на кожен елемент: ${n} копій')}";

  static String m182(n) =>
      "${Intl.plural(n, one: '${n} зв\'язок називає копію, якої немає у списку', few: '${n} зв\'язки називають копію, якої немає у списку', other: '${n} зв\'язків називають копію, якої немає у списку')}";

  static String m183(name) =>
      "${name} має константу і в цьому екземплярі: спершу очистьте її";

  static String m184(name) => "Блок не має входу ${name}";

  static String m185(name) =>
      "${name} лише для читання: його задає тільки внутрішня частина блоку";

  static String m186(max) => "Довший за ${max} байтів";

  static String m187(mark) =>
      "Усередині блоку напишіть ${mark} як цілий сегмент шляху блоку дії або запису: кожна копія ставить туди свій елемент.";

  static String m188(n, max) => "Елементів: ${n}, дозволено не більше ${max}";

  static String m189(copy) =>
      "Цей зв\'язок називає копію ${copy}, якої немає у списку";

  static String m190(id) => "Параметри ${id}";

  static String m191(time) =>
      "Решта подробиць у журналі брокера близько ${time}.";

  static String m192(field) =>
      "У формі поле ${field} позначено; виправте його та надішліть знову.";

  static String m193(role, site) =>
      "Ваша роль: ${role}. На ${site} нічого не змінено.";

  static String m194(call, key) => "${call} на ${key}";

  static String m195(type) => "studio · ${type}";

  static String m196(label, value) => "${label}: ${value}";

  static String m197(thing) => "розгорнути ${thing}";

  static String m198(thing) => "встановити ${thing}";

  static String m199(thing) => "отримати список ${thing}";

  static String m200(thing) => "увійти до ${thing}";

  static String m201(thing) => "відкрити ${thing}";

  static String m202(thing) => "прочитати ${thing}";

  static String m203(thing) => "вилучити ${thing}";

  static String m204(call, thing) => "виконати ${call} на ${thing}";

  static String m205(thing) => "зберегти ${thing}";

  static String m206(thing) => "запустити ${thing}";

  static String m207(step) => "завершити «${step}»";

  static String m208(thing) => "зупинити ${thing}";

  static String m209(thing) => "записати ${thing}";

  static String m210(thing) => "Розгортання ${thing}";

  static String m211(thing) => "Встановлення ${thing}";

  static String m212(thing) => "Список ${thing}";

  static String m213(thing) => "Вхід до ${thing}";

  static String m214(thing) => "Відкриття ${thing}";

  static String m215(thing) => "Читання ${thing}";

  static String m216(thing) => "Вилучення ${thing}";

  static String m217(call, thing) => "${call} на ${thing}";

  static String m218(thing) => "Збереження ${thing}";

  static String m219(thing) => "Запуск ${thing}";

  static String m220(thing) => "Зупинка ${thing}";

  static String m221(thing) => "Запис ${thing}";

  static String m222(offset, size) =>
      "Файл закінчився на ${offset} з ${size} байтів.";

  static String m223(why) => "${why}. Нічого не надіслано.";

  static String m224(flow) =>
      "Визначення флоу ${flow} не те, яке читає Studio.";

  static String m225(name) =>
      "Блок бібліотеки ${name} не той, який читає Studio.";

  static String m226(platform) => "На ${platform} немає ключа пристрою.";

  static String m227(call) => "${call}";

  static String m228(name) => "Жоден лінк не запускає пакет ${name}.";

  static String m229(site) => "Брокер на ${site} не відповів.";

  static String m230(status) => "Брокер відповів ${status} без повідомлення.";

  static String m231(status, message) => "${status}: ${message}";

  static String m232(task) =>
      "Запис завдання ${task} не той, який читає Studio.";

  static String m233(id) => "пристрій ${id}";

  static String m234(time) => "${time} (місцевий)";

  static String m235(doing, site) => "${doing}: помилка на ${site}";

  static String m236(doing) => "${doing}: помилка";

  static String m237(site, what) => "${site} зайнятий: ${what} не почато";

  static String m238(thing) => "${thing} більше немає";

  static String m239(thing) => "Історія ${thing} недоступна";

  static String m240(site) => "${site} не відповідає";

  static String m241(thing) => "Не вдалося прочитати ${thing}";

  static String m242(what) => "Ви не можете ${what}";

  static String m243(site) => "Живі значення з ${site} зупинилися";

  static String m244(what) => "Studio не вдалося ${what}";

  static String m245(thing, call) => "${thing} не підтримує ${call}";

  static String m246(seconds) => "Ще раз через ${seconds} с";

  static String m247(what, field) => "${what} Не читається поле ${field}.";

  static String m248(user, role) => "${user} (${role})";

  static String m249(key) =>
      "Цей екран читає ${key}. Сесія для одного екрана не може його охопити. Скопіюйте посилання та увійдіть на сторінці.";

  static String m250(count, most) =>
      "Цей екран читає ${count} ключів. Сесія для одного екрана приймає щонайбільше ${most}. Скопіюйте посилання та увійдіть на сторінці.";

  static String m251(name) =>
      "Gateway не підтверджує сервер перегляду за адресою ${name}. Він відхиляє власні імена та адреси, а також імена, які не є іменами комп\'ютера. Приберіть це ім\'я або вкажіть інше, яке веде на цей комп\'ютер.";

  static String m252(s) => "кожні ${s} с";

  static String m253(version) => "v${version}";

  static String m254(reason) =>
      "Нечитаний файл не вдалося відкласти: ${reason}";

  static String m255(name) =>
      "Нечитаний файл лишиться поруч із новим як ${name}. Ви знову додасте свої gateway та увійдете.";

  static String m256(panel) => "Studio не вдалося намалювати: ${panel}";

  static String m257(panel) => "Не вдалося намалювати: ${panel}";

  static String m258(word, n) => "${word} ${n}";

  static String m259(when) => "уперше ${when}";

  static String m260(mode) =>
      "замінює цей план; з require_approval «${mode}» кроки запису нового плану виконуються без людини";

  static String m261(copy) => "Копія ${copy}";

  static String m262(copy, label) => "Копія ${copy} · ${label}";

  static String m263(v) => "v${v} розгорнуто";

  static String m264(v) => "v${v} · помилка";

  static String m265(row) => "Рядок ${row}";

  static String m266(row, label) => "Рядок ${row} · ${label}";

  static String m267(n) => "Запуск ${n}";

  static String m268(done, total) => "${done} з ${total}";

  static String m269(n) =>
      "${Intl.plural(n, one: '${n} з помилкою', few: '${n} з помилкою', other: '${n} з помилкою')}";

  static String m270(n) =>
      "${Intl.plural(n, one: '${n} крок', few: '${n} кроки', other: '${n} кроків')}";

  static String m271(v) => "v${v} зупинено";

  static String m272(v) => "Версія ${v}";

  static String m273(site) => "Потоки на ${site}";

  static String m274(count) => "Блоків: ${count}";

  static String m275(label) => "Відкріпити «${label}» від блока";

  static String m276(task, steps) =>
      "Виконай кроки, пропущені в плані завдання ${task}: ${steps}.";

  static String m277(n) =>
      "${n} не записано: ваші права вже сплили. Вони діють 5 хв після вашого останнього виклику в цій задачі; хід після запуску їх не поновлює.";

  static String m278(n) => "${n} не записано: це не ключ вузла.";

  static String m279(n) => "${n} не записано: задача тримає не більше 12.";

  static String m280(n) =>
      "${n} не записано: поза тим, що можете читати ви або агент.";

  static String m281(n) =>
      "${n} не записано: ваші права не були відомі (агент перезапустився, або запит їх не мав).";

  static String m282(host, ms) => "${host} · відповів за ${ms} мс";

  static String m283(host) => "Немає відповіді від ${host}";

  static String m284(key) => "Перейти до ${key}";

  static String m285(id) => "Доступ для ${id}";

  static String m286(site) =>
      "Вузол під wy/${site}/downstream, dataflows або storage. Пишіть ${site} як є: брокер підставить власну назву.";

  static String m287(node) => "Розкажіть, що знаєте про ${node}…";

  static String m288(days) => "сирі дані ${days} д";

  static String m289(n) => "${n} рядів";

  static String m290(size) => "Історик ${size}";

  static String m291(id) => "Історія параметрів ${id}";

  static String m292(status) =>
      "Не вдалося прочитати історію: ${status}. Подробиці в «Проблемах».";

  static String m293(main, standby) => "${main} · резерв ${standby}";

  static String m294(n) =>
      "${Intl.plural(n, one: '${n} вхід', few: '${n} входи', other: '${n} входів')}";

  static String m295(name) =>
      "${name} ще нічого не читає. Надайте йому читання на вузли, значення яких ідуть угору.";

  static String m296(name, broker) => "${name} встановлено на ${broker}.";

  static String m297(n) =>
      "${Intl.plural(n, zero: 'у цьому флоу немає екземплярів', one: '${n} екземпляр у цьому флоу', few: '${n} екземпляри в цьому флоу', other: '${n} екземплярів у цьому флоу')} · зміна тут змінює всі";

  static String m298(count) => "Скопійовано ключів: ${count}";

  static String m299(lag) => "відставання ${lag}";

  static String m300(time) => "останнє читання ${time}";

  static String m301(n) =>
      "${Intl.plural(n, one: 'уже ${n} лінк', few: 'уже ${n} лінки', other: 'уже ${n} лінків')}";

  static String m302(n) =>
      "${Intl.plural(n, one: '${n} лінк', few: '${n} лінки', other: '${n} лінків')}";

  static String m303(site) =>
      "Запускає і стежить ${site}: вбудовані драйвери і встановлені пакети. Їх можна зупинити, змінити, оновити й видалити.";

  static String m304(site) => "Лінки на ${site}";

  static String m305(first, last) => "${first} і ${last}";

  static String m306(status) =>
      "Не вдалося прочитати список дочірніх вузлів: ${status}. Подробиці в «Проблемах».";

  static String m307(first, last) => "${first} або ${last}";

  static String m308(n) =>
      "${Intl.plural(n, one: '${n} зміна чекає в «Переглянути і застосувати»; її збережено.', few: '${n} зміни чекають у «Переглянути і застосувати»; їх збережено.', other: '${n} змін чекають у «Переглянути і застосувати»; їх збережено.')}";

  static String m309(reason) => "Шлюз відмовив: ${reason}.";

  static String m310(label) => "Відкриваємо сторінку входу ${label}…";

  static String m311(label) =>
      "Завершіть вхід через ${label} у браузері. Studio розблокується, коли браузер повернеться.";

  static String m312(user, site, min) =>
      "${user} на ${site} · заблоковано після ${min} хв без дій. Значення і дерево приховано; лінки, потоки і сесія працюють далі.";

  static String m313(id) => "Журнал ${id}";

  static String m314(name) => "${name} (спосіб, якого ця Studio не знає)";

  static String m315(n) =>
      "${Intl.plural(n, one: 'його вживає ${n} екземпляр', few: 'його вживають ${n} екземпляри', other: 'його вживають ${n} екземплярів')}";

  static String m316(n) => "бібліотека v${n}";

  static String m317(n) => "вжито: ${n}";

  static String m318(n) => "v${n}";

  static String m319(address) =>
      "Для команди вище. Для Claude Desktop відкрий там Settings › Extensions › WYRM і впиши ${address} та цей токен у два поля Studio.";

  static String m320(ago) => "Востаннє ${ago}";

  static String m321(count) =>
      "Щонайбільше ${count} клієнтів. Вилучи одного, щоб додати іншого.";

  static String m322(port) => "Порт ${port} зайнятий, використано інший.";

  static String m323(name) =>
      "${name} одразу перестане працювати, а його токен більше не діятиме.";

  static String m324(name, setting) =>
      "${name} змінює налаштування: ${setting}";

  static String m325(kind, count) => "${kind} · дій: ${count}";

  static String m326(status) =>
      "Не вдалося прочитати опис: ${status}. Подробиці в «Проблемах».";

  static String m327(n) =>
      "${Intl.plural(n, zero: 'Скласти план', one: 'Скласти план для ${n} пристрою', few: 'Скласти план для ${n} пристроїв', other: 'Скласти план для ${n} пристроїв')}";

  static String m328(count) =>
      "${Intl.plural(count, one: '… ще ${count} байт', few: '… ще ${count} байти', other: '… ще ${count} байтів')}";

  static String m329(count) =>
      "${Intl.plural(count, one: 'ще ${count} рядок', few: 'ще ${count} рядки', other: 'ще ${count} рядків')}";

  static String m330(level, section) => "потрібен ${level} на ${section}";

  static String m331(user, site) => "Що досягають ролі ${user} на ${site}";

  static String m332(count) => "Вибрано: ${count}";

  static String m333(level, path) => "потрібен рівень ${level} на ${path}";

  static String m334(level, have) => "Потрібно ${level} · у вас ${have}";

  static String m335(level) => "Потрібно ${level} · у вас є";

  static String m336(action) => "Цей вузол не має дії ${action}.";

  static String m337(param) => "Драйвер не має параметра ${param}.";

  static String m338(time) => "✓ Запит надіслано о ${time}";

  static String m339(site) =>
      "Адміністратори ${site} бачать його в Доступ › Вхід › Запити. Залиште це вікно відкритим: Studio впустить вас, щойно буде надано роль, або повідомить про відмову.";

  static String m340(admin) => "Відхилив ${admin}";

  static String m341(site) =>
      "Адміністратори ${site} не надали вам ролі. Запитайте когось із них чому, потім вийдіть.";

  static String m342(groups) => "групи: ${groups}";

  static String m343(site) =>
      "${site} не відповів кілька разів поспіль. Попросіть ще раз, щоб чекати далі; ваш запит залишається в адміністраторів.";

  static String m344(site) =>
      "Можете попросити адміністраторів ${site} ще раз.";

  static String m345(time) => "Запит надіслано ${time}, відповіді немає 7 днів";

  static String m346(method) => "вхід через ${method}";

  static String m347(method, site) =>
      "${method} знає вас, але жодна з ваших груп не відповідає ролі на цьому шлюзі, і ніхто не додав її для вас. Зверніться до адміністраторів ${site}; роль обирають вони.";

  static String m348(site) =>
      "Цей обліковий запис не має ролі на цьому шлюзі. Зверніться до адміністраторів ${site}; роль обирають вони.";

  static String m349(site) => "Ви ще не маєте ролі на ${site}";

  static String m350(site) =>
      "До того часу на ${site} для вас нічого не відкрито.";

  static String m351(site) => "немає: ${site} — вершина";

  static String m352(site) => "підписано CA сайту ${site} (відомий)";

  static String m353(site) => "сертифікат CA сайту ${site}, закріплено";

  static String m354(version) => "wyrmd ${version}";

  static String m355(name) => "Відкрити історію ${name}";

  static String m356(site) => "Дерево покаже wy/${site}.";

  static String m357(node) => "Відкрити ${node} в Explorer";

  static String m358(id) => "Відкрити tasks/${id}";

  static String m359(site) => "Відкриваємо дерево сайту ${site}…";

  static String m360(level, path) => "${level} на ${path}";

  static String m361(action, name) => "Виконати «${action}» для ${name}?";

  static String m362(time) => "надіслано ${time}";

  static String m363(count) => "Напрямки · ${count}";

  static String m364(count) => "${count} чекає";

  static String m365(name) => "пакет ${name}";

  static String m366(files, inBrowser) =>
      "${files} — це код, який написала модель. Studio зберігає власну копію, і ніхто не змінить її потім без нової чернетки. У Studio на комп\'ютері сторінка не має мережі. ${inBrowser}";

  static String m367(files, inBrowser) =>
      "${files} — це код. Studio зберігає власну копію, і ніхто не змінить її потім без нового імпорту або чернетки. У Studio на комп\'ютері сторінка не має мережі. ${inBrowser}";

  static String m368(count) => "і ще ${count}";

  static String m369(n) =>
      "${Intl.plural(n, one: '${n} випадок', few: '${n} випадки', other: '${n} випадків')}";

  static String m370(n) =>
      "${Intl.plural(n, zero: 'без параметрів', one: '${n} параметр', few: '${n} параметри', other: '${n} параметрів')}";

  static String m371(rev) => "Параметри (ревізія ${rev}, JSON)";

  static String m372(detail) => "Це не JSON: ${detail}";

  static String m373(n) =>
      "Додано ${n} ключів, найбільше для одного запиту. Спершу приберіть один.";

  static String m374(site) =>
      "Додайте вузол ${site} як @-чип: фільтруйте або введіть його ключ";

  static String m375(key) => "${key} поза тим, що агент може читати";

  static String m376(key) => "Додати ${key}";

  static String m377(site) => "${site} · вибрано в цій мережі";

  static String m378(site) =>
      "${site} · вибрано в цій мережі · резерв заповнено";

  static String m379(now, atRun) =>
      "чекає на схвалення · перевірено зараз: ${now}, під час виконання: ${atRun}";

  static String m380(n) => "потребує кроку ${n}";

  static String m381(path) =>
      "Збережено ${path}. Запустіть його через wyrm-agent run.";

  static String m382(steps) =>
      "Секретних аргументів у файлі немає: ${steps}. Додайте їх перед запуском.";

  static String m383(n, names) => "крок ${n}: ${names}";

  static String m384(s) => "${s} с";

  static String m385(n) =>
      "${Intl.plural(n, one: 'План · ${n} крок', few: 'План · ${n} кроки', many: 'План · ${n} кроків', other: 'План · ${n} кроку')}";

  static String m386(s) => "тайм-аут ${s} с";

  static String m387(n) =>
      "${Intl.plural(n, one: '${n} точка', few: '${n} точки', other: '${n} точок')}";

  static String m388(n) =>
      "${Intl.plural(n, one: '${n} порт', few: '${n} порти', other: '${n} портів')}";

  static String m389(step) => "${step} · пізніше";

  static String m390(site) => "Читання дерева сайту ${site}";

  static String m391(message) => "Чернетка не запускається: ${message}";

  static String m392(reason) =>
      "Недоступно: /api/info не відповів (${reason}).";

  static String m393(version) =>
      "Недоступно: цьому gateway потрібна Studio ${version} або новіша.";

  static String m394(count) =>
      "${Intl.plural(count, one: '${count} проблема', few: '${count} проблеми', many: '${count} проблем', other: '${count} проблеми')}";

  static String m395(base) => "змінює версію ${base}";

  static String m396(n) =>
      "${Intl.plural(n, one: 'Керує 1 ціллю; ви підписуєте її', few: 'Керує ${n} цілями; ви підписуєте кожну', other: 'Керує ${n} цілями; ви підписуєте кожну')}";

  static String m397(flow) => "${flow} змінився після пропозиції";

  static String m398(base, version) =>
      "змінює версію ${base}: повертає версію ${version}";

  static String m399(n) =>
      "${Intl.plural(n, one: 'Читає 1 ключ', few: 'Читає ${n} ключі', other: 'Читає ${n} ключів')}";

  static String m400(field) =>
      "Редактор потоків не може показати це визначення: ${field}";

  static String m401(flow) =>
      "Редактор потоків тримає нерозгорнуті зміни ${flow}. Спочатку розгорніть або скасуйте їх.";

  static String m402(name) => "${name} встановлено";

  static String m403(name) => "Встановлення ${name}…";

  static String m404(sites) => "досягає ${sites}";

  static String m405(status) =>
      "Не вдалося прочитати значення: ${status}. Подробиці в «Проблемах».";

  static String m406(site) => "Записані точки, які ви можете читати на ${site}";

  static String m407(n) => "Записані точки · ${n}";

  static String m408(field) =>
      "Цей брокер не може прив\'язати ${field} (його рушій флоу старший за ADR 0040)";

  static String m409(field) => "${field} не має входу: введіть значення";

  static String m410(from, to) => "${from} не підходить до ${to}";

  static String m411(cn) => "Відхилити ${cn}?";

  static String m412(n) =>
      "${Intl.plural(n, one: 'ретранслює ${n} сайт', few: 'ретранслює ${n} сайти', other: 'ретранслює ${n} сайтів')}";

  static String m413(id) => "Видалити ${id}?";

  static String m414(name) => "Видалити ${name}?";

  static String m415(id) =>
      "Цей план замінило завдання tasks/${id}, і його не можна схвалити. Схваліть план того завдання.";

  static String m416(action) => "Результат · ${action}";

  static String m417(what) => "повертає ${what}";

  static String m418(audit) =>
      "Кожен запис перевіряє лінк і фіксує в ${audit}. Значення зʼявляється лише після зворотного читання.";

  static String m419(rev) => "Ревізія ${rev}";

  static String m420(rev) => "Ревізія ${rev} · діє";

  static String m421(n) => "${n} MiB";

  static String m422(n) => "${n} мс";

  static String m423(path) => "на ${path}";

  static String m424(site, user, role, level) =>
      "Сайт ${site} · застосовується з вашими правами: ${user}, ${role} (${level})";

  static String m425(role, site) => "${role} на ${site}";

  static String m426(rev) => "Повернути ревізію ${rev}?";

  static String m427(count) => "з ${count}";

  static String m428(n) =>
      "${Intl.plural(n, one: '${n} рядок', few: '${n} рядки', other: '${n} рядків')}";

  static String m429(key) => "Ключ «${key}» уже має інше поле";

  static String m430(site, broker) => "З ${site} · wyrmd ${broker}";

  static String m431(when, n, sealed) =>
      "Створено ${when} · секцій: ${n} · секрети: ${sealed}";

  static String m432(fresh, exists) =>
      "Лінки: нових ${fresh}, наявних тут ${exists}";

  static String m433(site) => "Копія іншого сайту: ${site}";

  static String m434(files) => "Замінити ключі сайту: ${files}";

  static String m435(site) => "${site} перезапускається і застосовує копію";

  static String m436(site) => "Відновити ${site} з резервної копії";

  static String m437(done, size) => "Вивантаження: ${done} з ${size}";

  static String m438(user) =>
      "Виконується як ${user}. Нічого більше в дереві не змінюється, якщо результат не використати.";

  static String m439(s) => "усі кроки пройшли · ${s} с";

  static String m440(steps) => "виконано · пропущені кроки: ${steps}";

  static String m441(steps) =>
      "зупинено · кроки ${steps} щось змінили й лишаються виконаними";

  static String m442(n) =>
      "зупинено · крок ${n} щось змінив і лишається виконаним";

  static String m443(n, of) => "Виконання · крок ${n} з ${of}";

  static String m444(of) => "Виконання · кроків: ${of}";

  static String m445(site) => "Працює на ${site}";

  static String m446(action) => "Зберегти відповідь дії ${action}";

  static String m447(task) => "Зберегти план завдання ${task}";

  static String m448(name) => "${name}";

  static String m449(date) => "додано ${date}";

  static String m450(site) =>
      "Встановлено ${site} (gateway.devices.step_up: config); тут це не вимкнути.";

  static String m451(site) =>
      "${site} цього не просить (gateway.devices.step_up: none); увімкнути може лише шлюз.";

  static String m452(site) => "Ваші пристрої на ${site}";

  static String m453(n) =>
      "${Intl.plural(n, zero: 'пароль потрібен сьогодні', one: 'пароль потрібен за ${n} день', few: 'пароль потрібен за ${n} дні', many: 'пароль потрібен за ${n} днів', other: 'пароль потрібен за ${n} дня')}";

  static String m454(site, max) =>
      "Приховує дерево і значення; сесію і «Переглянути і застосувати» збережено. ${site} дозволяє щонайбільше ${max} хв.";

  static String m455(n) => "${n} хв";

  static String m456(device) => "На ${device}";

  static String m457(site) => "${site} просить ваш пароль перед новим ключем.";

  static String m458(site, state, max, again, confirm) =>
      "Політика ${site}: пристрої ${state} · до ${max} · ${again}${confirm}. Адміністратор бачить і видаляє пристрої в Доступ › Користувачі.";

  static String m459(days) =>
      "пароль раз на ${Intl.plural(days, one: '${days} день', few: '${days} дні', many: '${days} днів', other: '${days} дня')}";

  static String m460(label, days) =>
      "вхід через ${label} раз на ${Intl.plural(days, one: '${days} день', few: '${days} дні', many: '${days} днів', other: '${days} дня')}";

  static String m461(label) => "новий вхід через ${label} час від часу";

  static String m462(admin) => "видалив ${admin}";

  static String m463(user) =>
      "Усі сесії й усі пристрої ${user} завершуються, цей теж.";

  static String m464(store, date, device) =>
      "Ключ у ${store}, додано ${date}. Вимкнення видаляє ключ тут і ${device} з ваших пристроїв.";

  static String m465(store) =>
      "Вимкнено: Studio тут питає пароль. Увімкнення створює ключ у ${store}.";

  static String m466(s) => "${s} с";

  static String m467(level) => "Рівень журналу ${level}";

  static String m468(site) =>
      "Адміністратор ${site} вимкнув цей обліковий запис.";

  static String m469(site) =>
      "Шлюз перевіряє, хто це; ролі визначають, що можна робити. Секрети лишаються запечатаними на ${site} і більше не показуються. Кожна зміна тут — config і потрапляє в аудит.";

  static String m470(value, count) => "${value} (ще ${count} не взято)";

  static String m471(name) => "Вилучити атрибут ${name}?";

  static String m472(name, from) => "${name} ← ${from}";

  static String m473(type) => "${type} · Вилучити";

  static String m474(count, source) => "зіставлено: ${count} · з ${source}";

  static String m475(time) => "перевірено ${time}";

  static String m476(name, groups) => "імʼя: ${name} · групи: ${groups}";

  static String m477(label) => "Продовжити з ${label}";

  static String m478(site) =>
      "${site} не зміг досягти каталогу. Ваш пароль не перевірено.";

  static String m479(site, seconds) =>
      "${site} не зміг досягти каталогу за ${seconds} с. Ваш пароль не перевірено.";

  static String m480(label) => "Каталог ${label} не відповідає";

  static String m481(label) => "Каталог ${label}";

  static String m482(time, n) =>
      "discovery прочитано ${time} · ключів підпису: ${n}";

  static String m483(role) => "Прибрати ${role}";

  static String m484(groups) => "групи ${groups}";

  static String m485(role, by, date, end) =>
      "${role} · ${by}, ${date} · ${end}";

  static String m486(site) =>
      "Обліковий запис, який адміністратор ${site} створив на цьому шлюзі.";

  static String m487(site) =>
      "Локальні облікові записи мають лише адміністратори ${site} (вхід: лише локальні адміністратори). Користуйтеся ним, коли вхід компанії недоступний.";

  static String m488(site, label) => "${site} не може досягти ${label}.";

  static String m489(time) => "останній вхід ${time}";

  static String m490(directory, site) =>
      "${directory} відповідає в мережі обʼєкта. Сам вхід через браузер заблокує всіх, коли ${site} без інтернету.";

  static String m491(site) =>
      "З локальним обліковим записом тут входять лише адміністратори ${site}.";

  static String m492(group) => "Змінити роль для ${group}";

  static String m493(group, role) => "${group} → ${role}";

  static String m494(name, site) =>
      "${name} уже є локальним обліковим записом на ${site}. Зверніться до адміністратора.";

  static String m495(count, labels) =>
      "${Intl.plural(count, one: '${labels} потребує новішої версії WYRM Studio.', other: '${labels} потребують новішої версії WYRM Studio.')}";

  static String m496(methods) => "вхід: ${methods}";

  static String m497(text) => "«${text}»";

  static String m498(hours, days) =>
      "кожні ${hours} год · повторний вхід раз на ${Intl.plural(days, one: '${days} день', few: '${days} дні', many: '${days} днів', other: '${days} дня')}";

  static String m499(label) => "Видалити ${label}?";

  static String m500(by) => "Відхилено, ${by} · людині повідомлено";

  static String m501(role, end, by) =>
      "✓ Надано ${role} (${end}), ${by} · людина увійшла";

  static String m502(n) => "Запити на доступ · ${n}";

  static String m503(date) => "задано ${date}";

  static String m504(name) => "Завершити всі сеанси ${name}?";

  static String m505(site) => "${site} не відповів. Спробуйте ще раз.";

  static String m506(site, label) =>
      "${site} не прийняв відповідь ${label}. Спробуйте ще раз або зверніться до адміністратора.";

  static String m507(step, ms) => "${step} · ${ms} мс";

  static String m508(label) => "Перевірка ${label}";

  static String m509(ok, all) =>
      "Перевірено ${ok} з ${all} · завершіть справжнім входом";

  static String m510(seconds, days) =>
      "${seconds} с на сервер · повторний вхід раз на ${Intl.plural(days, one: '${days} день', few: '${days} дні', many: '${days} днів', other: '${days} дня')}";

  static String m511(label) => "Вимкнути ${label}?";

  static String m512(date) => "до ${date}";

  static String m513(ways) => "Скористайтеся: ${ways}.";

  static String m514(label) => "Користувач ${label}";

  static String m515(label, site) =>
      "${label} прийняв вас · назад на шлюзі ${site}";

  static String m516(label) =>
      "Очікування ${label} (пароль, MFA — як вимагає ваша компанія)…";

  static String m517(site) =>
      "Studio ніколи не бачить ваш пароль компанії. Браузер повертається на шлюз ${site}, а шлюз передає Studio одноразовий код лише для цього входу.";

  static String m518(label) => "Відкрито ${label} у вашому браузері";

  static String m519(site) => "Studio отримує сеанс від ${site}";

  static String m520(label) => "пароль ${label} нижче";

  static String m521(name, roles) => "${name} отримає: ${roles}";

  static String m522(site) => "Сайти навколо ${site}";

  static String m523(site) =>
      "До чого під’єднаний ${site} і що під’єднано до нього: брокери вище й нижче, виводи, якими його дані залишають сайт, і пристрої, чиї лінки працюють поза брокером.";

  static String m524(count) =>
      "${Intl.plural(count, one: '${count} байт', few: '${count} байти', other: '${count} байтів')}";

  static String m525(count) =>
      "${Intl.plural(count, one: '${count} символ', few: '${count} символи', other: '${count} символів')}";

  static String m526(count) =>
      "${Intl.plural(count, one: '${count} стовпець', few: '${count} стовпці', other: '${count} стовпців')}";

  static String m527(count) =>
      "${Intl.plural(count, one: '${count} елемент', few: '${count} елементи', other: '${count} елементів')}";

  static String m528(count) =>
      "${Intl.plural(count, one: '${count} ключ', few: '${count} ключі', other: '${count} ключів')}";

  static String m529(count) =>
      "${Intl.plural(count, one: '${count} рядок', few: '${count} рядки', other: '${count} рядків')}";

  static String m530(count) =>
      "${Intl.plural(count, one: '${count} рядок', few: '${count} рядки', other: '${count} рядків')}";

  static String m531(count) =>
      "${Intl.plural(count, zero: 'Немає підготовлених змін', one: '${count} підготовлена зміна', few: '${count} підготовлені зміни', other: '${count} підготовлених змін')}";

  static String m532(was) => "підготовлено · було ${was}";

  static String m533(site, ago) =>
      "${site} не відповідає. Показано: останнє, що він відповів, ${ago}.";

  static String m534(site) =>
      "${site} не відповідає. Показано: останнє, що він відповів.";

  static String m535(site, ago) =>
      "Показано: відповіді ${site}, збережені ${ago}. Читаю їх знову…";

  static String m536(host) => "Резерв: ${host}";

  static String m537(n, total) => "Крок ${n} з ${total}";

  static String m538(host) => "З’єднання з ${host}";

  static String m539(n) => "пропущено: потрібен крок ${n}";

  static String m540(name) => "додати користувача ${name}";

  static String m541(name) => "зареєструвати сервер перегляду ${name}";

  static String m542(op, field, to) => "${op} ${field} = ${to}";

  static String m543(name) => "Підтвердити через ${name}";

  static String m544(name, site, device) =>
      "${name} підписує лише цей запит: ${site} отримує доказ, прив’язаний до цих змін, і лишається підтвердженим на ${device} 5 хвилин.";

  static String m545(name) => "вимкнути користувача ${name}";

  static String m546(name) => "вимкнути сервер перегляду ${name}";

  static String m547(name) => "увімкнути користувача ${name}";

  static String m548(name) => "увімкнути сервер перегляду ${name}";

  static String m549(site) =>
      "${site} не прийняв підтвердження: ключ більше не відкривається";

  static String m550(n, site) =>
      "${Intl.plural(n, one: 'Застосувати ${n} зміну на ${site}.', few: 'Застосувати ${n} зміни на ${site}.', other: 'Застосувати ${n} змін на ${site}.')} ${site} просить свіже підтвердження перед змінами рівня config.";

  static String m551(site) =>
      "Введіть пароль: ${site} лишається підтвердженим 5 хвилин.";

  static String m552(site, reason) =>
      "${site} не прийняв підтвердження: ${reason}";

  static String m553(name) => "вилучити користувача ${name}";

  static String m554(name) => "видалити сервер перегляду ${name}";

  static String m555(name) => "записати ${name}";

  static String m556(name) => "задати пароль ${name}";

  static String m557(name) => "задати ролі ${name}";

  static String m558(name) =>
      "${name} не підтвердив. Спробуйте ще раз або введіть пароль.";

  static String m559(name) => "Очікування ${name}…";

  static String m560(n) => "Зупинено на кроці ${n}";

  static String m561(n, code) => "Зупинено на кроці ${n} · ${code}";

  static String m562(why) =>
      "${why}\nЗроблене до нього лишається; ніщо не скасовується само.";

  static String m563(version, os) => "${version} (${os})";

  static String m564(version, language) => "Studio ${version} · ${language}";

  static String m565(n) => "Відмов ACL побільшало на ${n}";

  static String m566(from) =>
      "acl_denied дорівнював ${from}, коли цей екран показували востаннє";

  static String m567(n) => "Резерв відстає на ${n} записів";

  static String m568(n) => "Відкладено розгалужень після розколу: ${n}";

  static String m569(site) => "${site} чекає на Authorize";

  static String m570(n) => "Нижчий брокер, що ретранслює сайтів: ${n}";

  static String m571(id) =>
      "sys/links/${id}/state має стан failed; причина в його журналі";

  static String m572(id) => "${id} не працює";

  static String m573(name) =>
      "${name} чекає в карантині, ця Studio не прочитала запис";

  static String m574(cn) => "${cn} чекає в карантині";

  static String m575(cn) => "Невідомий сертифікат CN ${cn}";

  static String m576(cn, t) => "Невідомий сертифікат CN ${cn} від ${t}";

  static String m577(n) =>
      "${Intl.plural(n, one: '${n} людина просить доступ', few: '${n} людини просять доступ', other: '${n} людей просять доступ')}";

  static String m578(size) =>
      "Усе, чим володіє брокер, лежить у його `data_dir` (тут ${size}). Studio не робить резервних копій: вони містять ключі сайту, їх роблять на хості. Кроки, готові до копіювання:";

  static String m579(n) =>
      "Наборів записів, відкладених після того, як обидва брокери були активні (усунений розкол): ${n}. Запис аудиту `standby_forked` каже які.";

  static String m580(n) =>
      "Записів реєстру, яких ще немає на резерві: ${n}. Перемикання зараз їх втратить.";

  static String m581(path) => "Сертифікат CA збережено до ${path}";

  static String m582(n) => "Очистити від’єднані лінки (${n})…";

  static String m583(ids) =>
      "${ids}\n\nЇхні id вибувають і більше не можуть бути використані.";

  static String m584(n) => "Очистити від’єднані лінки: ${n}…";

  static String m585(ids) => "Вилучено: ${ids}";

  static String m586(title) => "Копіювати: ${title}";

  static String m587(url) => "Посилання на посібник скопійовано: ${url}";

  static String m588(id) => "лінк: ${id}";

  static String m589(n) => "Скопійовано рядків: ${n}";

  static String m590(detail) => "Відповідь не є журналом (${detail}).";

  static String m591(path) => "Збережено ${path}";

  static String m592(n) =>
      "Рядків із кільця брокера: ${n} · новіші зверху · `sys/~act/get_log`";

  static String m593(n, m, time) =>
      "Рядків у межах 2 хв від ${time} UTC: ${n} з ${m} · новіші зверху · `sys/~act/get_log`";

  static String m594(t) => "запущено ${t}";

  static String m595(n) => "Потребує уваги · ${n}";

  static String m596(m, time) =>
      "Серед найновіших ${m} рядків немає жодного в межах 2 хв від ${time} UTC. Запитайте більше рядків або очистьте час.";

  static String m597(standby) =>
      "2. У `wyrmd.json5` на обох хостах: `${standby}` і `peers.listen`; радимо `arbiter` оренди на третьому хості.";

  static String m598(t) => "${t} · зараз";

  static String m599(n) => "з ${n}";

  static String m600(name) =>
      "Файл ${name}. Файл .cbor надсилається як є; файл JSON спершу кодується.";

  static String m601(name) => "Профіль ${name} додано";

  static String m602(name) => "Профіль ${name} вилучено";

  static String m603(reason) =>
      "Цей брокер не віддає перелік профілів через шлюз (${reason}). Профіль усе одно можна додати; брокер віддаватиме його як pub/<name>.";

  static String m604(name) => "Вилучити профіль ${name}";

  static String m605(name) =>
      "Брокер перестає віддавати pub/${name} і записує це в журнал аудиту (profile_remove).";

  static String m606(cn) => "зовнішній · CN ${cn}";

  static String m607(size) => "історія ${size} · відкрити Історію";

  static String m608(id) => "${id} не працює · відкрити Лінки";

  static String m609(site) => "${site} · відкрити Сайти";

  static String m610(cn) => "${cn} чекає · відкрити Карантин";

  static String m611(measure, from, to) =>
      "${measure} на вхід і вихід за секунду від ${from} до ${to}";

  static String m612(shown, total) => "${shown} з ${total} рядків";

  static String m613(up) => "нижче ${up}";

  static String m614(level) => "потрібно ${level}";

  static String m615(who) => "від ${who}";

  static String m616(n) => "помилка на кроці ${n}";

  static String m617(agent) => "Кожна задача — вузол: ${agent}/tasks/<id>";

  static String m618(id) => "замінено на ${id}";

  static String m619(who, op, key) => "${who} · ${op} ${key}";

  static String m620(point, range) => "${point} · останні ${range}";

  static String m621(site) => "TLS · сертифікат CA сайту ${site}";

  static String m622(site) => "TLS · CA сайту ${site}, ще не довірено";

  static String m623(site) =>
      "TLS · CA сайту ${site}, закріплено на цьому комп’ютері";

  static String m624(seconds) => "зникне через ${seconds} с";

  static String m625(site) => "лишається, доки ${site} не повернеться";

  static String m626(used, budget) => "${used} з ${budget} токенів";

  static String m627(title) => "${title} (спільний)";

  static String m628(site) => "Дерево · ${site}";

  static String m629(step) => "середнє за ${step}";

  static String m630(rollup, from, to) => "${rollup} · ${from}–${to}";

  static String m631(at, delta, key, over) =>
      "Δ від A (${at}): ${delta} ${key} за ${over}";

  static String m632(what, range) =>
      "${what}, ${range}. Виберіть діапазон вікном нижче.";

  static String m633(h, m) => "${h} год ${m} хв";

  static String m634(key) => "Ви не можете читати ${key}";

  static String m635(t) => "A · ${t}";

  static String m636(min, max) => "мін ${min} · макс ${max}";

  static String m637(m) => "${m} хв";

  static String m638(point) => "Тренд ${point}";

  static String m639(t) => "сирі · ${t}";

  static String m640(s) => "${s} с";

  static String m641(name) => "Показати або сховати ${name}";

  static String m642(n) => "${n} д";

  static String m643(n) => "${n} год";

  static String m644(n) => "${n} хв";

  static String m645(site) => "Збігається · довіряти ${site}";

  static String m646(host) =>
      "Сертифікат gateway не підписано цим CA, або він не називає ${host}. Нічому не довірено.";

  static String m647(site) => "Вперше на ${site} · перевірте сертифікат";

  static String m648(command) =>
      "На брокері: System › Gateway › Certificate code, або ${command} на його хості.";

  static String m649(site) =>
      "Gateway сайту ${site} має власний CA, якого цей комп’ютер не знає. Порівняйте код із кодом на брокері, перш ніж довіряти: будь-хто в цій мережі може оголосити ім’я.";

  static String m650(unit) => "адреса ${unit}";

  static String m651(name) => "${name} не відкрив ключ";

  static String m652(device) =>
      "Обличчя на ${device} змінилися, тож ключ, який зберігав Studio, більше не відкривається. Людина з новим обличчям не ввійде як ви.";

  static String m653(device) =>
      "Відбитки пальців на ${device} змінилися, тож ключ, який зберігав Studio, більше не відкривається. Людина з новим відбитком не ввійде як ви.";

  static String m654(name) => "${name} вимкнено для цього облікового запису";

  static String m655(site) => "Перевірка ключа на ${site}…";

  static String m656(site) => "підтвердити зміни на ${site}";

  static String m657(site, label, days) =>
      "${site} просить вхід через ${label} раз на ${Intl.plural(days, one: '${days} день', few: '${days} дні', many: '${days} днів', other: '${days} дня')}";

  static String m658(site, label) =>
      "${site} просить новий вхід через ${label}";

  static String m659(days, label, name) =>
      "Від останнього входу через ${label} тут ${Intl.plural(days, one: 'минув ${days} день', few: 'минуло ${days} дні', many: 'минуло ${days} днів', other: 'минуло ${days} дня')}. Увійдіть з паролем; після цього входу ${name} знову працює.";

  static String m660(label, site, name) =>
      "Як часто ${site} просить про це, задає ${label}. Увійдіть з паролем; після цього входу ${name} знову працює.";

  static String m661(name) => "Після цього входу ${name} знову працює.";

  static String m662(site) => "${site} просить новий вхід";

  static String m663(days, label, name) =>
      "Від останнього входу через ${label} тут ${Intl.plural(days, one: 'минув ${days} день', few: 'минуло ${days} дні', many: 'минуло ${days} днів', other: 'минуло ${days} дня')}. Після входу ${name} знову працює.";

  static String m664(label, site, name) =>
      "Як часто ${site} просить про це, задає ${label}. Після входу ${name} знову працює.";

  static String m665(days, name) =>
      "Від останнього пароля тут ${Intl.plural(days, one: 'минув ${days} день', few: 'минуло ${days} дні', many: 'минуло ${days} днів', other: 'минуло ${days} дня')}. Після цього входу ${name} знову працює.";

  static String m666(site, days) =>
      "${site} просить пароль раз на ${Intl.plural(days, one: '${days} день', few: '${days} дні', many: '${days} днів', other: '${days} дня')}";

  static String m667(site, user) => "увімкнути відмикання ${site} як ${user}";

  static String m668(site) => "${site} час від часу просить новий вхід.";

  static String m669(site, days) =>
      "${site} просить пароль раз на ${Intl.plural(days, one: '${days} день', few: '${days} дні', many: '${days} днів', other: '${days} дня')}.";

  static String m670(site, label, days) =>
      "${site} просить вхід через ${label} раз на ${Intl.plural(days, one: '${days} день', few: '${days} дні', many: '${days} днів', other: '${days} дня')}.";

  static String m671(site, label) =>
      "${site} час від часу просить новий вхід через ${label}.";

  static String m672(site) =>
      "Працює з ${site}. Інші шлюзи просять свій власний.";

  static String m673(site, standby) =>
      "Працює з ${site} і його резервним ${standby}. Інші шлюзи просять свій власний.";

  static String m674(user, site, store) =>
      "Один ключ для ${user} на ${site}, створений у ${store}. Він ніколи звідти не виходить; Studio ніколи не зберігає ваш пароль.";

  static String m675(label, name) =>
      "Увійдіть через ${label}. ${name} лишається ввімкненим на наступний раз.";

  static String m676(name) =>
      "Увійдіть з паролем. ${name} лишається ввімкненим на наступний раз.";

  static String m677(store, date) => "Ключ у ${store} · додано ${date}";

  static String m678(name, when) => "${name} · ${when}";

  static String m679(name) => "${name} не збігся 3 рази";

  static String m680(site) => "до шлюзу ${site}.";

  static String m681(label) =>
      "Адміністратор вимкнув пристрої на цьому шлюзі. Studio видалив свій ключ; увійдіть через ${label}.";

  static String m682(site) =>
      "${site} більше не дозволяє біометричне відмикання";

  static String m683(name) => "Не вдалося ввімкнути ${name}";

  static String m684(site, user, role) => "Вхід у ${site} як ${user} · ${role}";

  static String m685(name, site, device) =>
      "Замість пароля ${name} відкриває ключ, який доводить ${site}, що на ${device} саме ви.";

  static String m686(name) => "Наступного разу відмикати через ${name}?";

  static String m687(user) => "Пароль для ${user}";

  static String m688(host) => "${host} + резервний";

  static String m689(site, max) =>
      "${site} це дозволяє: біометричні пристрої увімкнено, до ${max} на користувача (gateway.devices). Вимкнути можна в меню облікового запису › Безпека.";

  static String m690(site, user) => "увійти в ${site} як ${user}";

  static String m691(name) => "Знову ввімкнути ${name} після входу";

  static String m692(device, label, name) =>
      "Адміністратор видалив ${device} з ваших пристроїв. Увійдіть через ${label}; потім можна знову ввімкнути ${name}.";

  static String m693(device, name) =>
      "Адміністратор видалив ${device} з ваших пристроїв. Увійдіть з паролем; потім можна знову ввімкнути ${name}.";

  static String m694(role, site) => "· ${role} на ${site}";

  static String m695(site) => "Відімкніть, щоб відкрити дерево ${site}.";

  static String m696(device, label, name) =>
      "Шлюз більше не має запису про ${device}. Увійдіть через ${label}; потім можна знову ввімкнути ${name}.";

  static String m697(device, name) =>
      "Шлюз більше не має запису про ${device}. Увійдіть з паролем; потім можна знову ввімкнути ${name}.";

  static String m698(site) => "${site} не знає цього ключа";

  static String m699(name) => "Використати ${name}";

  static String m700(label) => "Увійти через ${label}";

  static String m701(last, method) => "${last} · через ${method}";

  static String m702(method) => "через ${method}";

  static String m703(name) => "Відімкнути через ${name}";

  static String m704(d) => "працює ${d}";

  static String m705(n) => "Оновити лінків: ${n}";

  static String m706(version) => "${version} залишається, лінк не відповів";

  static String m707(package) =>
      "Дайте zip пакета ${package} з вищою версією. Брокер перевіряє його як будь-яке встановлення і оновлює всі лінки пакета.";

  static String m708(links) => "Гарячий старт, без перезапуску: ${links}";

  static String m709(version, when) =>
      "${version} залишається встановленою до ${when}. Точка відновлення запечатана для цього брокера і залишається на ньому.";

  static String m710(n) => "лінків: ${n}";

  static String m711(n, links) => "Лінки, що перезапускаються (${n}): ${links}";

  static String m712(link) => "Відкрити ${link}";

  static String m713(link) => "${link} · перед відновленням з резервної копії";

  static String m714(link, version) =>
      "${link} · ${version} · перед оновленням";

  static String m715(version, links) =>
      "Ці лінки зупиняться і запустяться на ${version}: ${links}. Брокер повертає їхні приватні дані до точки відновлення оновлення, якщо оновлення змінило формат сховища або закінчилося погано; після вдалого оновлення вони зберігають поточні дані. Після цього жодна версія не зберігається: другого відкату немає.";

  static String m716(package, version) => "Відкотити ${package} до ${version}?";

  static String m717(version) => "Відкотити до ${version}…";

  static String m718(version) => "Відкочено до ${version}";

  static String m719(version) => "Лінки працюють на ${version}";

  static String m720(links) => "${links}: повернулися з усіма вузлами.";

  static String m721(state) => "Він змінює формат сховища (зі state ${state})";

  static String m722(state) => "Формат сховища: той самий (state ${state})";

  static String m723(back, gone) =>
      "оголошено знову: ${back} · ще немає або зникло: ${gone}";

  static String m724(n) => "Власний пакет · лінків на ньому: ${n}";

  static String m725(n) => "Пакет репозиторію · лінків на ньому: ${n}";

  static String m726(package, from, to) => "Оновити ${package} ${from} → ${to}";

  static String m727(package, from) => "Оновити ${package} ${from} з файлу";

  static String m728(package) => "${package} оновлено";

  static String m729(package) => "Оновлення ${package} відкочено";

  static String m730(result) => "Брокер завершив його як «${result}»";

  static String m731(package) => "Оновлення ${package}";

  static String m732(package) => "Версії ${package}";

  static String m733(version) => "Що нового у ${version}";

  static String m734(site, upstream) =>
      "${site} не приймає змін config від ${upstream}: увімкни allow_config для upstream ${upstream} на ${site} (sys/upstream) або встанови через gateway ${site}";

  static String m735(source) =>
      "Обліковий запис компанії: ролі приходять із його груп у ${source} при кожному вході, пароля тут немає. Ролі вручну додають і забирають у Доступ › Вхід.";

  static String m736(v) => "Версія ${v} · розгорнута";

  static String m737(site) => "через ${site}";

  static String m738(file) => "У проєкті немає файлу ${file}.";

  static String m739(n) => "${n} кол.";

  static String m740(param) => "Пункт на кожен ${param}";

  static String m741(param) => "на кожен ${param}";

  static String m742(n) =>
      "${Intl.plural(n, zero: 'немає елементів', one: '1 елемент', few: '${n} елементи', many: '${n} елементів', other: '${n} елемента')}";

  static String m743(name, node) => "${name}: дочірній вузол ${node}";

  static String m744(n) =>
      "${Intl.plural(n, one: '1 рядок', few: '${n} рядки', many: '${n} рядків', other: '${n} рядка')}";

  static String m745(n) => "Правило ${n}: коли";

  static String m746(site) => "наживо · ${site}";

  static String m747(delimiter, header) =>
      "Так, як його читає блок: роздільник ${delimiter}, ${header}";

  static String m748(keys) => "${keys} зберігає · Esc скасовує";

  static String m749(site) =>
      "Gateway не знає цього комп\'ютера. Зареєструвати його може адміністратор ${site}: він входить у Studio на цьому комп\'ютері й відкриває це вікно. До того екрани використовують сертифікат, який Studio створила сама.";

  static String m750(site) =>
      "Змінити або видалити запис може лише адміністратор ${site}.";

  static String m751(date) =>
      "Сертифікат закінчився ${date}. Інші комп\'ютери отримують сертифікат, який Studio створила сама. Зареєструйте цей комп\'ютер знову.";

  static String m752(name, date) =>
      "Gateway більше не приймає ${name}, тому не поновлює сертифікат. Він діє до ${date}. Зареєструйте цей комп\'ютер знову без цього імені.";

  static String m753(name) =>
      "${name} не є адресою IPv4 або ім\'ям комп\'ютера.";

  static String m754(most) => "Щонайбільше ${most} імен.";

  static String m755(port) =>
      "Інші комп\'ютери відкривають екрани за цими іменами та адресами на порту ${port}. Сертифікат діє для них. Пізніше їх змінити не можна: зміна створює новий запис. Розділяйте їх комами.";

  static String m756(site) =>
      "Що gateway сайту ${site} знає про цей комп\'ютер як сервер екранів.";

  static String m757(port, was) =>
      "Екрани використовують порт ${port}, а в записі порт ${was}. Вхід через компанію не повертається до екранів. Поверніть порт ${was} або зареєструйте цей комп\'ютер знову.";

  static String m758(keys) => "${keys} зберігає · Esc відкидає зміни";

  static String m759(fingerprint) =>
      "Інші комп\'ютери відкривають екрани через HTTPS. Сертифікат Studio власний, тому браузер один раз попередить: порівняй відбиток SHA-256, який він покаже, з ${fingerprint}";

  static String m760(address) =>
      "Studio показує опубліковані екрани за адресою ${address}, доки працює.";

  static String m761(port) =>
      "Екрани, якими ви ділитеся, використовують порт ${port}.";

  static String m762(roles) =>
      "тільки адміністратори (були ролі ${roles}; оберіть групи в «Деталі…»)";

  static String m763(n) => "${n} активних";

  static String m764(who, when) => "${who} · ${when}";

  static String m765(action, key) => "Виконати ${action} на ${key}?";

  static String m766(value, key) => "Записати ${value} у ${key}?";

  static String m767(n) => "v${n} · чернетку змінено";

  static String m768(id) => "Його id буде ${id}";

  static String m769(roles) =>
      "Цей екран був обмежений ролями ${roles}. Тепер екрани відкриваються за групами компанії, тому до збереження його відкривають тільки адміністратори. Назвіть групи тут; якщо зберегти без груп, його зможуть відкрити всі, хто увійшов.";

  static String m770(n) =>
      "${Intl.plural(n, zero: 'немає сторінок', one: '1 сторінка', few: '${n} сторінки', many: '${n} сторінок', other: '${n} сторінки')}";

  static String m771(n) => "v${n} опубліковано";

  static String m772(name) =>
      "${name} з чернеткою і всіма версіями буде видалено з цього комп\'ютера. Скасувати це не можна.";

  static String m773(page) =>
      "Сторінка ${page} не приймає цей параметр: потрібен вузол під тим, який називає сторінка.";

  static String m774(page) => "Сторінки ${page} немає.";

  static String m775(action, key) => "Виконано ${action} на ${key}";

  static String m776(action, key, answer) =>
      "Виконано ${action} на ${key}: ${answer}";

  static String m777(value, key) => "Записано ${value} у ${key}";

  static String m778(port) =>
      "Увімкнено, але екрани не показано: порт ${port} зайнятий іншою програмою.";

  static String m779(part) => "${part} немає в каталозі";

  static String m780(actions) =>
      "Браузер отримає сесію лише для цього екрана. Ці дії потребують прав повного входу, тому там їх буде відхилено:\n${actions}\nЩоб виконувати їх, скопіюйте посилання та увійдіть на сторінці.";

  static String m781(count) => "і ще ${count}";

  static String m782(n, who, when) => "v${n} · ${who} · ${when}";

  static String m783(n) => "v${n} відкликано";

  static String m784(n, who) => "${n} чекають на допуск: ${who}";

  static String m785(value) => "було ${value}";

  static String m786(n) => "Групи спостереження · ${n}";

  static String m787(mode) =>
      "З require_approval «${mode}» план вибраного варіанта виконує кроки запису без людини. Мітка — здогад асистента, а не перевірка. Прочитайте плитку, перш ніж вибрати її.";

  static String m788(role, by, end) => "${role} — надано, ${by} (${end})";

  static String m789(roles, method) => "${roles} — з ваших груп у ${method}";

  static String m790(user) => "Вітаємо, ${user}";

  static String m791(value) => "запустив би на ${value}";

  static String m792(value) => "надіслав би ${value}";

  static String m793(value) => "записав би ${value}";

  static String m794(level) => "Щоб увімкнути, потрібен рівень ${level}";

  static String m795(site) => "wyrmd на ${site}";

  final messages = _notInlinedMessages(_notInlinedMessages);
  static Map<String, Function> _notInlinedMessages(_) => <String, Function>{
    "_locale": MessageLookupByLibrary.simpleMessage("uk"),
    "aCustomPackage": MessageLookupByLibrary.simpleMessage("Власний пакет"),
    "acceptFirst": MessageLookupByLibrary.simpleMessage(
      "Спершу прийміть запитані права.",
    ),
    "acceptRequestedRights": MessageLookupByLibrary.simpleMessage(
      "Прийняти запитані права",
    ),
    "accepted": MessageLookupByLibrary.simpleMessage("прийнято"),
    "accessOn": m0,
    "accessSubtitle": MessageLookupByLibrary.simpleMessage(
      "Хто може входити в цей gateway, що доступно кожній ролі і що було зроблено.",
    ),
    "actBackUp": MessageLookupByLibrary.simpleMessage("Резервна копія…"),
    "actBackUpNote": MessageLookupByLibrary.simpleMessage(
      "Один файл із налаштуваннями, приватними даними й пакетом; відновлюйте тут або на іншому брокері.",
    ),
    "actComesWithWyrmd": MessageLookupByLibrary.simpleMessage(
      "Входить до wyrmd",
    ),
    "actComesWithWyrmdNote": MessageLookupByLibrary.simpleMessage(
      "Вбудований драйвер оновлюється разом із брокером.",
    ),
    "actDeauthorize": MessageLookupByLibrary.simpleMessage("Відкликати допуск"),
    "actDeauthorizeNote": MessageLookupByLibrary.simpleMessage(
      "Заблокувати зараз: права забрано, наступне з’єднання чекатиме в карантині. Дерево лишається.",
    ),
    "actEditParams": MessageLookupByLibrary.simpleMessage("Змінити параметри"),
    "actEditParamsNote": MessageLookupByLibrary.simpleMessage(
      "Параметри лінка. Зберігаються як нова ревізія.",
    ),
    "actGrant": MessageLookupByLibrary.simpleMessage("Надати доступ"),
    "actGrantNote": MessageLookupByLibrary.simpleMessage(
      "Читання або запис поза власною гілкою.",
    ),
    "actGrants": MessageLookupByLibrary.simpleMessage("Доступи"),
    "actGrantsNote": MessageLookupByLibrary.simpleMessage(
      "Лише власна гілка. Додайте читання або запис деінде.",
    ),
    "actParamsHistory": MessageLookupByLibrary.simpleMessage(
      "Історія параметрів",
    ),
    "actParamsHistoryNote": MessageLookupByLibrary.simpleMessage(
      "Ревізії параметрів; поверніться до будь-якої.",
    ),
    "actRemoveForGood": MessageLookupByLibrary.simpleMessage(
      "Видалити назавжди",
    ),
    "actRemoveForGoodNote": MessageLookupByLibrary.simpleMessage(
      "Вилучити id: цей сертифікат більше не отримає прав. Новому пристрою потрібен новий сертифікат.",
    ),
    "actRemoveLink": MessageLookupByLibrary.simpleMessage("Видалити лінк"),
    "actRemoveLinkNote": MessageLookupByLibrary.simpleMessage(
      "Зупиняє його і видаляє його дерево.",
    ),
    "actSecrets": MessageLookupByLibrary.simpleMessage("Секрети"),
    "actSecretsNote": MessageLookupByLibrary.simpleMessage(
      "Паролі й ключі, запечатані; більше не показуються.",
    ),
    "actStart": MessageLookupByLibrary.simpleMessage("Запустити"),
    "actStartNote": MessageLookupByLibrary.simpleMessage(
      "Запустити знову з останніми параметрами.",
    ),
    "actStartStopRestart": MessageLookupByLibrary.simpleMessage(
      "Запуск, зупинка, перезапуск",
    ),
    "actStop": MessageLookupByLibrary.simpleMessage("Зупинити"),
    "actStopNote": MessageLookupByLibrary.simpleMessage(
      "Лишається встановленим; його точки стають bad до запуску.",
    ),
    "actUpdateFromFile": MessageLookupByLibrary.simpleMessage(
      "Оновити з файлу…",
    ),
    "actUpdateFromFileNote": MessageLookupByLibrary.simpleMessage(
      "Власний пакет: дайте його новіший архів.",
    ),
    "actUpdateTo": m1,
    "actUpdateToNote": MessageLookupByLibrary.simpleMessage(
      "У репозиторії є новіша версія його пакета. Спершу перегляньте, що зміниться.",
    ),
    "actUpgrade": MessageLookupByLibrary.simpleMessage("Оновити"),
    "actUpgradeNote": MessageLookupByLibrary.simpleMessage(
      "Встановити новішу версію пакета.",
    ),
    "actUpgradeParamsLog": MessageLookupByLibrary.simpleMessage(
      "Оновлення, параметри, журнал",
    ),
    "actVersions": MessageLookupByLibrary.simpleMessage(
      "Версії і точки відновлення",
    ),
    "actVersionsNote": MessageLookupByLibrary.simpleMessage(
      "Останнє оновлення, точки відновлення цього лінка, відкат до збереженої версії.",
    ),
    "actViewLog": MessageLookupByLibrary.simpleMessage("Журнал"),
    "actViewLogNote": MessageLookupByLibrary.simpleMessage(
      "Останні рядки і власний рівень журналу.",
    ),
    "actionAnswered": m2,
    "actionDeclined": m3,
    "actionInputs": m4,
    "actionsOf": m5,
    "addALink": MessageLookupByLibrary.simpleMessage("Додати лінк"),
    "addAgent": MessageLookupByLibrary.simpleMessage("Додати link агента"),
    "addAnother": MessageLookupByLibrary.simpleMessage("Додати ще"),
    "addFromExplorer": MessageLookupByLibrary.simpleMessage("+ з Explorer"),
    "addFromExplorerNone": MessageLookupByLibrary.simpleMessage(
      "Спершу відкрийте сайт; тоді його вузли можна додати сюди як @-чипи.",
    ),
    "addGrant": MessageLookupByLibrary.simpleMessage("Додати дозвіл"),
    "addInput": MessageLookupByLibrary.simpleMessage("Додати вхід"),
    "addOutput": MessageLookupByLibrary.simpleMessage("Додати вивід"),
    "addOutputNote": MessageLookupByLibrary.simpleMessage(
      "Надсилає дані цього сайту назовні: на платформу, у базу даних, у сховище файлів або в чат.",
    ),
    "addPair": MessageLookupByLibrary.simpleMessage("Додати випадок"),
    "addPoint": MessageLookupByLibrary.simpleMessage("Додати точку"),
    "addPort": MessageLookupByLibrary.simpleMessage("Додати порт"),
    "addPrefix": MessageLookupByLibrary.simpleMessage("+ префікс"),
    "addPrefixButton": MessageLookupByLibrary.simpleMessage("Підготувати"),
    "addPrefixHint": MessageLookupByLibrary.simpleMessage("wy/…"),
    "addPrefixNote": m6,
    "addPrefixTitle": MessageLookupByLibrary.simpleMessage("Додати префікс"),
    "addStandby": MessageLookupByLibrary.simpleMessage(
      "Додати резервний gateway",
    ),
    "addUser": MessageLookupByLibrary.simpleMessage("Додати користувача"),
    "addWatchPath": MessageLookupByLibrary.simpleMessage("Додати точку"),
    "addWatchPathNote": MessageLookupByLibrary.simpleMessage(
      "Записувати ще одну точку (ключ у downstream, dataflows або storage).",
    ),
    "adminsOnly": MessageLookupByLibrary.simpleMessage(
      "Користувачами керують адміністратори gateway.",
    ),
    "agoDays": m7,
    "agoHours": m8,
    "agoMinutes": m9,
    "agoNow": MessageLookupByLibrary.simpleMessage("щойно"),
    "allRecordedPoints": MessageLookupByLibrary.simpleMessage(
      "Усі записані точки",
    ),
    "allowAllLinks": MessageLookupByLibrary.simpleMessage(
      "Допускати всі лінки",
    ),
    "allowAllLinksNote": MessageLookupByLibrary.simpleMessage(
      "Кожен новий CN цього CA одразу стає лінком, без схвалення. Витеклий сертифікат теж пройде.",
    ),
    "andWord": MessageLookupByLibrary.simpleMessage("і"),
    "answerBroker": MessageLookupByLibrary.simpleMessage("Брокер"),
    "answerButton": MessageLookupByLibrary.simpleMessage("Відповісти"),
    "answerFailed": m10,
    "answerFrom": MessageLookupByLibrary.simpleMessage("Звідки"),
    "answerHint": MessageLookupByLibrary.simpleMessage(
      "Дайте відповідь своїми словами (Cmd+Enter)",
    ),
    "answerHttp": m11,
    "answerLink": MessageLookupByLibrary.simpleMessage("Лінк"),
    "answerMs": m12,
    "answerName": MessageLookupByLibrary.simpleMessage("Назва"),
    "answerNoRoute": MessageLookupByLibrary.simpleMessage(
      "немає мережевого маршруту",
    ),
    "answerNotGateway": MessageLookupByLibrary.simpleMessage("не шлюз WYRM"),
    "answerNotSaved": MessageLookupByLibrary.simpleMessage(
      "Не вдалося зберегти відповідь",
    ),
    "answerRefusedAfter": m13,
    "answerRights": MessageLookupByLibrary.simpleMessage("Права"),
    "answerRuns": MessageLookupByLibrary.simpleMessage("Працює"),
    "answerSaved": m14,
    "answerSeconds": m15,
    "answerTimedOut": MessageLookupByLibrary.simpleMessage("час вийшов"),
    "answerUntrusted": MessageLookupByLibrary.simpleMessage(
      "сертифікату не довіряють",
    ),
    "answerWaitingNote": MessageLookupByLibrary.simpleMessage(
      "Асистент чекає на вашу відповідь. До неї нічого не планується. Перезапуск брокера завершує завдання, що чекає.",
    ),
    "answerWrongShape": m16,
    "apiKeyNotSet": MessageLookupByLibrary.simpleMessage("не задано"),
    "apiKeySet": MessageLookupByLibrary.simpleMessage(
      "задано · ніколи не показується",
    ),
    "apiKeyUnknown": m17,
    "appTitle": MessageLookupByLibrary.simpleMessage("WYRM Studio"),
    "apply": MessageLookupByLibrary.simpleMessage("Застосувати"),
    "applyChanges": m18,
    "applyProfile": MessageLookupByLibrary.simpleMessage("Застосувати профіль"),
    "approve": MessageLookupByLibrary.simpleMessage("Схвалити"),
    "approveBrokerNote": MessageLookupByLibrary.simpleMessage(
      "Схвалення допускає його як брокер нижче з указаними ретрансляціями. Спершу порівняйте ключ із його sys/upstream/<цей сайт>/key.",
    ),
    "approveByAgent": m19,
    "approveCount": m20,
    "approveLinkNote": MessageLookupByLibrary.simpleMessage(
      "Схвалення робить його зовнішнім лінком із власною гілкою і токеном; скопіюйте токен на пристрій. Роутер перезавантажується приблизно на секунду. Відхилення відмовляє цьому CN надалі.",
    ),
    "approveNone": MessageLookupByLibrary.simpleMessage(
      "Позначте хоча б один крок.",
    ),
    "approveOtherSite": m21,
    "approveReasonNote": MessageLookupByLibrary.simpleMessage(
      "Схвалення в Studio з\'явиться з наступним кроком. Поки що схвалюй через wyrm-agent.",
    ),
    "approveRefused": m22,
    "approveRefusedChanged": MessageLookupByLibrary.simpleMessage(
      "план або його позначки змінилися після показу. Прочитайте план ще раз і схваліть те, що в ньому зараз.",
    ),
    "approveRefusedHint": MessageLookupByLibrary.simpleMessage(
      "Зніміть позначку з названого кроку й схваліть решту. Коли план виконано, попросіть пропущені кроки окремим завданням: їх схвалюють тоді.",
    ),
    "approveRefusedUnseen": m23,
    "approveReveal": m24,
    "approveSigns": m25,
    "areaCoil": MessageLookupByLibrary.simpleMessage("Coil"),
    "areaDiscrete": MessageLookupByLibrary.simpleMessage("DI"),
    "areaHolding": MessageLookupByLibrary.simpleMessage("HR"),
    "areaInput": MessageLookupByLibrary.simpleMessage("IR"),
    "argsMasked": MessageLookupByLibrary.simpleMessage(
      "Схема цього кроку ще невідома (його вузол створює попередній крок): аргументи приховано, і жоден не потрапить у збережений план.",
    ),
    "artifactAskRun": m26,
    "artifactAskSet": m27,
    "artifactEnded": MessageLookupByLibrary.simpleMessage(
      "Зупинено: сесія завершилася.",
    ),
    "artifactFlood": MessageLookupByLibrary.simpleMessage(
      "Зупинено: сторінка надіслала забагато запитів.",
    ),
    "artifactInBuilder": MessageLookupByLibrary.simpleMessage(
      "HTML-сторінка. Вона працює в перегляді, а не в редакторі.",
    ),
    "artifactLabel": m28,
    "artifactLeft": MessageLookupByLibrary.simpleMessage(
      "Зупинено: сторінка намагалася вийти зі свого місця.",
    ),
    "artifactNoFile": MessageLookupByLibrary.simpleMessage(
      "У проєкті немає такого файлу.",
    ),
    "artifactNoRoom": MessageLookupByLibrary.simpleMessage(
      "Не запущено: одночасно працює не більше шести HTML-сторінок.",
    ),
    "artifactNotLocked": MessageLookupByLibrary.simpleMessage(
      "Для HTML-сторінок потрібна macOS 14 або новіша.",
    ),
    "artifactRefused": MessageLookupByLibrary.simpleMessage(
      "Файл не показано: у ньому є те, що сторінці заборонено.",
    ),
    "artifactReload": MessageLookupByLibrary.simpleMessage("Запустити знову"),
    "artifactStudioOnly": MessageLookupByLibrary.simpleMessage(
      "Ця сторінка відкривається в Studio на комп\'ютері.",
    ),
    "artifactUnavailable": MessageLookupByLibrary.simpleMessage(
      "HTML-сторінки тут ще недоступні.",
    ),
    "askAdminFor": m29,
    "askAdminReason": MessageLookupByLibrary.simpleMessage(
      "Брокер ще не має виклику, щоб надіслати запит адміністратору.",
    ),
    "askButton": MessageLookupByLibrary.simpleMessage("Запитати"),
    "askHint": MessageLookupByLibrary.simpleMessage(
      "Опиши зміну або постав питання про мережу (Cmd+Enter)",
    ),
    "asksToJoin": MessageLookupByLibrary.simpleMessage("просить приєднатися"),
    "asksToJoinRelays": m30,
    "asksToRelay": m31,
    "attrNo": MessageLookupByLibrary.simpleMessage("ні"),
    "attrPhotoSize": m32,
    "attrPhotoUnreadable": MessageLookupByLibrary.simpleMessage(
      "Фото не можна показати.",
    ),
    "attrPresetAd": MessageLookupByLibrary.simpleMessage("Active Directory"),
    "attrPresetEntra": MessageLookupByLibrary.simpleMessage(
      "Microsoft Entra ID",
    ),
    "attrPresetGoogle": MessageLookupByLibrary.simpleMessage("Google"),
    "attrPresetKeycloak": MessageLookupByLibrary.simpleMessage("Keycloak"),
    "attrPresetOkta": MessageLookupByLibrary.simpleMessage("Okta"),
    "attrPresetOpenLdap": MessageLookupByLibrary.simpleMessage(
      "OpenLDAP (inetOrgPerson)",
    ),
    "attrProblemBinary": MessageLookupByLibrary.simpleMessage(
      "двійкове: зіставте як фото або не зіставляйте",
    ),
    "attrProblemControlChars": MessageLookupByLibrary.simpleMessage(
      "містить керівні символи",
    ),
    "attrProblemHostNotListed": MessageLookupByLibrary.simpleMessage(
      "хост фото не в списку",
    ),
    "attrProblemMissing": MessageLookupByLibrary.simpleMessage("немає"),
    "attrProblemNotImage": MessageLookupByLibrary.simpleMessage(
      "не зображення JPEG, PNG або WebP",
    ),
    "attrProblemNotJson": MessageLookupByLibrary.simpleMessage(
      "UserInfo не JSON (підписана відповідь не читається)",
    ),
    "attrProblemOverBudget": MessageLookupByLibrary.simpleMessage(
      "більше 4 КіБ на одну людину",
    ),
    "attrProblemSubMismatch": MessageLookupByLibrary.simpleMessage(
      "UserInfo називає іншу людину",
    ),
    "attrProblemTooLarge": MessageLookupByLibrary.simpleMessage(
      "фото більше 64 КіБ",
    ),
    "attrProblemTooLong": MessageLookupByLibrary.simpleMessage(
      "довше за 256 символів",
    ),
    "attrProblemUnreachable": MessageLookupByLibrary.simpleMessage(
      "немає відповіді",
    ),
    "attrProblemWrongType": MessageLookupByLibrary.simpleMessage(
      "не цього типу",
    ),
    "attrSourceIdToken": MessageLookupByLibrary.simpleMessage("ID token"),
    "attrSourceUserInfo": MessageLookupByLibrary.simpleMessage("UserInfo"),
    "attrTransformNone": MessageLookupByLibrary.simpleMessage("немає"),
    "attrTransformRdn": MessageLookupByLibrary.simpleMessage(
      "перша частина DN",
    ),
    "attrTypeFlag": MessageLookupByLibrary.simpleMessage("так або ні"),
    "attrTypeImage": MessageLookupByLibrary.simpleMessage("фото"),
    "attrTypeList": MessageLookupByLibrary.simpleMessage("список"),
    "attrTypeNumber": MessageLookupByLibrary.simpleMessage("число"),
    "attrTypeText": MessageLookupByLibrary.simpleMessage("текст"),
    "attrYes": MessageLookupByLibrary.simpleMessage("так"),
    "attrsLoading": MessageLookupByLibrary.simpleMessage(
      "Значення зараз читаються в постачальника.",
    ),
    "attrsMemoryOnly": MessageLookupByLibrary.simpleMessage(
      "Зберігається лише в пам\'яті. Після перезапуску значення знову читаються в постачальника.",
    ),
    "attrsRead": m33,
    "attrsReadFrom": m34,
    "attrsStale": MessageLookupByLibrary.simpleMessage(
      "Останнє читання не вдалося: ці значення з часу нижче.",
    ),
    "attrsTitle": MessageLookupByLibrary.simpleMessage("Атрибути"),
    "attrsUnavailable": MessageLookupByLibrary.simpleMessage(
      "Значень зараз немає: постачальника не можна запитати. Вони повернуться після наступного входу або читання.",
    ),
    "attrsYoursNote": MessageLookupByLibrary.simpleMessage(
      "Що каже про вас вхід через компанію. Сторінки можуть це показувати; це ніколи не дає прав.",
    ),
    "attrsYoursTitle": MessageLookupByLibrary.simpleMessage("Про вас"),
    "auditDone": MessageLookupByLibrary.simpleMessage("виконано"),
    "auditNeeds": MessageLookupByLibrary.simpleMessage(
      "Аудит потребує рівня config на sys/audit.",
    ),
    "auditRefused": m35,
    "back": MessageLookupByLibrary.simpleMessage("Назад"),
    "backToLinks": MessageLookupByLibrary.simpleMessage("До лінків"),
    "backupPassphrase": MessageLookupByLibrary.simpleMessage(
      "Парольна фраза копії",
    ),
    "backupPassphraseNote": MessageLookupByLibrary.simpleMessage(
      "Лише для копії, запечатаної парольною фразою. Копія, запечатана для свого сайту, фрази не потребує і відкривається лише на брокері з ключами того сайту. Studio її не зберігає.",
    ),
    "backupReplaces": m36,
    "backupRightsAsk": MessageLookupByLibrary.simpleMessage(
      "брокер запитає за потреби",
    ),
    "backupRightsNote": MessageLookupByLibrary.simpleMessage(
      "Потрібно, коли лінк має права або список дозволених мереж: без цього брокер показує їх і нічого не встановлює. Токен, сертифікат і ключ запитувача будуть нові.",
    ),
    "bakAbout": m37,
    "bakAll": MessageLookupByLibrary.simpleMessage("Усе"),
    "bakBackUp": MessageLookupByLibrary.simpleMessage("Створити копію…"),
    "bakCancelDownload": MessageLookupByLibrary.simpleMessage(
      "Скасувати завантаження",
    ),
    "bakCard": MessageLookupByLibrary.simpleMessage("Резервні копії"),
    "bakCardEmpty": MessageLookupByLibrary.simpleMessage(
      "На брокері немає резервних копій.",
    ),
    "bakCardNote": m38,
    "bakCardOld": MessageLookupByLibrary.simpleMessage(
      "Цей брокер не має резервних копій зі Studio (на ньому wyrmd до ADR 0048). Скористайтеся командами нижче.",
    ),
    "bakChooseConnection": MessageLookupByLibrary.simpleMessage(
      "Виберіть лінк і з\'єднання",
    ),
    "bakChooseFolder": m39,
    "bakConsistent": MessageLookupByLibrary.simpleMessage(
      "Кожне сховище читається в один узгоджений момент, у власній транзакції читання; брокер працює і записує далі.",
    ),
    "bakDo": MessageLookupByLibrary.simpleMessage("Створити копію"),
    "bakDoLink": m40,
    "bakDoneSub": m41,
    "bakDoneTitle": MessageLookupByLibrary.simpleMessage(
      "Резервна копія готова",
    ),
    "bakDownload": MessageLookupByLibrary.simpleMessage("Завантажити…"),
    "bakDownloading": m42,
    "bakFactBy": MessageLookupByLibrary.simpleMessage("Створив"),
    "bakFactContents": MessageLookupByLibrary.simpleMessage("Вміст"),
    "bakFactLink": MessageLookupByLibrary.simpleMessage("Лінк"),
    "bakFactSealed": MessageLookupByLibrary.simpleMessage("Секрети"),
    "bakFactSent": MessageLookupByLibrary.simpleMessage("Надіслано до"),
    "bakFailed": MessageLookupByLibrary.simpleMessage(
      "Брокер не створив резервну копію",
    ),
    "bakFailedTitle": m43,
    "bakKeysNeedPassphrase": MessageLookupByLibrary.simpleMessage(
      "Введіть нижче парольну фразу щонайменше з 12 символів: нею запечатуються ключі.",
    ),
    "bakKeysNeverSent": MessageLookupByLibrary.simpleMessage(
      "Резервну копію з ключами й секретами не надсилають: завантажте її на власному шлюзі сайту.",
    ),
    "bakKeysWarning": m44,
    "bakKindFull": MessageLookupByLibrary.simpleMessage("брокер"),
    "bakKindLink": m45,
    "bakKindPreRestore": MessageLookupByLibrary.simpleMessage(
      "перед відновленням",
    ),
    "bakKindPreUpdate": MessageLookupByLibrary.simpleMessage(
      "перед оновленням",
    ),
    "bakLast30": MessageLookupByLibrary.simpleMessage("Останні 30 днів"),
    "bakLast7": MessageLookupByLibrary.simpleMessage("Останні 7 днів"),
    "bakLast90": MessageLookupByLibrary.simpleMessage("Останні 90 днів"),
    "bakLinkRestoreNote": MessageLookupByLibrary.simpleMessage(
      "Відновлюйте через Лінки › Додати лінк › З резервної копії: на цьому брокері (замінює лінк після точки відновлення) або на іншому як новий лінк.",
    ),
    "bakNeedsConfig": MessageLookupByLibrary.simpleMessage("config на sys"),
    "bakNeedsConfigLinks": MessageLookupByLibrary.simpleMessage(
      "config на sys/links",
    ),
    "bakNoBackups": MessageLookupByLibrary.simpleMessage(
      "Цей брокер не створює резервні копії для Studio (wyrmd до ADR 0048).",
    ),
    "bakNoConnections": MessageLookupByLibrary.simpleMessage(
      "Цей лінк не має з\'єднань.",
    ),
    "bakNoSendLinks": MessageLookupByLibrary.simpleMessage(
      "Хост не вказав лінк файлового сховища для резервних копій (backups.send_links у wyrmd.json5).",
    ),
    "bakNotRead": MessageLookupByLibrary.simpleMessage(
      "Брокер описав свої резервні копії у формі, яку ця Studio не читає, тому тут їх не запропоновано. Поле вказано в журналі; дивись Проблеми.",
    ),
    "bakNotReadYet": MessageLookupByLibrary.simpleMessage(
      "Резервні копії цього брокера ще не прочитано.",
    ),
    "bakOffline": MessageLookupByLibrary.simpleMessage(
      "Коли брокер не запускається",
    ),
    "bakOfflineNote": MessageLookupByLibrary.simpleMessage(
      "Офлайн-спосіб для брокера, що не запускається, або хоста без Studio: копія data_dir, зроблена на хості. Кроки, готові до копіювання:",
    ),
    "bakOpen": MessageLookupByLibrary.simpleMessage("Відкрити"),
    "bakPassphrase": MessageLookupByLibrary.simpleMessage(
      "Парольна фраза для ключів і секретів",
    ),
    "bakPassphraseLink": MessageLookupByLibrary.simpleMessage(
      "Парольна фраза для його приватних даних",
    ),
    "bakPassphraseLinkNote": MessageLookupByLibrary.simpleMessage(
      "З нею файл відкривається на будь-якому брокері. Без неї приватні дані запечатуються для цього сайту й відкриваються лише на брокері з його ключами. Studio її не зберігає.",
    ),
    "bakPassphraseNote": MessageLookupByLibrary.simpleMessage(
      "Запечатує ключі, секрети й секрети лінків (Argon2id). Без неї ключі не потрапляють у файл, а сам файл відкривається лише на брокері з ключами цього сайту. Studio її не зберігає.",
    ),
    "bakPassphraseShort": m46,
    "bakProgressSub": MessageLookupByLibrary.simpleMessage(
      "Можна закрити; брокер завершить і збереже її в резервних копіях.",
    ),
    "bakProgressTitle": m47,
    "bakReadAgain": MessageLookupByLibrary.simpleMessage("Прочитати знову"),
    "bakReadFailed": MessageLookupByLibrary.simpleMessage(
      "Не вдалося прочитати резервні копії цього брокера, тому тут їх не запропоновано. Помилка є в Проблемах.",
    ),
    "bakRemoveNote": MessageLookupByLibrary.simpleMessage(
      "Файл видаляється з брокера. Завантажена чи надіслана копія залишається.",
    ),
    "bakRemoveRow": MessageLookupByLibrary.simpleMessage(
      "Видалити її з брокера",
    ),
    "bakRemoveTitle": m48,
    "bakRestore": MessageLookupByLibrary.simpleMessage("Відновити…"),
    "bakRowFailed": MessageLookupByLibrary.simpleMessage("помилка"),
    "bakRowNotRead": MessageLookupByLibrary.simpleMessage(
      "не прочитано: у формі, якої ця Studio не знає",
    ),
    "bakRowRunning": m49,
    "bakRowSending": m50,
    "bakSaved": m51,
    "bakSavedNote": m52,
    "bakSavedTo": m53,
    "bakSealedBroker": m54,
    "bakSealedNone": MessageLookupByLibrary.simpleMessage("у файлі немає"),
    "bakSealedPassphrase": MessageLookupByLibrary.simpleMessage(
      "запечатано парольною фразою",
    ),
    "bakSecConfig": MessageLookupByLibrary.simpleMessage(
      "wyrmd.json5 (лише читання)",
    ),
    "bakSecConfigNote": MessageLookupByLibrary.simpleMessage(
      "Конфігурація з прихованими секретами, для довідки; відновлення її не записує.",
    ),
    "bakSecControl": MessageLookupByLibrary.simpleMessage("Площина керування"),
    "bakSecControlNote": MessageLookupByLibrary.simpleMessage(
      "Реєстр (лінки, права, сусіди, токени), користувачі й ролі, сховище потоків, аудит. Потрібна для відновлення всього іншого.",
    ),
    "bakSecData": MessageLookupByLibrary.simpleMessage("Приватні дані"),
    "bakSecDataNote": MessageLookupByLibrary.simpleMessage(
      "Його секрети й приватний каталог: зміни драйвера під час роботи (з\'єднання, пристрої, точки), сховище портативного застосунку.",
    ),
    "bakSecDataflows": MessageLookupByLibrary.simpleMessage("Потоки даних"),
    "bakSecDataflowsNote": MessageLookupByLibrary.simpleMessage(
      "Артефакти рушія потоків; самі потоки містяться в площині керування.",
    ),
    "bakSecHistory": MessageLookupByLibrary.simpleMessage("Історія"),
    "bakSecHistoryNote": MessageLookupByLibrary.simpleMessage(
      "Записані дні історика та його індекс.",
    ),
    "bakSecKeys": MessageLookupByLibrary.simpleMessage("Ключі й секрети"),
    "bakSecKeysNote": MessageLookupByLibrary.simpleMessage(
      "CA сайту, ключі стану й секретів, ключі шлюзу, токени лінків і запечатані секрети. Запечатуються парольною фразою нижче.",
    ),
    "bakSecLinkHistoryNote": MessageLookupByLibrary.simpleMessage(
      "Записані рядки його точок.",
    ),
    "bakSecLinks": MessageLookupByLibrary.simpleMessage("Лінки"),
    "bakSecLinksNote": MessageLookupByLibrary.simpleMessage(
      "Для кожного лінка: його визначення, секрети й приватні дані, запечатані. Їхні пакети теж потрапляють у файл.",
    ),
    "bakSecPackage": MessageLookupByLibrary.simpleMessage("Пакет"),
    "bakSecPackageNote": MessageLookupByLibrary.simpleMessage(
      "Пакет, на якому він працює, як файли: відновлення можливе без доступу до репозиторію.",
    ),
    "bakSecPackages": MessageLookupByLibrary.simpleMessage(
      "Встановлені пакети",
    ),
    "bakSecPackagesNote": MessageLookupByLibrary.simpleMessage(
      "Кожен встановлений пакет як файли, тож відновленню не потрібен репозиторій.",
    ),
    "bakSecSettings": MessageLookupByLibrary.simpleMessage("Налаштування"),
    "bakSecSettingsNote": MessageLookupByLibrary.simpleMessage(
      "Визначення лінка: драйвер, режим, параметри, права.",
    ),
    "bakSecStorage": MessageLookupByLibrary.simpleMessage("Сховище брокера"),
    "bakSecStorageNote": MessageLookupByLibrary.simpleMessage(
      "Дерево сховища та його значення, з JSON-експортом для людей.",
    ),
    "bakSecretsHost": MessageLookupByLibrary.simpleMessage(
      "Хост не дозволяє секретам залишати цей брокер (backups.export_secrets у wyrmd.json5 дорівнює false). Секрети запечатуються для цього сайту.",
    ),
    "bakSecretsUpstream": MessageLookupByLibrary.simpleMessage(
      "Ця сесія дістається сайту через вищий брокер: його ключі й файл під парольною фразою не йдуть угору. Увійдіть на власному шлюзі сайту.",
    ),
    "bakSend": MessageLookupByLibrary.simpleMessage("Надіслати"),
    "bakSendConnection": MessageLookupByLibrary.simpleMessage("З\'єднання"),
    "bakSendFailed": m55,
    "bakSendFolder": MessageLookupByLibrary.simpleMessage(
      "Тека (задана на хості)",
    ),
    "bakSendLink": MessageLookupByLibrary.simpleMessage(
      "Лінк файлового сховища",
    ),
    "bakSendPath": MessageLookupByLibrary.simpleMessage(
      "Ім\'я файлу або підшлях",
    ),
    "bakSendPathNote": MessageLookupByLibrary.simpleMessage(
      "Порожньо: власне ім\'я файлу копії. Підтека має існувати; наявне ім\'я відхиляється, не замінюється.",
    ),
    "bakSending": m56,
    "bakSensitive": MessageLookupByLibrary.simpleMessage(
      "Резервна копія така ж чутлива, як каталог даних брокера: тримайте її там, куди мають доступ лише адміністратори.",
    ),
    "bakShow": MessageLookupByLibrary.simpleMessage(
      "Показати в резервних копіях",
    ),
    "bakStepWriting": MessageLookupByLibrary.simpleMessage("Запис файлу"),
    "bakSub": MessageLookupByLibrary.simpleMessage(
      "Виберіть, що потрапить у файл. Один файл .wyrm-backup (zip із маніфестом); брокер працює, поки його створюють.",
    ),
    "bakSubLink": m57,
    "bakTagAlways": MessageLookupByLibrary.simpleMessage("завжди"),
    "bakTagPassphrase": MessageLookupByLibrary.simpleMessage("парольна фраза"),
    "bakTagSite": MessageLookupByLibrary.simpleMessage(
      "запечатано для цього сайту",
    ),
    "bakTitle": m58,
    "bakTitleLink": m59,
    "bakWhatGoesIn": MessageLookupByLibrary.simpleMessage(
      "Що потрапляє у файл",
    ),
    "bakWhere": MessageLookupByLibrary.simpleMessage("Куди"),
    "bakWhereBroker": MessageLookupByLibrary.simpleMessage(
      "Залишити на брокері",
    ),
    "bakWhereBrokerNote": m60,
    "bakWhereComputer": MessageLookupByLibrary.simpleMessage("Цей комп\'ютер"),
    "bakWhereComputerNote": m61,
    "bakWhereStore": MessageLookupByLibrary.simpleMessage(
      "Лінк файлового сховища…",
    ),
    "bakWhereStoreNote": MessageLookupByLibrary.simpleMessage(
      "Лінк файлового сховища (S3, WebDAV, диск) бере її з брокера, оминаючи цей комп\'ютер.",
    ),
    "bakWorking": MessageLookupByLibrary.simpleMessage("Створення копії…"),
    "bindDo": MessageLookupByLibrary.simpleMessage("Прив\'язати"),
    "bindFailed": MessageLookupByLibrary.simpleMessage("Вузол не відповів."),
    "bindHint": MessageLookupByLibrary.simpleMessage(
      "Перетягніть сюди вихід, щоб зв’язати",
    ),
    "bindKey": MessageLookupByLibrary.simpleMessage("Ключ"),
    "bindNote": MessageLookupByLibrary.simpleMessage(
      "Виберіть значення. Ви бачите те, що можете читати.",
    ),
    "bindNothing": MessageLookupByLibrary.simpleMessage("Нижче нічого немає."),
    "bindReading": MessageLookupByLibrary.simpleMessage("Читаю…"),
    "bindRelative": MessageLookupByLibrary.simpleMessage(
      "Записати відносно змінної сторінки",
    ),
    "bindRemove": MessageLookupByLibrary.simpleMessage("Прибрати прив\'язку"),
    "bindTitle": m62,
    "bindWritable": MessageLookupByLibrary.simpleMessage("запис"),
    "block": MessageLookupByLibrary.simpleMessage("Блок"),
    "blockForm": MessageLookupByLibrary.simpleMessage("Форма"),
    "blockInputs": MessageLookupByLibrary.simpleMessage("Входи"),
    "blockOutputs": MessageLookupByLibrary.simpleMessage("Виходи"),
    "blocksCount": m63,
    "boundMark": MessageLookupByLibrary.simpleMessage("зв’язано"),
    "branchOrTag": MessageLookupByLibrary.simpleMessage("гілка або тег"),
    "bringOne": MessageLookupByLibrary.simpleMessage(
      "Оберіть файл або вкажіть, де пакет.",
    ),
    "brokerLog": MessageLookupByLibrary.simpleMessage("Журнал"),
    "brokerRefused": MessageLookupByLibrary.simpleMessage(
      "Брокер відхилив зміну; наступні не застосовано.",
    ),
    "brokerSays": MessageLookupByLibrary.simpleMessage("Брокер каже"),
    "brokerWaiting": MessageLookupByLibrary.simpleMessage("Брокер чекає"),
    "brokersDevices": m64,
    "builtIn": MessageLookupByLibrary.simpleMessage("вбудований"),
    "builtInDriver": m65,
    "builtInSummary": MessageLookupByLibrary.simpleMessage(
      "Вбудований у wyrmd · нічого не завантажується",
    ),
    "bupBackOn": m66,
    "bupBackOnNote": m67,
    "bupCard": MessageLookupByLibrary.simpleMessage("Версія брокера"),
    "bupCardAvailable": m68,
    "bupCardCurrent": m69,
    "bupCardRolledBack": m70,
    "bupCardTrial": m71,
    "bupCheckConfig": MessageLookupByLibrary.simpleMessage(
      "Новий бінарник приймає цю конфігурацію",
    ),
    "bupCheckConfigNote": MessageLookupByLibrary.simpleMessage(
      "Новий wyrmd виконує перевірку конфігурації цього брокера.",
    ),
    "bupCheckRoom": MessageLookupByLibrary.simpleMessage("Місце для нього"),
    "bupCheckRoomNote": MessageLookupByLibrary.simpleMessage(
      "Бінарник і резервна копія перед оновленням уміщаються на диску.",
    ),
    "bupCheckSchema": MessageLookupByLibrary.simpleMessage(
      "Формат сховища може змінитися",
    ),
    "bupCheckSchemaNote": m72,
    "bupCheckSigned": MessageLookupByLibrary.simpleMessage("Випуск підписано"),
    "bupCheckSignedNote": MessageLookupByLibrary.simpleMessage(
      "Підпис Ed25519 ключем випуску та SHA-256 архіву.",
    ),
    "bupCheckStandby": MessageLookupByLibrary.simpleMessage(
      "Спершу оновлюють резервний брокер",
    ),
    "bupCheckStandbyNote": MessageLookupByLibrary.simpleMessage(
      "Коли за цим брокером стежить резервний і випуск змінює протокол реплікації, брокер відмовляє, доки резервний не працює на новій версії.",
    ),
    "bupChecked": MessageLookupByLibrary.simpleMessage(
      "Перевіряється до будь-яких змін",
    ),
    "bupClosing": MessageLookupByLibrary.simpleMessage(
      "Закриття Studio його не зупиняє.",
    ),
    "bupDo": MessageLookupByLibrary.simpleMessage("Створити копію й оновити"),
    "bupDoneBack": MessageLookupByLibrary.simpleMessage(
      "Роутер, шлюз, лінки повернулися",
    ),
    "bupDoneConfirmed": MessageLookupByLibrary.simpleMessage("Підтверджено"),
    "bupDonePreBackup": MessageLookupByLibrary.simpleMessage(
      "Копія перед оновленням",
    ),
    "bupDoneRestart": m73,
    "bupDoneStaged": m74,
    "bupExternal": MessageLookupByLibrary.simpleMessage(
      "Цей брокер не замінює себе сам (updates.mode: \"external\": контейнер або пакет дистрибутива). Образ змінюють там, де визначено контейнер, а том даних переносить стан.",
    ),
    "bupExternalBackup": MessageLookupByLibrary.simpleMessage(
      "Studio все одно створить для вас резервну копію перед цим.",
    ),
    "bupFactAudit": MessageLookupByLibrary.simpleMessage("Аудит"),
    "bupFactDown": MessageLookupByLibrary.simpleMessage("Без брокера"),
    "bupFactLinks": MessageLookupByLibrary.simpleMessage("Лінки повернулися"),
    "bupFactNow": MessageLookupByLibrary.simpleMessage("Зараз"),
    "bupFactReason": MessageLookupByLibrary.simpleMessage("Причина"),
    "bupFactRollBack": MessageLookupByLibrary.simpleMessage("Відкат"),
    "bupFactTried": MessageLookupByLibrary.simpleMessage("Спроба"),
    "bupFactVersion": MessageLookupByLibrary.simpleMessage("Версія"),
    "bupHide": MessageLookupByLibrary.simpleMessage("Сховати"),
    "bupHow": MessageLookupByLibrary.simpleMessage("Як це відбувається"),
    "bupLinksBack": m75,
    "bupLost": m76,
    "bupMakeBackup": MessageLookupByLibrary.simpleMessage("Створити копію"),
    "bupMeanwhile": MessageLookupByLibrary.simpleMessage(
      "Лінки на інших машинах переходять до наступної точки або чекають; пристрої зберігають останні виходи. Значення, записані лінками під час перезапуску, не втрачаються, якщо лінк їх буферизує.",
    ),
    "bupNeedsConfig": MessageLookupByLibrary.simpleMessage(
      "Потрібен config на sys · з аудитом",
    ),
    "bupOnTrial": MessageLookupByLibrary.simpleMessage(
      "Шлюз повернувся; нова версія на випробуванні.",
    ),
    "bupOpenLog": m77,
    "bupPillContainer": MessageLookupByLibrary.simpleMessage("контейнер"),
    "bupPillRestarting": MessageLookupByLibrary.simpleMessage("перезапуск"),
    "bupReconnecting": MessageLookupByLibrary.simpleMessage("Під\'єднання…"),
    "bupRestarting": m78,
    "bupRollBackNote": MessageLookupByLibrary.simpleMessage(
      "Брокер перезапуститься на попередній версії й відновить копію площини керування, зроблену перед оновленням. Зміни після оновлення втрачаються.",
    ),
    "bupRollBackTitle": m79,
    "bupRollBackUntil": m80,
    "bupRolledBack": MessageLookupByLibrary.simpleMessage(
      "Оновлення відкочено",
    ),
    "bupRuns": m81,
    "bupRunsNote": m82,
    "bupSeconds": m83,
    "bupShow": MessageLookupByLibrary.simpleMessage("Показати…"),
    "bupStep1": MessageLookupByLibrary.simpleMessage(
      "Резервна копія площини керування перед оновленням, секрети запечатано (зберігається до підтвердження оновлення).",
    ),
    "bupStep2": m84,
    "bupStep3": m85,
    "bupStep4": m86,
    "bupStep5": m87,
    "bupSub": MessageLookupByLibrary.simpleMessage(
      "З каналу випусків цього брокера · брокер перезапускається один раз",
    ),
    "bupTitle": m88,
    "bupType": m89,
    "bupUpdate": MessageLookupByLibrary.simpleMessage("Оновити…"),
    "bupUpdated": m90,
    "bupUpdating": m91,
    "bupUpdatingSub": MessageLookupByLibrary.simpleMessage(
      "Цей екран під\'єднується самостійно.",
    ),
    "caSigned": m92,
    "canDoNothing": MessageLookupByLibrary.simpleMessage(
      "нічого: ні читання, ні запису",
    ),
    "cancel": MessageLookupByLibrary.simpleMessage("Скасувати"),
    "cancelTask": MessageLookupByLibrary.simpleMessage("Скасувати задачу"),
    "cannotReachGateway": MessageLookupByLibrary.simpleMessage(
      "Не вдалося з’єднатися з gateway",
    ),
    "cantReachGateway": MessageLookupByLibrary.simpleMessage(
      "Gateway не відповідає",
    ),
    "catalogAll": MessageLookupByLibrary.simpleMessage("Усі"),
    "catalogNote": MessageLookupByLibrary.simpleMessage(
      "Вбудований: у wyrmd, нічого не завантажується. Пакет: з індексу packages.repository, SHA-256 перевіряється; брокер показує лише пакети, які може встановити.",
    ),
    "catalogProcessForm": m93,
    "cbBadName": MessageLookupByLibrary.simpleMessage(
      "Назва має лише літери, цифри та _",
    ),
    "cbBadPort": MessageLookupByLibrary.simpleMessage(
      "Назва порту має лише літери, цифри та _",
    ),
    "cbCreate": MessageLookupByLibrary.simpleMessage("Створити"),
    "cbDefault": MessageLookupByLibrary.simpleMessage("за замовчуванням"),
    "cbDescription": MessageLookupByLibrary.simpleMessage("Опис"),
    "cbDuplicate": MessageLookupByLibrary.simpleMessage(
      "Два порти мають однакову назву",
    ),
    "cbInputs": MessageLookupByLibrary.simpleMessage("Входи"),
    "cbLimit": MessageLookupByLibrary.simpleMessage(
      "Не більше 64 блоків, 64 входів і 64 виходів у кожному",
    ),
    "cbName": MessageLookupByLibrary.simpleMessage("Назва"),
    "cbNone": MessageLookupByLibrary.simpleMessage("немає"),
    "cbNote": m94,
    "cbOutputs": MessageLookupByLibrary.simpleMessage("Виходи"),
    "cbTaken": MessageLookupByLibrary.simpleMessage(
      "Цей флоу вже має блок з такою назвою",
    ),
    "cbTitle": MessageLookupByLibrary.simpleMessage("Створити власний блок"),
    "cfgApiKey": MessageLookupByLibrary.simpleMessage("Секрет API-ключа"),
    "cfgApproval": MessageLookupByLibrary.simpleMessage("Схвалення для"),
    "cfgBudget": MessageLookupByLibrary.simpleMessage("Токенів на день"),
    "cfgModel": MessageLookupByLibrary.simpleMessage("Модель"),
    "cfgPrefixes": MessageLookupByLibrary.simpleMessage("Може змінювати"),
    "changeAnswers": MessageLookupByLibrary.simpleMessage("Змінити відповіді"),
    "changeFieldOf": m95,
    "changeKeys": m96,
    "changeOff": MessageLookupByLibrary.simpleMessage("вимкнено"),
    "changeOn": MessageLookupByLibrary.simpleMessage("увімкнено"),
    "changeOpAdd": MessageLookupByLibrary.simpleMessage("Додавання"),
    "changeOpEdit": MessageLookupByLibrary.simpleMessage("Зміна"),
    "changeOpRemove": MessageLookupByLibrary.simpleMessage("Видалення"),
    "changeRev": m97,
    "changeRevOf": m98,
    "changesGuess": m99,
    "chatDraft": MessageLookupByLibrary.simpleMessage("Чернетка"),
    "chatDraftMore": m100,
    "chatDraftNote": MessageLookupByLibrary.simpleMessage(
      "До прийняття нічого не змінюється.",
    ),
    "chatDraftRefused": MessageLookupByLibrary.simpleMessage("Не взято"),
    "chatDraftRefusedNote": MessageLookupByLibrary.simpleMessage(
      "Studio не взяла цю чернетку. Асистент знає причину й може надіслати іншу.",
    ),
    "chatDraftReview": MessageLookupByLibrary.simpleMessage("Переглянути"),
    "chatDraftSee": MessageLookupByLibrary.simpleMessage("Показати чернетку"),
    "chatDraftToldNote": MessageLookupByLibrary.simpleMessage(
      "Асистент дізнається про це з твого наступного повідомлення в цій задачі.",
    ),
    "chatDraftUnread": MessageLookupByLibrary.simpleMessage(
      "Чернетка, яку Studio не змогла прочитати",
    ),
    "chatOpen": m101,
    "chatOpenFlow": m102,
    "chatOpenView": m103,
    "checkAtRun": MessageLookupByLibrary.simpleMessage(
      "перевіряється під час виконання: вузол створює попередній крок",
    ),
    "checkFailed": MessageLookupByLibrary.simpleMessage(
      "Пакет не пройшов перевірку: принесіть інший.",
    ),
    "checkNow": MessageLookupByLibrary.simpleMessage(
      "перевірено на живому дереві",
    ),
    "checkYourConnection": MessageLookupByLibrary.simpleMessage(
      "Перевірте з’єднання та спробуйте ще раз.",
    ),
    "checkedHere": MessageLookupByLibrary.simpleMessage(
      "Перевірено тут; брокер перевірить ще раз перед встановленням.",
    ),
    "checkingGateway": MessageLookupByLibrary.simpleMessage(
      "Перевірка gateway",
    ),
    "childCount": m104,
    "childrenNote": MessageLookupByLibrary.simpleMessage(
      "Вибери рядок: вузол відкривається в дереві, значення — в інспекторі.",
    ),
    "chkAfterDownload": MessageLookupByLibrary.simpleMessage(
      "брокер перевіряє після завантаження",
    ),
    "chkArchive": MessageLookupByLibrary.simpleMessage("Архів"),
    "chkAsNewLink": MessageLookupByLibrary.simpleMessage(
      "брокер перевіряє як новий лінк",
    ),
    "chkBackupParts": MessageLookupByLibrary.simpleMessage(
      "Архів, маніфест, лінк",
    ),
    "chkBinaries": MessageLookupByLibrary.simpleMessage("Виконувані файли"),
    "chkComponent": MessageLookupByLibrary.simpleMessage("Компонент"),
    "chkComponentMissing": m105,
    "chkDownload": MessageLookupByLibrary.simpleMessage("Завантаження"),
    "chkEntries": m106,
    "chkEntryMissing": m107,
    "chkFetched": m108,
    "chkFetchedIt": MessageLookupByLibrary.simpleMessage(
      "його завантажує брокер",
    ),
    "chkKib": m109,
    "chkKibAndFiles": m110,
    "chkKind": MessageLookupByLibrary.simpleMessage("Вид"),
    "chkLink": MessageLookupByLibrary.simpleMessage("Лінк"),
    "chkLinkFrom": m111,
    "chkLinkParts": MessageLookupByLibrary.simpleMessage(
      "Визначення, права, файли пакета",
    ),
    "chkManifest": MessageLookupByLibrary.simpleMessage("Маніфест"),
    "chkMissing": m112,
    "chkMissingFields": m113,
    "chkNameVersion": MessageLookupByLibrary.simpleMessage("Назва і версія"),
    "chkNameVersionBad": m114,
    "chkNeedsEntries": MessageLookupByLibrary.simpleMessage(
      "пакет-процес потребує файлу для кожного хоста",
    ),
    "chkNoEntryFor": m115,
    "chkNoManifest": m116,
    "chkNoSecrets": MessageLookupByLibrary.simpleMessage("у файлі їх немає"),
    "chkNone": MessageLookupByLibrary.simpleMessage("(немає)"),
    "chkNotJson": m117,
    "chkNotJsonAt": m118,
    "chkNotObject": m119,
    "chkNotReadHere": m120,
    "chkNotWasm": MessageLookupByLibrary.simpleMessage("це не WebAssembly"),
    "chkNotWasmFile": m121,
    "chkNotZip": MessageLookupByLibrary.simpleMessage("це не zip"),
    "chkOtherKind": m122,
    "chkPackage": MessageLookupByLibrary.simpleMessage("Пакет"),
    "chkPackageInFile": m123,
    "chkPackageNotInFile": m124,
    "chkPathNotRelative": m125,
    "chkPaths": MessageLookupByLibrary.simpleMessage("Шляхи"),
    "chkPathsOk": MessageLookupByLibrary.simpleMessage(
      "відносні, без посилань",
    ),
    "chkProtocol": MessageLookupByLibrary.simpleMessage("Протокол"),
    "chkProtocolOk": m126,
    "chkProtocolOther": m127,
    "chkRemoteParts": MessageLookupByLibrary.simpleMessage(
      "Архів, маніфест, виконувані файли",
    ),
    "chkRightsAsked": MessageLookupByLibrary.simpleMessage("Запитані права"),
    "chkSealedForSite": m128,
    "chkSealedPassphrase": MessageLookupByLibrary.simpleMessage(
      "запечатано паролем",
    ),
    "chkSecrets": MessageLookupByLibrary.simpleMessage("Секрети"),
    "chkSections": MessageLookupByLibrary.simpleMessage("Секції"),
    "chkSize": MessageLookupByLibrary.simpleMessage("Розмір"),
    "chkSizeAndFiles": MessageLookupByLibrary.simpleMessage("Розмір і файли"),
    "chkSymbolicLink": m129,
    "chkThisHost": MessageLookupByLibrary.simpleMessage("Цей хост"),
    "chkTooDeep": m130,
    "chkTooDeepProfile": m131,
    "chkTooLarge": m132,
    "chkTooLargeZipped": m133,
    "chkTooManyFiles": m134,
    "chkUnknownField": m135,
    "chkUnknownFields": m136,
    "chkUnknownName": m137,
    "chkWasm": MessageLookupByLibrary.simpleMessage("WebAssembly"),
    "chkWorld": MessageLookupByLibrary.simpleMessage("World"),
    "chkWorldByBroker": MessageLookupByLibrary.simpleMessage(
      "брокер читає його з компонента",
    ),
    "chkWrongForm": m138,
    "chkWrongFormProfile": m139,
    "choicesConfirm": MessageLookupByLibrary.simpleMessage("Написати план"),
    "choicesFromCard": m140,
    "choicesNoAnswer": MessageLookupByLibrary.simpleMessage("без відповіді"),
    "choicesNote": MessageLookupByLibrary.simpleMessage(
      "Або дайте відповідь своїми словами нижче.",
    ),
    "choicesOwnWords": m141,
    "choicesPickOne": MessageLookupByLibrary.simpleMessage(
      "Оберіть варіант або дайте відповідь своїми словами нижче.",
    ),
    "choicesTitle": MessageLookupByLibrary.simpleMessage("Асистент питає"),
    "chooseBackupFile": MessageLookupByLibrary.simpleMessage(
      "Виберіть файл .wyrm-link",
    ),
    "chooseWasm": MessageLookupByLibrary.simpleMessage(
      "Оберіть компонент .wasm",
    ),
    "chooseZip": MessageLookupByLibrary.simpleMessage("Оберіть пакет .zip"),
    "clearConns": MessageLookupByLibrary.simpleMessage(
      "Прибрати від’єднані лінки",
    ),
    "clearConnsNote": MessageLookupByLibrary.simpleMessage(
      "Видаляє зовнішні лінки, які не під’єднані; їхні id вилучаються.",
    ),
    "clearSelection": MessageLookupByLibrary.simpleMessage("Очистити"),
    "closeDrawer": MessageLookupByLibrary.simpleMessage("Закрити (Cmd+J)"),
    "closeLabel": MessageLookupByLibrary.simpleMessage("Закрити"),
    "colAccountSource": MessageLookupByLibrary.simpleMessage("Джерело"),
    "colCertificate": MessageLookupByLibrary.simpleMessage("Сертифікат"),
    "colDeployedBy": MessageLookupByLibrary.simpleMessage("Хто розгорнув"),
    "colDevices": MessageLookupByLibrary.simpleMessage("Пристрої"),
    "colFlow": MessageLookupByLibrary.simpleMessage("Потік"),
    "colKey": MessageLookupByLibrary.simpleMessage("Ключ"),
    "colKind": MessageLookupByLibrary.simpleMessage("Вид"),
    "colLevel": MessageLookupByLibrary.simpleMessage("Рівень"),
    "colLink": MessageLookupByLibrary.simpleMessage("Лінк"),
    "colLinkDevice": MessageLookupByLibrary.simpleMessage("Лінк · пристрій"),
    "colMode": MessageLookupByLibrary.simpleMessage("Режим"),
    "colName": MessageLookupByLibrary.simpleMessage("Назва"),
    "colOp": MessageLookupByLibrary.simpleMessage("Що"),
    "colPoint": MessageLookupByLibrary.simpleMessage("Точка"),
    "colPoll": MessageLookupByLibrary.simpleMessage("Опитування"),
    "colProgress": MessageLookupByLibrary.simpleMessage("Хід"),
    "colQuality": MessageLookupByLibrary.simpleMessage("Якість"),
    "colReadRows": MessageLookupByLibrary.simpleMessage("Значень на тренді"),
    "colReadsWrites": MessageLookupByLibrary.simpleMessage("Читає → пише"),
    "colRegister": MessageLookupByLibrary.simpleMessage("Регістр"),
    "colResult": MessageLookupByLibrary.simpleMessage("Результат"),
    "colRole": MessageLookupByLibrary.simpleMessage("Роль"),
    "colRoles": MessageLookupByLibrary.simpleMessage("Ролі"),
    "colRows": MessageLookupByLibrary.simpleMessage("Рядків показано"),
    "colRunsAs": MessageLookupByLibrary.simpleMessage("Працює як"),
    "colSource": MessageLookupByLibrary.simpleMessage("Звідки"),
    "colState": MessageLookupByLibrary.simpleMessage("Стан"),
    "colTime": MessageLookupByLibrary.simpleMessage("Час"),
    "colType": MessageLookupByLibrary.simpleMessage("Тип"),
    "colUnit": MessageLookupByLibrary.simpleMessage("Одиниця"),
    "colUser": MessageLookupByLibrary.simpleMessage("Користувач"),
    "colValue": MessageLookupByLibrary.simpleMessage("Значення"),
    "colVersionSource": MessageLookupByLibrary.simpleMessage(
      "Версія · джерело",
    ),
    "colWatch": MessageLookupByLibrary.simpleMessage("Спостереження"),
    "colWho": MessageLookupByLibrary.simpleMessage("Хто"),
    "colWhyHere": MessageLookupByLibrary.simpleMessage("Чому тут"),
    "colWrite": MessageLookupByLibrary.simpleMessage("Запис"),
    "collecting": MessageLookupByLibrary.simpleMessage("Збираю значення…"),
    "columnsAdd": MessageLookupByLibrary.simpleMessage("Додати колонку"),
    "columnsDown": MessageLookupByLibrary.simpleMessage("Вниз"),
    "columnsEmpty": MessageLookupByLibrary.simpleMessage("Колонок не вибрано"),
    "columnsName": MessageLookupByLibrary.simpleMessage("Назва колонки"),
    "columnsUp": MessageLookupByLibrary.simpleMessage("Вгору"),
    "commandNote": MessageLookupByLibrary.simpleMessage(
      "Його натискає семпл на дроті. Під\'єднайте до нього подію (таймер, зміну, точку); Studio не може натиснути його у флоу, що працює.",
    ),
    "composerReplaces": MessageLookupByLibrary.simpleMessage(
      "Надсилання просить новий план: цей план буде замінено, і його вже не можна буде схвалити.",
    ),
    "condAdd": MessageLookupByLibrary.simpleMessage("Додати умову"),
    "condAddGroup": MessageLookupByLibrary.simpleMessage("Додати групу"),
    "condAdvanced": MessageLookupByLibrary.simpleMessage("Розширено"),
    "condBack": MessageLookupByLibrary.simpleMessage("Назад до умов"),
    "condColumn": MessageLookupByLibrary.simpleMessage("Колонка"),
    "condCount": m142,
    "condEmpty": MessageLookupByLibrary.simpleMessage(
      "Умов немає: проходить кожен рядок",
    ),
    "condExprLostBody": MessageLookupByLibrary.simpleMessage(
      "Вираз буде вилучено. Рядки знову вибиратимуть умови.",
    ),
    "condExprLostOk": MessageLookupByLibrary.simpleMessage("Вилучити вираз"),
    "condExprLostTitle": MessageLookupByLibrary.simpleMessage(
      "Повернутися до умов?",
    ),
    "condExprNote": MessageLookupByLibrary.simpleMessage(
      "Рядки вибирає вираз. Умови не використовуються.",
    ),
    "condGroup": MessageLookupByLibrary.simpleMessage("Група"),
    "condHigh": MessageLookupByLibrary.simpleMessage("До"),
    "condInMax": m143,
    "condItemAdd": MessageLookupByLibrary.simpleMessage("Новий елемент, Enter"),
    "condItemRemove": MessageLookupByLibrary.simpleMessage("Вилучити елемент"),
    "condLow": MessageLookupByLibrary.simpleMessage("Від"),
    "condMatchAll": MessageLookupByLibrary.simpleMessage("Збіг: усі"),
    "condMatchAny": MessageLookupByLibrary.simpleMessage("Збіг: будь-яка"),
    "condMax": m144,
    "condMode": MessageLookupByLibrary.simpleMessage("Рядки, що пройшли"),
    "condModeKeep": MessageLookupByLibrary.simpleMessage("Залишити"),
    "condModeRemove": MessageLookupByLibrary.simpleMessage("Вилучити"),
    "condOpAfter": MessageLookupByLibrary.simpleMessage("пізніше за"),
    "condOpBefore": MessageLookupByLibrary.simpleMessage("раніше за"),
    "condOpBetween": MessageLookupByLibrary.simpleMessage("між"),
    "condOpContains": MessageLookupByLibrary.simpleMessage("містить"),
    "condOpEndsWith": MessageLookupByLibrary.simpleMessage("закінчується на"),
    "condOpEquals": MessageLookupByLibrary.simpleMessage("дорівнює"),
    "condOpHasValue": MessageLookupByLibrary.simpleMessage("має значення"),
    "condOpIsEmpty": MessageLookupByLibrary.simpleMessage("порожнє"),
    "condOpIsFalse": MessageLookupByLibrary.simpleMessage("хиба"),
    "condOpIsTrue": MessageLookupByLibrary.simpleMessage("істина"),
    "condOpMatches": MessageLookupByLibrary.simpleMessage("відповідає шаблону"),
    "condOpOneOf": MessageLookupByLibrary.simpleMessage("один із"),
    "condOpStartsWith": MessageLookupByLibrary.simpleMessage("починається з"),
    "condOpUnsuited": m145,
    "condOperator": MessageLookupByLibrary.simpleMessage("Оператор"),
    "condPairBad": MessageLookupByLibrary.simpleMessage(
      "«Між» бере два числа. Брокер відхиляє це значення.",
    ),
    "condPort": m146,
    "condRemove": MessageLookupByLibrary.simpleMessage("Вилучити умову"),
    "condRemoveGroup": MessageLookupByLibrary.simpleMessage("Вилучити групу"),
    "condValue": MessageLookupByLibrary.simpleMessage("Значення"),
    "configAllowed": MessageLookupByLibrary.simpleMessage(
      "config дозволено для цього верхнього",
    ),
    "configureStaged": MessageLookupByLibrary.simpleMessage(
      "Налаштування · підготовлено",
    ),
    "configureStagedNote": MessageLookupByLibrary.simpleMessage(
      "Готуються разом з іншими змінами; застосовуються в перегляді.",
    ),
    "connect": MessageLookupByLibrary.simpleMessage("Під’єднати"),
    "connectNote": m147,
    "connectUpstream": MessageLookupByLibrary.simpleMessage(
      "Під’єднати до верхнього",
    ),
    "connected": MessageLookupByLibrary.simpleMessage("під’єднано"),
    "continueLabel": MessageLookupByLibrary.simpleMessage("Далі"),
    "controlPlane": MessageLookupByLibrary.simpleMessage("Площина керування"),
    "copiedValue": MessageLookupByLibrary.simpleMessage("Скопійовано"),
    "copyKey": MessageLookupByLibrary.simpleMessage("Копіювати ключ"),
    "copyKeys": MessageLookupByLibrary.simpleMessage("Копіювати ключі"),
    "copyText": MessageLookupByLibrary.simpleMessage("Копіювати"),
    "copyValue": MessageLookupByLibrary.simpleMessage("Копіювати"),
    "couldNotConnectToInternet": MessageLookupByLibrary.simpleMessage(
      "Не вдалося підключитися до інтернету.",
    ),
    "customPackage": MessageLookupByLibrary.simpleMessage("Власний пакет"),
    "customPackageNote": MessageLookupByLibrary.simpleMessage(
      "Архів пакета, який ви приносите: zip, URL, Git-репозиторій або один .wasm. Перевіряється перед встановленням.",
    ),
    "darkTheme": MessageLookupByLibrary.simpleMessage("Темна тема"),
    "dataDir": m148,
    "dataflow": MessageLookupByLibrary.simpleMessage("Потік даних"),
    "deauthorizeBrokerNote": MessageLookupByLibrary.simpleMessage(
      "Його права тут забрано зараз, наступне з’єднання чекатиме в карантині. Його сайти лишаються під ним.",
    ),
    "deauthorizeTitle": m149,
    "decideInLinks": MessageLookupByLibrary.simpleMessage("Вирішити в Лінках"),
    "decideInLinksNote": MessageLookupByLibrary.simpleMessage(
      "Лінк у карантині схвалюють або відхиляють у Лінках › Карантин.",
    ),
    "decideInSites": MessageLookupByLibrary.simpleMessage("вирішіть у Сайтах"),
    "deploy": MessageLookupByLibrary.simpleMessage("Розгорнути"),
    "deployAskMessage": m150,
    "deployAskTitle": MessageLookupByLibrary.simpleMessage(
      "Розгорнути цей потік?",
    ),
    "deployInside": MessageLookupByLibrary.simpleMessage(
      "Щоб розгорнути, повернися до флоу",
    ),
    "deployedByWho": m151,
    "deploying": MessageLookupByLibrary.simpleMessage("Розгортання…"),
    "designGallery": MessageLookupByLibrary.simpleMessage("Галерея дизайну"),
    "designGalleryNote": MessageLookupByLibrary.simpleMessage(
      "Усі частини дизайн-системи (лише для розробки).",
    ),
    "deviceForgetText": MessageLookupByLibrary.simpleMessage(
      "Запис зникає зі шлюзу.",
    ),
    "deviceForgetTitle": m152,
    "deviceLine": m153,
    "deviceRemoveText": m154,
    "deviceRemoveTitle": m155,
    "devicesNone": MessageLookupByLibrary.simpleMessage("Пристроїв немає."),
    "disableUser": MessageLookupByLibrary.simpleMessage("Вимкнути"),
    "disableUserNote": MessageLookupByLibrary.simpleMessage(
      "Вимкнений користувач не може увійти; ролі лишаються.",
    ),
    "discard": MessageLookupByLibrary.simpleMessage("Скасувати все"),
    "discardAll": MessageLookupByLibrary.simpleMessage("Скасувати все"),
    "discoverFound": m156,
    "discoverLooking": m157,
    "discoverNoneTitle": m158,
    "discoverNothing": MessageLookupByLibrary.simpleMessage(
      "Нічого не знайдено",
    ),
    "discoverPanel": MessageLookupByLibrary.simpleMessage(
      "Gateway у цій мережі",
    ),
    "discoverProbed": m159,
    "discoverProbing": m160,
    "doneLeftOutNote": m161,
    "doneNote": MessageLookupByLibrary.simpleMessage(
      "Задачу виконано. План і журнал лишаються в її записі.",
    ),
    "doneOnTheDevice": m162,
    "doneOnTheDeviceUpgrade": MessageLookupByLibrary.simpleMessage(
      "Хто керує пристроєм, той і оновлює його; він перепідключиться з тим самим сертифікатом.",
    ),
    "downstream": MessageLookupByLibrary.simpleMessage("нижче"),
    "downstreamBroker": MessageLookupByLibrary.simpleMessage("Брокер нижче"),
    "downstreamBrokerQuic": MessageLookupByLibrary.simpleMessage(
      "брокер нижче · через quic",
    ),
    "draftAccept": MessageLookupByLibrary.simpleMessage("Прийняти"),
    "draftAccepted": MessageLookupByLibrary.simpleMessage("Прийнято"),
    "draftActsNew": MessageLookupByLibrary.simpleMessage("Виконуватиме дії"),
    "draftAuthorSays": MessageLookupByLibrary.simpleMessage("Що каже автор"),
    "draftBlocksAdded": MessageLookupByLibrary.simpleMessage(
      "Додано власні блоки",
    ),
    "draftBlocksChanged": MessageLookupByLibrary.simpleMessage(
      "Змінено власні блоки",
    ),
    "draftBlocksRemoved": MessageLookupByLibrary.simpleMessage(
      "Прибрано власні блоки",
    ),
    "draftByPlacedFlow": m163,
    "draftChangedArtifact": MessageLookupByLibrary.simpleMessage(
      "Змінена HTML-сторінка",
    ),
    "draftChangedFlow": MessageLookupByLibrary.simpleMessage(
      "Змінений потік даних",
    ),
    "draftChangedPage": MessageLookupByLibrary.simpleMessage(
      "Змінена сторінка",
    ),
    "draftChangedProject": MessageLookupByLibrary.simpleMessage(
      "Налаштування проєкту",
    ),
    "draftCommandsNew": MessageLookupByLibrary.simpleMessage(
      "Записуватиме значення й виконуватиме будь-які дії тут",
    ),
    "draftCopied": MessageLookupByLibrary.simpleMessage("Скопійовано."),
    "draftDecline": MessageLookupByLibrary.simpleMessage("Відхилити"),
    "draftDeclineHint": MessageLookupByLibrary.simpleMessage(
      "Наприклад: залиш старі кольори",
    ),
    "draftDeclineWhy": MessageLookupByLibrary.simpleMessage(
      "Що має бути інакше? Автор це прочитає.",
    ),
    "draftDeclined": MessageLookupByLibrary.simpleMessage("Відхилено"),
    "draftDifference": MessageLookupByLibrary.simpleMessage("Що зміниться"),
    "draftFaults": m164,
    "draftFieldDescription": MessageLookupByLibrary.simpleMessage("Опис"),
    "draftFieldEmpty": MessageLookupByLibrary.simpleMessage("порожньо"),
    "draftFieldHome": MessageLookupByLibrary.simpleMessage("Перша сторінка"),
    "draftFieldMenu": MessageLookupByLibrary.simpleMessage("Меню"),
    "draftFieldStyle": MessageLookupByLibrary.simpleMessage("Стиль"),
    "draftFieldTags": MessageLookupByLibrary.simpleMessage("Мітки"),
    "draftFieldTitle": MessageLookupByLibrary.simpleMessage("Назва"),
    "draftFieldsChanged": MessageLookupByLibrary.simpleMessage(
      "Змінюються інші поля",
    ),
    "draftFlowBusy": MessageLookupByLibrary.simpleMessage(
      "Редактор потоків має нерозгорнуті зміни. Спершу розгорни або відкинь їх.",
    ),
    "draftFlowNote": MessageLookupByLibrary.simpleMessage(
      "«Прийняти» відкриває потік у редакторі. Він запрацює лише після розгортання.",
    ),
    "draftFromChat": MessageLookupByLibrary.simpleMessage("Від асистента"),
    "draftFromClient": m165,
    "draftHtmlInside": MessageLookupByLibrary.simpleMessage(
      "HTML-сторінки на цій сторінці не запускаються в попередньому перегляді.",
    ),
    "draftHtmlNote": m166,
    "draftInBlock": m167,
    "draftLoadsNew": MessageLookupByLibrary.simpleMessage(
      "Завантажуватиме з цих адрес",
    ),
    "draftMaxperm": m168,
    "draftMaxpermWas": m169,
    "draftNewArtifact": MessageLookupByLibrary.simpleMessage(
      "Нова HTML-сторінка",
    ),
    "draftNewFlow": MessageLookupByLibrary.simpleMessage("Новий потік даних"),
    "draftNewPage": MessageLookupByLibrary.simpleMessage("Нова сторінка"),
    "draftNewProject": MessageLookupByLibrary.simpleMessage("Новий проєкт"),
    "draftNoPageNow": MessageLookupByLibrary.simpleMessage(
      "Зараз тут нічого немає.",
    ),
    "draftNoPicture": MessageLookupByLibrary.simpleMessage(
      "Змінені блоки перелічено в «Що зміниться». «Прийняти» відкриває потік у редакторі.",
    ),
    "draftNoWrites": MessageLookupByLibrary.simpleMessage(
      "Попередній перегляд не записує значень.",
    ),
    "draftNotPublished": MessageLookupByLibrary.simpleMessage(
      "Прийняття нічого не публікує.",
    ),
    "draftNote": MessageLookupByLibrary.simpleMessage(
      "План і далі чекає на ваше схвалення: нікому нічого не надіслано. Скопіюйте текст і надішліть його самі.",
    ),
    "draftNow": MessageLookupByLibrary.simpleMessage("Зараз"),
    "draftOfFlow": m170,
    "draftOfProject": m171,
    "draftOff": MessageLookupByLibrary.simpleMessage(
      "вимкнено, доки людина не дозволить це в редакторі",
    ),
    "draftOnPage": m172,
    "draftOtherSite": MessageLookupByLibrary.simpleMessage(
      "Цей потік перевірено на іншому сайті. Відкрий той сайт, щоб прийняти його.",
    ),
    "draftPartsAdded": m173,
    "draftPartsChanged": m174,
    "draftPartsRemoved": m175,
    "draftPreview": MessageLookupByLibrary.simpleMessage(
      "Попередній перегляд сторінки",
    ),
    "draftProposed": MessageLookupByLibrary.simpleMessage("Пропоновано"),
    "draftQueriesNew": MessageLookupByLibrary.simpleMessage("Ставитиме запити"),
    "draftReach": MessageLookupByLibrary.simpleMessage("Новий доступ"),
    "draftReachNone": MessageLookupByLibrary.simpleMessage(
      "Нового доступу немає.",
    ),
    "draftReachNote": MessageLookupByLibrary.simpleMessage(
      "«Прийняти» дозволяє це й нічого більше.",
    ),
    "draftReading": MessageLookupByLibrary.simpleMessage(
      "Читаю, що саме зміниться…",
    ),
    "draftReadsNew": MessageLookupByLibrary.simpleMessage("Читатиме"),
    "draftReplace": MessageLookupByLibrary.simpleMessage("Усе одно замінити"),
    "draftRest": MessageLookupByLibrary.simpleMessage(
      "Змінюються також інші частини.",
    ),
    "draftSaid": m176,
    "draftSame": MessageLookupByLibrary.simpleMessage(
      "Тут нічого не змінюється.",
    ),
    "draftSaved": MessageLookupByLibrary.simpleMessage("Чернетку збережено"),
    "draftStale": MessageLookupByLibrary.simpleMessage(
      "Це змінили після того, як зроблено чернетку.",
    ),
    "draftTileNote": MessageLookupByLibrary.simpleMessage(
      "чернетка для копіювання · нічого не надсилає",
    ),
    "draftTitle": MessageLookupByLibrary.simpleMessage(
      "Повідомлення для копіювання",
    ),
    "draftUndo": MessageLookupByLibrary.simpleMessage("Скасувати"),
    "draftUndoChanged": MessageLookupByLibrary.simpleMessage(
      "Скасувати тут не можна: змінене чернеткою змінили знову.",
    ),
    "draftUndoOpen": MessageLookupByLibrary.simpleMessage(
      "Новий проєкт відкрито в редакторі. Закрий його там, щоб скасувати.",
    ),
    "draftValid": MessageLookupByLibrary.simpleMessage(
      "Чернетка · правильна, не розгорнута",
    ),
    "draftWires": MessageLookupByLibrary.simpleMessage(
      "Зв\'язки між блоками змінюються.",
    ),
    "draftWritesNew": MessageLookupByLibrary.simpleMessage("Записуватиме"),
    "draftsNone": MessageLookupByLibrary.simpleMessage(
      "Жодна чернетка не чекає.",
    ),
    "draftsOpen": m177,
    "draftsPickNote": MessageLookupByLibrary.simpleMessage(
      "Вибери чернетку, щоб побачити, що вона змінює. До прийняття нічого не змінюється.",
    ),
    "draftsWaiting": m178,
    "drawerHint": MessageLookupByLibrary.simpleMessage(
      "Спитайте про те, що бачите… (Cmd+Enter)",
    ),
    "drawerSuggests": MessageLookupByLibrary.simpleMessage("Асистент пропонує"),
    "drawerTitle": MessageLookupByLibrary.simpleMessage("Асистент"),
    "dropRead": MessageLookupByLibrary.simpleMessage("Читати"),
    "dropWrite": MessageLookupByLibrary.simpleMessage("Писати"),
    "eachAdd": MessageLookupByLibrary.simpleMessage("Додати"),
    "eachAddHint": MessageLookupByLibrary.simpleMessage(
      "Додайте елементи, по одному в рядку",
    ),
    "eachCopies": m179,
    "eachCopyNext": MessageLookupByLibrary.simpleMessage(
      "Показати наступну копію",
    ),
    "eachCopyPrevious": MessageLookupByLibrary.simpleMessage(
      "Показати попередню копію",
    ),
    "eachCopyShown": m180,
    "eachCopyTip": MessageLookupByLibrary.simpleMessage(
      "Блок показує цю копію: значення її виходів. Зв\'язок, який ви проводите від виходу, читає цю копію.",
    ),
    "eachCountTip": m181,
    "eachDangling": m182,
    "eachDropWires": MessageLookupByLibrary.simpleMessage("Вилучити їх"),
    "eachEmpty": MessageLookupByLibrary.simpleMessage(
      "Елементів ще немає: жодної копії не створено",
    ),
    "eachInRepeat": MessageLookupByLibrary.simpleMessage(
      "Цей блок виконує repeat. Екземпляр тут не може мати списку.",
    ),
    "eachInput": MessageLookupByLibrary.simpleMessage("Елемент іде на вхід"),
    "eachInputInValues": m183,
    "eachInputMissing": m184,
    "eachInputNone": MessageLookupByLibrary.simpleMessage("Жодного"),
    "eachInputNote": MessageLookupByLibrary.simpleMessage(
      "Цей вхід блоку отримує елемент як свою константу в кожній копії.",
    ),
    "eachInputReadOnly": m185,
    "eachItemEmpty": MessageLookupByLibrary.simpleMessage(
      "Елемент не може бути порожнім",
    ),
    "eachItemIllegal": MessageLookupByLibrary.simpleMessage(
      "Лише літери, цифри, _ - та . : елемент — це один сегмент ключа",
    ),
    "eachItemLong": m186,
    "eachItemNote": m187,
    "eachItemReserved": MessageLookupByLibrary.simpleMessage(
      "Елемент не може починатися з ~",
    ),
    "eachItemTwice": MessageLookupByLibrary.simpleMessage(
      "Цей елемент є у списку двічі",
    ),
    "eachMoveDown": MessageLookupByLibrary.simpleMessage(
      "Перемістити вниз: зв\'язки переходять разом з ним",
    ),
    "eachMoveUp": MessageLookupByLibrary.simpleMessage(
      "Перемістити вгору: зв\'язки переходять разом з ним",
    ),
    "eachNested": MessageLookupByLibrary.simpleMessage(
      "Цей блок використано всередині копії іншого списку. Екземпляр тут не може мати власного списку.",
    ),
    "eachNoCopies": MessageLookupByLibrary.simpleMessage("Немає елементів"),
    "eachOffNote": MessageLookupByLibrary.simpleMessage(
      "Створює цей блок один раз на кожен елемент списку: одна копія на кожен сайт, пристрій чи лінію.",
    ),
    "eachOnNote": MessageLookupByLibrary.simpleMessage(
      "Одна копія на елемент. Номер копії — це місце її елемента у списку, від 0. Коли ви переміщуєте елемент, його зв\'язки переходять разом з ним.",
    ),
    "eachRemove": MessageLookupByLibrary.simpleMessage(
      "Вилучити цей елемент і зв\'язки його копії",
    ),
    "eachTitle": MessageLookupByLibrary.simpleMessage("Для кожного"),
    "eachTooMany": m188,
    "eachWireDangling": m189,
    "editDataflow": MessageLookupByLibrary.simpleMessage("Редагувати потік"),
    "editDataflowNote": MessageLookupByLibrary.simpleMessage(
      "Відкрити в редакторі; нічого не змінюється до розгортання.",
    ),
    "editGroup": MessageLookupByLibrary.simpleMessage("Змінити групу"),
    "editGroupNote": MessageLookupByLibrary.simpleMessage(
      "Як і як часто записуються точки.",
    ),
    "editParamsNote": MessageLookupByLibrary.simpleMessage(
      "«Підготувати» застосовується з іншими змінами; лінк перезапуститься з новою ревізією.",
    ),
    "editParamsOf": m190,
    "enableUser": MessageLookupByLibrary.simpleMessage("Увімкнути"),
    "errAdviceBroker": m191,
    "errAdviceBrokerSaid": MessageLookupByLibrary.simpleMessage(
      "Виклик дійшов до брокера, і він відмовив. Перевірте те, що він назвав вище.",
    ),
    "errAdviceBusy": MessageLookupByLibrary.simpleMessage(
      "Зачекайте трохи та спробуйте ще раз.",
    ),
    "errAdviceBusyAuto": MessageLookupByLibrary.simpleMessage(
      "Studio спробує ще раз сама, коли брокер буде готовий.",
    ),
    "errAdviceGone": MessageLookupByLibrary.simpleMessage(
      "Хтось вилучив або перейменував це після завантаження екрана. Оновіть, щоб побачити поточний стан.",
    ),
    "errAdviceInput": MessageLookupByLibrary.simpleMessage(
      "Поверніться до форми, виправте значення та надішліть знову.",
    ),
    "errAdviceInputField": m192,
    "errAdviceReach": MessageLookupByLibrary.simpleMessage(
      "Спробуйте ще раз; якщо помилка повторюється, перевірте стан лінка в Links.",
    ),
    "errAdviceReachLogin": MessageLookupByLibrary.simpleMessage(
      "Увійдіть знову: Studio не має сесії з gateway.",
    ),
    "errAdviceReport": MessageLookupByLibrary.simpleMessage(
      "Скопіюйте звіт і надішліть нам: він не містить значень і паролів.",
    ),
    "errAdviceRights": MessageLookupByLibrary.simpleMessage(
      "Попросіть адміністратора надати право або зробити це.",
    ),
    "errAdviceRightsRole": m193,
    "errAdviceStudio": MessageLookupByLibrary.simpleMessage(
      "Спробуйте ще раз; якщо повторюється, перезапустіть Studio.",
    ),
    "errAdviceUnsupported": MessageLookupByLibrary.simpleMessage(
      "Цей брокер або лінк не має такого виклику; можливо, він старіший, ніж очікує Studio.",
    ),
    "errAgentParamsUnread": MessageLookupByLibrary.simpleMessage(
      "Параметри лінка агента не вдалося прочитати, тому нічого не підготовлено.",
    ),
    "errAssistantNoTask": MessageLookupByLibrary.simpleMessage(
      "Асистент не почав жодного завдання. Перевірте, чи задано його ключ API.",
    ),
    "errBackToForm": MessageLookupByLibrary.simpleMessage("Назад до форми"),
    "errBackupDigestMismatch": MessageLookupByLibrary.simpleMessage(
      "Отриманий файл — не ця копія: його SHA-256 не той, що показує брокер. Нічого не збережено. Обидва значення є в журналі.",
    ),
    "errBackupNoDigest": MessageLookupByLibrary.simpleMessage(
      "Брокер не показує SHA-256 цієї копії, тому перевірити отримане неможливо. Нічого не збережено.",
    ),
    "errCallOn": m194,
    "errCheckNotRun": MessageLookupByLibrary.simpleMessage(
      "Файл не вдалося перевірити, тому встановлення не продовжується. Візьми інший файл.",
    ),
    "errChipStudio": m195,
    "errCopied": MessageLookupByLibrary.simpleMessage("Скопійовано"),
    "errCopyDetails": MessageLookupByLibrary.simpleMessage(
      "Копіювати подробиці",
    ),
    "errCopyLine": m196,
    "errCopyReport": MessageLookupByLibrary.simpleMessage("Копіювати звіт"),
    "errDeedChangeViewer": MessageLookupByLibrary.simpleMessage(
      "Змінити запис цього сервера перегляду",
    ),
    "errDeedEnableDevice": MessageLookupByLibrary.simpleMessage(
      "увімкнути розблокування цим пристроєм",
    ),
    "errDeedImportPage": MessageLookupByLibrary.simpleMessage(
      "Взяти HTML-файл",
    ),
    "errDeedLogIn": MessageLookupByLibrary.simpleMessage("увійти"),
    "errDeedOpenInBrowser": MessageLookupByLibrary.simpleMessage(
      "Відкрити екран у браузері",
    ),
    "errDeedProbeRange": MessageLookupByLibrary.simpleMessage(
      "перевірити діапазон адрес",
    ),
    "errDeedReadDevices": MessageLookupByLibrary.simpleMessage(
      "прочитати пристрої",
    ),
    "errDeedReadMe": MessageLookupByLibrary.simpleMessage(
      "прочитати ваш обліковий запис",
    ),
    "errDeedRegisterViewer": MessageLookupByLibrary.simpleMessage(
      "Зареєструвати цю Studio як сервер перегляду",
    ),
    "errDeedSignOut": MessageLookupByLibrary.simpleMessage("вийти всюди"),
    "errDetails": MessageLookupByLibrary.simpleMessage("Подробиці"),
    "errDetailsCopied": MessageLookupByLibrary.simpleMessage(
      "Подробиці в буфері обміну.",
    ),
    "errDoDeploy": m197,
    "errDoInstall": m198,
    "errDoList": m199,
    "errDoLogIn": m200,
    "errDoOpen": m201,
    "errDoRead": m202,
    "errDoRemove": m203,
    "errDoRun": m204,
    "errDoSave": m205,
    "errDoStart": m206,
    "errDoStep": m207,
    "errDoStop": m208,
    "errDoWrite": m209,
    "errDoingDeploy": m210,
    "errDoingInstall": m211,
    "errDoingList": m212,
    "errDoingLogIn": m213,
    "errDoingOpen": m214,
    "errDoingRead": m215,
    "errDoingRemove": m216,
    "errDoingRun": m217,
    "errDoingSave": m218,
    "errDoingStart": m219,
    "errDoingStop": m220,
    "errDoingWrite": m221,
    "errEmptyPart": MessageLookupByLibrary.simpleMessage(
      "Брокер надіслав порожню частину до кінця файлу.",
    ),
    "errFaultMessage": MessageLookupByLibrary.simpleMessage(
      "Тут стався збій у Studio. Це помилка Studio, а не брокера; більше нічого не надіслано.",
    ),
    "errFileEndedEarly": m222,
    "errFileNotRead": MessageLookupByLibrary.simpleMessage(
      "Цей файл не у формі, яку читає Studio, тому нічого не надіслано. Поле з помилкою вказано в журналі.",
    ),
    "errFileNotReadBecause": m223,
    "errFlowDefInvalid": m224,
    "errGatewaySilent": MessageLookupByLibrary.simpleMessage(
      "Gateway не відповів, що він підтримує. Нічого не надіслано. Повторіть спробу.",
    ),
    "errKindBroker": MessageLookupByLibrary.simpleMessage("брокер"),
    "errKindBusy": MessageLookupByLibrary.simpleMessage("зайнято"),
    "errKindGone": MessageLookupByLibrary.simpleMessage("немає"),
    "errKindInput": MessageLookupByLibrary.simpleMessage("ввід"),
    "errKindReach": MessageLookupByLibrary.simpleMessage("зв’язок"),
    "errKindRights": MessageLookupByLibrary.simpleMessage("права"),
    "errKindStudio": MessageLookupByLibrary.simpleMessage("studio"),
    "errLibraryBlockInvalid": m225,
    "errNoAssistant": MessageLookupByLibrary.simpleMessage(
      "На цьому сайті немає лінка асистента.",
    ),
    "errNoDeviceKey": m226,
    "errNoEditAction": MessageLookupByLibrary.simpleMessage(
      "Цей вузол не має дії edit.",
    ),
    "errNotConnected": MessageLookupByLibrary.simpleMessage(
      "Studio не підключена до шлюзу.",
    ),
    "errNotSettable": MessageLookupByLibrary.simpleMessage(
      "Його meta не називає рівня, на якому значення можна записати, тому нічого не підготовлено.",
    ),
    "errNounDeploy": MessageLookupByLibrary.simpleMessage("розгортання"),
    "errNounInstall": MessageLookupByLibrary.simpleMessage("встановлення"),
    "errNounList": MessageLookupByLibrary.simpleMessage("список"),
    "errNounLogIn": MessageLookupByLibrary.simpleMessage("вхід"),
    "errNounOpen": MessageLookupByLibrary.simpleMessage("відкриття"),
    "errNounRead": MessageLookupByLibrary.simpleMessage("читання"),
    "errNounRemove": MessageLookupByLibrary.simpleMessage("вилучення"),
    "errNounRun": m227,
    "errNounSave": MessageLookupByLibrary.simpleMessage("збереження"),
    "errNounStart": MessageLookupByLibrary.simpleMessage("запуск"),
    "errNounStop": MessageLookupByLibrary.simpleMessage("зупинка"),
    "errNounWrite": MessageLookupByLibrary.simpleMessage("запис"),
    "errOpenLog": MessageLookupByLibrary.simpleMessage("Відкрити журнал"),
    "errPackageHasNoLink": m228,
    "errPageEmpty": MessageLookupByLibrary.simpleMessage("Файл порожній."),
    "errPageForbidden": MessageLookupByLibrary.simpleMessage(
      "Файл називає RTCPeerConnection, містить фрейм чи елемент link або оголошує тіньове дерево (shadowrootmode). Таку сторінку не показуємо.",
    ),
    "errPageNoText": MessageLookupByLibrary.simpleMessage(
      "Файл не є текстом UTF-8.",
    ),
    "errPageTooLarge": MessageLookupByLibrary.simpleMessage(
      "HTML-сторінка екрана може мати щонайбільше 1 МіБ.",
    ),
    "errPortOutOfRange": MessageLookupByLibrary.simpleMessage(
      "Порт — від 1 до 65535.",
    ),
    "errProjectFull": MessageLookupByLibrary.simpleMessage(
      "З цим файлом проєкт був би більший за 8 МіБ.",
    ),
    "errRefresh": MessageLookupByLibrary.simpleMessage("Оновити"),
    "errReportCopied": MessageLookupByLibrary.simpleMessage(
      "Звіт у буфері обміну.",
    ),
    "errReportNote": MessageLookupByLibrary.simpleMessage(
      "трасування стека є лише у скопійованому звіті",
    ),
    "errRowAs": MessageLookupByLibrary.simpleMessage("Від імені"),
    "errRowCall": MessageLookupByLibrary.simpleMessage("Виклик"),
    "errRowError": MessageLookupByLibrary.simpleMessage("Помилка"),
    "errRowGateway": MessageLookupByLibrary.simpleMessage("Gateway"),
    "errRowIn": MessageLookupByLibrary.simpleMessage("Де"),
    "errRowMessage": MessageLookupByLibrary.simpleMessage("Повідомлення"),
    "errRowReport": MessageLookupByLibrary.simpleMessage("Звіт"),
    "errRowScreen": MessageLookupByLibrary.simpleMessage("Екран"),
    "errRowSite": MessageLookupByLibrary.simpleMessage("Сайт"),
    "errRowStatus": MessageLookupByLibrary.simpleMessage("Статус"),
    "errRowStudio": MessageLookupByLibrary.simpleMessage("Studio"),
    "errRowTime": MessageLookupByLibrary.simpleMessage("Час"),
    "errRunDenied": MessageLookupByLibrary.simpleMessage(
      "Тобі не можна запустити його: це потребує write на флоу і прав на те, на що діють блок і блоки після нього.",
    ),
    "errRunNoTrigger": MessageLookupByLibrary.simpleMessage(
      "Цей брокер не має дії trigger (потрібен ADR 0040).",
    ),
    "errRunNotByHand": MessageLookupByLibrary.simpleMessage(
      "Цей блок не можна запустити вручну.",
    ),
    "errRunNotRunning": MessageLookupByLibrary.simpleMessage("Флоу не працює."),
    "errSaidBroker": MessageLookupByLibrary.simpleMessage("Брокер відповів"),
    "errSaidNoAnswer": MessageLookupByLibrary.simpleMessage("Studio чекала"),
    "errSaidStudio": MessageLookupByLibrary.simpleMessage("Що сталося"),
    "errSeeAccess": MessageLookupByLibrary.simpleMessage("Мої права"),
    "errSignCancelled": MessageLookupByLibrary.simpleMessage(
      "Запит скасовано.",
    ),
    "errSignFailed": MessageLookupByLibrary.simpleMessage(
      "Система не змогла використати ключ пристрою. Причина є в журналі Studio.",
    ),
    "errSignKeyGone": MessageLookupByLibrary.simpleMessage(
      "Ключ більше не відкривається.",
    ),
    "errSignLockedOut": MessageLookupByLibrary.simpleMessage(
      "Система заблокувала ключ після забагатьох спроб.",
    ),
    "errSignUnavailable": MessageLookupByLibrary.simpleMessage(
      "Біометрія на цьому комп’ютері недоступна.",
    ),
    "errSilentReach": m229,
    "errSilentStatus": m230,
    "errStatusLine": m231,
    "errStepBlocked": MessageLookupByLibrary.simpleMessage(
      "Цей крок ще не може початися, тому нічого не надіслано. Діалог показує, чого бракує.",
    ),
    "errTaskRecordInvalid": m232,
    "errThingAssistant": MessageLookupByLibrary.simpleMessage("асистента"),
    "errThingBroker": MessageLookupByLibrary.simpleMessage("брокер"),
    "errThingDevice": m233,
    "errThingProfile": MessageLookupByLibrary.simpleMessage("профіль"),
    "errThingThis": MessageLookupByLibrary.simpleMessage("це"),
    "errTimeLocal": m234,
    "errTitleBroker": m235,
    "errTitleBrokerNoSite": m236,
    "errTitleBusy": m237,
    "errTitleGone": m238,
    "errTitleHistory": m239,
    "errTitleInput": MessageLookupByLibrary.simpleMessage(
      "Брокер відхилив ці параметри",
    ),
    "errTitleInputValue": MessageLookupByLibrary.simpleMessage(
      "Брокер відхилив це значення",
    ),
    "errTitleNotConnected": MessageLookupByLibrary.simpleMessage(
      "Studio не з’єднана з gateway",
    ),
    "errTitlePlain": MessageLookupByLibrary.simpleMessage(
      "Studio не вдалося це завершити",
    ),
    "errTitleReach": m240,
    "errTitleReachNoSite": MessageLookupByLibrary.simpleMessage(
      "Брокер не відповідає",
    ),
    "errTitleRead": m241,
    "errTitleRights": m242,
    "errTitleStream": m243,
    "errTitleStudio": m244,
    "errTitleUnsupported": m245,
    "errTryAgain": MessageLookupByLibrary.simpleMessage("Спробувати ще раз"),
    "errTryAgainIn": m246,
    "errUnreadableAnswer": MessageLookupByLibrary.simpleMessage(
      "Брокер відповів у формі, яку ця Studio не читає, тому тут нічого не змінено. Поле вказано в журналі.",
    ),
    "errUnreadableField": m247,
    "errUnreadableRows": MessageLookupByLibrary.simpleMessage(
      "Брокер відповів про ці записи у формі, яку ця Studio не читає, тому їх не показано. Решту показано. Поля вказано в журналі.",
    ),
    "errUserRole": m248,
    "errViewKeyTooWide": m249,
    "errViewReadsNothing": MessageLookupByLibrary.simpleMessage(
      "Цей екран нічого не читає з сайту, тому окрему сесію для нього створити неможливо. Скопіюйте посилання та увійдіть на сторінці.",
    ),
    "errViewSessionOnly": MessageLookupByLibrary.simpleMessage(
      "Ця сторінка має сесію лише для цього екрана. Щоб виконати дію, скопіюйте посилання у Studio та увійдіть на сторінці.",
    ),
    "errViewTooManyKeys": m250,
    "errViewerNameRefused": m251,
    "errViewerTooMany": MessageLookupByLibrary.simpleMessage(
      "Gateway вже має 32 сервери перегляду. Видаліть той, що не використовується.",
    ),
    "errWhatYouCanDo": MessageLookupByLibrary.simpleMessage("Що можна зробити"),
    "errWriteNote": MessageLookupByLibrary.simpleMessage(
      "Запис, що не дочекався відповіді, міг бути застосований. Перевірте значення, перш ніж надсилати знову.",
    ),
    "eventNone": MessageLookupByLibrary.simpleMessage("ще не було"),
    "eventSends": MessageLookupByLibrary.simpleMessage(
      "Вихід подій. Він надсилає одну подію щоразу, коли це стається.",
    ),
    "everySeconds": m252,
    "factAbout": MessageLookupByLibrary.simpleMessage("Про"),
    "factAccess": MessageLookupByLibrary.simpleMessage("Доступ"),
    "factAgent": MessageLookupByLibrary.simpleMessage("Агент"),
    "factAllowConfig": MessageLookupByLibrary.simpleMessage("Config від нього"),
    "factAllowFlowConfig": MessageLookupByLibrary.simpleMessage(
      "Config від його потоків",
    ),
    "factAskedBy": MessageLookupByLibrary.simpleMessage("Запитав"),
    "factBacklog": MessageLookupByLibrary.simpleMessage("Чекає надсилання"),
    "factBelow": MessageLookupByLibrary.simpleMessage("Нижче"),
    "factBlocks": MessageLookupByLibrary.simpleMessage("Блоки"),
    "factBranch": MessageLookupByLibrary.simpleMessage("Гілка"),
    "factBuild": MessageLookupByLibrary.simpleMessage("Збірка"),
    "factCanDo": MessageLookupByLibrary.simpleMessage("Може"),
    "factCategory": MessageLookupByLibrary.simpleMessage("Категорія"),
    "factCertificate": MessageLookupByLibrary.simpleMessage("Сертифікат"),
    "factDeployedBy": MessageLookupByLibrary.simpleMessage("Розгорнув"),
    "factDevice": MessageLookupByLibrary.simpleMessage("Пристрій"),
    "factError": MessageLookupByLibrary.simpleMessage("Помилка"),
    "factEvents": MessageLookupByLibrary.simpleMessage("Події"),
    "factFlush": MessageLookupByLibrary.simpleMessage("Скидання"),
    "factFrom": MessageLookupByLibrary.simpleMessage("Звідки"),
    "factGrants": MessageLookupByLibrary.simpleMessage("Дозволи"),
    "factHistory": MessageLookupByLibrary.simpleMessage("Історія"),
    "factInterval": MessageLookupByLibrary.simpleMessage("Інтервал"),
    "factKey": MessageLookupByLibrary.simpleMessage("Ключ"),
    "factKind": MessageLookupByLibrary.simpleMessage("Тип"),
    "factLastSent": MessageLookupByLibrary.simpleMessage("Останнє надсилання"),
    "factLink": MessageLookupByLibrary.simpleMessage("Зв’язок"),
    "factLive": MessageLookupByLibrary.simpleMessage("Живі значення"),
    "factLogLevel": MessageLookupByLibrary.simpleMessage("Рівень журналу"),
    "factMayWrite": MessageLookupByLibrary.simpleMessage("Може писати"),
    "factOldest": MessageLookupByLibrary.simpleMessage("Найстаріший день"),
    "factProblem": MessageLookupByLibrary.simpleMessage("Проблема"),
    "factReads": MessageLookupByLibrary.simpleMessage("Читає"),
    "factRecord": MessageLookupByLibrary.simpleMessage("Запис"),
    "factRelays": MessageLookupByLibrary.simpleMessage("Ретранслює"),
    "factRestorePoints": MessageLookupByLibrary.simpleMessage(
      "Точки відновлення",
    ),
    "factRowsWritten": MessageLookupByLibrary.simpleMessage("Записано рядків"),
    "factRunning": MessageLookupByLibrary.simpleMessage("Працює"),
    "factRunsAs": MessageLookupByLibrary.simpleMessage("Працює як"),
    "factSeen": MessageLookupByLibrary.simpleMessage("Побачено"),
    "factSentTo": MessageLookupByLibrary.simpleMessage("Куди надсилається"),
    "factSince": MessageLookupByLibrary.simpleMessage("Від"),
    "factStarted": MessageLookupByLibrary.simpleMessage("Запущено"),
    "factStatus": MessageLookupByLibrary.simpleMessage("Стан"),
    "factSubject": MessageLookupByLibrary.simpleMessage("Суб’єкт"),
    "factTask": MessageLookupByLibrary.simpleMessage("Задача"),
    "factTaskState": MessageLookupByLibrary.simpleMessage("Стан"),
    "factThrough": MessageLookupByLibrary.simpleMessage("Через"),
    "factToday": MessageLookupByLibrary.simpleMessage("Сьогодні"),
    "factTree": MessageLookupByLibrary.simpleMessage("Дерево"),
    "factUpstreams": MessageLookupByLibrary.simpleMessage("Верхні"),
    "factValues": MessageLookupByLibrary.simpleMessage("Значення"),
    "factVersion": MessageLookupByLibrary.simpleMessage("Версія"),
    "factVersionOf": m253,
    "factWrites": MessageLookupByLibrary.simpleMessage("Пише"),
    "failed": MessageLookupByLibrary.simpleMessage("не пройшов"),
    "failedNote": MessageLookupByLibrary.simpleMessage(
      "Задача зупинилась. Те, що вже зроблено, лишається.",
    ),
    "fatalBody": MessageLookupByLibrary.simpleMessage(
      "Налаштування, збережені на цьому комп’ютері, не читаються, тому Studio не знає, які gateway ви використовуєте. Ваші брокери не зачеплено: ніщо на них не залежить від Studio.",
    ),
    "fatalFile": MessageLookupByLibrary.simpleMessage("Файл"),
    "fatalFresh": MessageLookupByLibrary.simpleMessage(
      "Почати з чистими налаштуваннями",
    ),
    "fatalMoveFailed": m254,
    "fatalNote": m255,
    "fatalQuit": MessageLookupByLibrary.simpleMessage("Вийти зі Studio"),
    "fatalTitle": MessageLookupByLibrary.simpleMessage(
      "Studio не вдалося запустити",
    ),
    "faultBody": MessageLookupByLibrary.simpleMessage(
      "Решта Studio працює; значення та дії в інших місцях не зачеплено.",
    ),
    "faultDrawAgain": MessageLookupByLibrary.simpleMessage("Намалювати ще раз"),
    "faultProblem": m256,
    "faultThisPart": MessageLookupByLibrary.simpleMessage("цю частину"),
    "faultTitle": m257,
    "faultTitleThis": MessageLookupByLibrary.simpleMessage(
      "Цю частину не вдалося намалювати",
    ),
    "faultUncaught": MessageLookupByLibrary.simpleMessage(
      "У Studio стався збій у фоні",
    ),
    "fieldAddress": MessageLookupByLibrary.simpleMessage("Адреса"),
    "fieldArea": MessageLookupByLibrary.simpleMessage("Область"),
    "fieldBit": MessageLookupByLibrary.simpleMessage("Біт"),
    "fieldDataType": MessageLookupByLibrary.simpleMessage("Тип даних"),
    "fieldNumbered": m258,
    "fieldOffset": MessageLookupByLibrary.simpleMessage("Зсув"),
    "fieldPrecision": MessageLookupByLibrary.simpleMessage("Точність"),
    "fieldReadOnlyInput": MessageLookupByLibrary.simpleMessage(
      "Задається лише всередині блоку: ззовні цей вхід не прив’язати",
    ),
    "fieldRegisters": MessageLookupByLibrary.simpleMessage("Регістри"),
    "fieldScale": MessageLookupByLibrary.simpleMessage("Масштаб"),
    "fieldUnit": MessageLookupByLibrary.simpleMessage("Одиниця"),
    "fieldWordAbsoluteChange": MessageLookupByLibrary.simpleMessage(
      "Абсолютна зміна",
    ),
    "fieldWordAlive": MessageLookupByLibrary.simpleMessage("На зв’язку"),
    "fieldWordAllowBadQuality": MessageLookupByLibrary.simpleMessage(
      "Дозволити погану якість",
    ),
    "fieldWordAutoRun": MessageLookupByLibrary.simpleMessage("Автозапуск"),
    "fieldWordAverage": MessageLookupByLibrary.simpleMessage("Середнє"),
    "fieldWordCaseOf": MessageLookupByLibrary.simpleMessage("Випадок"),
    "fieldWordCount": MessageLookupByLibrary.simpleMessage("Кількість"),
    "fieldWordDelayMs": MessageLookupByLibrary.simpleMessage("Затримка (мс)"),
    "fieldWordDelimiter": MessageLookupByLibrary.simpleMessage("Роздільник"),
    "fieldWordEvery": MessageLookupByLibrary.simpleMessage("Кожні"),
    "fieldWordExpression": MessageLookupByLibrary.simpleMessage("Вираз"),
    "fieldWordFactor": MessageLookupByLibrary.simpleMessage("Множник"),
    "fieldWordFunction": MessageLookupByLibrary.simpleMessage("Функція"),
    "fieldWordInput": MessageLookupByLibrary.simpleMessage("Вхід"),
    "fieldWordInputOutOfRange": MessageLookupByLibrary.simpleMessage(
      "Вхід поза діапазоном",
    ),
    "fieldWordIntervalS": MessageLookupByLibrary.simpleMessage("Інтервал (с)"),
    "fieldWordMaxSamples": MessageLookupByLibrary.simpleMessage(
      "Макс. зразків",
    ),
    "fieldWordMemoryMb": MessageLookupByLibrary.simpleMessage("Пам’ять (МБ)"),
    "fieldWordMessage": MessageLookupByLibrary.simpleMessage("Повідомлення"),
    "fieldWordMeta": MessageLookupByLibrary.simpleMessage("Метадані"),
    "fieldWordNode": MessageLookupByLibrary.simpleMessage("Вузол"),
    "fieldWordOffset": MessageLookupByLibrary.simpleMessage("Зсув"),
    "fieldWordOperation": MessageLookupByLibrary.simpleMessage("Операція"),
    "fieldWordOrder": MessageLookupByLibrary.simpleMessage("Порядок слів"),
    "fieldWordOutput": MessageLookupByLibrary.simpleMessage("Вихід"),
    "fieldWordPercentChange": MessageLookupByLibrary.simpleMessage(
      "Зміна у відсотках",
    ),
    "fieldWordPeriodMs": MessageLookupByLibrary.simpleMessage("Період (мс)"),
    "fieldWordPoint": MessageLookupByLibrary.simpleMessage("Точка"),
    "fieldWordQuietTimeMs": MessageLookupByLibrary.simpleMessage(
      "Час тиші (мс)",
    ),
    "fieldWordResetMode": MessageLookupByLibrary.simpleMessage(
      "Режим скидання",
    ),
    "fieldWordResult": MessageLookupByLibrary.simpleMessage("Результат"),
    "fieldWordRunOn": MessageLookupByLibrary.simpleMessage("Запускати за"),
    "fieldWordRunOnStart": MessageLookupByLibrary.simpleMessage(
      "Запуск на старті",
    ),
    "fieldWordRunWhen": MessageLookupByLibrary.simpleMessage("Запускати коли"),
    "fieldWordScope": MessageLookupByLibrary.simpleMessage("Межі"),
    "fieldWordThen": MessageLookupByLibrary.simpleMessage("Тоді"),
    "fieldWordTrigger": MessageLookupByLibrary.simpleMessage("Тригер"),
    "fieldWordValue": MessageLookupByLibrary.simpleMessage("Значення"),
    "fieldWordValueName": MessageLookupByLibrary.simpleMessage(
      "Назва значення",
    ),
    "fieldWordWriteOn": MessageLookupByLibrary.simpleMessage("Писати за"),
    "fieldWritable": MessageLookupByLibrary.simpleMessage("Запис дозволено"),
    "fieldWritableByMaster": MessageLookupByLibrary.simpleMessage(
      "Запис від майстра",
    ),
    "filter": MessageLookupByLibrary.simpleMessage("Фільтр"),
    "filterPoints": MessageLookupByLibrary.simpleMessage("Фільтр точок"),
    "findBlock": MessageLookupByLibrary.simpleMessage("Знайти блок"),
    "findInTree": MessageLookupByLibrary.simpleMessage("Знайти точку або дію"),
    "findOnNetwork": MessageLookupByLibrary.simpleMessage(
      "Знайти в цій мережі",
    ),
    "firesAtDeploy": MessageLookupByLibrary.simpleMessage(
      "спрацює при розгортанні",
    ),
    "firesAtDeployNote": MessageLookupByLibrary.simpleMessage(
      "Параметр надсилає значення під час запуску потоку, тож цей зв’язок пише при кожному розгортанні.",
    ),
    "firesAtStartNote": MessageLookupByLibrary.simpleMessage(
      "Це поле надсилає своє значення під час запуску потоку, тож цей зв’язок пише при кожному розгортанні.",
    ),
    "firstSeen": m259,
    "fixFirst": MessageLookupByLibrary.simpleMessage(
      "Чернетка не проходить перевірку.",
    ),
    "fixReplaces": MessageLookupByLibrary.simpleMessage("замінює цей план"),
    "fixReplacesModeUnknown": MessageLookupByLibrary.simpleMessage(
      "замінює цей план; невідомо, хто схвалює, тому кроки запису нового плану можуть виконатися без людини",
    ),
    "fixReplacesNoPerson": m260,
    "flowBack": MessageLookupByLibrary.simpleMessage("Назад"),
    "flowCopy": m261,
    "flowCopyLabelled": m262,
    "flowDeployed": m263,
    "flowError": m264,
    "flowName": MessageLookupByLibrary.simpleMessage("Ідентифікатор потоку"),
    "flowPipeline": MessageLookupByLibrary.simpleMessage("Конвеєр"),
    "flowPipelineHint": MessageLookupByLibrary.simpleMessage(
      "Клацніть крок, щоб вибрати його блок на полотні · попередні запуски є в журналі брокера",
    ),
    "flowPipelineNone": MessageLookupByLibrary.simpleMessage(
      "У цьому потоці немає кроків",
    ),
    "flowPipelineOpen": MessageLookupByLibrary.simpleMessage("Конвеєр"),
    "flowProblemUnknown": MessageLookupByLibrary.simpleMessage("помилка"),
    "flowPropertiesNote": MessageLookupByLibrary.simpleMessage(
      "Кожне поле має значення, вхід і вихід. Введіть значення або перетягніть на нього будь-який вихід, щоб зв’язати.",
    ),
    "flowPropertiesNote2": MessageLookupByLibrary.simpleMessage(
      "Зв’язане поле показує значення, яке надходить; його зв’язок і джерело світяться, коли на нього навести. Значок зв’язку веде до джерела або розв’язує.",
    ),
    "flowRow": m265,
    "flowRowLabelled": m266,
    "flowRunIdle": MessageLookupByLibrary.simpleMessage("Ще не запускався"),
    "flowRunNumber": m267,
    "flowStateUnread": MessageLookupByLibrary.simpleMessage(
      "стан не прочитано",
    ),
    "flowStepCancelled": MessageLookupByLibrary.simpleMessage("Скасовано"),
    "flowStepCount": m268,
    "flowStepDone": MessageLookupByLibrary.simpleMessage("Готово"),
    "flowStepFailed": MessageLookupByLibrary.simpleMessage("Помилка"),
    "flowStepFailedCount": m269,
    "flowStepPending": MessageLookupByLibrary.simpleMessage("Очікує"),
    "flowStepRunning": MessageLookupByLibrary.simpleMessage("Виконується"),
    "flowStepsCount": m270,
    "flowStopped": m271,
    "flowVersion": m272,
    "flowsFooter": MessageLookupByLibrary.simpleMessage(
      "Розгортання потребує config на dataflows; gateway додає ваші докази для кожної цілі. Глядачі можуть лише дивитися.",
    ),
    "flowsOn": m273,
    "flowsSubtitle": MessageLookupByLibrary.simpleMessage(
      "Кожен потік працює в брокері. Ви редагуєте чернетку; нічого не змінюється до розгортання.",
    ),
    "fmBlocks": m274,
    "fmBound": MessageLookupByLibrary.simpleMessage("зв’язане"),
    "fmCanvas": MessageLookupByLibrary.simpleMessage("Полотно"),
    "fmCreateCustom": MessageLookupByLibrary.simpleMessage(
      "Створити власний блок…",
    ),
    "fmEditCustom": MessageLookupByLibrary.simpleMessage(
      "Редагувати власний блок",
    ),
    "fmFields": MessageLookupByLibrary.simpleMessage("Поля"),
    "fmFieldsTitle": MessageLookupByLibrary.simpleMessage("Поля на блоці"),
    "fmNeedsBroker": MessageLookupByLibrary.simpleMessage(
      "Цей брокер не має власних блоків (його рушій флоу старший за ADR 0040)",
    ),
    "fmNeedsEngine": MessageLookupByLibrary.simpleMessage(
      "Потрібні власні блоки в рушії",
    ),
    "fmNotCustom": MessageLookupByLibrary.simpleMessage("Це не власний блок"),
    "fmNothingSelected": MessageLookupByLibrary.simpleMessage(
      "Спершу виділіть блок",
    ),
    "fmNothingToRedo": MessageLookupByLibrary.simpleMessage(
      "Нема чого повторювати",
    ),
    "fmNothingToUndo": MessageLookupByLibrary.simpleMessage(
      "Нема чого скасовувати",
    ),
    "fmTidy": MessageLookupByLibrary.simpleMessage("Упорядкувати"),
    "fmUnpin": MessageLookupByLibrary.simpleMessage("Відкріпити від блока"),
    "fmUnpinField": m275,
    "followNeeds": MessageLookupByLibrary.simpleMessage(
      "продовжити це завдання може лише той, хто його поставив, або користувач з config на лінку агента",
    ),
    "followUpAsk": m276,
    "followUpLeftOut": MessageLookupByLibrary.simpleMessage(
      "Попросити пропущені кроки",
    ),
    "followUpTileNote": MessageLookupByLibrary.simpleMessage(
      "нове прохання, що продовжує це завдання",
    ),
    "formLinear": MessageLookupByLibrary.simpleMessage("k × in + b"),
    "formRange": MessageLookupByLibrary.simpleMessage("Діапазон"),
    "foundBad": MessageLookupByLibrary.simpleMessage("зараз погано"),
    "foundGood": MessageLookupByLibrary.simpleMessage("зараз добре"),
    "foundNoValue": MessageLookupByLibrary.simpleMessage(
      "значення не прочитано",
    ),
    "foundNote": MessageLookupByLibrary.simpleMessage(
      "Слова належать асистентові. Кожна позначка показує живе значення вузла зараз, прочитане з вашими правами.",
    ),
    "foundRefusedExpired": m277,
    "foundRefusedInvalid": m278,
    "foundRefusedLimit": m279,
    "foundRefusedOutside": m280,
    "foundRefusedUnknown": m281,
    "foundTitle": MessageLookupByLibrary.simpleMessage(
      "Що я знайшов · лише читання",
    ),
    "foundUncertain": MessageLookupByLibrary.simpleMessage("зараз непевно"),
    "fromBackup": MessageLookupByLibrary.simpleMessage("З резервної копії"),
    "fromBackupNote": MessageLookupByLibrary.simpleMessage(
      "Резервна копія лінка (.wyrm-link), створена дією «Резервна копія…» на лінку: налаштування, приватні дані й пакет. Повертається під своїм або новим ідентифікатором.",
    ),
    "fromTheOfficialList": MessageLookupByLibrary.simpleMessage(
      "З офіційного списку",
    ),
    "gateway": MessageLookupByLibrary.simpleMessage("Gateway"),
    "gatewayAnswered": m282,
    "gatewayHasCredentials": MessageLookupByLibrary.simpleMessage(
      "Введіть користувача й пароль у їхні поля, а не в адресу.",
    ),
    "gatewayNoAnswer": m283,
    "gatewayUrl": MessageLookupByLibrary.simpleMessage("URL gateway"),
    "gatewayUrlHint": MessageLookupByLibrary.simpleMessage(
      "http://host:8445 або кілька через кому",
    ),
    "gatewayUser": MessageLookupByLibrary.simpleMessage("Користувач gateway"),
    "gitRef": MessageLookupByLibrary.simpleMessage("Ref"),
    "gitRepository": MessageLookupByLibrary.simpleMessage(
      "Git-репозиторій (HTTPS)",
    ),
    "goTo": m284,
    "goToSource": MessageLookupByLibrary.simpleMessage("До джерела"),
    "goUp": MessageLookupByLibrary.simpleMessage("Вгору"),
    "grantFor": m285,
    "grantLevel": MessageLookupByLibrary.simpleMessage("Рівень"),
    "grantPath": MessageLookupByLibrary.simpleMessage("Ключ або шаблон"),
    "grantPathAbout": m286,
    "groupBackup": MessageLookupByLibrary.simpleMessage("Резервна копія"),
    "groupChange": MessageLookupByLibrary.simpleMessage("Змінити"),
    "groupDevices": MessageLookupByLibrary.simpleMessage("Пристрої"),
    "groupOnTheDevice": MessageLookupByLibrary.simpleMessage(
      "Робиться на пристрої, не тут",
    ),
    "groupRemove": MessageLookupByLibrary.simpleMessage("Видалити"),
    "groupRun": MessageLookupByLibrary.simpleMessage("Робота"),
    "groupVersion": MessageLookupByLibrary.simpleMessage("Версія"),
    "groupWork": MessageLookupByLibrary.simpleMessage("Робота з ним"),
    "groupYouControl": MessageLookupByLibrary.simpleMessage(
      "Що ви контролюєте тут",
    ),
    "grpArguments": MessageLookupByLibrary.simpleMessage("Аргументи"),
    "grpBehaviour": MessageLookupByLibrary.simpleMessage("Поведінка"),
    "grpEvents": MessageLookupByLibrary.simpleMessage("Події"),
    "grpState": MessageLookupByLibrary.simpleMessage("Стан"),
    "grpTarget": MessageLookupByLibrary.simpleMessage("Ціль"),
    "heroHeadline1": MessageLookupByLibrary.simpleMessage(
      "Кожен пристрій, лінк і сайт",
    ),
    "heroHeadline2": MessageLookupByLibrary.simpleMessage(
      "в одному живому дереві.",
    ),
    "heroLead": MessageLookupByLibrary.simpleMessage(
      "Переглядайте, що тримають ваші брокери, додавайте лінки, впускайте пристрої, з’єднуйте сайти та будуйте потоки. Нічого не зміниться, доки ви не застосуєте зміни.",
    ),
    "hideArgs": MessageLookupByLibrary.simpleMessage("Приховати аргументи"),
    "hidePassword": MessageLookupByLibrary.simpleMessage("Сховати пароль"),
    "hideSteps": MessageLookupByLibrary.simpleMessage("Сховати кроки"),
    "hintAwaiting": MessageLookupByLibrary.simpleMessage(
      "Попросіть змінити план, напр. «пропусти крок 4»…",
    ),
    "hintDone": MessageLookupByLibrary.simpleMessage("Що далі?"),
    "hintFailed": m287,
    "hintPlanning": MessageLookupByLibrary.simpleMessage(
      "Дайте відповідь або спитайте інше…",
    ),
    "hintRunning": MessageLookupByLibrary.simpleMessage(
      "Можна писати, поки він виконується…",
    ),
    "historianKeep": m288,
    "historianSeries": m289,
    "historianSize": m290,
    "historyFooter": MessageLookupByLibrary.simpleMessage(
      "Лінки синхронізації читають журнал змін історика, тож нічого не губиться, поки база недоступна.",
    ),
    "historyOf": m291,
    "historyRange1h": MessageLookupByLibrary.simpleMessage("1 год"),
    "historyRange24h": MessageLookupByLibrary.simpleMessage("24 год"),
    "historyRange30d": MessageLookupByLibrary.simpleMessage("30 д"),
    "historyRange7d": MessageLookupByLibrary.simpleMessage("7 д"),
    "historyUnavailable": MessageLookupByLibrary.simpleMessage(
      "історія недоступна",
    ),
    "historyUnavailableTip": m292,
    "holdUnknown": MessageLookupByLibrary.simpleMessage(
      "Тримати невідомі з’єднання тут",
    ),
    "holdUnknownNote": MessageLookupByLibrary.simpleMessage(
      "Вимкнено (і «Допускати всі» вимкнено): невідомі сертифікати ігноруються.",
    ),
    "hostsWithStandby": m293,
    "howItRunsThere": MessageLookupByLibrary.simpleMessage("Як він там працює"),
    "importPoints": MessageLookupByLibrary.simpleMessage(
      "Імпорт CSV або дерева DSA",
    ),
    "inboxTitle": MessageLookupByLibrary.simpleMessage("Чернетки"),
    "inputsCount": m294,
    "insAction": MessageLookupByLibrary.simpleMessage("Дія"),
    "insBroker": MessageLookupByLibrary.simpleMessage("Брокер"),
    "insConnection": MessageLookupByLibrary.simpleMessage("Зʼєднання"),
    "insDevice": MessageLookupByLibrary.simpleMessage("Пристрій"),
    "insFolder": MessageLookupByLibrary.simpleMessage("Тека"),
    "insLink": MessageLookupByLibrary.simpleMessage("Лінк"),
    "insNode": MessageLookupByLibrary.simpleMessage("Вузол"),
    "insPoint": MessageLookupByLibrary.simpleMessage("Точка"),
    "insStorage": MessageLookupByLibrary.simpleMessage("Сховище"),
    "install": MessageLookupByLibrary.simpleMessage("Встановити"),
    "installNoWords": MessageLookupByLibrary.simpleMessage(
      "Брокер не назвав причини.",
    ),
    "installRailNote": MessageLookupByLibrary.simpleMessage(
      "Встановлення потребує config на sys (роль admin). Нічого не встановлюється, доки ви не натиснете «Встановити».",
    ),
    "installReadsNothing": m295,
    "installedOn": m296,
    "instancesInFlow": m297,
    "invalidGatewayUrl": MessageLookupByLibrary.simpleMessage(
      "Це не URL gateway (http:// або https:// і хост)",
    ),
    "issue": MessageLookupByLibrary.simpleMessage("Видати"),
    "keyCopied": MessageLookupByLibrary.simpleMessage("Ключ скопійовано"),
    "keysCopied": m298,
    "kindAction": MessageLookupByLibrary.simpleMessage("Дія"),
    "kindBlockPorts": MessageLookupByLibrary.simpleMessage("Власний блок"),
    "kindBroker": MessageLookupByLibrary.simpleMessage("брокер"),
    "kindConnection": MessageLookupByLibrary.simpleMessage("зʼєднання"),
    "kindDataflow": MessageLookupByLibrary.simpleMessage("потік даних"),
    "kindDevice": MessageLookupByLibrary.simpleMessage("пристрій"),
    "kindFlow": MessageLookupByLibrary.simpleMessage("Потік"),
    "kindFolder": MessageLookupByLibrary.simpleMessage("тека"),
    "kindLink": MessageLookupByLibrary.simpleMessage("лінк"),
    "kindLogic": MessageLookupByLibrary.simpleMessage("Логічний блок"),
    "kindMyBlock": MessageLookupByLibrary.simpleMessage("Власний блок"),
    "kindNode": MessageLookupByLibrary.simpleMessage("вузол"),
    "kindSink": MessageLookupByLibrary.simpleMessage("Вихід"),
    "kindStorage": MessageLookupByLibrary.simpleMessage("сховище"),
    "kindTreeNode": MessageLookupByLibrary.simpleMessage("Вузол дерева"),
    "lag": m299,
    "languageName": MessageLookupByLibrary.simpleMessage("Українська"),
    "lastRead": m300,
    "legendCommands": MessageLookupByLibrary.simpleMessage("команди"),
    "legendConnected": MessageLookupByLibrary.simpleMessage("під’єднано"),
    "legendFree": MessageLookupByLibrary.simpleMessage("вільне поле"),
    "legendNote": MessageLookupByLibrary.simpleMessage(
      "Анімація — лише прикраса; вона зупиняється, коли система просить менше руху.",
    ),
    "legendOffline": MessageLookupByLibrary.simpleMessage("офлайн"),
    "legendOutput": MessageLookupByLibrary.simpleMessage("вивід"),
    "legendReadOnly": MessageLookupByLibrary.simpleMessage(
      "без лівого порту = точка лише для читання",
    ),
    "legendReads": MessageLookupByLibrary.simpleMessage("читає значення"),
    "legendValues": MessageLookupByLibrary.simpleMessage("потік значень"),
    "legendWaiting": MessageLookupByLibrary.simpleMessage("чекає в карантині"),
    "legendWrites": MessageLookupByLibrary.simpleMessage("пише в пристрій"),
    "letItIn": MessageLookupByLibrary.simpleMessage("Допустити"),
    "letOthersIn": MessageLookupByLibrary.simpleMessage("Допустити інших"),
    "letTheBrokerIn": MessageLookupByLibrary.simpleMessage("Допустити брокер"),
    "levelConfig": MessageLookupByLibrary.simpleMessage("налаштування"),
    "levelList": MessageLookupByLibrary.simpleMessage("перелік"),
    "levelNone": MessageLookupByLibrary.simpleMessage("немає"),
    "levelRead": MessageLookupByLibrary.simpleMessage("читання"),
    "levelWrite": MessageLookupByLibrary.simpleMessage("запис"),
    "lightTheme": MessageLookupByLibrary.simpleMessage("Світла тема"),
    "linkCategoryApps": MessageLookupByLibrary.simpleMessage("Застосунки"),
    "linkCategoryEquipment": MessageLookupByLibrary.simpleMessage("Обладнання"),
    "linkCategoryFileStores": MessageLookupByLibrary.simpleMessage(
      "Сховища файлів",
    ),
    "linkCategoryHistorySync": MessageLookupByLibrary.simpleMessage(
      "Синхронізація історії",
    ),
    "linkCategoryMessaging": MessageLookupByLibrary.simpleMessage(
      "Повідомлення",
    ),
    "linkCategoryPackages": MessageLookupByLibrary.simpleMessage("Пакети"),
    "linkCategoryPlatforms": MessageLookupByLibrary.simpleMessage("Платформи"),
    "linkCategoryTest": MessageLookupByLibrary.simpleMessage("Тест"),
    "linkGroupDevices": MessageLookupByLibrary.simpleMessage("Пристрої"),
    "linkGroupOutputs": MessageLookupByLibrary.simpleMessage("Виводи"),
    "linkGroupSiteServices": MessageLookupByLibrary.simpleMessage(
      "Служби сайту",
    ),
    "linkName": MessageLookupByLibrary.simpleMessage("Назва лінка"),
    "linkOverTls": MessageLookupByLibrary.simpleMessage("лінк · через tls"),
    "linkSummaryAgent": MessageLookupByLibrary.simpleMessage(
      "Планує зміни, які схвалює людина",
    ),
    "linkSummaryAlarm": MessageLookupByLibrary.simpleMessage(
      "Класи тривог, записи й підтвердження",
    ),
    "linkSummaryBacnet": MessageLookupByLibrary.simpleMessage(
      "Who-Is/I-Am, RPM, BBMD, маршрутизовані пристрої",
    ),
    "linkSummaryDlms": MessageLookupByLibrary.simpleMessage(
      "Лічильники електроенергії",
    ),
    "linkSummaryDql": MessageLookupByLibrary.simpleMessage(
      "Таблиці з дерева, як запити DSA",
    ),
    "linkSummaryDynamodb": MessageLookupByLibrary.simpleMessage(
      "Рядки історії з TTL",
    ),
    "linkSummaryGdrive": MessageLookupByLibrary.simpleMessage(
      "Тека або спільний диск",
    ),
    "linkSummaryHttp": MessageLookupByLibrary.simpleMessage(
      "JSON API, які опитуються за розкладом",
    ),
    "linkSummaryInfluxdb": MessageLookupByLibrary.simpleMessage(
      "Line protocol, теги site і key",
    ),
    "linkSummaryLocalfs": MessageLookupByLibrary.simpleMessage(
      "Каталог хоста, USB/SD або змонтований том",
    ),
    "linkSummaryMock": MessageLookupByLibrary.simpleMessage(
      "Згенеровані точки для тестів і вимірювань",
    ),
    "linkSummaryMockdev": MessageLookupByLibrary.simpleMessage(
      "Імітований пристрій на каркасі драйверів",
    ),
    "linkSummaryModbus": MessageLookupByLibrary.simpleMessage(
      "TCP, RTU через TCP, послідовний RTU · master і slave",
    ),
    "linkSummaryMongodb": MessageLookupByLibrary.simpleMessage(
      "Рядки історії як документи",
    ),
    "linkSummaryMqtt": MessageLookupByLibrary.simpleMessage("Теми як точки"),
    "linkSummaryMysql": MessageLookupByLibrary.simpleMessage(
      "Рядки історії одним upsert на пакет",
    ),
    "linkSummaryOpcua": MessageLookupByLibrary.simpleMessage(
      "Вузли серверів OPC UA як точки",
    ),
    "linkSummaryPostgres": MessageLookupByLibrary.simpleMessage(
      "Надсилає журнал історії до бази даних",
    ),
    "linkSummaryPrometheus": MessageLookupByLibrary.simpleMessage(
      "Збирає метрики експортерів у точки",
    ),
    "linkSummaryS3": MessageLookupByLibrary.simpleMessage(
      "Бакет як дерево тек і файлів",
    ),
    "linkSummaryS7": MessageLookupByLibrary.simpleMessage(
      "S7-300/400/1200/1500 через ISO-on-TCP",
    ),
    "linkSummaryScheduler": MessageLookupByLibrary.simpleMessage(
      "Тижневі розклади й особливі дні",
    ),
    "linkSummarySnmp": MessageLookupByLibrary.simpleMessage("Агенти v2c і v3"),
    "linkSummaryUplinkAws": MessageLookupByLibrary.simpleMessage(
      "Поточні значення до AWS IoT Core через HTTPS",
    ),
    "linkSummaryUplinkAzure": MessageLookupByLibrary.simpleMessage(
      "Поточні значення до Azure IoT Hub як пристрій",
    ),
    "linkSummaryUplinkHomeassistant": MessageLookupByLibrary.simpleMessage(
      "Поточні значення до Home Assistant; команди назад, якщо дозволено",
    ),
    "linkSummaryUplinkMqtt": MessageLookupByLibrary.simpleMessage(
      "Поточні значення до брокера MQTT як Unified Namespace",
    ),
    "linkSummaryUplinkSparkplug": MessageLookupByLibrary.simpleMessage(
      "Поточні значення до вузла Sparkplug B: birth, data, rebirth",
    ),
    "linkSummaryUplinkThingsboard": MessageLookupByLibrary.simpleMessage(
      "Поточні значення до ThingsBoard через його gateway API",
    ),
    "linkSummaryWebdav": MessageLookupByLibrary.simpleMessage(
      "Nextcloud, ownCloud та інші сервери WebDAV",
    ),
    "linkTitleAgent": MessageLookupByLibrary.simpleMessage("Агент-асистент"),
    "linkTitleAlarm": MessageLookupByLibrary.simpleMessage("Тривоги"),
    "linkTitleBacnet": MessageLookupByLibrary.simpleMessage("BACnet/IP"),
    "linkTitleDlms": MessageLookupByLibrary.simpleMessage("DLMS/COSEM"),
    "linkTitleDql": MessageLookupByLibrary.simpleMessage("Запити DQL"),
    "linkTitleDynamodb": MessageLookupByLibrary.simpleMessage("DynamoDB"),
    "linkTitleGdrive": MessageLookupByLibrary.simpleMessage("Google Drive"),
    "linkTitleHttp": MessageLookupByLibrary.simpleMessage("HTTP / REST"),
    "linkTitleInfluxdb": MessageLookupByLibrary.simpleMessage(
      "InfluxDB 2.x / 3.x",
    ),
    "linkTitleLocalfs": MessageLookupByLibrary.simpleMessage("Локальна тека"),
    "linkTitleMock": MessageLookupByLibrary.simpleMessage("Mock"),
    "linkTitleMockdev": MessageLookupByLibrary.simpleMessage(
      "Імітований пристрій",
    ),
    "linkTitleModbus": MessageLookupByLibrary.simpleMessage("Modbus"),
    "linkTitleMongodb": MessageLookupByLibrary.simpleMessage("MongoDB"),
    "linkTitleMqtt": MessageLookupByLibrary.simpleMessage("MQTT"),
    "linkTitleMysql": MessageLookupByLibrary.simpleMessage("MySQL / MariaDB"),
    "linkTitleOpcua": MessageLookupByLibrary.simpleMessage("Клієнт OPC UA"),
    "linkTitlePostgres": MessageLookupByLibrary.simpleMessage(
      "PostgreSQL / TimescaleDB",
    ),
    "linkTitlePrometheus": MessageLookupByLibrary.simpleMessage("Prometheus"),
    "linkTitleS3": MessageLookupByLibrary.simpleMessage("S3 і сумісні"),
    "linkTitleS7": MessageLookupByLibrary.simpleMessage("Siemens S7"),
    "linkTitleScheduler": MessageLookupByLibrary.simpleMessage("Планувальник"),
    "linkTitleSnmp": MessageLookupByLibrary.simpleMessage("SNMP"),
    "linkTitleUplinkAws": MessageLookupByLibrary.simpleMessage("AWS IoT Core"),
    "linkTitleUplinkAzure": MessageLookupByLibrary.simpleMessage(
      "Azure IoT Hub",
    ),
    "linkTitleUplinkHomeassistant": MessageLookupByLibrary.simpleMessage(
      "Home Assistant",
    ),
    "linkTitleUplinkMqtt": MessageLookupByLibrary.simpleMessage("MQTT (UNS)"),
    "linkTitleUplinkSparkplug": MessageLookupByLibrary.simpleMessage(
      "Sparkplug B",
    ),
    "linkTitleUplinkThingsboard": MessageLookupByLibrary.simpleMessage(
      "ThingsBoard",
    ),
    "linkTitleWebdav": MessageLookupByLibrary.simpleMessage("WebDAV"),
    "linkTwoWay": MessageLookupByLibrary.simpleMessage("в обидва боки"),
    "linksAlready": m301,
    "linksCount": m302,
    "linksLocalNote": m303,
    "linksOn": m304,
    "linksQuarantineNote": MessageLookupByLibrary.simpleMessage(
      "З’єднання із сертифікатом цього сайту, для яких немає лінка. Вони нічого не читають і не пишуть, доки ви їх не схвалите.",
    ),
    "linksRemoteNote": MessageLookupByLibrary.simpleMessage(
      "Вони працюють на своїх машинах і під’єднуються із сертифікатом цього сайту. Ви вирішуєте, що їм доступно і чи лишаються вони; сам пристрій оновлюють там, де він працює.",
    ),
    "linksSubtitle": MessageLookupByLibrary.simpleMessage(
      "Лінками на цьому брокері ви керуєте повністю. Лінки на інших пристроях ви лише допускаєте, обмежуєте або відключаєте.",
    ),
    "listAnd": m305,
    "listFailedTip": m306,
    "listOr": m307,
    "liveRefused": MessageLookupByLibrary.simpleMessage(
      "Ви не можете читати всі джерела й цілі цього потоку",
    ),
    "loading": MessageLookupByLibrary.simpleMessage("Завантаження…"),
    "lockKept": m308,
    "lockRefused": m309,
    "lockSsoStarting": m310,
    "lockSsoWaiting": m311,
    "lockText": m312,
    "lockTitle": MessageLookupByLibrary.simpleMessage("Studio заблоковано"),
    "lockUnlock": MessageLookupByLibrary.simpleMessage("Відімкнути"),
    "lockWrongPassword": MessageLookupByLibrary.simpleMessage(
      "Пароль неправильний.",
    ),
    "logEmpty": MessageLookupByLibrary.simpleMessage("Рядків немає."),
    "logIn": MessageLookupByLibrary.simpleMessage("Увійти"),
    "logInLead": MessageLookupByLibrary.simpleMessage(
      "до gateway брокера. Ваша роль там визначає, що ви можете змінювати.",
    ),
    "logInSubtitle": MessageLookupByLibrary.simpleMessage(
      "Увійдіть у gateway WYRM.",
    ),
    "logOf": m313,
    "logOut": MessageLookupByLibrary.simpleMessage("Вийти"),
    "logTypeAllData": MessageLookupByLibrary.simpleMessage("Усі дані"),
    "logTypeInterval": MessageLookupByLibrary.simpleMessage("Інтервал"),
    "logTypeNone": MessageLookupByLibrary.simpleMessage("Нічого"),
    "logTypeOther": m314,
    "logTypePointChange": MessageLookupByLibrary.simpleMessage("Зміна точки"),
    "lookAgain": MessageLookupByLibrary.simpleMessage("Шукати ще"),
    "mAclDenials": MessageLookupByLibrary.simpleMessage("Відмови ACL"),
    "mAuditRecords": MessageLookupByLibrary.simpleMessage("Записи аудиту"),
    "mFreeDisk": MessageLookupByLibrary.simpleMessage("Вільний диск"),
    "mInQuarantine": MessageLookupByLibrary.simpleMessage("У карантині"),
    "mLinksConnected": MessageLookupByLibrary.simpleMessage(
      "Лінків під’єднано",
    ),
    "mMemory": MessageLookupByLibrary.simpleMessage("Пам’ять"),
    "mSessions": MessageLookupByLibrary.simpleMessage("Сесії"),
    "mStandby": MessageLookupByLibrary.simpleMessage("Резерв"),
    "mUpDown": MessageLookupByLibrary.simpleMessage("Верхні / нижні"),
    "manifest": MessageLookupByLibrary.simpleMessage("Маніфест"),
    "mayDoEditNote": MessageLookupByLibrary.simpleMessage(
      "Це параметри лінка агента (потрібен config). Вибір додається до змін і виконується, коли ви застосуєте його в Review. Зміна адреси, куди надсилається ключ, видаляє ключ; потім введіть його знову.",
    ),
    "mayDoModes": MessageLookupByLibrary.simpleMessage("Хто схвалює"),
    "mayDoNote": MessageLookupByLibrary.simpleMessage(
      "Це параметри самого link агента. Зміни їх у Links › Edit params.",
    ),
    "mayReadProjects": MessageLookupByLibrary.simpleMessage(
      "Дозволити асистентові читати мої проєкти",
    ),
    "mayReadProjectsNote": MessageLookupByLibrary.simpleMessage(
      "Коли це ввімкнено, асистент може читати всі проєкти переглядів у цій Studio, а прочитані тексти йдуть до постачальника моделі.",
    ),
    "mbBackFirst": MessageLookupByLibrary.simpleMessage(
      "Спершу повернися до флоу",
    ),
    "mbDelete": MessageLookupByLibrary.simpleMessage("Видалити"),
    "mbEdit": MessageLookupByLibrary.simpleMessage("Редагувати власний блок"),
    "mbInUse": m315,
    "mbInsideItself": MessageLookupByLibrary.simpleMessage(
      "Блок не може містити сам себе",
    ),
    "mbLibraryBusy": MessageLookupByLibrary.simpleMessage(
      "Чекаємо на відповідь бібліотеки",
    ),
    "mbNotInLibrary": MessageLookupByLibrary.simpleMessage(
      "У бібліотеці немає блока з такою назвою",
    ),
    "mbRemoveLibrary": MessageLookupByLibrary.simpleMessage(
      "Видалити з бібліотеки",
    ),
    "mbRename": MessageLookupByLibrary.simpleMessage("Перейменувати"),
    "mbSameVersion": MessageLookupByLibrary.simpleMessage(
      "Флоу має версію з бібліотеки",
    ),
    "mbSave": MessageLookupByLibrary.simpleMessage("Зберегти в бібліотеку"),
    "mbUpdate": MessageLookupByLibrary.simpleMessage("Оновити з бібліотеки"),
    "mbUpdateTo": m316,
    "mbUsed": m317,
    "mbVersion": m318,
    "mcpAbout": MessageLookupByLibrary.simpleMessage(
      "Дає Claude на цьому комп’ютері читати твої проєкти переглядів, пропонувати зміни та змінювати деякі налаштування Studio. На обладнання воно не пише.",
    ),
    "mcpAddClient": MessageLookupByLibrary.simpleMessage("Додати клієнта"),
    "mcpAddress": MessageLookupByLibrary.simpleMessage("Адреса"),
    "mcpAnswered": MessageLookupByLibrary.simpleMessage("відповідь"),
    "mcpCalls": MessageLookupByLibrary.simpleMessage("Останні виклики"),
    "mcpClientName": MessageLookupByLibrary.simpleMessage("Назва"),
    "mcpClients": MessageLookupByLibrary.simpleMessage("Клієнти"),
    "mcpCommand": MessageLookupByLibrary.simpleMessage(
      "Команда для Claude Code",
    ),
    "mcpCommandNote": MessageLookupByLibrary.simpleMessage(
      "Виконай обидва рядки в терміналі, де запускаєш Claude Code. Другий чекає на токен: встав його й натисни Enter; на екрані нічого не з’явиться. Повторюй цей рядок у кожному новому терміналі.",
    ),
    "mcpDesktop": MessageLookupByLibrary.simpleMessage("Токен"),
    "mcpDesktopNote": m319,
    "mcpFault": MessageLookupByLibrary.simpleMessage(
      "На цьому комп’ютері не вдалося відкрити порт.",
    ),
    "mcpLastUsed": m320,
    "mcpMaySee": MessageLookupByLibrary.simpleMessage("Може бачити сторінки"),
    "mcpMaySeeNote": MessageLookupByLibrary.simpleMessage(
      "Знімок сторінки показує клієнту її живі значення.",
    ),
    "mcpMost": m321,
    "mcpNeverUsed": MessageLookupByLibrary.simpleMessage("Ще не використано"),
    "mcpNoCalls": MessageLookupByLibrary.simpleMessage(
      "Викликів від запуску Studio ще не було.",
    ),
    "mcpNoClients": MessageLookupByLibrary.simpleMessage("Ще немає клієнтів."),
    "mcpOn": MessageLookupByLibrary.simpleMessage(
      "Слухати на цьому комп’ютері",
    ),
    "mcpOnNote": MessageLookupByLibrary.simpleMessage(
      "Доступний лише програмам цього комп’ютера, кожній зі своїм токеном. Вписуй адресу так, як її показано: localhost замість неї не приймається.",
    ),
    "mcpPortTaken": m322,
    "mcpRefusedBusy": MessageLookupByLibrary.simpleMessage(
      "відмова: людина саме працювала в Studio",
    ),
    "mcpRefusedFailed": MessageLookupByLibrary.simpleMessage("не вдалося"),
    "mcpRefusedInvalid": MessageLookupByLibrary.simpleMessage(
      "відмова: аргументи не читаються",
    ),
    "mcpRefusedLocked": MessageLookupByLibrary.simpleMessage(
      "відмова: Studio була заблокована",
    ),
    "mcpRefusedLoggedOut": MessageLookupByLibrary.simpleMessage(
      "відмова: ніхто не ввійшов",
    ),
    "mcpRefusedNotAllowed": MessageLookupByLibrary.simpleMessage(
      "відмова: немає дозволу",
    ),
    "mcpRefusedNotFound": MessageLookupByLibrary.simpleMessage(
      "відмова: не знайдено",
    ),
    "mcpRefusedStale": MessageLookupByLibrary.simpleMessage(
      "відмова: документ змінився",
    ),
    "mcpRefusedTooBig": MessageLookupByLibrary.simpleMessage(
      "відмова: завеликий",
    ),
    "mcpRemoveAsk": m323,
    "mcpRemoveClient": MessageLookupByLibrary.simpleMessage("Вилучити клієнта"),
    "mcpSettingChanged": m324,
    "mcpSettingDensity": MessageLookupByLibrary.simpleMessage(
      "щільність у лабораторії переглядів",
    ),
    "mcpSettingLanguage": MessageLookupByLibrary.simpleMessage("мова"),
    "mcpSettingPanel": MessageLookupByLibrary.simpleMessage("ширина панелі"),
    "mcpSettingPreview": MessageLookupByLibrary.simpleMessage(
      "вікно перегляду поверх інших",
    ),
    "mcpSettingTheme": MessageLookupByLibrary.simpleMessage("тема"),
    "mcpTitle": MessageLookupByLibrary.simpleMessage("Studio для Claude"),
    "mcpTokenDone": MessageLookupByLibrary.simpleMessage("Скопійовано"),
    "mcpTokenOnce": MessageLookupByLibrary.simpleMessage(
      "Скопіюй зараз: токен показують лише один раз.",
    ),
    "mcpUndo": MessageLookupByLibrary.simpleMessage("Скасувати"),
    "menuLanguage": MessageLookupByLibrary.simpleMessage("Мова"),
    "menuOther": MessageLookupByLibrary.simpleMessage("Інше"),
    "menuSubtitle": m325,
    "menuTheme": MessageLookupByLibrary.simpleMessage("Тема"),
    "messagesPerSecond": MessageLookupByLibrary.simpleMessage(
      "Повідомлень роутера за секунду",
    ),
    "metaFailedTip": m326,
    "modeConfig": MessageLookupByLibrary.simpleMessage("Лише кроки config"),
    "modeConfigDetail": MessageLookupByLibrary.simpleMessage(
      "Кроки запису виконуються одразу власним ключем агента; кроки config чекають на людину.",
    ),
    "modeEmbedded": MessageLookupByLibrary.simpleMessage("Вбудований"),
    "modeEmbeddedNote": MessageLookupByLibrary.simpleMessage(
      "Усередині брокера: найлегший; зупиняється разом із брокером.",
    ),
    "modeExternal": MessageLookupByLibrary.simpleMessage("Зовнішній"),
    "modeExternalNote": MessageLookupByLibrary.simpleMessage(
      "На іншій машині: під’єднується із сертифікатом цього сайту.",
    ),
    "modeNever": MessageLookupByLibrary.simpleMessage(
      "Ніколи — кроки запису виконуються одразу; кроки config і далі чекають на людину",
    ),
    "modeNeverDetail": MessageLookupByLibrary.simpleMessage(
      "Агент виконує кроки config лише з токеном людини, як у «Лише кроки config». Текст у дереві може керувати планом.",
    ),
    "modeProcess": MessageLookupByLibrary.simpleMessage("Процес"),
    "modeProcessNote": MessageLookupByLibrary.simpleMessage(
      "Окремий процес на цьому хості; брокер стежить і перезапускає.",
    ),
    "modeUnknown": MessageLookupByLibrary.simpleMessage("Невідомо"),
    "modeUnknownCaution": MessageLookupByLibrary.simpleMessage(
      "Невідомо, хто схвалює (налаштування агента не вдалося прочитати): план вибраного варіанта може виконати кроки запису без людини. Мітка — здогад асистента, а не перевірка. Прочитайте плитку, перш ніж вибрати її.",
    ),
    "modeUnknownDetail": MessageLookupByLibrary.simpleMessage(
      "Налаштування агента не вдалося прочитати, тому невідомо, хто схвалює.",
    ),
    "modeWasm": MessageLookupByLibrary.simpleMessage("WASM"),
    "modeWasmNote": MessageLookupByLibrary.simpleMessage(
      "Усередині брокера в пісочниці: без файлів, лише дозволена мережа, обмеження пам’яті й часу. Визначається типом пакета.",
    ),
    "modeWrite": MessageLookupByLibrary.simpleMessage("Кожен крок"),
    "modeWriteDetail": MessageLookupByLibrary.simpleMessage(
      "Людина схвалює кожен set та invoke. Рекомендовано.",
    ),
    "modelReviewed": MessageLookupByLibrary.simpleMessage(
      "що асистент прочитав про це",
    ),
    "modelSays": MessageLookupByLibrary.simpleMessage("асистент каже"),
    "monthsShort": MessageLookupByLibrary.simpleMessage(
      "січ,лют,бер,кві,тра,чер,лип,сер,вер,жов,лис,гру",
    ),
    "more": MessageLookupByLibrary.simpleMessage("Ще"),
    "moreButton": m327,
    "moreBytes": m328,
    "moreLines": m329,
    "moreNone": MessageLookupByLibrary.simpleMessage(
      "Позначте вузли, для яких потрібен план.",
    ),
    "moreNote": MessageLookupByLibrary.simpleMessage(
      "Рядки запропонував асистент. Його план для них чекає на ваше схвалення.",
    ),
    "myAccessAll": MessageLookupByLibrary.simpleMessage("повністю"),
    "myAccessGrants": MessageLookupByLibrary.simpleMessage("Дозволи"),
    "myAccessGrantsNote": MessageLookupByLibrary.simpleMessage(
      "По порядку: рівень ключа визначає перший дозвіл, що йому відповідає.",
    ),
    "myAccessHidden": MessageLookupByLibrary.simpleMessage("Немає на панелі"),
    "myAccessHiddenNote": MessageLookupByLibrary.simpleMessage(
      "Цим робочим просторам потрібні права, яких ваші ролі не дають. Попросіть адміністратора про роль із ними.",
    ),
    "myAccessMax": MessageLookupByLibrary.simpleMessage("Найвищий рівень"),
    "myAccessNeeds": m330,
    "myAccessNoRole": MessageLookupByLibrary.simpleMessage("Без ролі"),
    "myAccessReach": MessageLookupByLibrary.simpleMessage("Розділи"),
    "myAccessReachNote": MessageLookupByLibrary.simpleMessage(
      "Шлюз перевіряє кожен запит за цим. Нижній сайт перевіряється як цей.",
    ),
    "myAccessRoles": MessageLookupByLibrary.simpleMessage("Ролі"),
    "myAccessRolesNote": MessageLookupByLibrary.simpleMessage(
      "Ролі дає адміністратор у Доступ › Користувачі.",
    ),
    "myAccessSome": MessageLookupByLibrary.simpleMessage("частково"),
    "myAccessSubtitle": m331,
    "myAccessTitle": MessageLookupByLibrary.simpleMessage("Мій доступ"),
    "myBlocksEmpty": MessageLookupByLibrary.simpleMessage(
      "Власних блоків ще немає. Вибери блоки на полотні та натисни «Створити власний блок…» у їхньому меню.",
    ),
    "myBlocksLibrary": MessageLookupByLibrary.simpleMessage("Бібліотека сайту"),
    "myBlocksOff": MessageLookupByLibrary.simpleMessage(
      "Цей брокер не має власних блоків: його рушій флоу старший за ADR 0040.",
    ),
    "myBlocksReason": MessageLookupByLibrary.simpleMessage(
      "Потрібні власні блоки в рушії",
    ),
    "myBlocksThisFlow": MessageLookupByLibrary.simpleMessage("Цей флоу"),
    "nSelected": m332,
    "nameIt": MessageLookupByLibrary.simpleMessage("Дайте лінку назву."),
    "nameRule": MessageLookupByLibrary.simpleMessage(
      "Літери, цифри, . _ - · не зайнята іншим лінком, видаленим лінком або сайтом",
    ),
    "nameTaken": MessageLookupByLibrary.simpleMessage(
      "Ця назва вже є в іншого лінка.",
    ),
    "needsConfigOnSys": MessageLookupByLibrary.simpleMessage(
      "Потрібен config на sys",
    ),
    "needsLevelOn": m333,
    "needsLevelYouHave": m334,
    "needsLevelYouHaveIt": m335,
    "networkError": MessageLookupByLibrary.simpleMessage(
      "Проблема зі з’єднанням",
    ),
    "newCertificate": MessageLookupByLibrary.simpleMessage("новий сертифікат"),
    "newDataflow": MessageLookupByLibrary.simpleMessage("Новий потік"),
    "newTask": MessageLookupByLibrary.simpleMessage("Нова задача"),
    "newValue": MessageLookupByLibrary.simpleMessage("Нове значення"),
    "no": MessageLookupByLibrary.simpleMessage("ні"),
    "noActionReason": m336,
    "noAgent": MessageLookupByLibrary.simpleMessage(
      "На цьому сайті немає асистента. Асистент — це link агента: додай його, дай йому API-ключ і питай тут.",
    ),
    "noAudit": MessageLookupByLibrary.simpleMessage(
      "Немає записів аудиту, доступних вам.",
    ),
    "noAuditHere": MessageLookupByLibrary.simpleMessage(
      "Немає записів для цього вузла серед останніх 500 у sys/audit.",
    ),
    "noChildren": MessageLookupByLibrary.simpleMessage(
      "Під цим вузлом нічого немає.",
    ),
    "noEditReason": MessageLookupByLibrary.simpleMessage(
      "Ця точка не має дії edit.",
    ),
    "noFlows": MessageLookupByLibrary.simpleMessage(
      "На цьому сайті ще немає потоків.",
    ),
    "noGrants": MessageLookupByLibrary.simpleMessage(
      "Немає дозволів, доступних вам.",
    ),
    "noHistory": MessageLookupByLibrary.simpleMessage(
      "Немає записаних значень у цьому проміжку. Точку записує спостереження в sys/history.",
    ),
    "noHistoryAction": MessageLookupByLibrary.simpleMessage(
      "Запис точки налаштовується в Історії (групи спостереження).",
    ),
    "noLocalLinks": MessageLookupByLibrary.simpleMessage(
      "На цьому брокері ще немає лінків. Додайте лінк, щоб під’єднати пристрій.",
    ),
    "noParamReason": m337,
    "noPingReason": MessageLookupByLibrary.simpleMessage(
      "Цей вузол не має дії ping: драйвер пінгує сам (cfg ping).",
    ),
    "noPoints": MessageLookupByLibrary.simpleMessage(
      "Тут немає значень. Відкрийте гілку в дереві.",
    ),
    "noPointsYet": MessageLookupByLibrary.simpleMessage("Ще немає точок"),
    "noProfileReason": MessageLookupByLibrary.simpleMessage(
      "Брокер ще не має дії, що застосовує профіль до пристрою.",
    ),
    "noReadFlow": MessageLookupByLibrary.simpleMessage(
      "Щоб відкрити редактор, потрібне право read на цей потік.",
    ),
    "noRecordedAsk": MessageLookupByLibrary.simpleMessage(
      "Щоб записувати значення, попросіть адміністратора додати його в групу спостереження на екрані Історія.",
    ),
    "noRecordedHow": MessageLookupByLibrary.simpleMessage(
      "Щоб записувати значення, додайте його в групу спостереження на екрані Історія.",
    ),
    "noRecordedPoints": MessageLookupByLibrary.simpleMessage(
      "Історик не записує жодного значення цього вузла.",
    ),
    "noRemoteLinks": MessageLookupByLibrary.simpleMessage(
      "Жоден пристрій не під’єднаний як зовнішній лінк.",
    ),
    "noRevisions": MessageLookupByLibrary.simpleMessage("Ревізій немає."),
    "noRoleAsk": MessageLookupByLibrary.simpleMessage("Попросити доступ"),
    "noRoleAskAgain": MessageLookupByLibrary.simpleMessage("Попросити ще раз"),
    "noRoleAsked": MessageLookupByLibrary.simpleMessage("✓ Запит надіслано"),
    "noRoleAskedAt": m338,
    "noRoleAskedNext": m339,
    "noRoleDeclined": MessageLookupByLibrary.simpleMessage("Відхилено"),
    "noRoleDeclinedBy": m340,
    "noRoleDeclinedText": m341,
    "noRoleDeclinedTitle": MessageLookupByLibrary.simpleMessage(
      "Ваш запит відхилено",
    ),
    "noRoleGroups": m342,
    "noRoleLostText": m343,
    "noRoleLostTitle": MessageLookupByLibrary.simpleMessage(
      "Studio зараз не може прочитати відповідь",
    ),
    "noRoleOldText": m344,
    "noRoleOldTitle": m345,
    "noRoleSignedInLocal": MessageLookupByLibrary.simpleMessage(
      "локальний обліковий запис",
    ),
    "noRoleSignedInWith": m346,
    "noRoleText": m347,
    "noRoleTextLocal": m348,
    "noRoleTitle": m349,
    "noRoleWaitingText": m350,
    "noRoleWaitingTitle": MessageLookupByLibrary.simpleMessage(
      "Очікування адміністратора",
    ),
    "noRoleWhy": MessageLookupByLibrary.simpleMessage(
      "Навіщо вам доступ (це побачать адміністратори)",
    ),
    "noTasks": MessageLookupByLibrary.simpleMessage(
      "Опиши зміну. Агент читає дерево, пише план і чекає схвалення. Нічого не зміниться без твого схвалення.",
    ),
    "noUpstream": m351,
    "noUsers": MessageLookupByLibrary.simpleMessage(
      "Немає користувачів, доступних вам.",
    ),
    "noValue": MessageLookupByLibrary.simpleMessage("немає значення"),
    "noWatchGroups": MessageLookupByLibrary.simpleMessage(
      "Груп спостереження ще немає. Додайте, щоб записувати точки.",
    ),
    "noWatchPaths": MessageLookupByLibrary.simpleMessage(
      "У цій групі немає точок.",
    ),
    "none": MessageLookupByLibrary.simpleMessage("немає"),
    "noneAsked": MessageLookupByLibrary.simpleMessage("не запитано"),
    "notApplied": MessageLookupByLibrary.simpleMessage("не застосовано"),
    "notBound": MessageLookupByLibrary.simpleMessage("не зв’язано"),
    "notDeployed": MessageLookupByLibrary.simpleMessage("не розгорнуто"),
    "notInstalled": MessageLookupByLibrary.simpleMessage(
      "Брокер не встановив його.",
    ),
    "notRecorded": MessageLookupByLibrary.simpleMessage("не записується"),
    "notWritable": MessageLookupByLibrary.simpleMessage(
      "Лише читання: драйвер не приймає тут значення.",
    ),
    "noteAction": MessageLookupByLibrary.simpleMessage(
      "Перетягнута з дерева. Запускається, коли run when стає true.",
    ),
    "noteActionBlock": MessageLookupByLibrary.simpleMessage(
      "Дія з дерева. Запускається за тригером, за зміною аргументу, за періодом або кнопкою «Запустити».",
    ),
    "noteBlockInputs": MessageLookupByLibrary.simpleMessage(
      "Що блок приймає. Перетягни дріт від входу до кожного внутрішнього поля, яке він живить; тут введи його значення за замовчуванням. + додає вхід.",
    ),
    "noteBlockOutputs": MessageLookupByLibrary.simpleMessage(
      "Що блок віддає. Перетягни внутрішній вихід на кожен. + додає вихід.",
    ),
    "noteKnownAs": m352,
    "noteNew": MessageLookupByLibrary.simpleMessage(
      "власний CA · перевірте код, перш ніж довіряти",
    ),
    "notePinned": m353,
    "notePlain": MessageLookupByLibrary.simpleMessage(
      "простий http на цьому комп’ютері",
    ),
    "noteTreeNode": MessageLookupByLibrary.simpleMessage(
      "Точка дерева. Точка лише для читання не має входу; зв’язок у записувану точку пише ~set.",
    ),
    "noteTrusted": MessageLookupByLibrary.simpleMessage(
      "цей комп’ютер довіряє сертифікату",
    ),
    "noteWyrmd": m354,
    "nothingInQuarantine": MessageLookupByLibrary.simpleMessage(
      "У карантині нічого не чекає.",
    ),
    "nothingStaged": MessageLookupByLibrary.simpleMessage(
      "Нічого не підготовлено. Змініть значення або параметр.",
    ),
    "nothingToDeploy": MessageLookupByLibrary.simpleMessage(
      "Нічого розгортати",
    ),
    "now": MessageLookupByLibrary.simpleMessage("зараз"),
    "officialList": MessageLookupByLibrary.simpleMessage("Офіційний список"),
    "officialListNote": MessageLookupByLibrary.simpleMessage(
      "Драйвери у wyrmd і пакети з вашого репозиторію. Оберіть, де працюватиме, і встановіть.",
    ),
    "officialMark": MessageLookupByLibrary.simpleMessage("офіційний"),
    "offline": MessageLookupByLibrary.simpleMessage(
      "З’єднання з gateway втрачено. Перепідключення; на екрані останні отримані значення.",
    ),
    "ok": MessageLookupByLibrary.simpleMessage("OK"),
    "onOtherDevices": MessageLookupByLibrary.simpleMessage(
      "На інших пристроях",
    ),
    "onThisBroker": MessageLookupByLibrary.simpleMessage("На цьому брокері"),
    "onWhichBroker": MessageLookupByLibrary.simpleMessage("На якому брокері"),
    "openFull": MessageLookupByLibrary.simpleMessage("Відкрити повністю"),
    "openHistoryOf": m355,
    "openInExplorer": MessageLookupByLibrary.simpleMessage("Відкрити в дереві"),
    "openInLinks": MessageLookupByLibrary.simpleMessage("Відкрити в Лінках"),
    "openInLinksNote": MessageLookupByLibrary.simpleMessage(
      "Доступи, відкликання і видалення — у Лінках › На інших пристроях.",
    ),
    "openInside": MessageLookupByLibrary.simpleMessage("Відкрити вміст"),
    "openItsTree": MessageLookupByLibrary.simpleMessage("Відкрити його дерево"),
    "openItsTreeNote": m356,
    "openNodeInExplorer": m357,
    "openRepeatRow": MessageLookupByLibrary.simpleMessage("Відкрити рядок"),
    "openReplacement": m358,
    "openSettings": MessageLookupByLibrary.simpleMessage("Відкрити параметри"),
    "openingTree": MessageLookupByLibrary.simpleMessage("Відкриваємо дерево"),
    "openingTreeOf": m359,
    "operateRunsNow": MessageLookupByLibrary.simpleMessage(
      "Керування · виконується одразу",
    ),
    "operateRunsNowNote": MessageLookupByLibrary.simpleMessage(
      "Виконується на пристрої з вашими правами і записується в аудит.",
    ),
    "osAndroid": MessageLookupByLibrary.simpleMessage("Android"),
    "osIos": MessageLookupByLibrary.simpleMessage("iOS"),
    "osLinux": MessageLookupByLibrary.simpleMessage("Linux"),
    "osMac": MessageLookupByLibrary.simpleMessage("macOS"),
    "osUnknown": MessageLookupByLibrary.simpleMessage("невідома"),
    "osWeb": MessageLookupByLibrary.simpleMessage("веб"),
    "osWindows": MessageLookupByLibrary.simpleMessage("Windows"),
    "outputAccessOn": m360,
    "outputAddUpstreamNote": MessageLookupByLibrary.simpleMessage(
      "Ще одне місце, куди надсилає цей лінк.",
    ),
    "outputCommandsNeedWrite": MessageLookupByLibrary.simpleMessage(
      "Командам із Home Assistant також потрібен запис на точки, які вони можуть змінювати.",
    ),
    "outputEyebrow": MessageLookupByLibrary.simpleMessage("Вивід"),
    "outputGrantNote": MessageLookupByLibrary.simpleMessage(
      "Вузли, значення яких він може читати. Без доступу він нічого не читає.",
    ),
    "outputNoAccess": MessageLookupByLibrary.simpleMessage("немає"),
    "outputNoAnswer": MessageLookupByLibrary.simpleMessage(
      "Виконано. Лінк більше нічого не повідомив.",
    ),
    "outputNoUpstreams": MessageLookupByLibrary.simpleMessage(
      "Напрямків ще немає. Додайте один, щоб почати надсилання.",
    ),
    "outputNote": MessageLookupByLibrary.simpleMessage(
      "Його налаштування й лічильники — у його власному дереві.",
    ),
    "outputNothingSent": MessageLookupByLibrary.simpleMessage(
      "ще нічого не надіслано",
    ),
    "outputReadsNothing": MessageLookupByLibrary.simpleMessage(
      "Цей лінк ще нічого не читає. Надайте йому читання на вузли, значення яких ідуть угору.",
    ),
    "outputRunConfirm": m361,
    "outputSentAt": m362,
    "outputUpstreams": MessageLookupByLibrary.simpleMessage("Напрямки"),
    "outputUpstreamsCount": m363,
    "outputWaiting": m364,
    "package": MessageLookupByLibrary.simpleMessage("пакет"),
    "packageNamed": m365,
    "packageSummary": MessageLookupByLibrary.simpleMessage(
      "Пакет із вашого репозиторію · SHA-256 звіряється з індексом під час завантаження",
    ),
    "packageUrl": MessageLookupByLibrary.simpleMessage("URL пакета (HTTPS)"),
    "pageTrustAfter": MessageLookupByLibrary.simpleMessage(
      "Код також може скласти адресу, якої цей пошук не бачить. Підтверджуйте, тільки якщо довіряєте джерелу сторінки.",
    ),
    "pageTrustConfirm": MessageLookupByLibrary.simpleMessage("Довіряю"),
    "pageTrustDraft": m366,
    "pageTrustFile": m367,
    "pageTrustFound": MessageLookupByLibrary.simpleMessage(
      "Адреси, які простий пошук знайшов у сторінці:",
    ),
    "pageTrustInBrowser": MessageLookupByLibrary.simpleMessage(
      "У браузері код сторінки може надіслати те, що сторінка читає, на інший комп\'ютер (у Chrome: через ім\'я, яке браузер шукає).",
    ),
    "pageTrustMore": m368,
    "pageTrustNone": MessageLookupByLibrary.simpleMessage(
      "Простий пошук не знайшов у сторінці жодної адреси.",
    ),
    "pageTrustTitle": MessageLookupByLibrary.simpleMessage(
      "Довіряти цій HTML-сторінці?",
    ),
    "pairsCount": m369,
    "paletteBlocks": MessageLookupByLibrary.simpleMessage("Блоки"),
    "paletteMyBlocks": MessageLookupByLibrary.simpleMessage("Мої блоки"),
    "paletteTree": MessageLookupByLibrary.simpleMessage("Дерево"),
    "panelCanvas": MessageLookupByLibrary.simpleMessage("полотно редактора"),
    "panelDrawer": MessageLookupByLibrary.simpleMessage("бічна панель"),
    "panelInspector": MessageLookupByLibrary.simpleMessage("інспектор"),
    "panelMayDo": MessageLookupByLibrary.simpleMessage("Що йому можна"),
    "panelThisTask": MessageLookupByLibrary.simpleMessage("Ця задача"),
    "panelTree": MessageLookupByLibrary.simpleMessage("дерево"),
    "panelWorkspace": MessageLookupByLibrary.simpleMessage("робоча область"),
    "paramClear": MessageLookupByLibrary.simpleMessage("Очистити"),
    "paramCleared": MessageLookupByLibrary.simpleMessage(
      "Очищено: збережене значення буде прибрано",
    ),
    "paramCount": m370,
    "paramUndoClear": MessageLookupByLibrary.simpleMessage("Скасувати"),
    "paramsJson": m371,
    "paramsNotJson": m372,
    "paramsNotObject": MessageLookupByLibrary.simpleMessage(
      "Параметри мають бути одним об’єктом JSON.",
    ),
    "paramsNote": MessageLookupByLibrary.simpleMessage(
      "~meta вузла, як його оголошує брокер: профіль, cfg і attr.",
    ),
    "paramsStaged": MessageLookupByLibrary.simpleMessage(
      "Зміну параметрів агента підготовлено. Вона виконається, коли ви застосуєте її в Review.",
    ),
    "passed": MessageLookupByLibrary.simpleMessage("пройшов"),
    "password": MessageLookupByLibrary.simpleMessage("Пароль"),
    "passwordBlank": MessageLookupByLibrary.simpleMessage(
      "Пароль не може бути порожнім або лише з пробілів.",
    ),
    "pickKeyFull": m373,
    "pickKeyHint": m374,
    "pickKeyOutside": m375,
    "pickKeySelected": MessageLookupByLibrary.simpleMessage(
      "вибрано в Explorer",
    ),
    "pickKeyTyped": m376,
    "pickOne": MessageLookupByLibrary.simpleMessage("Оберіть лінк зі списку."),
    "pickPointHint": MessageLookupByLibrary.simpleMessage(
      "Клацніть точку, щоб побачити її тренд; ⌘/Ctrl-клацання додає до трьох.",
    ),
    "pickPointTrend": MessageLookupByLibrary.simpleMessage(
      "Виберіть точку, щоб побачити її тренд",
    ),
    "pickedFrom": m377,
    "pickedWithStandby": m378,
    "pinField": MessageLookupByLibrary.simpleMessage("Закріпити на блоці"),
    "pinLocked": MessageLookupByLibrary.simpleMessage(
      "Зв’язане поле лишається на блоці",
    ),
    "ping": MessageLookupByLibrary.simpleMessage("Пінг"),
    "pipelineOpenCopy": MessageLookupByLibrary.simpleMessage(
      "Відкрити блок так, як його виконує ця копія",
    ),
    "pipelineOpenRow": MessageLookupByLibrary.simpleMessage(
      "Відкрити блок так, як його виконує цей рядок",
    ),
    "planCard": MessageLookupByLibrary.simpleMessage("План"),
    "planChecked": MessageLookupByLibrary.simpleMessage(
      "чекає на схвалення · перевірено",
    ),
    "planCheckedPartly": m379,
    "planNeedsStep": m380,
    "planNote": MessageLookupByLibrary.simpleMessage(
      "План записаний у задачі. Studio покаже його, коли gateway зможе читати документи (docs/studio.md §10 п. 11). Поки що читай план через wyrm-agent.",
    ),
    "planSaved": m381,
    "planSavedSecrets": m382,
    "planSavedStep": m383,
    "planSecretNote": MessageLookupByLibrary.simpleMessage(
      "Секретний аргумент не показано. Схвалення все одно стосується значення, яке тримає план.",
    ),
    "planSleep": m384,
    "planSteps": m385,
    "planTimeout": m386,
    "planWaiting": MessageLookupByLibrary.simpleMessage(
      "План чекає на схвалення. До нього нічого не виконується.",
    ),
    "planWhyNote": MessageLookupByLibrary.simpleMessage(
      "Рядки після «why» і під «асистент каже» пише модель; попередження на жовтій смузі — власна перевірка лінка. Прочитай ключ і аргументи кожного кроку: виконується саме це.",
    ),
    "pleaseCheckYourNetworkSettings": MessageLookupByLibrary.simpleMessage(
      "Перевірте налаштування мережі.",
    ),
    "pleaseLogInAgain": MessageLookupByLibrary.simpleMessage(
      "Увійдіть ще раз.",
    ),
    "pointR": MessageLookupByLibrary.simpleMessage("R"),
    "pointRw": MessageLookupByLibrary.simpleMessage("RW"),
    "pointsCount": m387,
    "pointsNote": MessageLookupByLibrary.simpleMessage(
      "Значення оновлюються наживо. Зміни готуються в цій сесії; нічого не записується в пристрій до застосування.",
    ),
    "portBad": MessageLookupByLibrary.simpleMessage("Порт — від 1 до 65535."),
    "portsCount": m388,
    "prefixesLabel": MessageLookupByLibrary.simpleMessage(
      "Де він може пропонувати зміни",
    ),
    "prefixesNote": MessageLookupByLibrary.simpleMessage(
      "allowed_prefixes · поза ними крок відхиляє перевірка.",
    ),
    "preloadBlocks": MessageLookupByLibrary.simpleMessage(
      "Читання блоків потоків",
    ),
    "preloadFlows": MessageLookupByLibrary.simpleMessage("Читання потоків"),
    "preloadLater": m389,
    "preloadLinks": MessageLookupByLibrary.simpleMessage("Читання лінків"),
    "preloadSites": MessageLookupByLibrary.simpleMessage("Читання сайтів"),
    "preloadTree": m390,
    "previewGone": MessageLookupByLibrary.simpleMessage(
      "Цей проєкт тут не показати: увійди в Studio і відкрий його знову з іконки в треї.",
    ),
    "previewInvalid": m391,
    "previewKeepInFocus": MessageLookupByLibrary.simpleMessage(
      "Тримати у фокусі",
    ),
    "previewTag": MessageLookupByLibrary.simpleMessage("перегляд"),
    "probeButton": MessageLookupByLibrary.simpleMessage("Перевірити"),
    "probeNote": MessageLookupByLibrary.simpleMessage(
      "Один запит HTTPS до /api/info на кожну адресу, 16 одночасно, не більше 1024 адрес. Спитайте дозволу, перш ніж перевіряти чужу мережу.",
    ),
    "probePortField": MessageLookupByLibrary.simpleMessage("Порт"),
    "probeRangeField": MessageLookupByLibrary.simpleMessage("Діапазон"),
    "probeRangeTitle": MessageLookupByLibrary.simpleMessage(
      "Перевірити діапазон",
    ),
    "problemCodeMismatch": MessageLookupByLibrary.simpleMessage(
      "Недоступно: оголошений код CA не збігається з кодом його CA.",
    ),
    "problemInvalid": MessageLookupByLibrary.simpleMessage("недійсний"),
    "problemNoAnswer": m392,
    "problemNoCa": MessageLookupByLibrary.simpleMessage(
      "Недоступно: цей комп’ютер не довіряє сертифікату, а CA для перевірки gateway не надсилає.",
    ),
    "problemNoInfo": MessageLookupByLibrary.simpleMessage(
      "Недоступно: цей wyrmd старіший, ніж потрібно Studio (немає /api/info).",
    ),
    "problemNoName": MessageLookupByLibrary.simpleMessage(
      "Недоступно: сертифікат не називає ні цю адресу, ні ім’я хоста. Введіть адресу.",
    ),
    "problemPlainHttp": MessageLookupByLibrary.simpleMessage(
      "Недоступно: простий http поза цим комп’ютером заборонено (insecure_plaintext).",
    ),
    "problemStudioTooOld": m393,
    "problemUnnamed": MessageLookupByLibrary.simpleMessage("назвіть потік"),
    "problems": MessageLookupByLibrary.simpleMessage("Проблеми"),
    "problemsClear": MessageLookupByLibrary.simpleMessage("Очистити все"),
    "problemsClose": MessageLookupByLibrary.simpleMessage("Закрити проблеми"),
    "problemsCount": m394,
    "problemsEmpty": MessageLookupByLibrary.simpleMessage(
      "У цьому сеансі проблем немає.",
    ),
    "problemsNote": MessageLookupByLibrary.simpleMessage(
      "Збої того, що Studio робила сама (читання, оновлення, живі значення), і кожен закритий діалог. Зберігаються до закриття Studio; найновіші зверху.",
    ),
    "problemsShown": MessageLookupByLibrary.simpleMessage("показано як діалог"),
    "problemsTitle": MessageLookupByLibrary.simpleMessage(
      "Проблеми · цей сеанс",
    ),
    "proposalChanged": m395,
    "proposalCommands": m396,
    "proposalNew": MessageLookupByLibrary.simpleMessage("новий потік"),
    "proposalNoCommands": MessageLookupByLibrary.simpleMessage(
      "Нічим не керує",
    ),
    "proposalNoSources": MessageLookupByLibrary.simpleMessage(
      "Нічого не читає",
    ),
    "proposalOpen": MessageLookupByLibrary.simpleMessage(
      "Відкрити в редакторі потоків",
    ),
    "proposalOpenNote": MessageLookupByLibrary.simpleMessage(
      "Редактор відкриє його як чернетку, без розгортання. Схвалення розгортає потік таким, як тут, без змін, зроблених у редакторі.",
    ),
    "proposalOutdated": m397,
    "proposalOutdatedLine": MessageLookupByLibrary.simpleMessage(
      "Редактор показує розгорнуту версію. Попросіть в асистента новий план.",
    ),
    "proposalRestores": m398,
    "proposalSources": m399,
    "proposalUnreadable": m400,
    "proposalUnsaved": m401,
    "purgeHistory": MessageLookupByLibrary.simpleMessage(
      "Видалити проміжок часу",
    ),
    "purgeHistoryNote": MessageLookupByLibrary.simpleMessage(
      "Видаляє записані рядки проміжку для всіх точок.",
    ),
    "qCheckFailed": MessageLookupByLibrary.simpleMessage(
      "Пакет не пройшов перевірку",
    ),
    "qCheckOk": MessageLookupByLibrary.simpleMessage(
      "Пакет виглядає правильно",
    ),
    "qChoose": MessageLookupByLibrary.simpleMessage("Що ви хочете додати?"),
    "qFailed": MessageLookupByLibrary.simpleMessage("Брокер не встановив його"),
    "qInstalled": m402,
    "qInstalling": m403,
    "qRun": MessageLookupByLibrary.simpleMessage(
      "Де він працюватиме і під якою назвою?",
    ),
    "qualityBad": MessageLookupByLibrary.simpleMessage("погана"),
    "qualityGood": MessageLookupByLibrary.simpleMessage("добра"),
    "qualityUncertain": MessageLookupByLibrary.simpleMessage("невизначена"),
    "quarantine": MessageLookupByLibrary.simpleMessage("Карантин"),
    "quarantineAndAdmission": MessageLookupByLibrary.simpleMessage(
      "Карантин і допуск",
    ),
    "quarantineAndAdmissionNote": MessageLookupByLibrary.simpleMessage(
      "Невідомі сертифікати чекають у Лінках › Карантин.",
    ),
    "rangeBadPart": MessageLookupByLibrary.simpleMessage(
      "Кожна частина адреси — від 0 до 255.",
    ),
    "rangeBadPrefix": MessageLookupByLibrary.simpleMessage(
      "Префікс — від 0 до 32.",
    ),
    "rangeBadText": MessageLookupByLibrary.simpleMessage(
      "Введіть діапазон IPv4, наприклад 10.0.7.0/24.",
    ),
    "rangeTooBig": MessageLookupByLibrary.simpleMessage(
      "Не більше 1024 адрес: /22 або менше.",
    ),
    "reachesSites": m404,
    "readAgain": MessageLookupByLibrary.simpleMessage("Прочитати знову"),
    "readFailed": MessageLookupByLibrary.simpleMessage("не прочитано"),
    "readFailedTip": m405,
    "readableHistoryCapped": MessageLookupByLibrary.simpleMessage(
      "Пошук зупинився на межі: відкрийте гілку в Дереві, щоб знайти більше.",
    ),
    "readableHistoryEmpty": MessageLookupByLibrary.simpleMessage(
      "Не знайдено записаної точки, яку ви можете читати.",
    ),
    "readableHistoryNote": MessageLookupByLibrary.simpleMessage(
      "Точки, значення яких записує спостереження, у розділах, які досягає ваша роль. Виберіть точку, щоб відкрити її тренд.",
    ),
    "readableHistoryPoints": MessageLookupByLibrary.simpleMessage(
      "Записані точки",
    ),
    "readableHistorySearch": MessageLookupByLibrary.simpleMessage(
      "Шукати знову",
    ),
    "readableHistorySearching": MessageLookupByLibrary.simpleMessage(
      "Пошук у дереві…",
    ),
    "readableHistorySubtitle": m406,
    "readableHistoryTitle": MessageLookupByLibrary.simpleMessage("Історія"),
    "readsNote": MessageLookupByLibrary.simpleMessage(
      "Читання не потребує схвалення. Агент читає лише в межах ваших прав і своїх.",
    ),
    "recordInHistory": MessageLookupByLibrary.simpleMessage(
      "Записувати в історію…",
    ),
    "recorded": MessageLookupByLibrary.simpleMessage("записується"),
    "recordedPoints": m407,
    "recordedPointsNote": MessageLookupByLibrary.simpleMessage(
      "Значення цього вузла, які записує історик. Виберіть значення, щоб побачити його тренд і рядки.",
    ),
    "refresh": MessageLookupByLibrary.simpleMessage("Оновити"),
    "refusalBadPassword": MessageLookupByLibrary.simpleMessage(
      "пароль неправильний",
    ),
    "refusalConfirmRequired": MessageLookupByLibrary.simpleMessage(
      "він спершу просить підтвердження",
    ),
    "refusalDeviceRemoved": MessageLookupByLibrary.simpleMessage(
      "цей пристрій видалено",
    ),
    "refusalDevicesOff": MessageLookupByLibrary.simpleMessage(
      "відмикання пристроєм на цьому шлюзі вимкнено",
    ),
    "refusalPasswordChanged": MessageLookupByLibrary.simpleMessage(
      "пароль змінено",
    ),
    "refusalPasswordDue": MessageLookupByLibrary.simpleMessage(
      "час знову ввести пароль",
    ),
    "refusalPasswordRequired": MessageLookupByLibrary.simpleMessage(
      "він спершу просить пароль",
    ),
    "refusalTooManyDevices": MessageLookupByLibrary.simpleMessage(
      "у цього користувача забагато пристроїв",
    ),
    "refuseLoop": MessageLookupByLibrary.simpleMessage(
      "Це замикає цикл (лише через delay)",
    ),
    "refuseNeedsBroker": m408,
    "refuseNoInput": m409,
    "refuseOutput": MessageLookupByLibrary.simpleMessage(
      "Вихід не можна зв’язати",
    ),
    "refuseSelf": MessageLookupByLibrary.simpleMessage(
      "Блок не може живити сам себе",
    ),
    "refuseType": m410,
    "reject": MessageLookupByLibrary.simpleMessage("Відхилити"),
    "rejectNote": MessageLookupByLibrary.simpleMessage(
      "Цей сертифікат надалі відхилятиметься.",
    ),
    "rejectPlanHint": MessageLookupByLibrary.simpleMessage("Причина"),
    "rejectPlanNote": MessageLookupByLibrary.simpleMessage(
      "План не виконується. Причина зберігається в записі завдання.",
    ),
    "rejectPlanTitle": MessageLookupByLibrary.simpleMessage("Відхилити план?"),
    "rejectTitle": m411,
    "relayedFooter": MessageLookupByLibrary.simpleMessage(
      "Звідси нічого робити: він прийшов разом зі своїм ретранслятором. Відкличте ретранслятор, щоб відрізати його.",
    ),
    "relaysSites": m412,
    "rememberGatewayAndUser": MessageLookupByLibrary.simpleMessage(
      "Запам’ятати gateway і користувача на цьому комп’ютері",
    ),
    "remoteFooter": MessageLookupByLibrary.simpleMessage(
      "Якщо пристрій втрачено або вкрадено: «Видалити назавжди». Відкликання — це пауза: схваліть знову з карантину, і він збереже ім’я та дерево.",
    ),
    "remove": MessageLookupByLibrary.simpleMessage("Видалити"),
    "removeBlock": MessageLookupByLibrary.simpleMessage("Видалити блок"),
    "removeDeletesTree": MessageLookupByLibrary.simpleMessage(
      "Його буде зупинено, дерево видалено. Ім’я можна використати знову.",
    ),
    "removeEllipsis": MessageLookupByLibrary.simpleMessage("Видалити…"),
    "removeGroup": MessageLookupByLibrary.simpleMessage("Видалити групу"),
    "removeGroupNote": MessageLookupByLibrary.simpleMessage(
      "Запис зупиниться; рядки лишаються, якщо не видалити їх.",
    ),
    "removeInput": MessageLookupByLibrary.simpleMessage(
      "Прибрати останній вхід",
    ),
    "removeLinkTitle": m413,
    "removePair": MessageLookupByLibrary.simpleMessage(
      "Прибрати останній випадок",
    ),
    "removePort": MessageLookupByLibrary.simpleMessage(
      "Прибрати останній порт",
    ),
    "removeRetiresId": MessageLookupByLibrary.simpleMessage(
      "Його буде зупинено, дерево видалено, а id вилучено: його не можна використати знову.",
    ),
    "removeUser": MessageLookupByLibrary.simpleMessage("Видалити користувача"),
    "removeUserNote": MessageLookupByLibrary.simpleMessage(
      "Він більше не зможе увійти; його сесії завершаться.",
    ),
    "removeUserTitle": m414,
    "replacedNote": m415,
    "replacedTitle": MessageLookupByLibrary.simpleMessage("замінено"),
    "requiredField": MessageLookupByLibrary.simpleMessage("Обов’язкове поле"),
    "resultNoValue": MessageLookupByLibrary.simpleMessage("—"),
    "resultNote": MessageLookupByLibrary.simpleMessage(
      "Ключі, яких торкнувся план, з їхніми значеннями зараз.",
    ),
    "resultOf": m416,
    "resultTitle": MessageLookupByLibrary.simpleMessage("Результат"),
    "returns": m417,
    "review": MessageLookupByLibrary.simpleMessage("Перегляд"),
    "reviewAndApply": MessageLookupByLibrary.simpleMessage(
      "Переглянути й застосувати",
    ),
    "reviewNote": m418,
    "reviewingNote": MessageLookupByLibrary.simpleMessage(
      "Асистент читає, чому виконання зупинилось…",
    ),
    "revision": m419,
    "revisionNow": m420,
    "rightCall": MessageLookupByLibrary.simpleMessage("виклик"),
    "rightMemory": MessageLookupByLibrary.simpleMessage("пам’ять"),
    "rightMib": m421,
    "rightMs": m422,
    "rightNetwork": MessageLookupByLibrary.simpleMessage("мережа"),
    "rightOn": m423,
    "rightStore": MessageLookupByLibrary.simpleMessage("сховище"),
    "rightsChanged": MessageLookupByLibrary.simpleMessage(
      "Ваші права змінилися",
    ),
    "rightsChangedLine": MessageLookupByLibrary.simpleMessage(
      "Панель і екрани тепер ідуть за новими правами.",
    ),
    "rightsLine": m424,
    "rightsNone": MessageLookupByLibrary.simpleMessage("немає"),
    "rightsNote": MessageLookupByLibrary.simpleMessage(
      "Без цього брокер нічого не встановить. Доступи змінюються пізніше через «Надати доступ», інше — параметрами лінка.",
    ),
    "rightsTitle": MessageLookupByLibrary.simpleMessage(
      "Пакет просить такі права",
    ),
    "roleOnSite": m425,
    "rollBack": MessageLookupByLibrary.simpleMessage("Повернути"),
    "rollBackNote": MessageLookupByLibrary.simpleMessage(
      "Ці параметри стануть новою ревізією, і лінк перезапуститься з ними.",
    ),
    "rollBackTo": m426,
    "rowBarEditsAll": MessageLookupByLibrary.simpleMessage(
      "Зміна тут змінює блок для кожного рядка",
    ),
    "rowBarEditsAllCopies": MessageLookupByLibrary.simpleMessage(
      "Зміна тут змінює блок для кожної копії",
    ),
    "rowBarNext": MessageLookupByLibrary.simpleMessage("Наступний рядок"),
    "rowBarNextCopy": MessageLookupByLibrary.simpleMessage("Наступна копія"),
    "rowBarNumber": MessageLookupByLibrary.simpleMessage(
      "Номер рядка, від 0: натисніть Enter, щоб його показати",
    ),
    "rowBarNumberCopy": MessageLookupByLibrary.simpleMessage(
      "Номер копії, від 0: натисніть Enter, щоб її показати",
    ),
    "rowBarOf": m427,
    "rowBarPrevious": MessageLookupByLibrary.simpleMessage("Попередній рядок"),
    "rowBarPreviousCopy": MessageLookupByLibrary.simpleMessage(
      "Попередня копія",
    ),
    "rowBarRunning": MessageLookupByLibrary.simpleMessage("Працює"),
    "rowBarStopped": MessageLookupByLibrary.simpleMessage(
      "У цьому рядку не працює жоден екземпляр",
    ),
    "rowBarStoppedCopy": MessageLookupByLibrary.simpleMessage(
      "У списку немає копії з цим номером",
    ),
    "rowBarUnseen": MessageLookupByLibrary.simpleMessage(
      "Цей брокер не показує значень одного рядка",
    ),
    "rowBarWaiting": MessageLookupByLibrary.simpleMessage(
      "Чекає на живі значення",
    ),
    "rowsAdd": MessageLookupByLibrary.simpleMessage("Додати рядок"),
    "rowsAddField": MessageLookupByLibrary.simpleMessage("Додати поле"),
    "rowsAddItem": MessageLookupByLibrary.simpleMessage("Додати елемент"),
    "rowsAnswered": m428,
    "rowsEmpty": MessageLookupByLibrary.simpleMessage("Рядків ще немає"),
    "rowsEmptyList": MessageLookupByLibrary.simpleMessage("Немає елементів"),
    "rowsEmptyMap": MessageLookupByLibrary.simpleMessage("Немає полів"),
    "rowsKey": MessageLookupByLibrary.simpleMessage("Ключ"),
    "rowsKeyMissing": MessageLookupByLibrary.simpleMessage(
      "Назвіть це поле: полю потрібен ключ",
    ),
    "rowsKeyTwice": m429,
    "rowsKindFlag": MessageLookupByLibrary.simpleMessage("так/ні"),
    "rowsKindList": MessageLookupByLibrary.simpleMessage("список"),
    "rowsKindMap": MessageLookupByLibrary.simpleMessage("мапа"),
    "rowsKindNone": MessageLookupByLibrary.simpleMessage("null"),
    "rowsKindNumber": MessageLookupByLibrary.simpleMessage("число"),
    "rowsKindText": MessageLookupByLibrary.simpleMessage("текст"),
    "rowsRemove": MessageLookupByLibrary.simpleMessage("Вилучити"),
    "rowsRequiredMark": MessageLookupByLibrary.simpleMessage(" *"),
    "rowsTooDeep": MessageLookupByLibrary.simpleMessage(
      "Вкладено надто глибоко, щоб редагувати тут; лишається як є",
    ),
    "rstAcceptLinks": MessageLookupByLibrary.simpleMessage(
      "Прийняти права й мережу, які просять лінки з файлу",
    ),
    "rstAcceptPackages": MessageLookupByLibrary.simpleMessage(
      "Прийняти права й мережу, які просять пакети з файлу",
    ),
    "rstAdd": MessageLookupByLibrary.simpleMessage(
      "Лише додати: лінки й вузли сховища, яких ще немає; нічого не замінюється, без перезапуску",
    ),
    "rstAddNote": MessageLookupByLibrary.simpleMessage("Нічого не замінюється"),
    "rstAdded": MessageLookupByLibrary.simpleMessage(
      "Додано; нічого не замінено, без перезапуску",
    ),
    "rstApplied": MessageLookupByLibrary.simpleMessage(
      "Копію застосовано; брокер працює на ній",
    ),
    "rstCheck": MessageLookupByLibrary.simpleMessage("Перевірити файл"),
    "rstChecked": MessageLookupByLibrary.simpleMessage("Перевірено"),
    "rstChoose": MessageLookupByLibrary.simpleMessage("Вибрати файл…"),
    "rstConfigNever": MessageLookupByLibrary.simpleMessage(
      "Копія для довідки; відновлення її не записує.",
    ),
    "rstConfirmKeys": MessageLookupByLibrary.simpleMessage(
      "Спершу позначте заміну ключів сайту",
    ),
    "rstControlOther": MessageLookupByLibrary.simpleMessage(
      "Площина керування не відкривається ключами цього брокера",
    ),
    "rstControlOtherNote": MessageLookupByLibrary.simpleMessage(
      "Вона відновлюється лише разом із ключами й секретами.",
    ),
    "rstDoAdd": MessageLookupByLibrary.simpleMessage("Додати"),
    "rstDoReplace": MessageLookupByLibrary.simpleMessage(
      "Відновити й перезапустити",
    ),
    "rstFactSections": MessageLookupByLibrary.simpleMessage("Секції"),
    "rstFile": m430,
    "rstFileNote": m431,
    "rstHow": MessageLookupByLibrary.simpleMessage("Як"),
    "rstInTheFile": MessageLookupByLibrary.simpleMessage("У файлі"),
    "rstKeysDiffer": MessageLookupByLibrary.simpleMessage(
      "CA цього сайту, інші файли ключів",
    ),
    "rstKeysNeedPassphrase": MessageLookupByLibrary.simpleMessage(
      "Введіть парольну фразу копії: ключі відновлюються лише з нею.",
    ),
    "rstKeysNone": MessageLookupByLibrary.simpleMessage("У файлі немає ключів"),
    "rstKeysNoneNote": MessageLookupByLibrary.simpleMessage(
      "Цей брокер зберігає власні ключі.",
    ),
    "rstKeysOther": MessageLookupByLibrary.simpleMessage("Інший CA"),
    "rstKeysOtherNote": MessageLookupByLibrary.simpleMessage(
      "Відновлення ключів змінює ідентичність сайту: лінки, оператори й сусідні брокери реєструються знову.",
    ),
    "rstKeysSame": MessageLookupByLibrary.simpleMessage("Ті самі ключі"),
    "rstKeysSameNote": MessageLookupByLibrary.simpleMessage(
      "Кожен файл ключів копії належить цьому брокеру; токени й сертифікати чинні.",
    ),
    "rstLinkExists": MessageLookupByLibrary.simpleMessage("вже є тут"),
    "rstLinkNew": MessageLookupByLibrary.simpleMessage("новий"),
    "rstLinks": m432,
    "rstLogIn": MessageLookupByLibrary.simpleMessage("Увійти знову"),
    "rstLost": MessageLookupByLibrary.simpleMessage(
      "Брокер не повернувся для цієї сесії",
    ),
    "rstLostNote": MessageLookupByLibrary.simpleMessage(
      "Він може ще запускатися або працює з іншими ключами: після відновлення ключів і секретів ця сесія більше не належить сайту. Увійдіть знову; якщо шлюз не відповідає, перевірте брокер на хості.",
    ),
    "rstNotApplied": MessageLookupByLibrary.simpleMessage(
      "Відновлення не застосовано",
    ),
    "rstNotAppliedNote": MessageLookupByLibrary.simpleMessage(
      "Брокер повернув усе назад і працює на попередньому стані. План і причина збережені на хості в data_dir/restore.failed.",
    ),
    "rstNotChecked": MessageLookupByLibrary.simpleMessage(
      "Спершу завантаж і перевір файл",
    ),
    "rstNotInAdd": MessageLookupByLibrary.simpleMessage(
      "Додавання бере лише лінки й сховище.",
    ),
    "rstNothingTicked": MessageLookupByLibrary.simpleMessage(
      "Позначте секцію, яку бере цей режим",
    ),
    "rstOtherSite": m433,
    "rstOtherSiteNote": MessageLookupByLibrary.simpleMessage(
      "Брокер відмовляє копії з іншою назвою сайту. Спершу задайте site у wyrmd.json5 як у копії.",
    ),
    "rstPassphrase": MessageLookupByLibrary.simpleMessage(
      "Парольна фраза копії",
    ),
    "rstPassphraseKept": MessageLookupByLibrary.simpleMessage(
      "Надсилається знову з відновленням. Studio її не зберігає.",
    ),
    "rstPassphraseNote": MessageLookupByLibrary.simpleMessage(
      "Лише для копії, запечатаної парольною фразою. Studio її не зберігає.",
    ),
    "rstPick": MessageLookupByLibrary.simpleMessage(
      "Виберіть файл .wyrm-backup.",
    ),
    "rstPickNote": MessageLookupByLibrary.simpleMessage(
      "Файл надходить до брокера частинами. Нічого не зміниться, доки ви не побачите, що брокер у ньому знайшов.",
    ),
    "rstReplace": MessageLookupByLibrary.simpleMessage(
      "Замінити позначене і один раз перезапустити брокер (спершу створюється копія того, що замінюється)",
    ),
    "rstReplaceKeys": m434,
    "rstReplaceKeysOther": MessageLookupByLibrary.simpleMessage(
      "Замінити ключі сайту іншим CA: лінки, оператори й сусідні брокери реєструються знову",
    ),
    "rstReplaceNote": MessageLookupByLibrary.simpleMessage(
      "Спершу створюється копія того, що замінюється",
    ),
    "rstReplaceProblems": MessageLookupByLibrary.simpleMessage(
      "Перевірка знайшла проблеми, які блокують заміну.",
    ),
    "rstReplaceUpstream": MessageLookupByLibrary.simpleMessage(
      "Ця сесія дістається сайту через вищий брокер: брокер відмовляє в заміні згори. Додавання доступне.",
    ),
    "rstRestarting": m435,
    "rstRestartingMore": MessageLookupByLibrary.simpleMessage(
      "Спершу створено копію того, що замінюється (pre-restore, у резервних копіях). Брокер зупиняється, і наступний старт застосовує підготовлені секції до відкриття сховищ.",
    ),
    "rstRestartingNote": MessageLookupByLibrary.simpleMessage(
      "Studio під\'єднається самостійно.",
    ),
    "rstSchemas": MessageLookupByLibrary.simpleMessage(
      "Формати сховищ відрізняються (копія → тут)",
    ),
    "rstStillUploading": MessageLookupByLibrary.simpleMessage(
      "Файл ще надсилається на брокер",
    ),
    "rstTick": MessageLookupByLibrary.simpleMessage("позначте, що повернути"),
    "rstTitle": m436,
    "rstUnknown": MessageLookupByLibrary.simpleMessage("Брокер повернувся"),
    "rstUnknownNote": MessageLookupByLibrary.simpleMessage(
      "В аудиті ще немає ні restore_applied, ні restore_failed. Перегляньте Система › Журнал, перш ніж покладатися на відновлення.",
    ),
    "rstUploaded": MessageLookupByLibrary.simpleMessage("Файл на брокері"),
    "rstUploadedNote": MessageLookupByLibrary.simpleMessage(
      "Ще нічого не змінено. Перевірка читає маніфест і порівнює його з цим брокером.",
    ),
    "rstUploading": m437,
    "rstUploadingButton": MessageLookupByLibrary.simpleMessage("Вивантаження…"),
    "runBlock": MessageLookupByLibrary.simpleMessage("Запустити"),
    "runDraft": MessageLookupByLibrary.simpleMessage(
      "Спершу розгорни: «Запустити» діє на розгорнуту версію, а чернетка від неї відрізняється",
    ),
    "runNoBroker": MessageLookupByLibrary.simpleMessage(
      "Цей брокер не має дії trigger (його рушій флоу старший за ADR 0040)",
    ),
    "runNoInstance": MessageLookupByLibrary.simpleMessage(
      "Відкрий блок з екземпляра, щоб запустити його",
    ),
    "runNotDeployed": MessageLookupByLibrary.simpleMessage(
      "Спершу розгорни флоу",
    ),
    "runNotRun": MessageLookupByLibrary.simpleMessage("не виконано"),
    "runNow": MessageLookupByLibrary.simpleMessage("Виконати"),
    "runNowNote": m438,
    "runOff": MessageLookupByLibrary.simpleMessage("Блок вимкнено"),
    "runOnStartTitle": MessageLookupByLibrary.simpleMessage(
      "Запускати на кожному старті?",
    ),
    "runPassed": MessageLookupByLibrary.simpleMessage("усі кроки пройшли"),
    "runPassedIn": m439,
    "runPassedLeftOut": m440,
    "runRunning": MessageLookupByLibrary.simpleMessage("виконується…"),
    "runStopped": m441,
    "runStoppedFirst": MessageLookupByLibrary.simpleMessage(
      "зупинено · нічого не змінено",
    ),
    "runStoppedOne": m442,
    "runStopsNote": MessageLookupByLibrary.simpleMessage(
      "зупиняється на першому кроці, що не вдався",
    ),
    "runTitle": m443,
    "runTitleEnded": m444,
    "runWaiting": MessageLookupByLibrary.simpleMessage("чекає"),
    "running": MessageLookupByLibrary.simpleMessage("Працює"),
    "runningNote": MessageLookupByLibrary.simpleMessage(
      "Агент працює над задачею. Скасування зупиняє її; зроблене лишається.",
    ),
    "runsOn": m445,
    "runsOnAnotherDevice": MessageLookupByLibrary.simpleMessage(
      "Працює на іншому пристрої",
    ),
    "sameCallCli": MessageLookupByLibrary.simpleMessage(
      "Той самий виклик з CLI",
    ),
    "saveAnswerAs": MessageLookupByLibrary.simpleMessage("Зберегти як…"),
    "saveAnswerTitle": m446,
    "saveAsPlan": MessageLookupByLibrary.simpleMessage("Зберегти як план"),
    "savePlanTitle": m447,
    "scAddToSelection": MessageLookupByLibrary.simpleMessage(
      "Додати до виділення або зняти",
    ),
    "scClick": MessageLookupByLibrary.simpleMessage("клік"),
    "scCopy": MessageLookupByLibrary.simpleMessage("Копіювати"),
    "scCut": MessageLookupByLibrary.simpleMessage("Вирізати"),
    "scDelete": MessageLookupByLibrary.simpleMessage("Видалити"),
    "scDeploy": MessageLookupByLibrary.simpleMessage(
      "Розгорнути (з підтвердженням)",
    ),
    "scDoubleClick": MessageLookupByLibrary.simpleMessage("подвійний клік"),
    "scDrag": MessageLookupByLibrary.simpleMessage("тягнути"),
    "scDragEmpty": MessageLookupByLibrary.simpleMessage(
      "тягнути по порожньому полотну",
    ),
    "scDragHeader": MessageLookupByLibrary.simpleMessage("тягнути заголовок"),
    "scDuplicate": MessageLookupByLibrary.simpleMessage("Дублювати"),
    "scEscape": MessageLookupByLibrary.simpleMessage(
      "Скасувати, зняти виділення",
    ),
    "scGroupEdit": MessageLookupByLibrary.simpleMessage("Редагування"),
    "scGroupSelect": MessageLookupByLibrary.simpleMessage("Виділення"),
    "scGroupView": MessageLookupByLibrary.simpleMessage("Вигляд і потік"),
    "scHelp": MessageLookupByLibrary.simpleMessage("Ця картка"),
    "scMarquee": MessageLookupByLibrary.simpleMessage("Виділити рамкою"),
    "scMiddleDrag": MessageLookupByLibrary.simpleMessage(
      "тягнути середньою кнопкою",
    ),
    "scMoveSelection": MessageLookupByLibrary.simpleMessage(
      "Перемістити виділене",
    ),
    "scNote": MessageLookupByLibrary.simpleMessage(
      "Клавіші діють, доки фокус не в текстовому полі.",
    ),
    "scNudge": MessageLookupByLibrary.simpleMessage("Зсунути на крок сітки"),
    "scNudgeFar": MessageLookupByLibrary.simpleMessage("10 кроків"),
    "scOr": MessageLookupByLibrary.simpleMessage("або"),
    "scPan": MessageLookupByLibrary.simpleMessage("Прокрутити полотно"),
    "scPaste": MessageLookupByLibrary.simpleMessage("Вставити"),
    "scPinch": MessageLookupByLibrary.simpleMessage("щипок"),
    "scRedo": MessageLookupByLibrary.simpleMessage("Повторити дію"),
    "scScroll": MessageLookupByLibrary.simpleMessage("колесо / два пальці"),
    "scSearchPalette": MessageLookupByLibrary.simpleMessage("Знайти блок"),
    "scSelectAll": MessageLookupByLibrary.simpleMessage("Виділити все"),
    "scSpace": MessageLookupByLibrary.simpleMessage("Пробіл"),
    "scTitle": MessageLookupByLibrary.simpleMessage("Клавіатура і миша"),
    "scUnbind": MessageLookupByLibrary.simpleMessage("Розв’язати поле"),
    "scUndo": MessageLookupByLibrary.simpleMessage("Скасувати дію"),
    "scViewValue": MessageLookupByLibrary.simpleMessage(
      "Переглянути значення під вказівником",
    ),
    "scWheel": MessageLookupByLibrary.simpleMessage("колесо"),
    "scZoom": MessageLookupByLibrary.simpleMessage("Масштаб"),
    "scZoomFit": MessageLookupByLibrary.simpleMessage("Показати всі блоки"),
    "scZoomIn": MessageLookupByLibrary.simpleMessage("Збільшити"),
    "scZoomOut": MessageLookupByLibrary.simpleMessage("Зменшити"),
    "scZoomReset": MessageLookupByLibrary.simpleMessage("Масштаб 100 %"),
    "scopeEdit": MessageLookupByLibrary.simpleMessage("Змінити межі"),
    "scopeEmpty": MessageLookupByLibrary.simpleMessage(
      "Введи межі: ключ із дроту їх потребує",
    ),
    "scopeNote": MessageLookupByLibrary.simpleMessage(
      "Ключ, що приходить дротом, читається лише в цих межах. Той, хто розгортає, має читати їх усі.",
    ),
    "scopeOtherSite": MessageLookupByLibrary.simpleMessage(
      "Межі лежать у цьому сайті",
    ),
    "scopeSection": MessageLookupByLibrary.simpleMessage(
      "Межі починаються з downstream, dataflows або storage",
    ),
    "scopeSegment": MessageLookupByLibrary.simpleMessage(
      "Це не вираз ключа: сегменти з літер, цифр, _ . - або * та **",
    ),
    "scopeTitle": MessageLookupByLibrary.simpleMessage(
      "Цей блок може читати ключі в межах",
    ),
    "screenOf": m448,
    "searchHint": MessageLookupByLibrary.simpleMessage(
      "Перейти до вузла, дії або лінка",
    ),
    "searchLinks": MessageLookupByLibrary.simpleMessage("Шукати у списку"),
    "secAttributes": MessageLookupByLibrary.simpleMessage("Атрибути"),
    "secDiagnostics": MessageLookupByLibrary.simpleMessage("Діагностика"),
    "secParameters": MessageLookupByLibrary.simpleMessage("Параметри"),
    "secPolling": MessageLookupByLibrary.simpleMessage("Опитування"),
    "secPublish": MessageLookupByLibrary.simpleMessage("Що опублікує дерево"),
    "secRegister": MessageLookupByLibrary.simpleMessage("Регістр"),
    "secState": MessageLookupByLibrary.simpleMessage("Стан"),
    "secValue": MessageLookupByLibrary.simpleMessage("Значення"),
    "secWrite": MessageLookupByLibrary.simpleMessage("Запис"),
    "secretName": MessageLookupByLibrary.simpleMessage("Назва"),
    "secretValue": MessageLookupByLibrary.simpleMessage(
      "Значення (порожнє — видалити)",
    ),
    "secretsNote": MessageLookupByLibrary.simpleMessage(
      "Брокер запечатує секрет, і він більше не показується; лінк читає його за назвою.",
    ),
    "sectionEarlier": MessageLookupByLibrary.simpleMessage("Раніше"),
    "sectionNow": MessageLookupByLibrary.simpleMessage("Зараз"),
    "securityAdded": m449,
    "securityConfirm": MessageLookupByLibrary.simpleMessage(
      "Підтверджувати перед змінами config",
    ),
    "securityConfirmForced": m450,
    "securityConfirmNone": m451,
    "securityDevicesOn": m452,
    "securityDue": m453,
    "securityForget": MessageLookupByLibrary.simpleMessage("Забути"),
    "securityLockAfter": MessageLookupByLibrary.simpleMessage(
      "Блокувати Studio через",
    ),
    "securityLockDesc": m454,
    "securityLockOff": MessageLookupByLibrary.simpleMessage("Вимкнено"),
    "securityMenu": MessageLookupByLibrary.simpleMessage("Безпека"),
    "securityMinutes": m455,
    "securityNoBio": MessageLookupByLibrary.simpleMessage(
      "На цьому комп’ютері немає біометричного відмикання: він питає пароль.",
    ),
    "securityNoDevices": MessageLookupByLibrary.simpleMessage(
      "Пристроїв ще немає.",
    ),
    "securityOn": m456,
    "securityPasswordNeeded": m457,
    "securityPolicy": m458,
    "securityPolicyConfirm": MessageLookupByLibrary.simpleMessage(
      " · підтвердження змін config",
    ),
    "securityPolicyFresh": MessageLookupByLibrary.simpleMessage(
      "новий вхід час від часу",
    ),
    "securityPolicyOff": MessageLookupByLibrary.simpleMessage("вимкнено"),
    "securityPolicyOn": MessageLookupByLibrary.simpleMessage("увімкнено"),
    "securityPolicyPassword": m459,
    "securityPolicySignIn": m460,
    "securityPolicySignInNoDays": m461,
    "securityRemove": MessageLookupByLibrary.simpleMessage("Видалити"),
    "securityRemoved": MessageLookupByLibrary.simpleMessage(
      "видалено · входить лише з паролем",
    ),
    "securityRemovedBy": m462,
    "securitySignOutAll": MessageLookupByLibrary.simpleMessage("Вийти всюди"),
    "securitySignOutAllNote": m463,
    "securitySignedOut": MessageLookupByLibrary.simpleMessage("вийшов"),
    "securityThisDevice": MessageLookupByLibrary.simpleMessage("цей пристрій"),
    "securityTitle": MessageLookupByLibrary.simpleMessage("Безпека"),
    "securityTurnOff": MessageLookupByLibrary.simpleMessage("Вимкнути"),
    "securityTurnOn": MessageLookupByLibrary.simpleMessage("Увімкнути"),
    "securityUnlockDesc": m464,
    "securityUnlockOffDesc": m465,
    "securityUsedNow": MessageLookupByLibrary.simpleMessage(
      "використано зараз",
    ),
    "seeLinks": MessageLookupByLibrary.simpleMessage("див. Лінки"),
    "seenAgo": m466,
    "seenNow": MessageLookupByLibrary.simpleMessage("зараз"),
    "selectANode": MessageLookupByLibrary.simpleMessage(
      "Оберіть вузол у дереві.",
    ),
    "sessionExpired": MessageLookupByLibrary.simpleMessage("Сесія завершилася"),
    "setLogLevel": m467,
    "setLogLevelNote": MessageLookupByLibrary.simpleMessage(
      "Діє одразу, без перезапуску. Готується разом з іншими змінами.",
    ),
    "setPassword": MessageLookupByLibrary.simpleMessage("Задати пароль"),
    "setPasswordNote": MessageLookupByLibrary.simpleMessage(
      "Відкриті сесії лишаються до завершення.",
    ),
    "setPoll": MessageLookupByLibrary.simpleMessage("Задати опитування…"),
    "setRoles": MessageLookupByLibrary.simpleMessage("Задати ролі"),
    "setRolesNote": MessageLookupByLibrary.simpleMessage(
      "Ролі визначають, що доступно (див. Дозволи).",
    ),
    "setSecret": MessageLookupByLibrary.simpleMessage("Зберегти"),
    "setValue": MessageLookupByLibrary.simpleMessage("Задати значення"),
    "showAnswer": MessageLookupByLibrary.simpleMessage("Показати"),
    "showArgs": MessageLookupByLibrary.simpleMessage("Показати аргументи"),
    "showPassword": MessageLookupByLibrary.simpleMessage("Показати пароль"),
    "showSteps": MessageLookupByLibrary.simpleMessage("Показати кроки"),
    "signInAccountDisabled": m468,
    "signInAddHandRole": MessageLookupByLibrary.simpleMessage(
      "Додати роль вручну",
    ),
    "signInAddLdap": MessageLookupByLibrary.simpleMessage("Додати LDAP"),
    "signInAddOidc": MessageLookupByLibrary.simpleMessage(
      "Додати OpenID Connect",
    ),
    "signInAdminNote": m469,
    "signInAdminsOnly": MessageLookupByLibrary.simpleMessage(
      "Входом керують адміністратори шлюзу.",
    ),
    "signInAttrAdd": MessageLookupByLibrary.simpleMessage("Додати атрибут"),
    "signInAttrAddNote": MessageLookupByLibrary.simpleMessage(
      "Зіставте claim або атрибут каталогу з назвою, яку можуть показувати сторінки. Атрибут ніколи не дає прав.",
    ),
    "signInAttrCut": m470,
    "signInAttrRemoveNote": MessageLookupByLibrary.simpleMessage(
      "Сторінки, що його показують, нічого не покажуть на його місці. Значення одразу зникають з пам\'яті.",
    ),
    "signInAttrRemoveTitle": m471,
    "signInAttrRow": m472,
    "signInAttrRowNote": m473,
    "signInAttrSource": MessageLookupByLibrary.simpleMessage(
      "Звідки беруться атрибути",
    ),
    "signInAttrSourceNote": MessageLookupByLibrary.simpleMessage(
      "ID token або UserInfo, і хости, з яких можна брати фото.",
    ),
    "signInAttrSuggest": MessageLookupByLibrary.simpleMessage(
      "Запропонувати для постачальника",
    ),
    "signInAttrSuggestNote": MessageLookupByLibrary.simpleMessage(
      "Додає звичайні рядки постачальника. Вилучіть рядки, які вам не потрібні.",
    ),
    "signInAttrsFrom": m474,
    "signInAttrsMemory": MessageLookupByLibrary.simpleMessage(
      "Значення зберігаються лише в пам\'яті. Після перезапуску вони знову читаються в постачальника.",
    ),
    "signInAttrsNone": MessageLookupByLibrary.simpleMessage("не зіставлено"),
    "signInBusy": MessageLookupByLibrary.simpleMessage(
      "Зміна ще надсилається.",
    ),
    "signInCaSet": MessageLookupByLibrary.simpleMessage(
      "закріплено власний CA",
    ),
    "signInCaSystem": MessageLookupByLibrary.simpleMessage(
      "системні кореневі сертифікати",
    ),
    "signInCheck": MessageLookupByLibrary.simpleMessage("Перевірити"),
    "signInCheckPerson": MessageLookupByLibrary.simpleMessage(
      "Перевірити людину",
    ),
    "signInCheckPersonFooter": MessageLookupByLibrary.simpleMessage(
      "Вимкнули в корпоративному каталозі? Сеанси завершаться під час наступної перевірки або одразу — через «Вийти всюди».",
    ),
    "signInCheckPersonNote": MessageLookupByLibrary.simpleMessage(
      "Звідки їхні ролі — станом на останній вхід.",
    ),
    "signInCheckedAgain": m475,
    "signInClaims": m476,
    "signInColGroups": MessageLookupByLibrary.simpleMessage("Привʼязані групи"),
    "signInColKind": MessageLookupByLibrary.simpleMessage("Тип"),
    "signInColSecret": MessageLookupByLibrary.simpleMessage("Секрет"),
    "signInContinueWith": m477,
    "signInCopyRedirect": MessageLookupByLibrary.simpleMessage(
      "Скопіювати redirect URI",
    ),
    "signInCopyRedirectNote": MessageLookupByLibrary.simpleMessage(
      "Додайте його в реєстрацію застосунку в IdP.",
    ),
    "signInDecline": MessageLookupByLibrary.simpleMessage("Відхилити"),
    "signInDirectoryDown": m478,
    "signInDirectoryDownIn": m479,
    "signInDirectoryDownTitle": m480,
    "signInDirectoryOf": m481,
    "signInDiscovery": m482,
    "signInDropHandRole": m483,
    "signInEdit": MessageLookupByLibrary.simpleMessage("Змінити спосіб"),
    "signInEditNote": MessageLookupByLibrary.simpleMessage(
      "Усі рядки, крім секрету. Зберігається одразу; config, потрапляє в аудит.",
    ),
    "signInFieldAttrField": MessageLookupByLibrary.simpleMessage(
      "Поле claim-об\'єкта (OIDC)",
    ),
    "signInFieldAttrFrom": MessageLookupByLibrary.simpleMessage(
      "Звідки (claim або атрибут)",
    ),
    "signInFieldAttrName": MessageLookupByLibrary.simpleMessage(
      "Назва (a-z, 0-9, _)",
    ),
    "signInFieldAttrPreset": MessageLookupByLibrary.simpleMessage(
      "Постачальник",
    ),
    "signInFieldAttrSource": MessageLookupByLibrary.simpleMessage("Читати з"),
    "signInFieldAttrTransform": MessageLookupByLibrary.simpleMessage(
      "Перетворення",
    ),
    "signInFieldAttrType": MessageLookupByLibrary.simpleMessage("Тип"),
    "signInFieldFor": MessageLookupByLibrary.simpleMessage("На"),
    "signInFieldPictureHosts": MessageLookupByLibrary.simpleMessage(
      "Хости фото",
    ),
    "signInFieldRole": MessageLookupByLibrary.simpleMessage("Роль"),
    "signInFilterDefault": MessageLookupByLibrary.simpleMessage(
      "типовий фільтр шлюзу (коротке імʼя або імʼя@домен)",
    ),
    "signInFilterHint": MessageLookupByLibrary.simpleMessage(
      "Порожньо: типовий, що знаходить olena.k та olena.k@corp.example.",
    ),
    "signInFor1Day": MessageLookupByLibrary.simpleMessage("1 день"),
    "signInFor30Days": MessageLookupByLibrary.simpleMessage("30 днів"),
    "signInFor7Days": MessageLookupByLibrary.simpleMessage("7 днів"),
    "signInFromFile": MessageLookupByLibrary.simpleMessage(
      "Цей спосіб задано у wyrmd.json5; змінюйте його там.",
    ),
    "signInFromFilePill": MessageLookupByLibrary.simpleMessage("з wyrmd.json5"),
    "signInGive": MessageLookupByLibrary.simpleMessage("Надати"),
    "signInGiveFor": MessageLookupByLibrary.simpleMessage("на"),
    "signInGiveRole": MessageLookupByLibrary.simpleMessage("Надати роль"),
    "signInGroupAttrs": MessageLookupByLibrary.simpleMessage("Атрибути"),
    "signInGroupConnection": MessageLookupByLibrary.simpleMessage("Зʼєднання"),
    "signInGroupMap": MessageLookupByLibrary.simpleMessage(
      "Групи → ролі · читаються під час кожного входу",
    ),
    "signInGroupTest": MessageLookupByLibrary.simpleMessage("Перевірка"),
    "signInGroupsMember": MessageLookupByLibrary.simpleMessage(
      "групи, де людина є member",
    ),
    "signInGroupsMemberOf": MessageLookupByLibrary.simpleMessage(
      "з memberOf людини",
    ),
    "signInGroupsNested": MessageLookupByLibrary.simpleMessage(
      "також вкладені групи",
    ),
    "signInGroupsOf": m484,
    "signInHandRole": m485,
    "signInHintDirectory": MessageLookupByLibrary.simpleMessage(
      "Ваше ім’я для входу у Windows, з доменом або без нього.",
    ),
    "signInHintLocal": m486,
    "signInHintLocalAdmins": m487,
    "signInIdpDown": m488,
    "signInKindLdap": MessageLookupByLibrary.simpleMessage("LDAP"),
    "signInKindLocal": MessageLookupByLibrary.simpleMessage(
      "Локальний обліковий запис",
    ),
    "signInKindLocalAdmin": MessageLookupByLibrary.simpleMessage(
      "Локальний адміністратор",
    ),
    "signInKindOidc": MessageLookupByLibrary.simpleMessage("OpenID Connect"),
    "signInLastSignIn": m489,
    "signInLoading": MessageLookupByLibrary.simpleMessage(
      "Читаємо способи входу…",
    ),
    "signInLocalAdmins": MessageLookupByLibrary.simpleMessage(
      "Лише адміністратори (типово, коли є корпоративний спосіб)",
    ),
    "signInLocalAdminsNote": MessageLookupByLibrary.simpleMessage(
      "Локальні записи з роллю admin і далі входять; решта користується корпоративним входом. Лишіть на випадок, коли немає інтернету чи каталогу.",
    ),
    "signInLocalEveryone": MessageLookupByLibrary.simpleMessage(
      "Усі, хто має локальний запис",
    ),
    "signInLocalEveryoneNote": MessageLookupByLibrary.simpleMessage(
      "Локальні записи працюють поряд із корпоративним входом. Зручно на час переходу.",
    ),
    "signInLocalLink": MessageLookupByLibrary.simpleMessage(
      "Локальний обліковий запис",
    ),
    "signInLocalLinkAdmin": MessageLookupByLibrary.simpleMessage(
      "Обліковий запис локального адміністратора",
    ),
    "signInLocalNobody": MessageLookupByLibrary.simpleMessage("Ніхто"),
    "signInLocalNobodyNote": MessageLookupByLibrary.simpleMessage(
      "Потрібен каталог у мережі обʼєкта, який відповідає.",
    ),
    "signInLocalNobodyRefused": MessageLookupByLibrary.simpleMessage(
      "Спершу додайте спосіб LDAP: сам вхід через браузер без інтернету заблокує всіх.",
    ),
    "signInLocalNobodyWarning": m490,
    "signInLocalNotAllowed": m491,
    "signInLocalTitle": MessageLookupByLibrary.simpleMessage(
      "Хто може входити з локальним записом",
    ),
    "signInLocalUser": MessageLookupByLibrary.simpleMessage(
      "Локальний користувач",
    ),
    "signInMapEdit": m492,
    "signInMapGroup": MessageLookupByLibrary.simpleMessage("Привʼязати групу"),
    "signInMapGroupField": MessageLookupByLibrary.simpleMessage(
      "Група (назва або id)",
    ),
    "signInMapNote": MessageLookupByLibrary.simpleMessage(
      "Немає привʼязаної групи → немає ролі; людина може попросити (Запити).",
    ),
    "signInMapRemoveChoice": MessageLookupByLibrary.simpleMessage(
      "без ролі (прибрати рядок)",
    ),
    "signInMapRow": m493,
    "signInMethodsNote": MessageLookupByLibrary.simpleMessage(
      "Виберіть спосіб, щоб побачити його рядки, перевірити й привʼязати групи.",
    ),
    "signInMethodsTitle": MessageLookupByLibrary.simpleMessage("Способи входу"),
    "signInNameClash": m494,
    "signInNewer": m495,
    "signInNoEnd": MessageLookupByLibrary.simpleMessage("без кінця"),
    "signInNoMethods": MessageLookupByLibrary.simpleMessage(
      "Корпоративного входу ще немає. Додайте OpenID Connect або LDAP.",
    ),
    "signInNoPublicUrl": MessageLookupByLibrary.simpleMessage(
      "Шлюз ще не має публічної адреси (gateway.public_url).",
    ),
    "signInNoRequests": MessageLookupByLibrary.simpleMessage(
      "Ніхто не просить доступу.",
    ),
    "signInNoRoles": MessageLookupByLibrary.simpleMessage("жодної ролі"),
    "signInNote": m496,
    "signInNoteLocal": MessageLookupByLibrary.simpleMessage(
      "локальні облікові записи",
    ),
    "signInNoteLocalAdmins": MessageLookupByLibrary.simpleMessage(
      "локальні адміністратори",
    ),
    "signInOffPill": MessageLookupByLibrary.simpleMessage("вимкнено"),
    "signInOffTag": MessageLookupByLibrary.simpleMessage("вимкнено"),
    "signInOpenAgain": MessageLookupByLibrary.simpleMessage(
      "Відкрити браузер ще раз",
    ),
    "signInOrPassword": MessageLookupByLibrary.simpleMessage("або з паролем"),
    "signInPersonByHand": MessageLookupByLibrary.simpleMessage("Додано вручну"),
    "signInPersonEffective": MessageLookupByLibrary.simpleMessage("Чинні"),
    "signInPersonFromGroups": MessageLookupByLibrary.simpleMessage("З груп"),
    "signInPersonGroups": MessageLookupByLibrary.simpleMessage("Групи"),
    "signInPersonName": MessageLookupByLibrary.simpleMessage("Імʼя"),
    "signInPersonSource": MessageLookupByLibrary.simpleMessage("Джерело"),
    "signInPictureHostsHint": MessageLookupByLibrary.simpleMessage(
      "Один https-хост на рядок. Немає: фото не завантажується.",
    ),
    "signInPictureHostsNone": MessageLookupByLibrary.simpleMessage(
      "немає: фото не завантажується",
    ),
    "signInQuoted": m497,
    "signInReachesSys": MessageLookupByLibrary.simpleMessage("досягає sys"),
    "signInRecheck": m498,
    "signInRemove": MessageLookupByLibrary.simpleMessage("Видалити спосіб"),
    "signInRemoveNote": MessageLookupByLibrary.simpleMessage(
      "Хто входив через нього, зберігає запис, але більше не зможе увійти.",
    ),
    "signInRemoveTitle": m499,
    "signInReplaceNote": MessageLookupByLibrary.simpleMessage(
      "Задається одразу й запечатується на шлюзі; більше не показується.",
    ),
    "signInReplacePassword": MessageLookupByLibrary.simpleMessage(
      "Замінити пароль",
    ),
    "signInReplaceSecret": MessageLookupByLibrary.simpleMessage(
      "Замінити секрет клієнта",
    ),
    "signInRequestDeclined": m500,
    "signInRequestExpired": MessageLookupByLibrary.simpleMessage(
      "Ніхто не відповів за 7 днів",
    ),
    "signInRequestGiven": m501,
    "signInRequestsNote": MessageLookupByLibrary.simpleMessage(
      "Роль, надана тут, додається вручну: вона лишається, коли групи людини змінюються, до обраної дати або доки ви її не приберете. Запит без відповіді завершується через 7 днів; людина може попросити знову.",
    ),
    "signInRequestsTitle": m502,
    "signInRowAttrs": MessageLookupByLibrary.simpleMessage("Атрибути"),
    "signInRowBindDn": MessageLookupByLibrary.simpleMessage(
      "Службовий обліковий запис",
    ),
    "signInRowBindPassword": MessageLookupByLibrary.simpleMessage(
      "Його пароль",
    ),
    "signInRowCa": MessageLookupByLibrary.simpleMessage("CA"),
    "signInRowCaPem": MessageLookupByLibrary.simpleMessage(
      "Сертифікат CA (PEM)",
    ),
    "signInRowClaims": MessageLookupByLibrary.simpleMessage("Claims"),
    "signInRowClientId": MessageLookupByLibrary.simpleMessage("Client ID"),
    "signInRowGroupBase": MessageLookupByLibrary.simpleMessage("База груп"),
    "signInRowGroups": MessageLookupByLibrary.simpleMessage("Групи"),
    "signInRowGroupsBy": MessageLookupByLibrary.simpleMessage(
      "Як читати групи",
    ),
    "signInRowGroupsClaim": MessageLookupByLibrary.simpleMessage("Claim груп"),
    "signInRowId": MessageLookupByLibrary.simpleMessage("Ідентифікатор"),
    "signInRowIssuer": MessageLookupByLibrary.simpleMessage("Видавець"),
    "signInRowLabel": MessageLookupByLibrary.simpleMessage("Назва"),
    "signInRowNameClaim": MessageLookupByLibrary.simpleMessage("Claim імені"),
    "signInRowNested": MessageLookupByLibrary.simpleMessage("Вкладені групи"),
    "signInRowPictureHosts": MessageLookupByLibrary.simpleMessage("Хости фото"),
    "signInRowReauthDays": MessageLookupByLibrary.simpleMessage(
      "Входити знову кожні, днів",
    ),
    "signInRowRecheck": MessageLookupByLibrary.simpleMessage("Перевірка"),
    "signInRowRecheckH": MessageLookupByLibrary.simpleMessage(
      "Перевіряти знову кожні, годин",
    ),
    "signInRowRedirect": MessageLookupByLibrary.simpleMessage("Redirect URI"),
    "signInRowScopes": MessageLookupByLibrary.simpleMessage("Scopes"),
    "signInRowSecret": MessageLookupByLibrary.simpleMessage("Секрет клієнта"),
    "signInRowServers": MessageLookupByLibrary.simpleMessage(
      "Сервери, по порядку",
    ),
    "signInRowTimeout": MessageLookupByLibrary.simpleMessage("Тайм-аут"),
    "signInRowTimeoutS": MessageLookupByLibrary.simpleMessage(
      "Тайм-аут на сервер, секунд",
    ),
    "signInRowTls": MessageLookupByLibrary.simpleMessage("TLS"),
    "signInRowUserBase": MessageLookupByLibrary.simpleMessage(
      "База користувачів",
    ),
    "signInRowUserFilter": MessageLookupByLibrary.simpleMessage(
      "Фільтр пошуку",
    ),
    "signInSecretNotSet": MessageLookupByLibrary.simpleMessage("не задано"),
    "signInSecretSet": m503,
    "signInSecretSetNoDate": MessageLookupByLibrary.simpleMessage("задано"),
    "signInServersHint": MessageLookupByLibrary.simpleMessage(
      "По одному в рядку: ldaps://dc1.corp.example",
    ),
    "signInSignOutConfirm": MessageLookupByLibrary.simpleMessage("Завершити"),
    "signInSignOutEverywhere": MessageLookupByLibrary.simpleMessage(
      "Вийти всюди",
    ),
    "signInSignOutNote": MessageLookupByLibrary.simpleMessage(
      "Усі сеанси цієї людини завершаться зараз, на всіх пристроях.",
    ),
    "signInSignOutTitle": m504,
    "signInSourceLocal": MessageLookupByLibrary.simpleMessage(
      "локальний запис",
    ),
    "signInSsoCancelled": MessageLookupByLibrary.simpleMessage(
      "Вхід у браузері скасовано. Нічого не відкрито.",
    ),
    "signInSsoNoAnswer": m505,
    "signInSsoRefused": m506,
    "signInStepBind": MessageLookupByLibrary.simpleMessage(
      "Вхід службового запису",
    ),
    "signInStepClientSecret": MessageLookupByLibrary.simpleMessage(
      "Секрет клієнта",
    ),
    "signInStepConnect": MessageLookupByLibrary.simpleMessage("Зʼєднання"),
    "signInStepDiscovery": MessageLookupByLibrary.simpleMessage("Discovery"),
    "signInStepFind": MessageLookupByLibrary.simpleMessage("Пошук користувача"),
    "signInStepGroups": MessageLookupByLibrary.simpleMessage("Читання груп"),
    "signInStepKeys": MessageLookupByLibrary.simpleMessage("Ключі підпису"),
    "signInStepRedirectUri": MessageLookupByLibrary.simpleMessage(
      "Redirect URI",
    ),
    "signInStepTime": m507,
    "signInStepUserBind": MessageLookupByLibrary.simpleMessage(
      "Вхід від імені користувача",
    ),
    "signInTestAsYou": MessageLookupByLibrary.simpleMessage(
      "Увійти як ви для перевірки",
    ),
    "signInTestAsYouNote": MessageLookupByLibrary.simpleMessage(
      "Відкриває браузер; ваш сеанс не змінюється.",
    ),
    "signInTestAttrs": MessageLookupByLibrary.simpleMessage(
      "Атрибути за зіставленням",
    ),
    "signInTestClaims": MessageLookupByLibrary.simpleMessage(
      "Claims в ID token",
    ),
    "signInTestConnection": MessageLookupByLibrary.simpleMessage(
      "Перевірити зʼєднання",
    ),
    "signInTestConnectionNote": MessageLookupByLibrary.simpleMessage(
      "Перевіряє всі кроки, які шлюз може зробити без людини.",
    ),
    "signInTestNames": MessageLookupByLibrary.simpleMessage("Атрибути запису"),
    "signInTestOf": m508,
    "signInTestPartly": m509,
    "signInTestPassword": MessageLookupByLibrary.simpleMessage(
      "Пароль (необовʼязково)",
    ),
    "signInTestUser": MessageLookupByLibrary.simpleMessage(
      "Перевірити з користувачем",
    ),
    "signInTestUserNote": MessageLookupByLibrary.simpleMessage(
      "Імʼя та, за бажанням, пароль — щоб перевірити і вхід.",
    ),
    "signInTimeout": m510,
    "signInTurnOff": MessageLookupByLibrary.simpleMessage("Вимкнути спосіб"),
    "signInTurnOffConfirm": MessageLookupByLibrary.simpleMessage("Вимкнути"),
    "signInTurnOffNote": MessageLookupByLibrary.simpleMessage(
      "Його кнопка зникне зі сторінки входу, а люди, що увійшли через нього, вийдуть. Спосіб, його групи і секрет залишаться.",
    ),
    "signInTurnOffTitle": m511,
    "signInTurnOn": MessageLookupByLibrary.simpleMessage("Увімкнути спосіб"),
    "signInTurnOnNote": MessageLookupByLibrary.simpleMessage(
      "Його кнопка повернеться на сторінку входу.",
    ),
    "signInUntil": m512,
    "signInUse": m513,
    "signInUserOf": m514,
    "signInWaitAccepted": m515,
    "signInWaitIdp": m516,
    "signInWaitNote": m517,
    "signInWaitOpened": m518,
    "signInWaitSession": m519,
    "signInWaitTitle": MessageLookupByLibrary.simpleMessage(
      "Завершіть вхід у браузері",
    ),
    "signInWayLocal": MessageLookupByLibrary.simpleMessage(
      "локальний обліковий запис",
    ),
    "signInWayLocalAdmin": MessageLookupByLibrary.simpleMessage(
      "обліковий запис локального адміністратора",
    ),
    "signInWayPassword": m520,
    "signInWouldGet": m521,
    "signOut": MessageLookupByLibrary.simpleMessage("Вийти"),
    "signingIn": MessageLookupByLibrary.simpleMessage("Вхід…"),
    "siteRelayedBelow": MessageLookupByLibrary.simpleMessage(
      "Сайт, ретрансльований нижче",
    ),
    "sitesAround": m522,
    "sitesSubtitle": m523,
    "sizeBytes": m524,
    "sizeChars": m525,
    "sizeColumns": m526,
    "sizeItems": m527,
    "sizeKeys": m528,
    "sizeLines": m529,
    "sizeRows": m530,
    "stage": MessageLookupByLibrary.simpleMessage("Підготувати"),
    "stagedActionNote": MessageLookupByLibrary.simpleMessage(
      "«Підготувати» додає дію до перегляду разом з іншими змінами.",
    ),
    "stagedChanges": m531,
    "stagedNote": MessageLookupByLibrary.simpleMessage(
      "Нічого не записується, доки ви не застосуєте. Кожна зміна виконується з вашими правами.",
    ),
    "stagedWas": m532,
    "stale": MessageLookupByLibrary.simpleMessage("застаріле"),
    "staleAway": m533,
    "staleAwayNoAge": m534,
    "staleCached": m535,
    "standbyAnswersAt": MessageLookupByLibrary.simpleMessage(
      "Його резервний gateway відповідає на",
    ),
    "standbyGateway": MessageLookupByLibrary.simpleMessage("Резервний gateway"),
    "standbyIs": m536,
    "stateConnected": MessageLookupByLibrary.simpleMessage("Під’єднано"),
    "stateFailed": MessageLookupByLibrary.simpleMessage("Збій"),
    "stateInstalled": MessageLookupByLibrary.simpleMessage("Встановлено"),
    "stateOffline": MessageLookupByLibrary.simpleMessage("Офлайн"),
    "stateStarting": MessageLookupByLibrary.simpleMessage("Запускається"),
    "stateStopped": MessageLookupByLibrary.simpleMessage("Зупинено"),
    "stateStopping": MessageLookupByLibrary.simpleMessage("Зупиняється"),
    "stateUnknown": MessageLookupByLibrary.simpleMessage("невідомо"),
    "stateWaiting": MessageLookupByLibrary.simpleMessage("Чекає"),
    "stepBring": MessageLookupByLibrary.simpleMessage("Принести"),
    "stepByAgent": MessageLookupByLibrary.simpleMessage(
      "виконується ключем агента: у цьому режимі людина для нього не потрібна, і його не можна пропустити",
    ),
    "stepCheck": MessageLookupByLibrary.simpleMessage("Перевірка"),
    "stepChecking": MessageLookupByLibrary.simpleMessage(
      "Перевірка користувача і пароля",
    ),
    "stepChoose": MessageLookupByLibrary.simpleMessage("Вибір"),
    "stepInstall": MessageLookupByLibrary.simpleMessage("Встановлення"),
    "stepLeftOut": MessageLookupByLibrary.simpleMessage(
      "пропущено: не виконається",
    ),
    "stepOf": m537,
    "stepReaching": m538,
    "stepReading": MessageLookupByLibrary.simpleMessage(
      "Читання вашої ролі та сайтів",
    ),
    "stepSkippedNeeds": m539,
    "stepUpAddUser": m540,
    "stepUpAddViewer": m541,
    "stepUpChange": m542,
    "stepUpConfirm": MessageLookupByLibrary.simpleMessage("Підтвердити"),
    "stepUpConfirmWith": m543,
    "stepUpDevice": m544,
    "stepUpDisableUser": m545,
    "stepUpDisableViewer": m546,
    "stepUpEnableUser": m547,
    "stepUpEnableViewer": m548,
    "stepUpKeyGone": m549,
    "stepUpLead": m550,
    "stepUpPasswordOnly": m551,
    "stepUpRefused": m552,
    "stepUpRemoveDevice": MessageLookupByLibrary.simpleMessage(
      "вилучити пристрій",
    ),
    "stepUpRemoveUser": m553,
    "stepUpRemoveViewer": m554,
    "stepUpSet": m555,
    "stepUpSetPassword": m556,
    "stepUpSetRoles": m557,
    "stepUpStopped": m558,
    "stepUpTitle": MessageLookupByLibrary.simpleMessage(
      "Підтвердіть, що це ви",
    ),
    "stepUpWaiting": m559,
    "stepWhere": MessageLookupByLibrary.simpleMessage("Де працює"),
    "stopRecording": MessageLookupByLibrary.simpleMessage("Припинити запис"),
    "stoppedAt": m560,
    "stoppedAtCode": m561,
    "stoppedNote": m562,
    "studioAbout": m563,
    "studioSignedInHere": MessageLookupByLibrary.simpleMessage(
      "Studio увійшла сюди",
    ),
    "studioVersion": m564,
    "suggestPick": MessageLookupByLibrary.simpleMessage("Вибрати значення"),
    "sysActiveNote": MessageLookupByLibrary.simpleMessage(
      "Обслуговує лінки, потоки, шлюз і сусідів. Відповідає на `sys/replication/**` для свого резерву.",
    ),
    "sysAdminOnly": MessageLookupByLibrary.simpleMessage("sys/**, лише admin"),
    "sysArbiterLease": MessageLookupByLibrary.simpleMessage("Оренда арбітра"),
    "sysAround": MessageLookupByLibrary.simpleMessage("Близько (UTC)"),
    "sysAroundBad": MessageLookupByLibrary.simpleMessage(
      "Введіть час як гг:хх або гг:хх:сс.",
    ),
    "sysAroundClear": MessageLookupByLibrary.simpleMessage("Показати весь час"),
    "sysAroundHint": MessageLookupByLibrary.simpleMessage("гг:хх:сс"),
    "sysAttnAcl": m565,
    "sysAttnAclDetail": m566,
    "sysAttnBehind": m567,
    "sysAttnBehindDetail": m568,
    "sysAttnBehindPlain": MessageLookupByLibrary.simpleMessage(
      "standby_lag більший за 0: перемикання зараз втратить записи",
    ),
    "sysAttnBroker": m569,
    "sysAttnBrokerPlain": MessageLookupByLibrary.simpleMessage("Нижчий брокер"),
    "sysAttnBrokerRelays": m570,
    "sysAttnFork": MessageLookupByLibrary.simpleMessage(
      "Резерв відклав розгалуження",
    ),
    "sysAttnLinkDetail": m571,
    "sysAttnLinkFailed": m572,
    "sysAttnNoStandby": MessageLookupByLibrary.simpleMessage(
      "За цим брокером не слідує резерв",
    ),
    "sysAttnNoStandbyDetail": MessageLookupByLibrary.simpleMessage(
      "standby_connected дорівнює 0",
    ),
    "sysAttnNotRead": m573,
    "sysAttnOpenAudit": MessageLookupByLibrary.simpleMessage(
      "Відкрити Аудит ›",
    ),
    "sysAttnOpenAvail": MessageLookupByLibrary.simpleMessage(
      "Відкрити Доступність ›",
    ),
    "sysAttnOpenLinks": MessageLookupByLibrary.simpleMessage(
      "Відкрити в Лінках ›",
    ),
    "sysAttnOpenQuarantine": MessageLookupByLibrary.simpleMessage(
      "Відкрити Карантин ›",
    ),
    "sysAttnOpenRequests": MessageLookupByLibrary.simpleMessage(
      "Відкрити Запити ›",
    ),
    "sysAttnOpenSites": MessageLookupByLibrary.simpleMessage(
      "Відкрити в Сайтах ›",
    ),
    "sysAttnQuarantine": m574,
    "sysAttnQuarantineDetail": m575,
    "sysAttnQuarantineSince": m576,
    "sysAttnRequests": m577,
    "sysAttnRequestsDetail": MessageLookupByLibrary.simpleMessage(
      "Увійшли обліковим записом компанії й ще не мають ролі; чекають відповіді",
    ),
    "sysBackup": MessageLookupByLibrary.simpleMessage(
      "Резервна копія та відновлення",
    ),
    "sysBackupNote": m578,
    "sysBackupNoteNoSize": MessageLookupByLibrary.simpleMessage(
      "Усе, чим володіє брокер, лежить у його `data_dir`. Studio не робить резервних копій: вони містять ключі сайту, їх роблять на хості. Кроки, готові до копіювання:",
    ),
    "sysBackupWarning": MessageLookupByLibrary.simpleMessage(
      "Резервна копія містить CA сайту і ключ шлюзу: хто її читає, той адміністратор. Зашифруйте її і тримайте там, де читати можуть лише адміністратори брокера.",
    ),
    "sysBannerBehind": MessageLookupByLibrary.simpleMessage("Резерв відстає"),
    "sysBannerBoth": MessageLookupByLibrary.simpleMessage(
      "Резерв відстає і відклав розгалуження",
    ),
    "sysBannerFork": MessageLookupByLibrary.simpleMessage(
      "Резерв відклав розгалуження",
    ),
    "sysBannerForks": m579,
    "sysBannerLag": m580,
    "sysBrokerAll": MessageLookupByLibrary.simpleMessage("брокер (усе)"),
    "sysBrokerLogLevel": MessageLookupByLibrary.simpleMessage(
      "Рівень журналу брокера",
    ),
    "sysBytes": MessageLookupByLibrary.simpleMessage("Байти"),
    "sysCaNotSaved": MessageLookupByLibrary.simpleMessage(
      "Сертифікат CA не збережено",
    ),
    "sysCaSaved": m581,
    "sysClear": m582,
    "sysClearAsk": MessageLookupByLibrary.simpleMessage(
      "Очистити ці від’єднані лінки?",
    ),
    "sysClearAskBody": m583,
    "sysClearBoard": m584,
    "sysClearConfirm": MessageLookupByLibrary.simpleMessage("Очистити"),
    "sysClearFooter": MessageLookupByLibrary.simpleMessage(
      "`sys/~act/clear_conns` · config · питає перед запуском",
    ),
    "sysClearNone": MessageLookupByLibrary.simpleMessage(
      "Очистити від’єднані лінки…",
    ),
    "sysClearOne": MessageLookupByLibrary.simpleMessage(
      "Очистити 1 від’єднаний лінк…",
    ),
    "sysCleared": m585,
    "sysClearedNone": MessageLookupByLibrary.simpleMessage(
      "Брокер не вилучив жодного лінка.",
    ),
    "sysCmdBackup": MessageLookupByLibrary.simpleMessage(
      "Резервна копія (брокер зупинено)",
    ),
    "sysCmdBackupNote": MessageLookupByLibrary.simpleMessage(
      "Узгоджено й найпростіше. Зі знімком файлової системи (LVM, btrfs, ZFS) брокер може працювати далі.",
    ),
    "sysCmdCheck": MessageLookupByLibrary.simpleMessage(
      "Перед перезапуском зі зміненим файлом",
    ),
    "sysCmdCheckNote": MessageLookupByLibrary.simpleMessage(
      "Конфігурація розбирається і проходить перевірку; інакше код виходу 1.",
    ),
    "sysCmdVerify": MessageLookupByLibrary.simpleMessage("Перевірити копію"),
    "sysCmdVerifyNote": MessageLookupByLibrary.simpleMessage(
      "Перевіряє кожне сховище площини керування без запуску: CRC, ланцюг HMAC, якорі. Запустіть на відновленому data_dir перед стартом.",
    ),
    "sysCollecting": MessageLookupByLibrary.simpleMessage("Збираю…"),
    "sysCommandCopied": MessageLookupByLibrary.simpleMessage(
      "Команди скопійовано",
    ),
    "sysCopy": MessageLookupByLibrary.simpleMessage("Копіювати"),
    "sysCopyCommand": m586,
    "sysDownstream": MessageLookupByLibrary.simpleMessage("Нижчі брокери"),
    "sysElsewhere": MessageLookupByLibrary.simpleMessage(
      "Також налаштування брокера, що лежать там, де їх застосовують:",
    ),
    "sysElsewhereAccess": MessageLookupByLibrary.simpleMessage(
      "Ролі та права › Доступ",
    ),
    "sysElsewhereHistory": MessageLookupByLibrary.simpleMessage(
      "Зберігання та очищення › Історія",
    ),
    "sysElsewhereLinks": MessageLookupByLibrary.simpleMessage(
      "Допуск нових лінків › Лінки › Карантин",
    ),
    "sysElsewhereSites": MessageLookupByLibrary.simpleMessage(
      "Токени для нижчих сайтів › Сайти",
    ),
    "sysEvery5s": MessageLookupByLibrary.simpleMessage("кожні 5 с"),
    "sysFactLiveliness": MessageLookupByLibrary.simpleMessage("Живучість"),
    "sysFactSite": MessageLookupByLibrary.simpleMessage("Сайт"),
    "sysFilter": MessageLookupByLibrary.simpleMessage("Фільтр"),
    "sysFilterHint": MessageLookupByLibrary.simpleMessage(
      "текст у джерелі або повідомленні",
    ),
    "sysFlow": MessageLookupByLibrary.simpleMessage(
      "WAL, файли, сховище, історія",
    ),
    "sysForks": MessageLookupByLibrary.simpleMessage("Відкладені розгалуження"),
    "sysFrames": MessageLookupByLibrary.simpleMessage("Кадри"),
    "sysGetLog": MessageLookupByLibrary.simpleMessage("Отримати журнал"),
    "sysGroupLinks": MessageLookupByLibrary.simpleMessage("Лінки та сайти"),
    "sysGroupProcess": MessageLookupByLibrary.simpleMessage("Процес і диск"),
    "sysGuideCopied": m587,
    "sysGuideLink": MessageLookupByLibrary.simpleMessage(
      "Посібник: docs/operations.md › Warm standby ›",
    ),
    "sysHeld": MessageLookupByLibrary.simpleMessage("Що зберігає резерв"),
    "sysHeldControl": MessageLookupByLibrary.simpleMessage("Площина керування"),
    "sysHeldControlNote": MessageLookupByLibrary.simpleMessage(
      "Реєстр, визначення потоків і користувачі шлюзу: самі записи WAL, перевірені ланцюгом HMAC.",
    ),
    "sysHeldHistory": MessageLookupByLibrary.simpleMessage("Історія"),
    "sysHeldHistoryNote": MessageLookupByLibrary.simpleMessage(
      "Рядки кожної серії з журналу змін, записані у власні денні файли резерву.",
    ),
    "sysHeldSecrets": MessageLookupByLibrary.simpleMessage(
      "Секрети та дані лінків",
    ),
    "sysHeldSecretsNote": MessageLookupByLibrary.simpleMessage(
      "secrets.bin, токени лінків, data_dir лінків і пакети: запечатані частини по 1 MiB, файли до 64 MiB, вилучені, коли зникли тут.",
    ),
    "sysHeldStorage": MessageLookupByLibrary.simpleMessage("Сховище брокера"),
    "sysHeldStorageNote": MessageLookupByLibrary.simpleMessage(
      "Журнал змін сховища, застосований до власного сховища резерву (ціле дерево понад 20 000 змін).",
    ),
    "sysIn": MessageLookupByLibrary.simpleMessage("вхід"),
    "sysLag": MessageLookupByLibrary.simpleMessage("Відставання"),
    "sysLevelMore": MessageLookupByLibrary.simpleMessage("Рівень і суворіші"),
    "sysLines": MessageLookupByLibrary.simpleMessage("Рядків"),
    "sysLinkSource": m588,
    "sysLogCopied": m589,
    "sysLogInvalid": m590,
    "sysLogLevelNote": MessageLookupByLibrary.simpleMessage(
      "Потрапляє до «Переглянути й застосувати»; після застосування діє одразу, без перезапуску, і замінює `RUST_LOG`. Zenoh лишається на warn нижче trace. Значення й токени не журналюються нижче trace. Власний рівень лінка: Лінки › лінк › Журнал.",
    ),
    "sysLogNeedsConfig": MessageLookupByLibrary.simpleMessage(
      "Журнал читають із рівнем config на sys.",
    ),
    "sysLogNotSaved": MessageLookupByLibrary.simpleMessage(
      "Не вдалося зберегти журнал",
    ),
    "sysLogSaved": m591,
    "sysLogSummary": m592,
    "sysLogSummaryAround": m593,
    "sysLogSummaryNone": MessageLookupByLibrary.simpleMessage(
      "`sys/~act/get_log` · config",
    ),
    "sysMessages": MessageLookupByLibrary.simpleMessage("Повідомлення"),
    "sysMetaStarted": m594,
    "sysNeedsLook": m595,
    "sysNeedsLookNote": MessageLookupByLibrary.simpleMessage(
      "Зі значень самого брокера. Кожна картка відкриває екран, де це виправляють.",
    ),
    "sysNoLines": MessageLookupByLibrary.simpleMessage(
      "На цьому рівні рядків немає.",
    ),
    "sysNoLinesAround": m596,
    "sysNoProfiles": MessageLookupByLibrary.simpleMessage("Профілів немає."),
    "sysNoStale": MessageLookupByLibrary.simpleMessage(
      "Від’єднаних лінків немає.",
    ),
    "sysNoStandbyBody": MessageLookupByLibrary.simpleMessage(
      "`sys/standby_connected` дорівнює 0. Теплий резерв не налаштовано, або налаштований не досягає цього брокера. Якщо цей хост відмовить, сайт зупиниться, доки хост не повернеться; лінки на інших машинах перейдуть до наступної адреси, лише якщо її мають.",
    ),
    "sysNoStandbyStep1": MessageLookupByLibrary.simpleMessage(
      "1. Скопіюйте ключі на другий хост: `wyrmd keys export` тут, `wyrmd keys import` там.",
    ),
    "sysNoStandbyStep2": m597,
    "sysNoStandbyStep3": MessageLookupByLibrary.simpleMessage(
      "3. Запустіть другий хост; ця вкладка покаже його за секунду.",
    ),
    "sysNoStandbySteps": MessageLookupByLibrary.simpleMessage(
      "Щоб додати резерв (на хостах, не в Studio)",
    ),
    "sysNoStandbyTitle": MessageLookupByLibrary.simpleMessage(
      "За цим брокером не слідує жоден резерв",
    ),
    "sysNotConnected": MessageLookupByLibrary.simpleMessage("не з’єднано"),
    "sysNothing": MessageLookupByLibrary.simpleMessage(
      "Ніщо не потребує уваги.",
    ),
    "sysNothingToClear": MessageLookupByLibrary.simpleMessage(
      "Немає від’єднаних лінків для очищення",
    ),
    "sysNow": m598,
    "sysOfTotal": m599,
    "sysOpenAuditRecord": MessageLookupByLibrary.simpleMessage(
      "Відкрити запис аудиту ›",
    ),
    "sysOut": MessageLookupByLibrary.simpleMessage("вихід"),
    "sysPackages": MessageLookupByLibrary.simpleMessage("Пакети"),
    "sysProfileFile": m600,
    "sysProfileName": MessageLookupByLibrary.simpleMessage("Назва"),
    "sysProfileNameHint": MessageLookupByLibrary.simpleMessage(
      "<vendor>:<model>",
    ),
    "sysProfilePut": m601,
    "sysProfileRemoved": m602,
    "sysProfiles": MessageLookupByLibrary.simpleMessage("Профілі пристроїв"),
    "sysProfilesFooter": MessageLookupByLibrary.simpleMessage(
      "`sys/profiles` › Put Profile, Remove Profile · config",
    ),
    "sysProfilesNote": MessageLookupByLibrary.simpleMessage(
      "Моделі, які брокер віддає як `pub/<vendor>:<model>`: точки, одиниці та діапазони, що їх успадковують лінки й асистент.",
    ),
    "sysProfilesUnlisted": m603,
    "sysPulled": MessageLookupByLibrary.simpleMessage("забирає щосекунди"),
    "sysPut": MessageLookupByLibrary.simpleMessage("Додати профіль"),
    "sysPutProfile": MessageLookupByLibrary.simpleMessage("Додати профіль…"),
    "sysRecords": MessageLookupByLibrary.simpleMessage("записів"),
    "sysRemove": MessageLookupByLibrary.simpleMessage("Вилучити"),
    "sysRemoveProfile": m604,
    "sysRemoveProfileAsk": m605,
    "sysRunningActive": MessageLookupByLibrary.simpleMessage(
      "Працює · активний",
    ),
    "sysSaveLog": MessageLookupByLibrary.simpleMessage("Зберегти як .log"),
    "sysSecondsLeft": MessageLookupByLibrary.simpleMessage("с лишилось"),
    "sysSinceStart": MessageLookupByLibrary.simpleMessage("від запуску"),
    "sysSource": MessageLookupByLibrary.simpleMessage("Джерело"),
    "sysStale": MessageLookupByLibrary.simpleMessage("Від’єднані лінки"),
    "sysStaleNote": MessageLookupByLibrary.simpleMessage(
      "Лінки, допущені під час роботи, що працюють на інших машинах і зараз не з’єднані. Очищення вилучає їх із реєстру; їхні id вибувають і більше не можуть бути використані.",
    ),
    "sysStaleRow": m606,
    "sysStandbyBehind": MessageLookupByLibrary.simpleMessage(
      "Резерв · відстає",
    ),
    "sysStandbyConnected": MessageLookupByLibrary.simpleMessage(
      "Резерв з’єднано",
    ),
    "sysStandbyFollowing": MessageLookupByLibrary.simpleMessage(
      "Резерв · слідує",
    ),
    "sysStandbyNote": MessageLookupByLibrary.simpleMessage(
      "Ті самі ключі, власний `data_dir`. Перебирає роботу, лише коли цей брокер не відповідає, а свідок йому ще відповідає.",
    ),
    "sysSubAcl": MessageLookupByLibrary.simpleMessage(
      "від запуску маршрутизатора · відкрити Аудит",
    ),
    "sysSubAudit": MessageLookupByLibrary.simpleMessage(
      "хто що зробив · відкрити Аудит",
    ),
    "sysSubCpu": MessageLookupByLibrary.simpleMessage("100 = одне ядро"),
    "sysSubData": m607,
    "sysSubDisk": MessageLookupByLibrary.simpleMessage(
      "на файловій системі data_dir",
    ),
    "sysSubFollows": MessageLookupByLibrary.simpleMessage(
      "слідує за цим брокером через з’єднання сусідів",
    ),
    "sysSubForks": MessageLookupByLibrary.simpleMessage(
      "після усуненого розколу · аудит standby_forked",
    ),
    "sysSubForksNone": MessageLookupByLibrary.simpleMessage(
      "жодного розколу від запуску брокера",
    ),
    "sysSubLag": MessageLookupByLibrary.simpleMessage(
      "ще не на резерві: перемикання зараз їх втратить",
    ),
    "sysSubLagNone": MessageLookupByLibrary.simpleMessage(
      "резерв має всі записи реєстру",
    ),
    "sysSubLease": MessageLookupByLibrary.simpleMessage(
      "поновлює арбітр оренди",
    ),
    "sysSubLeaseLate": MessageLookupByLibrary.simpleMessage(
      "поновлюється пізно: перевірте хост арбітра",
    ),
    "sysSubLinkFailed": m608,
    "sysSubMemory": MessageLookupByLibrary.simpleMessage("резидентна"),
    "sysSubNoArbiter": MessageLookupByLibrary.simpleMessage(
      "арбітра не налаштовано",
    ),
    "sysSubOpenHistory": MessageLookupByLibrary.simpleMessage(
      "відкрити Історію",
    ),
    "sysSubOpenLinks": MessageLookupByLibrary.simpleMessage("відкрити Лінки"),
    "sysSubOpenQuarantine": MessageLookupByLibrary.simpleMessage(
      "відкрити Карантин",
    ),
    "sysSubOpenSites": MessageLookupByLibrary.simpleMessage("відкрити Сайти"),
    "sysSubPackages": MessageLookupByLibrary.simpleMessage(
      "встановлені пакети лінків",
    ),
    "sysSubPeer": m609,
    "sysSubSessions": MessageLookupByLibrary.simpleMessage(
      "мережеві сесії; користувачів шлюзу не враховано",
    ),
    "sysSubWaits": m610,
    "sysTabAvailability": MessageLookupByLibrary.simpleMessage("Доступність"),
    "sysTabLog": MessageLookupByLibrary.simpleMessage("Журнал"),
    "sysTabMaintenance": MessageLookupByLibrary.simpleMessage("Обслуговування"),
    "sysTabOverview": MessageLookupByLibrary.simpleMessage("Огляд"),
    "sysTabsLabel": MessageLookupByLibrary.simpleMessage("Розділи системи"),
    "sysThisActive": MessageLookupByLibrary.simpleMessage(
      "Цей брокер · активний",
    ),
    "sysThisBroker": MessageLookupByLibrary.simpleMessage("Цей брокер"),
    "sysTraffic": MessageLookupByLibrary.simpleMessage("Трафік маршрутизатора"),
    "sysTrafficDescribe": m611,
    "sysTrafficNote": MessageLookupByLibrary.simpleMessage(
      "Зібрано зі значень `sys`, поки Studio відкрито (брокер не зберігає їхньої історії). Лише мережеві сесії: вбудовані лінки та користувачі шлюзу працюють усередині процесу, їх не враховано.",
    ),
    "sysUnitConnected": MessageLookupByLibrary.simpleMessage("з’єднано"),
    "sysUnreachable": MessageLookupByLibrary.simpleMessage("Недосяжний"),
    "sysUpstream": MessageLookupByLibrary.simpleMessage("Вищі брокери"),
    "sysWriteFailed": MessageLookupByLibrary.simpleMessage(
      "Система не записала файл. Причина є в журналі Studio.",
    ),
    "sysWriteNoAccess": MessageLookupByLibrary.simpleMessage(
      "Система не дозволяє Studio писати туди.",
    ),
    "sysWriteNoRoom": MessageLookupByLibrary.simpleMessage("Диск заповнений."),
    "systemFooter": MessageLookupByLibrary.simpleMessage(
      "wyrmd.json5 задає початковий стан; усе, що змінено тут, живе в журналі попереднього запису.",
    ),
    "tabActions": MessageLookupByLibrary.simpleMessage("Дії"),
    "tabAudit": MessageLookupByLibrary.simpleMessage("Аудит"),
    "tabContents": MessageLookupByLibrary.simpleMessage("Вміст"),
    "tabGrants": MessageLookupByLibrary.simpleMessage("Дозволи"),
    "tabHistory": MessageLookupByLibrary.simpleMessage("Історія"),
    "tabParameters": MessageLookupByLibrary.simpleMessage("Параметри"),
    "tabPoints": MessageLookupByLibrary.simpleMessage("Точки"),
    "tabSignIn": MessageLookupByLibrary.simpleMessage("Вхід"),
    "tabUsers": MessageLookupByLibrary.simpleMessage("Користувачі"),
    "tableAddColumn": MessageLookupByLibrary.simpleMessage("Додати стовпець"),
    "tableAddRow": MessageLookupByLibrary.simpleMessage("Додати рядок"),
    "tableFilter": MessageLookupByLibrary.simpleMessage("Фільтр рядків"),
    "tableFiltered": m612,
    "tableMore": MessageLookupByLibrary.simpleMessage("Ще"),
    "tableNoColumns": MessageLookupByLibrary.simpleMessage(
      "таблиця без стовпців",
    ),
    "tableNoColumnsEdit": MessageLookupByLibrary.simpleMessage(
      "Стовпців ще немає. Додай стовпець кнопкою «Додати стовпець».",
    ),
    "tableNoRows": MessageLookupByLibrary.simpleMessage("Немає рядків"),
    "tableRefusedBytes": MessageLookupByLibrary.simpleMessage(
      "Відмовлено: клітинки таблиці займають не більше 512 KiB.",
    ),
    "tableRefusedColumns": MessageLookupByLibrary.simpleMessage(
      "Відмовлено: таблиця містить не більше 128 стовпців.",
    ),
    "tableRefusedName": MessageLookupByLibrary.simpleMessage(
      "Відмовлено: назва стовпця має від 1 до 256 байтів.",
    ),
    "tableRefusedNameTaken": MessageLookupByLibrary.simpleMessage(
      "Відмовлено: у таблиці вже є стовпець з цією назвою.",
    ),
    "tableRefusedRows": MessageLookupByLibrary.simpleMessage(
      "Відмовлено: таблиця містить не більше 10 000 рядків.",
    ),
    "tableRemoveColumn": MessageLookupByLibrary.simpleMessage(
      "Видалити стовпець",
    ),
    "tableRemoveRow": MessageLookupByLibrary.simpleMessage("Видалити рядок"),
    "tableRenameColumn": MessageLookupByLibrary.simpleMessage(
      "Перейменувати стовпець",
    ),
    "tagActiveStandby": MessageLookupByLibrary.simpleMessage(
      "активний + резерв",
    ),
    "tagDownstreamOf": m613,
    "tagNeeds": m614,
    "tagNew": MessageLookupByLibrary.simpleMessage("новий"),
    "tagPlainHttp": MessageLookupByLibrary.simpleMessage("простий http"),
    "tagRunsNow": MessageLookupByLibrary.simpleMessage("виконується одразу"),
    "tagStaged": MessageLookupByLibrary.simpleMessage("готується"),
    "tagUsedBefore": MessageLookupByLibrary.simpleMessage("вже використано"),
    "taskAwaiting": MessageLookupByLibrary.simpleMessage("чекає схвалення"),
    "taskAwaitingAnswer": MessageLookupByLibrary.simpleMessage(
      "чекає на твою відповідь",
    ),
    "taskBy": m615,
    "taskDone": MessageLookupByLibrary.simpleMessage("виконано"),
    "taskFailed": MessageLookupByLibrary.simpleMessage(
      "не вдалося або зупинено",
    ),
    "taskFailedAt": m616,
    "taskListNote": m617,
    "taskNoChanges": MessageLookupByLibrary.simpleMessage("нічого не змінено"),
    "taskPlanning": MessageLookupByLibrary.simpleMessage("планує"),
    "taskReplaced": m618,
    "taskRunning": MessageLookupByLibrary.simpleMessage("виконує"),
    "thisBroker": MessageLookupByLibrary.simpleMessage("цей брокер"),
    "thisNetwork": MessageLookupByLibrary.simpleMessage("цій мережі"),
    "timelineAudit": MessageLookupByLibrary.simpleMessage("З sys/audit"),
    "timelineAuditLine": m619,
    "timelineAuditNone": MessageLookupByLibrary.simpleMessage(
      "Немає змін цієї точки в останніх 500 записах sys/audit.",
    ),
    "timelineLabel": m620,
    "tlsCertificateOf": m621,
    "tlsNotTrusted": m622,
    "tlsPinned": m623,
    "toAccept": MessageLookupByLibrary.simpleMessage("прийняти"),
    "toastDismiss": MessageLookupByLibrary.simpleMessage("Закрити"),
    "toastHidesIn": m624,
    "toastNotifications": MessageLookupByLibrary.simpleMessage("Сповіщення"),
    "toastStays": m625,
    "toastStream": MessageLookupByLibrary.simpleMessage(
      "Studio відкриє потоки знову, коли він повернеться.",
    ),
    "todayUsed": m626,
    "tokenForBelow": MessageLookupByLibrary.simpleMessage(
      "Токен для сайту нижче",
    ),
    "tokenHours": MessageLookupByLibrary.simpleMessage("Дійсний годин"),
    "tokenNote": MessageLookupByLibrary.simpleMessage(
      "Один токен одразу допускає брокер. Показується один раз; задайте кількість використань і години.",
    ),
    "tokenUses": MessageLookupByLibrary.simpleMessage("Використань"),
    "trayNoProjects": MessageLookupByLibrary.simpleMessage("Проєктів ще немає"),
    "trayOpenStudio": MessageLookupByLibrary.simpleMessage(
      "Відкрити WYRM Studio",
    ),
    "trayProjectShared": m627,
    "trayProjects": MessageLookupByLibrary.simpleMessage("Проєкти"),
    "trayQuit": MessageLookupByLibrary.simpleMessage("Вийти з WYRM Studio"),
    "traySharingHere": MessageLookupByLibrary.simpleMessage(
      "Екрани відкриті для браузерів на цьому комп\'ютері",
    ),
    "traySharingNetwork": MessageLookupByLibrary.simpleMessage(
      "Екрани відкриті для браузерів у мережі",
    ),
    "trayTooltip": MessageLookupByLibrary.simpleMessage("WYRM Studio"),
    "treeAction": MessageLookupByLibrary.simpleMessage("Дія"),
    "treeActionNote": MessageLookupByLibrary.simpleMessage(
      "блок, що запускає її, коли run when стає true; її аргументи — поля.",
    ),
    "treeActionNote2": MessageLookupByLibrary.simpleMessage(
      "блок, що її виконує: її параметри є полями, які заповнюють інші блоки, з тригером.",
    ),
    "treeDraft": MessageLookupByLibrary.simpleMessage("чернетка"),
    "treeEmpty": MessageLookupByLibrary.simpleMessage("Тут нічого немає."),
    "treeLoading": MessageLookupByLibrary.simpleMessage("Читаю дерево…"),
    "treeNoteLead": MessageLookupByLibrary.simpleMessage(
      "Дерево показує лише дані.",
    ),
    "treeNoteMiddle": MessageLookupByLibrary.simpleMessage("змінюється в"),
    "treeOf": m628,
    "treePoint": MessageLookupByLibrary.simpleMessage("Точка"),
    "treePointNote": MessageLookupByLibrary.simpleMessage(
      "на блоці: додає її як поле. На полотні: новий блок цього вузла.",
    ),
    "treePointNote2": MessageLookupByLibrary.simpleMessage(
      "на полотні: блок, що її читає (записувана точка питає «Читати» чи «Писати»; Alt пише). На полі: прив\'язується до нього.",
    ),
    "trendAll": MessageLookupByLibrary.simpleMessage("усе"),
    "trendAllHidden": MessageLookupByLibrary.simpleMessage("Усі ряди сховано."),
    "trendAvg": m629,
    "trendBadRecorded": MessageLookupByLibrary.simpleMessage(
      "записано погану якість",
    ),
    "trendBucket": m630,
    "trendClearMarker": MessageLookupByLibrary.simpleMessage(
      "Клацніть A ще раз, щоб прибрати її",
    ),
    "trendDelta": m631,
    "trendDescribe": m632,
    "trendFollowNow": MessageLookupByLibrary.simpleMessage("До поточного часу"),
    "trendHint": MessageLookupByLibrary.simpleMessage(
      "Наведіть для значень · тягніть по графіку, щоб наблизити · клацніть, щоб поставити мітку A · тягніть або змінюйте вікно внизу · подвійне клацання скидає · ← → рухають вибрану ручку",
    ),
    "trendHoursMinutes": m633,
    "trendLocked": m634,
    "trendMarker": m635,
    "trendMinMax": m636,
    "trendMinutes": m637,
    "trendMonths": MessageLookupByLibrary.simpleMessage(
      "січ,лют,бер,кві,тра,чер,лип,сер,вер,жов,лис,гру",
    ),
    "trendMoveWindow": MessageLookupByLibrary.simpleMessage(
      "Тягніть, щоб посунути вікно",
    ),
    "trendNoData": MessageLookupByLibrary.simpleMessage("немає даних"),
    "trendNoDataRecorded": MessageLookupByLibrary.simpleMessage(
      "даних не записано",
    ),
    "trendNothing": MessageLookupByLibrary.simpleMessage(
      "У цьому діапазоні немає записаних значень.",
    ),
    "trendNow": MessageLookupByLibrary.simpleMessage("зараз"),
    "trendPoint": m638,
    "trendRaw": MessageLookupByLibrary.simpleMessage("сирі"),
    "trendRawAt": m639,
    "trendResetZoom": MessageLookupByLibrary.simpleMessage("Скинути масштаб"),
    "trendSeconds": m640,
    "trendSetMarker": MessageLookupByLibrary.simpleMessage(
      "Клацніть, щоб поставити мітку A",
    ),
    "trendShowHide": m641,
    "trendStepDays": m642,
    "trendStepHours": m643,
    "trendStepMinutes": m644,
    "trendUncertain": MessageLookupByLibrary.simpleMessage(
      "uncertain · застарілі читання в цьому інтервалі",
    ),
    "trendWeekdays": MessageLookupByLibrary.simpleMessage(
      "Пн,Вт,Ср,Чт,Пт,Сб,Нд",
    ),
    "trendWindowEnd": MessageLookupByLibrary.simpleMessage("Кінець вікна"),
    "trendWindowStart": MessageLookupByLibrary.simpleMessage("Початок вікна"),
    "triggerBlock": MessageLookupByLibrary.simpleMessage(
      "Тригерний блок: він діє, коли спрацьовує тригерний порт",
    ),
    "triggerFires": MessageLookupByLibrary.simpleMessage(
      "Тригерний порт. Його запускає подія або значення, що відрізняється від попереднього. Стартове значення, константа і null його не запускають.",
    ),
    "trustCode": MessageLookupByLibrary.simpleMessage("Код CA"),
    "trustMatches": m645,
    "trustRefusedChain": m646,
    "trustRefusedChanged": MessageLookupByLibrary.simpleMessage(
      "Gateway тепер надсилає інший CA, ніж показано. Нічому не довірено.",
    ),
    "trustRefusedMismatch": MessageLookupByLibrary.simpleMessage(
      "Код, який заявляє gateway, не є кодом його CA. Нічому не довірено.",
    ),
    "trustRefusedNoAnswer": MessageLookupByLibrary.simpleMessage(
      "Gateway не відповів удруге. Нічому не довірено.",
    ),
    "trustTitle": m647,
    "trustWhere": m648,
    "trustWhy": m649,
    "tryAgain": MessageLookupByLibrary.simpleMessage("Спробувати ще"),
    "turnOn": MessageLookupByLibrary.simpleMessage("Увімкнути"),
    "typeOrFind": MessageLookupByLibrary.simpleMessage(
      "Введіть адресу або знайдіть її в цій мережі.",
    ),
    "unbind": MessageLookupByLibrary.simpleMessage("Розв’язати"),
    "unitNumber": m650,
    "unlockAgoNow": MessageLookupByLibrary.simpleMessage("зараз"),
    "unlockAnother": MessageLookupByLibrary.simpleMessage(
      "Інший обліковий запис або шлюз",
    ),
    "unlockCancelTitle": m651,
    "unlockChangedFaces": m652,
    "unlockChangedFingers": m653,
    "unlockChangedTitle": m654,
    "unlockChecking": m655,
    "unlockConfirmPrompt": m656,
    "unlockDeviceComputer": MessageLookupByLibrary.simpleMessage(
      "цьому комп’ютері",
    ),
    "unlockDeviceIphone": MessageLookupByLibrary.simpleMessage("цьому iPhone"),
    "unlockDeviceMac": MessageLookupByLibrary.simpleMessage("цьому Mac"),
    "unlockDevicePc": MessageLookupByLibrary.simpleMessage("цьому ПК"),
    "unlockDevicePhone": MessageLookupByLibrary.simpleMessage("цьому телефоні"),
    "unlockDontAsk": MessageLookupByLibrary.simpleMessage(
      "Не питати на цьому комп’ютері",
    ),
    "unlockDueCompanyDaysTitle": m657,
    "unlockDueCompanyTitle": m658,
    "unlockDueDirDaysNext": m659,
    "unlockDueDirNext": m660,
    "unlockDuePlainText": m661,
    "unlockDuePlainTitle": m662,
    "unlockDueSsoDaysNext": m663,
    "unlockDueSsoNext": m664,
    "unlockDueText": m665,
    "unlockDueTitle": m666,
    "unlockEnablePrompt": m667,
    "unlockFactEndsFaces": MessageLookupByLibrary.simpleMessage(
      "Він перестає діяти, коли тут змінюються обличчя, коли змінюється ваш пароль або коли адміністратор видаляє цей пристрій.",
    ),
    "unlockFactEndsFingers": MessageLookupByLibrary.simpleMessage(
      "Він перестає діяти, коли тут змінюються відбитки пальців, коли змінюється ваш пароль або коли адміністратор видаляє цей пристрій.",
    ),
    "unlockFactFresh": m668,
    "unlockFactPassword": m669,
    "unlockFactSignIn": m670,
    "unlockFactSignInNoDays": m671,
    "unlockFactSite": m672,
    "unlockFactStandby": m673,
    "unlockFactStore": m674,
    "unlockFallbackSso": m675,
    "unlockFallbackText": m676,
    "unlockKeyIn": m677,
    "unlockLastPassword": MessageLookupByLibrary.simpleMessage("пароль"),
    "unlockLastUsed": m678,
    "unlockLockoutTitle": m679,
    "unlockLogInTo": m680,
    "unlockNameBiometric": MessageLookupByLibrary.simpleMessage("біометрію"),
    "unlockNameFace": MessageLookupByLibrary.simpleMessage(
      "розпізнавання обличчя",
    ),
    "unlockNameFingerprint": MessageLookupByLibrary.simpleMessage(
      "відбиток пальця",
    ),
    "unlockNameIris": MessageLookupByLibrary.simpleMessage("райдужку"),
    "unlockNoBioFactOther": MessageLookupByLibrary.simpleMessage(
      "На комп’ютері зі сканером відбитків відмикайте ним у macOS або Windows.",
    ),
    "unlockNoBioFactRemember": MessageLookupByLibrary.simpleMessage(
      "Studio пам’ятає шлюз і користувача, ніколи — пароль.",
    ),
    "unlockNoBioText": MessageLookupByLibrary.simpleMessage(
      "Studio може прив’язати ключ лише до Touch ID, Face ID, Windows Hello або відбитка на Android. Тут він щоразу питатиме пароль.",
    ),
    "unlockNoBioTitle": MessageLookupByLibrary.simpleMessage(
      "Цей комп’ютер не має біометричного відмикання",
    ),
    "unlockNoneLinux": MessageLookupByLibrary.simpleMessage(
      "У Linux немає системного запиту, до якого Studio може прив’язати ключ, тож цей комп’ютер завжди питає пароль.",
    ),
    "unlockNoneOther": MessageLookupByLibrary.simpleMessage(
      "Studio не знайшов тут налаштованого Touch ID чи Windows Hello, тож цей комп’ютер питає пароль.",
    ),
    "unlockNoneTitle": MessageLookupByLibrary.simpleMessage(
      "На цьому комп’ютері немає біометричного відмикання",
    ),
    "unlockNotNow": MessageLookupByLibrary.simpleMessage("Не зараз"),
    "unlockOffSso": m681,
    "unlockOffText": MessageLookupByLibrary.simpleMessage(
      "Адміністратор вимкнув пристрої на цьому шлюзі. Studio видалив свій ключ; увійдіть з паролем.",
    ),
    "unlockOffTitle": m682,
    "unlockOffToast": m683,
    "unlockOfferChecked": m684,
    "unlockOfferText": m685,
    "unlockOfferTitle": m686,
    "unlockOpenStudio": MessageLookupByLibrary.simpleMessage("Відкрити Studio"),
    "unlockOrEnter": MessageLookupByLibrary.simpleMessage(
      "Або натисніть Enter",
    ),
    "unlockPasswordChangedText": MessageLookupByLibrary.simpleMessage(
      "Новий пароль виводить з усіх пристроїв. Увійдіть з новим.",
    ),
    "unlockPasswordChangedTitle": MessageLookupByLibrary.simpleMessage(
      "Ваш пароль змінився",
    ),
    "unlockPasswordFor": m687,
    "unlockPlusStandby": m688,
    "unlockPolicyLine": m689,
    "unlockPrompt": m690,
    "unlockReEnable": m691,
    "unlockRemovedSso": m692,
    "unlockRemovedText": m693,
    "unlockRemovedTitle": MessageLookupByLibrary.simpleMessage(
      "Видалено адміністратором",
    ),
    "unlockRoleOn": m694,
    "unlockStoreAndroid": MessageLookupByLibrary.simpleMessage(
      "апаратному сховищі ключів цього телефона",
    ),
    "unlockStoreIos": MessageLookupByLibrary.simpleMessage(
      "Secure Enclave цього iPhone",
    ),
    "unlockStoreMac": MessageLookupByLibrary.simpleMessage(
      "Secure Enclave цього Mac",
    ),
    "unlockStoreWindows": MessageLookupByLibrary.simpleMessage("TPM цього ПК"),
    "unlockToOpen": m695,
    "unlockUnknownSso": m696,
    "unlockUnknownText": m697,
    "unlockUnknownTitle": m698,
    "unlockUse": m699,
    "unlockUsePassword": MessageLookupByLibrary.simpleMessage(
      "Увійти з паролем",
    ),
    "unlockUseSso": m700,
    "unlockVia": m701,
    "unlockViaOnly": m702,
    "unlockWelcomeBack": MessageLookupByLibrary.simpleMessage("З поверненням"),
    "unlockWith": m703,
    "unpinField": MessageLookupByLibrary.simpleMessage("Відкріпити від блока"),
    "unreachableAdvice": MessageLookupByLibrary.simpleMessage(
      "Брокер, можливо, перезапускається, або цей комп’ютер в іншій мережі.",
    ),
    "unsubscribeNote": MessageLookupByLibrary.simpleMessage(
      "Точка більше не записується; рядки лишаються.",
    ),
    "upFor": m704,
    "updAllOfficial": MessageLookupByLibrary.simpleMessage(
      "Оновити всі офіційні…",
    ),
    "updAsksMore": MessageLookupByLibrary.simpleMessage(
      "Він просить більше прав",
    ),
    "updAuditRollback": MessageLookupByLibrary.simpleMessage(
      "Аудит: update_rollback",
    ),
    "updAuditUpdate": MessageLookupByLibrary.simpleMessage(
      "Аудит: package_update, restore_point",
    ),
    "updBefore": MessageLookupByLibrary.simpleMessage("Перед початком"),
    "updChecking": MessageLookupByLibrary.simpleMessage("перевірка стану"),
    "updChooseArchive": MessageLookupByLibrary.simpleMessage("Вибрати архів…"),
    "updClose": MessageLookupByLibrary.simpleMessage("Закрити"),
    "updColPackage": MessageLookupByLibrary.simpleMessage("Пакет"),
    "updColVersion": MessageLookupByLibrary.simpleMessage("Версія"),
    "updCustom": MessageLookupByLibrary.simpleMessage("власний"),
    "updDo": m705,
    "updFailed": m706,
    "updFailedNote": MessageLookupByLibrary.simpleMessage(
      "Перевірка стану закінчилась без відповіді від кожного лінка.",
    ),
    "updFromFile": MessageLookupByLibrary.simpleMessage("Новіший архів"),
    "updFromFileNote": m707,
    "updFromFileRow": MessageLookupByLibrary.simpleMessage("Оновити з файлу…"),
    "updGoneTile": MessageLookupByLibrary.simpleMessage("зникли"),
    "updHotStart": m708,
    "updHotStartNote": MessageLookupByLibrary.simpleMessage(
      "Запущений застосунок отримує новий код на місці.",
    ),
    "updKept": MessageLookupByLibrary.simpleMessage(
      "Налаштування і вузли зберігаються",
    ),
    "updKeptNote": MessageLookupByLibrary.simpleMessage(
      "Кожен лінк зберігає свої приватні дані; нова версія їх читає.",
    ),
    "updKeptTile": MessageLookupByLibrary.simpleMessage("збережено"),
    "updKeptUntil": m709,
    "updLeave": MessageLookupByLibrary.simpleMessage(
      "Можна піти з цього екрана; оновлення триває.",
    ),
    "updLinksCount": m710,
    "updLinksRestart": m711,
    "updLinksRestartNote": MessageLookupByLibrary.simpleMessage(
      "Їхні значення зупиняються на час перезапуску; вузли оголошуються знову з налаштувань, які вони зберігають.",
    ),
    "updNeedsConfig": MessageLookupByLibrary.simpleMessage(
      "Потрібен config на sys/links",
    ),
    "updNeverUpdated": MessageLookupByLibrary.simpleMessage(
      "Цей пакет ще не оновлювали на цьому брокері.",
    ),
    "updNewTile": MessageLookupByLibrary.simpleMessage("нові"),
    "updNoNotes": MessageLookupByLibrary.simpleMessage(
      "Репозиторій не дає приміток до цієї версії.",
    ),
    "updNoPoints": MessageLookupByLibrary.simpleMessage(
      "Для його лінків немає збережених точок відновлення.",
    ),
    "updNodes": MessageLookupByLibrary.simpleMessage("Вузли до і після"),
    "updNothing": MessageLookupByLibrary.simpleMessage("Усі пакети актуальні."),
    "updOfficial": MessageLookupByLibrary.simpleMessage("офіційний"),
    "updOpenLink": m712,
    "updOpenLog": MessageLookupByLibrary.simpleMessage("Відкрити журнал"),
    "updOptAccept": MessageLookupByLibrary.simpleMessage(
      "Прийняти нові права, які він просить",
    ),
    "updOptAuto": MessageLookupByLibrary.simpleMessage(
      "Відкотити самостійно, якщо лінк не повернеться з усіма вузлами за 2 хв",
    ),
    "updOptPoint": MessageLookupByLibrary.simpleMessage(
      "Зберегти точку відновлення кожного лінка (налаштування, секрети, приватні дані)",
    ),
    "updOptPointLocked": MessageLookupByLibrary.simpleMessage(
      "Формат сховища змінюється: відкату потрібна точка відновлення",
    ),
    "updPillDone": MessageLookupByLibrary.simpleMessage("готово"),
    "updPillFailed": MessageLookupByLibrary.simpleMessage("помилка"),
    "updPillRolledBack": MessageLookupByLibrary.simpleMessage("відкочено"),
    "updPillUnknown": MessageLookupByLibrary.simpleMessage("невідомо"),
    "updPointBeforeRestore": m713,
    "updPointBeforeUpdate": m714,
    "updPoints": MessageLookupByLibrary.simpleMessage("Точки відновлення"),
    "updRights": MessageLookupByLibrary.simpleMessage("Права і мережа"),
    "updRightsNote": MessageLookupByLibrary.simpleMessage(
      "Якщо нова версія просить більше, ніж мають лінки, брокер нічого не встановлює і показує перелік тут для прийняття.",
    ),
    "updRollBack": MessageLookupByLibrary.simpleMessage("Відкотити"),
    "updRollBackNote": m715,
    "updRollBackTitle": m716,
    "updRollBackTo": m717,
    "updRolledBackNote": MessageLookupByLibrary.simpleMessage(
      "Лінки знову працюють на збереженій версії.",
    ),
    "updRolledBackTo": m718,
    "updRowChecking": MessageLookupByLibrary.simpleMessage("перевіряється"),
    "updRuns": m719,
    "updRunsNote": m720,
    "updStateChanges": m721,
    "updStateChangesNote": MessageLookupByLibrary.simpleMessage(
      "Стара версія не читає нове сховище: відкат відновлює сховище з точки відновлення.",
    ),
    "updStateCustom": MessageLookupByLibrary.simpleMessage(
      "Формат сховища: каже архів",
    ),
    "updStateCustomNote": MessageLookupByLibrary.simpleMessage(
      "Якщо архів не читає встановлений формат сховища, брокер відмовляє в оновленні без точки відновлення.",
    ),
    "updStateSame": m722,
    "updStateSameNote": MessageLookupByLibrary.simpleMessage(
      "Нова версія читає сховище встановленої.",
    ),
    "updStepNodes": MessageLookupByLibrary.simpleMessage(
      "Стан: кожен лінк повернувся зі своїми вузлами",
    ),
    "updStepNodesCount": m723,
    "updStepPackage": MessageLookupByLibrary.simpleMessage(
      "Пакет отримано, перевірено і розпаковано поруч зі старою версією",
    ),
    "updStepPoint": MessageLookupByLibrary.simpleMessage(
      "Точки відновлення збережено",
    ),
    "updStepPointSaved": MessageLookupByLibrary.simpleMessage(
      "по одній на лінк",
    ),
    "updStepRestart": MessageLookupByLibrary.simpleMessage(
      "Лінки перезапущено",
    ),
    "updStopAndRollBack": MessageLookupByLibrary.simpleMessage(
      "Зупинити і відкотити",
    ),
    "updSubCustom": m724,
    "updSubOfficial": m725,
    "updTab": MessageLookupByLibrary.simpleMessage("Оновлення"),
    "updTabNote": MessageLookupByLibrary.simpleMessage(
      "Лінки, пакет яких має новішу версію. Усі лінки пакета оновлюються разом, і брокер зберігає потрібне для повернення.",
    ),
    "updThen": MessageLookupByLibrary.simpleMessage("Потім"),
    "updTitle": m726,
    "updTitleCustom": m727,
    "updTitleDone": m728,
    "updTitleRolledBack": m729,
    "updTogether": MessageLookupByLibrary.simpleMessage("оновлюються разом"),
    "updUnknownResult": m730,
    "updUnknownResultNote": MessageLookupByLibrary.simpleMessage(
      "Studio не знає такого результату. Більше скаже журнал брокера.",
    ),
    "updUpdating": m731,
    "updUpdatingButton": MessageLookupByLibrary.simpleMessage("Оновлення…"),
    "updUpdatingSub": MessageLookupByLibrary.simpleMessage(
      "Значення його лінків зупиняються на час перезапуску.",
    ),
    "updVersionsOf": m732,
    "updWhatChanges": MessageLookupByLibrary.simpleMessage(
      "Що змінюється для брокера",
    ),
    "updWhatIsNew": m733,
    "updWorking": MessageLookupByLibrary.simpleMessage("встановлення"),
    "updating": MessageLookupByLibrary.simpleMessage("Оновлення…"),
    "upstream": MessageLookupByLibrary.simpleMessage("вище"),
    "upstreamBroker": MessageLookupByLibrary.simpleMessage("Верхній брокер"),
    "upstreamConfigOff": m734,
    "upstreamFooter": MessageLookupByLibrary.simpleMessage(
      "Верхній із wyrmd.json5 змінюють там; доданий тут видаляють через sys/upstream/<name> ▸ Remove.",
    ),
    "useStandby": MessageLookupByLibrary.simpleMessage("Резервний gateway"),
    "user": MessageLookupByLibrary.simpleMessage("Користувач"),
    "userActive": MessageLookupByLibrary.simpleMessage("Активний"),
    "userDisabled": MessageLookupByLibrary.simpleMessage("Вимкнено"),
    "userRolesByHand": MessageLookupByLibrary.simpleMessage("Ролі вручну"),
    "userRolesByHandNote": m735,
    "userSourceLocal": MessageLookupByLibrary.simpleMessage("локальний"),
    "validate": MessageLookupByLibrary.simpleMessage("Перевірити"),
    "valueCopied": MessageLookupByLibrary.simpleMessage("Значення скопійовано"),
    "valuesDeployed": MessageLookupByLibrary.simpleMessage("розгорнута версія"),
    "valuesPreview": MessageLookupByLibrary.simpleMessage(
      "перегляд чернетки; нічого не записано",
    ),
    "versionDeployed": m736,
    "viaSite": m737,
    "viewEdActAction": MessageLookupByLibrary.simpleMessage("Дія"),
    "viewEdActAsk": MessageLookupByLibrary.simpleMessage("Спитати спершу"),
    "viewEdActAskNote": MessageLookupByLibrary.simpleMessage(
      "Порожньо: без питання. Запис на пристрій варто підтверджувати.",
    ),
    "viewEdActEnabled": MessageLookupByLibrary.simpleMessage("Активна, коли"),
    "viewEdActEquals": MessageLookupByLibrary.simpleMessage("дорівнює"),
    "viewEdActInvoke": MessageLookupByLibrary.simpleMessage("Запустити дію"),
    "viewEdActKey": MessageLookupByLibrary.simpleMessage("Ключ"),
    "viewEdActNode": MessageLookupByLibrary.simpleMessage("Вузол"),
    "viewEdActNone": MessageLookupByLibrary.simpleMessage("Нічого"),
    "viewEdActNote": MessageLookupByLibrary.simpleMessage(
      "Виконується з правами того, хто натискає, а не з вашими. \$value — це нове значення самого елемента керування.",
    ),
    "viewEdActOpen": MessageLookupByLibrary.simpleMessage("Відкрити сторінку"),
    "viewEdActPage": MessageLookupByLibrary.simpleMessage("Сторінка"),
    "viewEdActSet": MessageLookupByLibrary.simpleMessage("Встановити значення"),
    "viewEdActValue": MessageLookupByLibrary.simpleMessage("Значення"),
    "viewEdAdd": MessageLookupByLibrary.simpleMessage("Додати"),
    "viewEdAddMimic": MessageLookupByLibrary.simpleMessage("+ Мнемосхема"),
    "viewEdAddPage": MessageLookupByLibrary.simpleMessage("+ Сторінка"),
    "viewEdAddRule": MessageLookupByLibrary.simpleMessage("+ Правило"),
    "viewEdArtifactAllow": MessageLookupByLibrary.simpleMessage(
      "Дозволити встановлювати значення",
    ),
    "viewEdArtifactAllowNote": MessageLookupByLibrary.simpleMessage(
      "Кожен запис спершу питає людину. Дозвіл діє для цього файлу, яким він є зараз: змінений файл треба дозволити знову.",
    ),
    "viewEdArtifactChanged": MessageLookupByLibrary.simpleMessage(
      "Файл змінився після дозволу. Дозвольте його знову.",
    ),
    "viewEdArtifactForbidden": MessageLookupByLibrary.simpleMessage(
      "Цей сайт забороняє HTML-сторінкам встановлювати значення.",
    ),
    "viewEdArtifactNoFile": m738,
    "viewEdArtifactNoWrites": MessageLookupByLibrary.simpleMessage(
      "Сторінка не просить жодного ключа для запису.",
    ),
    "viewEdArtifactNone": MessageLookupByLibrary.simpleMessage("нічого"),
    "viewEdArtifactQueries": MessageLookupByLibrary.simpleMessage(
      "Збережені запити",
    ),
    "viewEdArtifactReads": MessageLookupByLibrary.simpleMessage("Може читати"),
    "viewEdArtifactStage": MessageLookupByLibrary.simpleMessage(
      "HTML-сторінка",
    ),
    "viewEdArtifactWrites": MessageLookupByLibrary.simpleMessage(
      "Може просити встановити",
    ),
    "viewEdAuto": MessageLookupByLibrary.simpleMessage("авто"),
    "viewEdBind": MessageLookupByLibrary.simpleMessage("Прив\'язати…"),
    "viewEdBindHint": MessageLookupByLibrary.simpleMessage(
      "Ключ (wy/…) прив\'язує значення до живих даних; будь-що інше є самим значенням.",
    ),
    "viewEdBoxNote": MessageLookupByLibrary.simpleMessage(
      "В одиницях аркуша, від лівого верхнього кута. Елемент, що нижче в «Шарах», малюється поверх попереднього.",
    ),
    "viewEdBoxNotePercent": MessageLookupByLibrary.simpleMessage(
      "У відсотках площі стека, від лівого верхнього кута. Елемент, що нижче в «Шарах», малюється поверх попереднього.",
    ),
    "viewEdBoxX": MessageLookupByLibrary.simpleMessage("X"),
    "viewEdBoxY": MessageLookupByLibrary.simpleMessage("Y"),
    "viewEdCmpAbove": MessageLookupByLibrary.simpleMessage("більше"),
    "viewEdCmpBelow": MessageLookupByLibrary.simpleMessage("менше"),
    "viewEdCmpEquals": MessageLookupByLibrary.simpleMessage("дорівнює"),
    "viewEdCmpNot": MessageLookupByLibrary.simpleMessage("не дорівнює"),
    "viewEdCols": m739,
    "viewEdDesktop": MessageLookupByLibrary.simpleMessage("Desktop"),
    "viewEdEarlier": MessageLookupByLibrary.simpleMessage("Раніше"),
    "viewEdElements": MessageLookupByLibrary.simpleMessage("Елементи"),
    "viewEdElementsNote": MessageLookupByLibrary.simpleMessage(
      "Новий елемент потрапляє у вибраний контейнер або на сторінку.",
    ),
    "viewEdGroupControl": MessageLookupByLibrary.simpleMessage("Керування"),
    "viewEdGroupLayout": MessageLookupByLibrary.simpleMessage("Розкладка"),
    "viewEdGroupName": MessageLookupByLibrary.simpleMessage("Назва групи"),
    "viewEdGroupShow": MessageLookupByLibrary.simpleMessage("Показ"),
    "viewEdHeight": MessageLookupByLibrary.simpleMessage("Висота"),
    "viewEdImportPage": MessageLookupByLibrary.simpleMessage("+ HTML-файл…"),
    "viewEdLater": MessageLookupByLibrary.simpleMessage("Пізніше"),
    "viewEdLayers": MessageLookupByLibrary.simpleMessage("Шари"),
    "viewEdLayersNote": MessageLookupByLibrary.simpleMessage(
      "Порядок тут є порядком малювання.",
    ),
    "viewEdMenu": MessageLookupByLibrary.simpleMessage("Меню"),
    "viewEdMenuAddGroup": MessageLookupByLibrary.simpleMessage("+ Група"),
    "viewEdMenuAddPage": MessageLookupByLibrary.simpleMessage("+ Ця сторінка"),
    "viewEdMenuEach": m740,
    "viewEdMenuEachOff": MessageLookupByLibrary.simpleMessage(
      "Тільки один пункт",
    ),
    "viewEdMenuEmpty": MessageLookupByLibrary.simpleMessage("Меню порожнє."),
    "viewEdMenuGroup": MessageLookupByLibrary.simpleMessage("група"),
    "viewEdMenuGroupList": MessageLookupByLibrary.simpleMessage(
      "Перелік сторінок",
    ),
    "viewEdMenuNest": MessageLookupByLibrary.simpleMessage("У групу вище"),
    "viewEdMenuNote": MessageLookupByLibrary.simpleMessage(
      "Меню проекту: сторінки, групи сторінок або один пункт на кожен дочірній вузол. Сторінку поза меню все одно відкриває кнопка чи картка.",
    ),
    "viewEdMenuPerChild": m741,
    "viewEdMenuUnnest": MessageLookupByLibrary.simpleMessage("З групи"),
    "viewEdNewGroupNote": MessageLookupByLibrary.simpleMessage(
      "Група меню містить сторінки.",
    ),
    "viewEdNewGroupTitle": MessageLookupByLibrary.simpleMessage("Нова група"),
    "viewEdNewMimicNote": MessageLookupByLibrary.simpleMessage(
      "Сторінка-мнемосхема: аркуш сталого розміру, елементи стоять вільно.",
    ),
    "viewEdNewPageNote": MessageLookupByLibrary.simpleMessage(
      "Сторінка-панель: сітка з 12 колонок.",
    ),
    "viewEdNewPageTitle": MessageLookupByLibrary.simpleMessage("Нова сторінка"),
    "viewEdNoDraft": MessageLookupByLibrary.simpleMessage(
      "Документ цієї сторінки не читається як сторінка. Відкрийте його у views lab.",
    ),
    "viewEdNothingPicked": MessageLookupByLibrary.simpleMessage(
      "Виберіть елемент на сторінці або додайте його з «Елементів».",
    ),
    "viewEdOnPress": MessageLookupByLibrary.simpleMessage("При натисканні"),
    "viewEdOrder": MessageLookupByLibrary.simpleMessage("Порядок"),
    "viewEdPageElements": m742,
    "viewEdPageFree": MessageLookupByLibrary.simpleMessage("вільна"),
    "viewEdPageGrid": MessageLookupByLibrary.simpleMessage("сітка"),
    "viewEdPageHome": MessageLookupByLibrary.simpleMessage("перша сторінка"),
    "viewEdPageName": MessageLookupByLibrary.simpleMessage("Назва сторінки"),
    "viewEdPageParam": m743,
    "viewEdPages": MessageLookupByLibrary.simpleMessage("Сторінки"),
    "viewEdPagesNote": MessageLookupByLibrary.simpleMessage(
      "Сторінка зі змінною є однією розкладкою для багатьох об\'єктів: її ключі пишуться відносно змінної.",
    ),
    "viewEdPhone": MessageLookupByLibrary.simpleMessage("Телефон"),
    "viewEdPlace": MessageLookupByLibrary.simpleMessage("Місце на сітці"),
    "viewEdPlaceCanvas": MessageLookupByLibrary.simpleMessage(
      "Місце на аркуші",
    ),
    "viewEdPlaceStack": MessageLookupByLibrary.simpleMessage("Місце в стеку"),
    "viewEdPreview": MessageLookupByLibrary.simpleMessage("Перегляд"),
    "viewEdProperties": MessageLookupByLibrary.simpleMessage("Властивості"),
    "viewEdPublish": MessageLookupByLibrary.simpleMessage("Опублікувати"),
    "viewEdRedo": MessageLookupByLibrary.simpleMessage("Повторити"),
    "viewEdRemove": MessageLookupByLibrary.simpleMessage("Видалити елемент"),
    "viewEdRemoveRule": MessageLookupByLibrary.simpleMessage(
      "Вилучити правило",
    ),
    "viewEdRows": m744,
    "viewEdRuleWhen": m745,
    "viewEdRules": MessageLookupByLibrary.simpleMessage("Правила"),
    "viewEdRulesNote": MessageLookupByLibrary.simpleMessage(
      "Стан дає перше правило, що виконується; без нього стан у елемента власний. Стан — це роль: колір дає стильовий гід.",
    ),
    "viewEdShowNote": MessageLookupByLibrary.simpleMessage(
      "Порожньо: показано завжди. Ключ, потім як порівняти його значення.",
    ),
    "viewEdShowWhen": MessageLookupByLibrary.simpleMessage("Показувати, коли"),
    "viewEdStateAlarm": MessageLookupByLibrary.simpleMessage("Аварія"),
    "viewEdStateNormal": MessageLookupByLibrary.simpleMessage("Норма"),
    "viewEdStateOff": MessageLookupByLibrary.simpleMessage("Вимкнено"),
    "viewEdStateOn": MessageLookupByLibrary.simpleMessage("Увімкнено"),
    "viewEdStateRules": MessageLookupByLibrary.simpleMessage(
      "Стан за правилом",
    ),
    "viewEdStateWarn": MessageLookupByLibrary.simpleMessage("Попередження"),
    "viewEdTablet": MessageLookupByLibrary.simpleMessage("Планшет"),
    "viewEdUndo": MessageLookupByLibrary.simpleMessage("Скасувати"),
    "viewEdWidth": MessageLookupByLibrary.simpleMessage("Ширина"),
    "viewPartTipAlarmList": MessageLookupByLibrary.simpleMessage(
      "Список тривог від alarm link",
    ),
    "viewPartTipArtifact": MessageLookupByLibrary.simpleMessage(
      "HTML-файл проєкту у власному фреймі",
    ),
    "viewPartTipButton": MessageLookupByLibrary.simpleMessage(
      "Запускає дію, встановлює значення або відкриває сторінку",
    ),
    "viewPartTipCanvas": MessageLookupByLibrary.simpleMessage(
      "Аркуш сталого розміру: елементи стоять вільно",
    ),
    "viewPartTipCard": MessageLookupByLibrary.simpleMessage(
      "Контейнер із заголовком",
    ),
    "viewPartTipColumn": MessageLookupByLibrary.simpleMessage(
      "Його частини одна під одною",
    ),
    "viewPartTipGrid": MessageLookupByLibrary.simpleMessage(
      "Сітка з 12 колонок",
    ),
    "viewPartTipImage": MessageLookupByLibrary.simpleMessage(
      "Зображення за адресою, з кешем",
    ),
    "viewPartTipLamp": MessageLookupByLibrary.simpleMessage(
      "Увімк./вимк. або стан кольором",
    ),
    "viewPartTipPipe": MessageLookupByLibrary.simpleMessage(
      "Труба на мнемосхемі: пряма чи коліно, з кольором, коли тече",
    ),
    "viewPartTipRow": MessageLookupByLibrary.simpleMessage(
      "Його частини поруч",
    ),
    "viewPartTipShape": MessageLookupByLibrary.simpleMessage(
      "Контур на мнемосхемі: посудина, кімната, зона",
    ),
    "viewPartTipSlider": MessageLookupByLibrary.simpleMessage(
      "Записує число в діапазоні",
    ),
    "viewPartTipStack": MessageLookupByLibrary.simpleMessage(
      "Елементи один над одним, місце у відсотках його площі",
    ),
    "viewPartTipSwitch": MessageLookupByLibrary.simpleMessage(
      "Записує true або false",
    ),
    "viewPartTipSymbol": MessageLookupByLibrary.simpleMessage(
      "Насос, засувка, двигун, вентилятор чи бак: працює, аварія, рівень",
    ),
    "viewPartTipText": MessageLookupByLibrary.simpleMessage(
      "Заголовок або примітка",
    ),
    "viewPartTipTrend": MessageLookupByLibrary.simpleMessage(
      "Лінії живих даних та історії",
    ),
    "viewPartTipValue": MessageLookupByLibrary.simpleMessage(
      "Число або текст з одиницею",
    ),
    "viewRunDraft": MessageLookupByLibrary.simpleMessage("чернетка"),
    "viewRunFullScreen": MessageLookupByLibrary.simpleMessage("На весь екран"),
    "viewRunLive": m746,
    "viewValue": MessageLookupByLibrary.simpleMessage("Переглянути значення"),
    "viewerBadBool": MessageLookupByLibrary.simpleMessage("true або false"),
    "viewerBadJson": MessageLookupByLibrary.simpleMessage(
      "Не JSON-об’єкт і не список",
    ),
    "viewerBadNumber": MessageLookupByLibrary.simpleMessage("Не число"),
    "viewerCopyCsv": MessageLookupByLibrary.simpleMessage("Копіювати CSV"),
    "viewerCopyJson": MessageLookupByLibrary.simpleMessage("Копіювати JSON"),
    "viewerCsvHeaderOff": MessageLookupByLibrary.simpleMessage(
      "без рядка назв",
    ),
    "viewerCsvHeaderOn": MessageLookupByLibrary.simpleMessage(
      "перший рядок містить назви стовпців",
    ),
    "viewerCsvRefused": MessageLookupByLibrary.simpleMessage(
      "Блок відмовляє цьому тексту (parse_error): у ньому немає рядка, або він перевищує межу таблиці.",
    ),
    "viewerCsvRules": m747,
    "viewerCsvWired": MessageLookupByLibrary.simpleMessage(
      "Роздільник або заголовок надходить дротом: таблиця бере їхні поточні значення.",
    ),
    "viewerDiscard": MessageLookupByLibrary.simpleMessage("Відкинути"),
    "viewerEdit": MessageLookupByLibrary.simpleMessage("Редагувати"),
    "viewerEditJson": MessageLookupByLibrary.simpleMessage(
      "Редагувати як JSON",
    ),
    "viewerEmpty": MessageLookupByLibrary.simpleMessage(
      "Порожньо: поле повернеться до типового значення",
    ),
    "viewerLockedBound": MessageLookupByLibrary.simpleMessage(
      "Лише читання: поле живить зв’язок. Розв’яжіть його, щоб ввести значення.",
    ),
    "viewerLockedInput": MessageLookupByLibrary.simpleMessage(
      "Лише читання: цей вхід не має введеного значення. Зв’яжіть з ним вихід.",
    ),
    "viewerLockedOutput": MessageLookupByLibrary.simpleMessage(
      "Лише читання: цей вихід обчислює блок.",
    ),
    "viewerNotAvailable": MessageLookupByLibrary.simpleMessage(
      "Цей екран недоступний",
    ),
    "viewerSave": MessageLookupByLibrary.simpleMessage("Зберегти"),
    "viewerSaveHint": m748,
    "viewerServerAgain": MessageLookupByLibrary.simpleMessage(
      "Зареєструвати знову…",
    ),
    "viewerServerAskAdmin": m749,
    "viewerServerCa": MessageLookupByLibrary.simpleMessage("CA, SHA-256"),
    "viewerServerCaNote": MessageLookupByLibrary.simpleMessage(
      "Установіть сертифікат CA на комп\'ютерах глядачів і порівняйте там його SHA-256. Тоді їхні браузери відкривають екрани без попереджень. Studio сама поновлює сертифікат цього комп\'ютера, доки хтось увійшов.",
    ),
    "viewerServerChangeAdmin": m750,
    "viewerServerDisable": MessageLookupByLibrary.simpleMessage("Вимкнути"),
    "viewerServerDisabled": MessageLookupByLibrary.simpleMessage(
      "Запис вимкнено. Інші комп\'ютери отримують сертифікат, який Studio створила сама.",
    ),
    "viewerServerEnable": MessageLookupByLibrary.simpleMessage("Увімкнути"),
    "viewerServerExpired": m751,
    "viewerServerGood": MessageLookupByLibrary.simpleMessage(
      "Gateway знає цей комп\'ютер, і екрани використовують сертифікат сайту.",
    ),
    "viewerServerLocal": MessageLookupByLibrary.simpleMessage(
      "Gateway знає цей комп\'ютер. Зараз екрани не відкрито для мережі.",
    ),
    "viewerServerMoved": MessageLookupByLibrary.simpleMessage(
      "Тепер цей комп\'ютер має інші адреси, ніж у записі. Зареєструйте його знову з його адресами.",
    ),
    "viewerServerName": MessageLookupByLibrary.simpleMessage("Назва"),
    "viewerServerNameRefused": m752,
    "viewerServerNames": MessageLookupByLibrary.simpleMessage(
      "Імена та адреси",
    ),
    "viewerServerNamesBad": m753,
    "viewerServerNamesMany": m754,
    "viewerServerNamesNone": MessageLookupByLibrary.simpleMessage(
      "Вкажіть щонайменше одну адресу або ім\'я цього комп\'ютера.",
    ),
    "viewerServerNamesNote": m755,
    "viewerServerNote": m756,
    "viewerServerPortMoved": m757,
    "viewerServerRefused": MessageLookupByLibrary.simpleMessage(
      "Gateway більше не має цього запису, або його там вимкнено. Інші комп\'ютери отримують сертифікат, який Studio створила сама. Зареєструйте цей комп\'ютер знову.",
    ),
    "viewerServerRegister": MessageLookupByLibrary.simpleMessage(
      "Зареєструвати",
    ),
    "viewerServerRemove": MessageLookupByLibrary.simpleMessage("Видалити…"),
    "viewerServerRemoveMessage": MessageLookupByLibrary.simpleMessage(
      "Gateway забуде цей комп\'ютер, а його сертифікат і ключ буде видалено тут. Інші комп\'ютери отримуватимуть сертифікат, який Studio створила сама. Раніше скопійовані посилання можуть перестати працювати.",
    ),
    "viewerServerRemoveTitle": MessageLookupByLibrary.simpleMessage(
      "Видалити цей сервер перегляду?",
    ),
    "viewerServerReplaces": MessageLookupByLibrary.simpleMessage(
      "Новий запис замінить той, що gateway має зараз.",
    ),
    "viewerServerSaveCa": MessageLookupByLibrary.simpleMessage(
      "Зберегти сертифікат CA…",
    ),
    "viewerServerTitle": MessageLookupByLibrary.simpleMessage(
      "Сервер перегляду",
    ),
    "viewerServerUntil": MessageLookupByLibrary.simpleMessage("Сертифікат до"),
    "viewerSessionEnded": MessageLookupByLibrary.simpleMessage(
      "Ця сесія завершилася",
    ),
    "viewerSessionEndedNote": MessageLookupByLibrary.simpleMessage(
      "Відкрийте екран зі Studio ще раз або увійдіть тут.",
    ),
    "viewerSsoFailed": MessageLookupByLibrary.simpleMessage(
      "Вхід не вдався. Повторіть спробу.",
    ),
    "viewerSsoReturn": MessageLookupByLibrary.simpleMessage(
      "Gateway зараз не приймає корпоративний вхід на цій сторінці. Увійдіть з паролем або зверніться до адміністратора.",
    ),
    "viewerTabTable": MessageLookupByLibrary.simpleMessage("Як таблиця"),
    "viewerTabText": MessageLookupByLibrary.simpleMessage("Текст"),
    "viewerTableHint": m758,
    "viewsAcknowledge": MessageLookupByLibrary.simpleMessage("Підтвердити"),
    "viewsActCopyLink": MessageLookupByLibrary.simpleMessage(
      "Скопіювати посилання",
    ),
    "viewsActCopyLinkNote": MessageLookupByLibrary.simpleMessage(
      "Адреса цього екрана для браузера.",
    ),
    "viewsActCopyLinkNothing": MessageLookupByLibrary.simpleMessage(
      "Спочатку поділися екранами й опублікуй проєкт.",
    ),
    "viewsActDetails": MessageLookupByLibrary.simpleMessage("Деталі…"),
    "viewsActDetailsNote": MessageLookupByLibrary.simpleMessage(
      "Назва, теги, опис і що екрану дозволено.",
    ),
    "viewsActEdit": MessageLookupByLibrary.simpleMessage("Редагувати"),
    "viewsActEditNote": MessageLookupByLibrary.simpleMessage(
      "Відкриває чернетку; глядачі бачать опубліковану версію.",
    ),
    "viewsActOpen": MessageLookupByLibrary.simpleMessage("Відкрити"),
    "viewsActOpenBrowser": MessageLookupByLibrary.simpleMessage(
      "Відкрити в браузері",
    ),
    "viewsActOpenBrowserNote": MessageLookupByLibrary.simpleMessage(
      "Відкриває цей екран у браузері цього комп\'ютера без повторного входу. Gateway, який це вміє, дає браузеру сесію лише для цього екрана; старіший отримує вашу. Посилання діє один раз, одну хвилину.",
    ),
    "viewsActOpenNote": MessageLookupByLibrary.simpleMessage(
      "В окремому вікні, на живих значеннях.",
    ),
    "viewsActPublish": MessageLookupByLibrary.simpleMessage("Опублікувати"),
    "viewsActPublishNote": MessageLookupByLibrary.simpleMessage(
      "Чернетка стає наступною версією.",
    ),
    "viewsActPublishNothing": MessageLookupByLibrary.simpleMessage(
      "Чернетка збігається з опублікованою версією.",
    ),
    "viewsActRemove": MessageLookupByLibrary.simpleMessage("Видалити…"),
    "viewsActRemoveNote": MessageLookupByLibrary.simpleMessage(
      "Чернетка і всі версії зникнуть із цього комп\'ютера.",
    ),
    "viewsActServer": MessageLookupByLibrary.simpleMessage("Сервер перегляду…"),
    "viewsActServerGood": MessageLookupByLibrary.simpleMessage(
      "Gateway знає цей комп\'ютер.",
    ),
    "viewsActServerNone": MessageLookupByLibrary.simpleMessage(
      "Gateway не знає цього комп\'ютера. Після реєстрації він отримає сертифікат сайту, а gateway рахуватиме кожного глядача за його власною адресою.",
    ),
    "viewsActServerOff": MessageLookupByLibrary.simpleMessage(
      "Запис цього комп\'ютера вимкнено.",
    ),
    "viewsActServerTrouble": MessageLookupByLibrary.simpleMessage(
      "Запис цього комп\'ютера потребує уваги.",
    ),
    "viewsActShare": MessageLookupByLibrary.simpleMessage(
      "Поділитися екранами",
    ),
    "viewsActShareNetwork": MessageLookupByLibrary.simpleMessage(
      "Відкрити для мережі",
    ),
    "viewsActShareNetworkNote": MessageLookupByLibrary.simpleMessage(
      "Експериментально. Зараз екрани відкриває лише браузер на цьому комп\'ютері. Відкрий їх для інших комп\'ютерів через HTTPS: вони входять через цей комп\'ютер, а їхні браузери попереджають про власний сертифікат Studio.",
    ),
    "viewsActShareNetworkOn": m759,
    "viewsActShareNetworkSite": MessageLookupByLibrary.simpleMessage(
      "Інші комп\'ютери відкривають екрани через HTTPS із сертифікатом сайту. Комп\'ютер, що довіряє CA сайту, не показує попереджень: дивіться «Сервер перегляду».",
    ),
    "viewsActShareNetworkStop": MessageLookupByLibrary.simpleMessage(
      "Лише цей комп\'ютер",
    ),
    "viewsActShareNetworkWaits": MessageLookupByLibrary.simpleMessage(
      "Увімкнено. Інші комп\'ютери відкриють екрани через HTTPS, щойно ними поділяться.",
    ),
    "viewsActShareNote": MessageLookupByLibrary.simpleMessage(
      "Опубліковані екрани відкриваються в браузері на цьому комп\'ютері. Кожен глядач входить під своїм обліковим записом.",
    ),
    "viewsActShareOn": m760,
    "viewsActSharePort": MessageLookupByLibrary.simpleMessage("Змінити порт…"),
    "viewsActSharePortNote": m761,
    "viewsActShareStop": MessageLookupByLibrary.simpleMessage(
      "Припинити показ екранів",
    ),
    "viewsActShareWaits": MessageLookupByLibrary.simpleMessage(
      "Увімкнено. Екрани буде показано після входу на gateway.",
    ),
    "viewsActUnpublish": MessageLookupByLibrary.simpleMessage(
      "Відкликати публікацію",
    ),
    "viewsActUnpublishNote": MessageLookupByLibrary.simpleMessage(
      "Глядачі й кіоски перестають його відкривати; версії лишаються.",
    ),
    "viewsActUnpublishNothing": MessageLookupByLibrary.simpleMessage(
      "Його не опубліковано.",
    ),
    "viewsActionRunning": MessageLookupByLibrary.simpleMessage(
      "Дія виконується…",
    ),
    "viewsAdminsOnly": m762,
    "viewsAlarmsActive": m763,
    "viewsAlarmsNone": MessageLookupByLibrary.simpleMessage(
      "Немає активних тривог",
    ),
    "viewsArtifactsInBrowser": MessageLookupByLibrary.simpleMessage(
      "HTML-сторінки також у браузері",
    ),
    "viewsArtifactsInBrowserNote": MessageLookupByLibrary.simpleMessage(
      "Увімкнено: HTML-сторінки екрана відкриваються також у переглядачі. Вимкнено: тільки в Studio на комп\'ютері. У браузері код сторінки може надіслати те, що сторінка читає, на інший комп\'ютер (у Chrome: через ім\'я, яке браузер шукає). Вимкніть для сторінок, яким не довіряєте.",
    ),
    "viewsBack": MessageLookupByLibrary.simpleMessage("Назад"),
    "viewsBadQuality": MessageLookupByLibrary.simpleMessage("погана якість"),
    "viewsCancel": MessageLookupByLibrary.simpleMessage("Скасувати"),
    "viewsChangedBy": m764,
    "viewsClosed": MessageLookupByLibrary.simpleMessage("закрито"),
    "viewsColChanged": MessageLookupByLibrary.simpleMessage("Змінено"),
    "viewsColPages": MessageLookupByLibrary.simpleMessage("Сторінки"),
    "viewsColState": MessageLookupByLibrary.simpleMessage("Стан"),
    "viewsColView": MessageLookupByLibrary.simpleMessage("Екран"),
    "viewsConfirmRun": m765,
    "viewsConfirmRunTitle": MessageLookupByLibrary.simpleMessage(
      "Виконати цю дію?",
    ),
    "viewsConfirmSet": m766,
    "viewsConfirmSetTitle": MessageLookupByLibrary.simpleMessage(
      "Записати це значення?",
    ),
    "viewsCreate": MessageLookupByLibrary.simpleMessage("Створити"),
    "viewsDensity": MessageLookupByLibrary.simpleMessage("Щільність"),
    "viewsDensityAuto": MessageLookupByLibrary.simpleMessage("За шириною"),
    "viewsDensityKiosk": MessageLookupByLibrary.simpleMessage("Кіоск"),
    "viewsDensityPanel": MessageLookupByLibrary.simpleMessage("Панель"),
    "viewsDetailsTitle": MessageLookupByLibrary.simpleMessage("Деталі екрана"),
    "viewsDraftChanged": m767,
    "viewsEmpty": MessageLookupByLibrary.simpleMessage(
      "Документ нічого не малює.",
    ),
    "viewsEveryone": MessageLookupByLibrary.simpleMessage("усі, хто увійшов"),
    "viewsEyebrow": MessageLookupByLibrary.simpleMessage("Екран"),
    "viewsFactChanged": MessageLookupByLibrary.simpleMessage("Змінено"),
    "viewsFactLink": MessageLookupByLibrary.simpleMessage("Посилання"),
    "viewsFactOpens": MessageLookupByLibrary.simpleMessage("Хто може відкрити"),
    "viewsFactPages": MessageLookupByLibrary.simpleMessage("Сторінки"),
    "viewsFactStyle": MessageLookupByLibrary.simpleMessage("Стиль"),
    "viewsFactTags": MessageLookupByLibrary.simpleMessage("Теги"),
    "viewsFactVersions": MessageLookupByLibrary.simpleMessage("Версії"),
    "viewsFactWrites": MessageLookupByLibrary.simpleMessage(
      "Встановлює значення",
    ),
    "viewsFault": MessageLookupByLibrary.simpleMessage("несправність"),
    "viewsFilterAll": MessageLookupByLibrary.simpleMessage("Усі"),
    "viewsFilterDrafts": MessageLookupByLibrary.simpleMessage("Чернетки"),
    "viewsFilterPublished": MessageLookupByLibrary.simpleMessage(
      "Опубліковані",
    ),
    "viewsFooter": MessageLookupByLibrary.simpleMessage(
      "Екрани зберігаються в Studio на цьому комп\'ютері. Broker тримає дані, які вони показують.",
    ),
    "viewsGroupBrowser": MessageLookupByLibrary.simpleMessage("У браузері"),
    "viewsLab": MessageLookupByLibrary.simpleMessage("Лабораторія виглядів"),
    "viewsLabNote": MessageLookupByLibrary.simpleMessage(
      "Прототип GenUI: збережений документ A2UI з живими значеннями.",
    ),
    "viewsLive": MessageLookupByLibrary.simpleMessage("наживо"),
    "viewsMayWrite": MessageLookupByLibrary.simpleMessage(
      "Може встановлювати значення",
    ),
    "viewsMayWriteNote": MessageLookupByLibrary.simpleMessage(
      "Вимкнено: екран тільки показує. Увімкнено: його елементи керування встановлюють значення і запускають дії, кожну після підтвердження і в межах прав глядача.",
    ),
    "viewsMore": MessageLookupByLibrary.simpleMessage("Ще"),
    "viewsNeverPublished": MessageLookupByLibrary.simpleMessage(
      "не опубліковано",
    ),
    "viewsNew": MessageLookupByLibrary.simpleMessage("Новий екран"),
    "viewsNewDescription": MessageLookupByLibrary.simpleMessage("Опис"),
    "viewsNewId": m768,
    "viewsNewIdNone": MessageLookupByLibrary.simpleMessage(
      "Введіть назву з літерою або цифрою.",
    ),
    "viewsNewName": MessageLookupByLibrary.simpleMessage("Назва"),
    "viewsNewNameHint": MessageLookupByLibrary.simpleMessage("Насосна станція"),
    "viewsNewStart": MessageLookupByLibrary.simpleMessage("Почати з"),
    "viewsNewTags": MessageLookupByLibrary.simpleMessage("Теги"),
    "viewsNewTagsHint": MessageLookupByLibrary.simpleMessage("line2, water"),
    "viewsNewTitle": MessageLookupByLibrary.simpleMessage("Новий екран"),
    "viewsNo": MessageLookupByLibrary.simpleMessage("ні, тільки показує"),
    "viewsNoChecks": MessageLookupByLibrary.simpleMessage(
      "Ще нічого не перевірено.",
    ),
    "viewsNoData": MessageLookupByLibrary.simpleMessage("немає даних"),
    "viewsNoImage": MessageLookupByLibrary.simpleMessage("немає зображення"),
    "viewsNone": MessageLookupByLibrary.simpleMessage(
      "Екранів ще немає. «Новий екран» створить перший.",
    ),
    "viewsNoneFiltered": MessageLookupByLibrary.simpleMessage(
      "Жоден екран не відповідає фільтру.",
    ),
    "viewsOpen": MessageLookupByLibrary.simpleMessage("відкрито"),
    "viewsOpening": MessageLookupByLibrary.simpleMessage(
      "Views lab відкривається…",
    ),
    "viewsOpens": MessageLookupByLibrary.simpleMessage("Хто може відкрити"),
    "viewsOpensHint": MessageLookupByLibrary.simpleMessage(
      "Групи компанії: OT-Engineers, Operators — порожньо: усі, хто увійшов",
    ),
    "viewsOpensKnown": MessageLookupByLibrary.simpleMessage(
      "Групи, які знає Studio",
    ),
    "viewsOpensLegacy": m769,
    "viewsOpensNote": MessageLookupByLibrary.simpleMessage(
      "Опублікований екран відкривають тільки люди цих груп компанії (і адміністратори); локальний обліковий запис відкриває його, тільки коли жодну групу не названо. Це визначає, хто бачить екрани, а не дані: кожне значення і дія все одно потребують власних прав глядача.",
    ),
    "viewsPagesCount": m770,
    "viewsPaste": MessageLookupByLibrary.simpleMessage("Вставити JSONL"),
    "viewsPasted": MessageLookupByLibrary.simpleMessage("Вставлене"),
    "viewsPortConfirm": MessageLookupByLibrary.simpleMessage("Змінити"),
    "viewsPortLabel": MessageLookupByLibrary.simpleMessage("Порт"),
    "viewsPortNote": MessageLookupByLibrary.simpleMessage(
      "Число від 1024 до 65535. Раніше скопійовані посилання перестануть працювати.",
    ),
    "viewsPortTitle": MessageLookupByLibrary.simpleMessage(
      "Порт для спільних екранів",
    ),
    "viewsProject": MessageLookupByLibrary.simpleMessage("Проєкт"),
    "viewsPublished": m771,
    "viewsRefine": MessageLookupByLibrary.simpleMessage(
      "Застосувати уточнення",
    ),
    "viewsRemoveMessage": m772,
    "viewsRemoveTitle": MessageLookupByLibrary.simpleMessage(
      "Видалити цей екран?",
    ),
    "viewsResult": MessageLookupByLibrary.simpleMessage("Остання дія"),
    "viewsResultBadParam": m773,
    "viewsResultNoPage": m774,
    "viewsResultRan": m775,
    "viewsResultRanAnswer": m776,
    "viewsResultWrote": m777,
    "viewsRun": MessageLookupByLibrary.simpleMessage("Виконати"),
    "viewsRunning": MessageLookupByLibrary.simpleMessage("працює"),
    "viewsSample": MessageLookupByLibrary.simpleMessage("Зразок"),
    "viewsSave": MessageLookupByLibrary.simpleMessage("Зберегти"),
    "viewsSaveProject": MessageLookupByLibrary.simpleMessage(
      "Зберегти в Studio",
    ),
    "viewsShareBusy": m778,
    "viewsShareFailed": MessageLookupByLibrary.simpleMessage(
      "Увімкнено, але екрани не показано: сервер не запустився. Дивись журнал.",
    ),
    "viewsShareNoViewer": MessageLookupByLibrary.simpleMessage(
      "Увімкнено, але екрани не показано: у цій збірці Studio немає viewer.",
    ),
    "viewsShow": MessageLookupByLibrary.simpleMessage("Показати"),
    "viewsStopped": MessageLookupByLibrary.simpleMessage("зупинено"),
    "viewsStudioStyle": MessageLookupByLibrary.simpleMessage("стиль Studio"),
    "viewsSubtitle": MessageLookupByLibrary.simpleMessage(
      "Екрани, які ви будуєте для людей, що керують обладнанням: панелі та мнемосхеми на живих значеннях.",
    ),
    "viewsTabChecks": MessageLookupByLibrary.simpleMessage("Перевірки"),
    "viewsTabData": MessageLookupByLibrary.simpleMessage("Дані"),
    "viewsTabMessages": MessageLookupByLibrary.simpleMessage("A2UI"),
    "viewsTemplateDemo": MessageLookupByLibrary.simpleMessage("Демо-завод"),
    "viewsTemplateEmpty": MessageLookupByLibrary.simpleMessage("Порожній"),
    "viewsTitle": MessageLookupByLibrary.simpleMessage("Екрани"),
    "viewsUncertain": MessageLookupByLibrary.simpleMessage("непевне"),
    "viewsUnknownPart": m779,
    "viewsUnservedMessage": m780,
    "viewsUnservedMore": m781,
    "viewsUnservedOpen": MessageLookupByLibrary.simpleMessage(
      "Усе одно відкрити",
    ),
    "viewsUnservedTitle": MessageLookupByLibrary.simpleMessage(
      "Деякі дії не працюватимуть",
    ),
    "viewsVersionLine": m782,
    "viewsWidthDesktop": MessageLookupByLibrary.simpleMessage("Стіл"),
    "viewsWidthPanel": MessageLookupByLibrary.simpleMessage("Панель 10\""),
    "viewsWidthPhone": MessageLookupByLibrary.simpleMessage("Телефон"),
    "viewsWithdrawn": m783,
    "viewsWithheld": MessageLookupByLibrary.simpleMessage(
      "Значення не показано",
    ),
    "viewsWrite": MessageLookupByLibrary.simpleMessage("Записати"),
    "viewsYes": MessageLookupByLibrary.simpleMessage("так"),
    "waitNotRead": MessageLookupByLibrary.simpleMessage(
      "ця Studio не прочитала",
    ),
    "waitNotReadNote": MessageLookupByLibrary.simpleMessage(
      "Відповідь у формі, якої ця Studio не читає; вирішуй на брокері. Дивись Проблеми.",
    ),
    "waitingInQuarantine": MessageLookupByLibrary.simpleMessage(
      "Чекає в карантині",
    ),
    "waitingToBeLetIn": m784,
    "warnLiveTable": MessageLookupByLibrary.simpleMessage(
      "Ця змінна бере таблицю з дроту, тому рушій відмовляється її редагувати. Від\'єднайте її вхід або виберіть іншу змінну.",
    ),
    "warnNoTable": MessageLookupByLibrary.simpleMessage(
      "Жодна таблична змінна цього флоу не має такого id",
    ),
    "wasValue": m785,
    "wasWord": MessageLookupByLibrary.simpleMessage("було"),
    "watchGroup": MessageLookupByLibrary.simpleMessage("Група спостереження"),
    "watchGroups": m786,
    "waysCaution": m787,
    "waysNote": MessageLookupByLibrary.simpleMessage(
      "Вибір — це нове прохання. Його план перевіряють, і він чекає на ваше схвалення крок за кроком.",
    ),
    "waysOut": MessageLookupByLibrary.simpleMessage("Що далі"),
    "welcomeRoleByHand": m788,
    "welcomeRolesFromGroups": m789,
    "welcomeUser": m790,
    "whatItRead": MessageLookupByLibrary.simpleMessage("Що прочитано"),
    "whyAnnounce": MessageLookupByLibrary.simpleMessage(
      "На брокері може бути вимкнено gateway.announce (захищені сайти), або його gateway слухає лише loopback.",
    ),
    "whyBring": MessageLookupByLibrary.simpleMessage(
      "Приносьте власний пакет лише тоді, коли його немає в офіційному списку. Zip, URL або Git-репозиторій зі зібраним пакетом, або один компонент.",
    ),
    "whyBringBackup": MessageLookupByLibrary.simpleMessage(
      "Резервна копія лінка — це один файл з усім потрібним для його повернення. Studio читає тут її маніфест; брокер перевіряє все як новий лінк.",
    ),
    "whyBroker": MessageLookupByLibrary.simpleMessage("Брокер"),
    "whyCheck": MessageLookupByLibrary.simpleMessage(
      "Перед встановленням перевіряються архів і вміст: розмір, шляхи, маніфест і його поля, версія протоколу, для яких хостів є бінарники.",
    ),
    "whyChoose": MessageLookupByLibrary.simpleMessage(
      "Більшість лінків — з офіційного списку: драйвер у wyrmd або пакет із вашого репозиторію. Власний пакет — лише якщо його там немає.",
    ),
    "whyDeauthorized": MessageLookupByLibrary.simpleMessage("Відкликано"),
    "whyFailed": MessageLookupByLibrary.simpleMessage(
      "Брокер відповів success: false. Його повідомлення пояснює чому.",
    ),
    "whyInstalled": MessageLookupByLibrary.simpleMessage(
      "Він працює, має власну ідентичність і оголосив свою гілку.",
    ),
    "whyInstalling": MessageLookupByLibrary.simpleMessage(
      "Це триває кілька секунд. Можна піти — встановлення продовжиться.",
    ),
    "whyMulticast": MessageLookupByLibrary.simpleMessage(
      "Multicast не проходить через цю мережу: гостьовий Wi-Fi, VPN або VLAN без відбивача mDNS.",
    ),
    "whyNew": MessageLookupByLibrary.simpleMessage("Новий"),
    "whyNotRead": MessageLookupByLibrary.simpleMessage("не прочитано"),
    "whyPermission": MessageLookupByLibrary.simpleMessage(
      "Studio, можливо, не має дозволу бачити локальну мережу.",
    ),
    "whyPermissionIos": MessageLookupByLibrary.simpleMessage(
      "Studio, можливо, не має дозволу бачити локальну мережу. iOS: Параметри › Приватність і безпека › Локальна мережа.",
    ),
    "whyPermissionMac": MessageLookupByLibrary.simpleMessage(
      "Studio, можливо, не має дозволу бачити локальну мережу. macOS: Системні параметри › Приватність і безпека › Локальна мережа.",
    ),
    "whyRunBackup": MessageLookupByLibrary.simpleMessage(
      "Залиште його ідентифікатор, щоб відновити, або дайте новий, щоб створити другий лінк. Режим той, у якому він працював.",
    ),
    "whyRunCustom": MessageLookupByLibrary.simpleMessage(
      "Оберіть брокер. Лише брокери, для чийого хоста зібрано пакет, можуть його прийняти; спосіб роботи задає тип пакета.",
    ),
    "whyRunOfficial": MessageLookupByLibrary.simpleMessage(
      "Оберіть брокер, потім як лінк на ньому працюватиме. Вбудований драйвер може працювати в брокері, окремим процесом або на іншій машині.",
    ),
    "whyType": MessageLookupByLibrary.simpleMessage(
      "Ви завжди можете ввести адресу або відкрити посилання чи код зі сторінки System брокера.",
    ),
    "windowClose": MessageLookupByLibrary.simpleMessage("Закрити вікно"),
    "windowMaximize": MessageLookupByLibrary.simpleMessage("Розгорнути"),
    "windowMinimize": MessageLookupByLibrary.simpleMessage("Згорнути"),
    "windowRestore": MessageLookupByLibrary.simpleMessage("Відновити"),
    "wireCopyNote": MessageLookupByLibrary.simpleMessage(
      "Один із кількох дротів у цей вхід: перетягни його на інший вхід або вбік, щоб відв\'язати; подвійний клік теж відв\'язує",
    ),
    "wordOrderReason": MessageLookupByLibrary.simpleMessage(
      "Задається типом даних: суфіксом _wswap, _bswap або _wbswap.",
    ),
    "wouldRun": m791,
    "wouldSend": m792,
    "wouldWrite": m793,
    "writableNeeds": m794,
    "wrongPassword": MessageLookupByLibrary.simpleMessage(
      "Неправильний користувач або пароль. Попросіть адміністратора скинути пароль; gateway ніколи не надсилає його поштою.",
    ),
    "wsAccess": MessageLookupByLibrary.simpleMessage("Доступ"),
    "wsAssistant": MessageLookupByLibrary.simpleMessage("Асистент"),
    "wsExplorer": MessageLookupByLibrary.simpleMessage("Дерево"),
    "wsFlows": MessageLookupByLibrary.simpleMessage("Потоки"),
    "wsHistory": MessageLookupByLibrary.simpleMessage("Історія"),
    "wsLinks": MessageLookupByLibrary.simpleMessage("Лінки"),
    "wsSites": MessageLookupByLibrary.simpleMessage("Сайти"),
    "wsSystem": MessageLookupByLibrary.simpleMessage("Система"),
    "wsViews": MessageLookupByLibrary.simpleMessage("Екрани"),
    "wyrmdOn": m795,
    "yes": MessageLookupByLibrary.simpleMessage("так"),
    "youTag": MessageLookupByLibrary.simpleMessage("ВИ"),
    "yourAnswers": MessageLookupByLibrary.simpleMessage("Ваші відповіді"),
    "yourAnswersNote": MessageLookupByLibrary.simpleMessage(
      "Ваші відповіді. Натисніть крок ліворуч, щоб змінити.",
    ),
    "yourUpstream": MessageLookupByLibrary.simpleMessage("ваш верхній"),
    "zipFile": MessageLookupByLibrary.simpleMessage("Zip-файл"),
  };
}
