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

  static String m2(n) => "${n} вх.";

  static String m3(example) =>
      "Префікс ключа, під яким агент може пропонувати зміни, повністю: ${example}.";

  static String m4(n) => "${n} д тому";

  static String m5(n) => "${n} год тому";

  static String m6(n) => "${n} хв тому";

  static String m7(type) => "збій (${type})";

  static String m8(code) => "HTTP ${code}";

  static String m9(ms) => "${ms} мс";

  static String m10(after) => "з’єднання відхилено через ${after}";

  static String m11(s) => "${s} с";

  static String m12(path) => "не шлюз WYRM: поле ${path} не читається";

  static String m13(id) => "невідомо: потрібен config на sys/links/${id}";

  static String m14(count) =>
      "${Intl.plural(count, one: 'Застосувати 1 зміну', few: 'Застосувати ${count} зміни', other: 'Застосувати ${count} змін')}";

  static String m15(n) =>
      "${Intl.plural(n, one: '1 крок без позначки змінює щось і виконується власним ключем агента; його не можна пропустити. Щоб зупинити його, відхиліть план.', few: '${n} кроки без позначки змінюють щось і виконуються власним ключем агента; їх не можна пропустити. Щоб зупинити їх, відхиліть план.', other: '${n} кроків без позначки змінюють щось і виконуються власним ключем агента; їх не можна пропустити. Щоб зупинити їх, відхиліть план.')}";

  static String m16(n) =>
      "${Intl.plural(n, one: 'Схвалити 1 зміну й запустити', few: 'Схвалити ${n} зміни й запустити', other: 'Схвалити ${n} змін і запустити')}";

  static String m17(site) =>
      "Це завдання на сайті ${site}. Цей шлюз підписує схвалення лише для завдань власного сайту. Схваліть його через шлюз сайту ${site}.";

  static String m18(why) => "Схвалення відхилено; завдання ще чекає. ${why}";

  static String m19(step) =>
      "аргументи кроку ${step} приховано: їхня схема невідома. Покажіть їх, потім схвалюйте.";

  static String m20(n) =>
      "Спершу покажіть аргументи кроку ${n}: його схема невідома, тому їх приховано.";

  static String m21(role) =>
      "Підписує один токен на кожен позначений крок з вашими правами (${role}). Непозначені кроки пропускаються.";

  static String m22(count) => "Попросити адміністратора: ${count}";

  static String m23(n) => "просить приєднатися · ретранслює ${n}";

  static String m24(sites) => "просить ретранслювати: ${sites}";

  static String m25(kib) => "фото, ${kib} КіБ";

  static String m26(time) => "Прочитано ${time}. Зберігається лише в пам\'яті.";

  static String m27(from, time) =>
      "З ${from}, прочитано ${time}. Зберігається лише в пам\'яті.";

  static String m28(code) => "відмовлено (${code})";

  static String m29(id) =>
      "Лінк ${id} уже є на цьому брокері: його буде замінено на місці (той самий драйвер і режим), спершу створюється його точка відновлення.";

  static String m30(size, rights) => "Близько ${size} · ${rights}";

  static String m31(days) =>
      "Створюються під час роботи брокера і зберігаються на ньому ${days} днів. Завантажте копію або надішліть у файлове сховище.";

  static String m32(name) => "Виберіть теку для ${name}";

  static String m33(link) => "Створити копію ${link}";

  static String m34(when) =>
      "Зберігається на брокері до ${when} (резервні копії).";

  static String m35(done, size) => "Завантаження: ${done} з ${size}";

  static String m36(what) => "Копію ${what} не створено";

  static String m37(site) =>
      "У ній ключі сайту: хто має файл і парольну фразу, той адміністратор ${site}.";

  static String m38(link) => "лінк ${link}";

  static String m39(n) => "Щонайменше ${n} символів";

  static String m40(what) => "Створення копії ${what}";

  static String m41(name) => "Видалити ${name}?";

  static String m42(percent) => "створюється · ${percent} %";

  static String m43(percent) => "надсилається · ${percent} %";

  static String m44(name) => "Збережено ${name}";

  static String m45(size, n) => "${size} · секцій: ${n}";

  static String m46(path) => "Збережено до ${path}; SHA-256 перевірено.";

  static String m47(site) =>
      "запечатано для ${site}: відкривається лише на брокері з його ключами";

  static String m48(error) => "Не надіслано: ${error}";

  static String m49(to) => "Надсилання до ${to}";

  static String m50(link) =>
      "Один файл .wyrm-link з усім, що потрібно ${link} для повернення тут або на іншому брокері.";

  static String m51(site) => "Резервна копія ${site}";

  static String m52(link) => "Резервна копія лінка ${link}";

  static String m53(days) => "Зберігається в резервних копіях ${days} днів.";

  static String m54(days) =>
      "Завантажується частинами, коли готова; також зберігається на брокері ${days} днів.";

  static String m55(prop, part) => "Прив\'язати ${prop} елемента ${part}";

  static String m56(block) => "Редагує таблицю ${block}";

  static String m57(n) =>
      "${Intl.plural(n, one: '${n} блок', few: '${n} блоки', other: '${n} блоків')}";

  static String m58(brokers, devices) =>
      "${brokers} брокерів · ${devices} пристроїв";

  static String m59(driver) => "вбудований драйвер ${driver}";

  static String m60(version) => "Знову на ${version}";

  static String m61(tried, version) =>
      "${tried} не пройшла пробний старт. Наступний старт повернув ${version} і відновив площину керування з копії перед оновленням.";

  static String m62(version, latest) => "${version} · доступна ${latest}";

  static String m63(version) => "${version} · актуальна";

  static String m64(version) => "${version} · оновлення відкочено";

  static String m65(version) => "${version} на випробуванні";

  static String m66(version) =>
      "Якщо нова версія записує новішу SCHEMA, ${version} потім її не прочитає: відкат відновлює копію площини керування, зроблену перед оновленням, тож зміни після оновлення втрачаються.";

  static String m67(from, to) => "Зупинено на ${from}, запущено на ${to}";

  static String m68(version) => "${version} підготовлено";

  static String m69(back, all, seconds) => "${back} з ${all} за ${seconds} с";

  static String m70(time) =>
      "Studio втратила шлюз і пробує знову самостійно · ${time}";

  static String m71(version) => "Відкрити журнал ${version}";

  static String m72(site, version) => "${site} перезапускається на ${version}";

  static String m73(site, version) => "Відкотити ${site} до ${version}?";

  static String m74(when) => "можливий до ${when}";

  static String m75(site, version) => "${site} працює на ${version}";

  static String m76(version) =>
      "Оновлення підтверджено; ${version} і копія перед оновленням зберігаються для відкату.";

  static String m77(n) => "${n} с";

  static String m78(version) =>
      "Новий бінарник розміщується поруч із поточним; ${version} залишається на диску.";

  static String m79(version) =>
      "Брокер чисто зупиняється, і менеджер служб запускає ${version} (приблизно 5–15 с без брокера).";

  static String m80(version) =>
      "${version} працює на випробуванні: за 3 хв мають повернутися роутер, шлюз і його лінки.";

  static String m81(version) =>
      "Потім він підтверджує себе. Якщо ні, наступний старт повертає ${version} з копією з кроку 1.";

  static String m82(site, version) => "Оновити ${site} до wyrmd ${version}";

  static String m83(site) => "Введіть ${site} для підтвердження";

  static String m84(site) => "${site} оновлено";

  static String m85(site) => "Оновлення ${site}";

  static String m86(site) => "підписано CA · ${site} CA";

  static String m87(title) => "${title} (процес)";

  static String m88(n) =>
      "${Intl.plural(n, one: '1 блок стає', few: '${n} блоки стають', other: '${n} блоків стають')} одним блоком цього флоу. Дроти, що перетинають його межу, стають його входами та виходами.";

  static String m89(field, names) => "${field} · ${names}";

  static String m90(count) => "ключів верхнього рівня: ${count}";

  static String m91(rev) => "ред. ${rev}";

  static String m92(rev, detail) => "ред. ${rev}: ${detail}";

  static String m93(n) =>
      "${Intl.plural(n, zero: 'нічого · його здогад', one: '1 зміна · його здогад', few: '${n} зміни · його здогад', other: '${n} змін · його здогад')}";

  static String m94(count) =>
      "${Intl.plural(count, zero: 'без дочірніх вузлів', one: '${count} дочірній вузол', few: '${count} дочірні вузли', other: '${count} дочірніх вузлів')}";

  static String m95(entry) => "файлу ${entry} немає в zip";

  static String m96(n) => "записів: ${n}";

  static String m97(hosts) => "немає файлу для ${hosts}";

  static String m98(what) => "${what} завантажує брокер";

  static String m99(kib) => "${kib} KiB";

  static String m100(kib, files) => "${kib} KiB, файлів: ${files}";

  static String m101(id, mode, driver, site, broker, created) =>
      "${id} · ${mode} · ${driver} · із ${site} (wyrmd ${broker}, ${created})";

  static String m102(field) => "немає ${field}";

  static String m103(fields) => "немає або хибні: ${fields}";

  static String m104(name, version) =>
      "${name} ${version}: назва — сегмент ключа, версія — 1–32 знаки з A–Z a–z 0–9 . _ - +";

  static String m105(host) => "немає файлу для ${host}";

  static String m106(file) => "у корені архіву немає ${file}";

  static String m107(file) => "${file} — не JSON";

  static String m108(file, at) => "${file} — не JSON (на знаку ${at})";

  static String m109(file) => "${file} — не об’єкт JSON";

  static String m110(mib) =>
      "${mib} MiB: Studio не читає; брокер перевірить після вивантаження. Назви лінк на наступному кроці";

  static String m111(entry) => "${entry} — не WebAssembly";

  static String m112(kind) =>
      "копія виду ${kind}: «Додати лінк» бере копію лінка (.wyrm-link); копію брокера відновлюють у Системі";

  static String m113(name, version) => "${name} ${version}, є у файлі";

  static String m114(name, version) =>
      "${name} ${version} немає у файлі: він має бути встановлений на брокері";

  static String m115(path) => "шлях не відносний: ${path}";

  static String m116(n) => "wyrm_link ${n}";

  static String m117(found, speak) =>
      "wyrm_link ${found}; брокери працюють з ${speak}";

  static String m118(site) =>
      "запечатано для ${site}: файл відкриється лише на брокері з ключами цього сайту";

  static String m119(name) => "символьне посилання: ${name}";

  static String m120(file) =>
      "${file} має глибшу вкладеність, ніж дозволено маніфесту";

  static String m121(file) =>
      "${file} має глибшу вкладеність, ніж дозволено профілю";

  static String m122(mib, limit) => "${mib} MiB; не більше ніж ${limit} MiB";

  static String m123(mib, limit) =>
      "${mib} MiB у zip; не більше ніж ${limit} MiB";

  static String m124(files, mib, maxFiles, maxMib) =>
      "файлів: ${files}, розпаковано ${mib} MiB; не більше ніж ${maxFiles} і ${maxMib} MiB";

  static String m125(field) => "${field} — поле, якого цей файл не має";

  static String m126(fields) => "невідомі поля: ${fields}";

  static String m127(field, found) =>
      "${field}: ${found} — назва, якої ця Studio не знає";

  static String m128(field) => "${field} має не ту форму, яку має в маніфесті";

  static String m129(field) => "${field} має не ту форму, яку має в профілі";

  static String m130(answer) => "з картки: ${answer}";

  static String m131(answer) => "своїми словами: ${answer}";

  static String m132(count, total) => "${count} з ${total} рядків";

  static String m133(n) => "Список бере щонайбільше ${n} елементів";

  static String m134(choice) => "Збіг: ${choice}";

  static String m135(n) => "Щонайбільше ${n} умов";

  static String m136(port) =>
      "Порт ${port}: показати його на блоці. Дріт у нього замінює значення.";

  static String m137(site) =>
      "${site} під’єднується до нього; там авторизують ${site}.";

  static String m138(size) => "data_dir ${size}";

  static String m139(id) => "Відкликати допуск ${id}?";

  static String m140(flow) =>
      "Чернетка «${flow}» замінить версію, що працює зараз.";

  static String m141(who) => "розгорнув ${who}";

  static String m142(name) => "Забути ${name}?";

  static String m143(method, when) => "${method} · ${when}";

  static String m144(user) =>
      "${user} більше не зможе відмикати ним; лише вхід з паролем. Запис лишається як видалений вами, доки його не забудуть.";

  static String m145(name) => "Видалити ${name}?";

  static String m146(n, where) =>
      "${Intl.plural(n, one: '${n} gateway у ${where} · оголошено через DNS-SD', few: '${n} gateway у ${where} · оголошено через DNS-SD', other: '${n} gateway у ${where} · оголошено через DNS-SD')}";

  static String m147(where) => "Пошук у ${where}…";

  static String m148(where) => "За 8 с у ${where} не відповів жоден gateway";

  static String m149(n, range) =>
      "${Intl.plural(n, one: '${n} gateway у ${range} · знайдено перевіркою діапазону', few: '${n} gateway у ${range} · знайдено перевіркою діапазону', other: '${n} gateway у ${range} · знайдено перевіркою діапазону')}";

  static String m150(range, port) => "Перевірка ${range} на порту ${port}…";

  static String m151(steps) =>
      "Завдання виконано. Пропущені кроки: ${steps}. Попросіть їх окремим завданням; його план схвалюють окремо.";

  static String m152(device) =>
      "Працює на ${device}; брокер не може його запустити чи зупинити.";

  static String m153(id) => "Параметри ${id}";

  static String m154(time) =>
      "Решта подробиць у журналі брокера близько ${time}.";

  static String m155(field) =>
      "У формі поле ${field} позначено; виправте його та надішліть знову.";

  static String m156(role, site) =>
      "Ваша роль: ${role}. На ${site} нічого не змінено.";

  static String m157(call, key) => "${call} на ${key}";

  static String m158(type) => "studio · ${type}";

  static String m159(label, value) => "${label}: ${value}";

  static String m160(thing) => "розгорнути ${thing}";

  static String m161(thing) => "встановити ${thing}";

  static String m162(thing) => "отримати список ${thing}";

  static String m163(thing) => "увійти до ${thing}";

  static String m164(thing) => "відкрити ${thing}";

  static String m165(thing) => "прочитати ${thing}";

  static String m166(thing) => "вилучити ${thing}";

  static String m167(call, thing) => "виконати ${call} на ${thing}";

  static String m168(thing) => "зберегти ${thing}";

  static String m169(thing) => "запустити ${thing}";

  static String m170(step) => "завершити «${step}»";

  static String m171(thing) => "зупинити ${thing}";

  static String m172(thing) => "записати ${thing}";

  static String m173(thing) => "Розгортання ${thing}";

  static String m174(thing) => "Встановлення ${thing}";

  static String m175(thing) => "Список ${thing}";

  static String m176(thing) => "Вхід до ${thing}";

  static String m177(thing) => "Відкриття ${thing}";

  static String m178(thing) => "Читання ${thing}";

  static String m179(thing) => "Вилучення ${thing}";

  static String m180(call, thing) => "${call} на ${thing}";

  static String m181(thing) => "Збереження ${thing}";

  static String m182(thing) => "Запуск ${thing}";

  static String m183(thing) => "Зупинка ${thing}";

  static String m184(thing) => "Запис ${thing}";

  static String m185(offset, size) =>
      "Файл закінчився на ${offset} з ${size} байтів.";

  static String m186(why) => "${why}. Нічого не надіслано.";

  static String m187(flow) =>
      "Визначення флоу ${flow} не те, яке читає Studio.";

  static String m188(name) =>
      "Блок бібліотеки ${name} не той, який читає Studio.";

  static String m189(platform) => "На ${platform} немає ключа пристрою.";

  static String m190(call) => "${call}";

  static String m191(name) => "Жоден лінк не запускає пакет ${name}.";

  static String m192(site) => "Брокер на ${site} не відповів.";

  static String m193(status) => "Брокер відповів ${status} без повідомлення.";

  static String m194(status, message) => "${status}: ${message}";

  static String m195(task) =>
      "Запис завдання ${task} не той, який читає Studio.";

  static String m196(id) => "пристрій ${id}";

  static String m197(time) => "${time} (місцевий)";

  static String m198(doing, site) => "${doing}: помилка на ${site}";

  static String m199(doing) => "${doing}: помилка";

  static String m200(site, what) => "${site} зайнятий: ${what} не почато";

  static String m201(thing) => "${thing} більше немає";

  static String m202(thing) => "Історія ${thing} недоступна";

  static String m203(site) => "${site} не відповідає";

  static String m204(thing) => "Не вдалося прочитати ${thing}";

  static String m205(what) => "Ви не можете ${what}";

  static String m206(site) => "Живі значення з ${site} зупинилися";

  static String m207(what) => "Studio не вдалося ${what}";

  static String m208(thing, call) => "${thing} не підтримує ${call}";

  static String m209(seconds) => "Ще раз через ${seconds} с";

  static String m210(what, field) => "${what} Не читається поле ${field}.";

  static String m211(user, role) => "${user} (${role})";

  static String m212(s) => "кожні ${s} с";

  static String m213(version) => "v${version}";

  static String m214(reason) =>
      "Нечитаний файл не вдалося відкласти: ${reason}";

  static String m215(name) =>
      "Нечитаний файл лишиться поруч із новим як ${name}. Ви знову додасте свої gateway та увійдете.";

  static String m216(panel) => "Studio не вдалося намалювати: ${panel}";

  static String m217(panel) => "Не вдалося намалювати: ${panel}";

  static String m218(word, n) => "${word} ${n}";

  static String m219(when) => "уперше ${when}";

  static String m220(mode) =>
      "замінює цей план; з require_approval «${mode}» кроки запису нового плану виконуються без людини";

  static String m221(v) => "v${v} розгорнуто";

  static String m222(v) => "v${v} · помилка";

  static String m223(row) => "Рядок ${row}";

  static String m224(row, label) => "Рядок ${row} · ${label}";

  static String m225(n) => "Запуск ${n}";

  static String m226(done, total) => "${done} з ${total}";

  static String m227(n) =>
      "${Intl.plural(n, one: '${n} з помилкою', few: '${n} з помилкою', other: '${n} з помилкою')}";

  static String m228(n) =>
      "${Intl.plural(n, one: '${n} крок', few: '${n} кроки', other: '${n} кроків')}";

  static String m229(v) => "v${v} зупинено";

  static String m230(v) => "Версія ${v}";

  static String m231(site) => "Потоки на ${site}";

  static String m232(count) => "Блоків: ${count}";

  static String m233(label) => "Відкріпити «${label}» від блока";

  static String m234(task, steps) =>
      "Виконай кроки, пропущені в плані завдання ${task}: ${steps}.";

  static String m235(n) =>
      "${n} не записано: ваші права вже сплили. Вони діють 5 хв після вашого останнього виклику в цій задачі; хід після запуску їх не поновлює.";

  static String m236(n) => "${n} не записано: це не ключ вузла.";

  static String m237(n) => "${n} не записано: задача тримає не більше 12.";

  static String m238(n) =>
      "${n} не записано: поза тим, що можете читати ви або агент.";

  static String m239(n) =>
      "${n} не записано: ваші права не були відомі (агент перезапустився, або запит їх не мав).";

  static String m240(host, ms) => "${host} · відповів за ${ms} мс";

  static String m241(host) => "Немає відповіді від ${host}";

  static String m242(key) => "Перейти до ${key}";

  static String m243(id) => "Доступ для ${id}";

  static String m244(site) =>
      "Вузол під wy/${site}/downstream, dataflows або storage. Пишіть ${site} як є: брокер підставить власну назву.";

  static String m245(node) => "Розкажіть, що знаєте про ${node}…";

  static String m246(days) => "сирі дані ${days} д";

  static String m247(n) => "${n} рядів";

  static String m248(size) => "Історик ${size}";

  static String m249(id) => "Історія параметрів ${id}";

  static String m250(status) =>
      "Не вдалося прочитати історію: ${status}. Подробиці в «Проблемах».";

  static String m251(main, standby) => "${main} · резерв ${standby}";

  static String m252(n) =>
      "${Intl.plural(n, one: '1 вхід', few: '${n} входи', other: '${n} входів')}";

  static String m253(name) =>
      "${name} ще нічого не читає. Надайте йому читання на вузли, значення яких ідуть угору.";

  static String m254(name, broker) => "${name} встановлено на ${broker}.";

  static String m255(n) =>
      "${Intl.plural(n, zero: 'у цьому флоу немає екземплярів', one: '1 екземпляр у цьому флоу', few: '${n} екземпляри в цьому флоу', other: '${n} екземплярів у цьому флоу')} · зміна тут змінює всі";

  static String m256(count) => "Скопійовано ключів: ${count}";

  static String m257(lag) => "відставання ${lag}";

  static String m258(time) => "останнє читання ${time}";

  static String m259(n) =>
      "${Intl.plural(n, one: 'уже ${n} лінк', few: 'уже ${n} лінки', other: 'уже ${n} лінків')}";

  static String m260(n) =>
      "${Intl.plural(n, one: '${n} лінк', few: '${n} лінки', other: '${n} лінків')}";

  static String m261(site) =>
      "Запускає і стежить ${site}: вбудовані драйвери і встановлені пакети. Їх можна зупинити, змінити, оновити й видалити.";

  static String m262(site) => "Лінки на ${site}";

  static String m263(first, last) => "${first} і ${last}";

  static String m264(status) =>
      "Не вдалося прочитати список дочірніх вузлів: ${status}. Подробиці в «Проблемах».";

  static String m265(first, last) => "${first} або ${last}";

  static String m266(n) =>
      "${Intl.plural(n, one: '1 зміна чекає в «Переглянути і застосувати»; її збережено.', few: '${n} зміни чекають у «Переглянути і застосувати»; їх збережено.', other: '${n} змін чекають у «Переглянути і застосувати»; їх збережено.')}";

  static String m267(reason) => "Шлюз відмовив: ${reason}.";

  static String m268(user, site, min) =>
      "${user} на ${site} · заблоковано після ${min} хв без дій. Значення і дерево приховано; лінки, потоки і сесія працюють далі.";

  static String m269(id) => "Журнал ${id}";

  static String m270(name) => "${name} (спосіб, якого ця Studio не знає)";

  static String m271(n) =>
      "${Intl.plural(n, one: 'його вживає 1 екземпляр', few: 'його вживають ${n} екземпляри', other: 'його вживають ${n} екземплярів')}";

  static String m272(n) => "бібліотека v${n}";

  static String m273(n) => "вжито: ${n}";

  static String m274(n) => "v${n}";

  static String m275(kind, count) => "${kind} · дій: ${count}";

  static String m276(status) =>
      "Не вдалося прочитати опис: ${status}. Подробиці в «Проблемах».";

  static String m277(n) =>
      "${Intl.plural(n, zero: 'Скласти план', one: 'Скласти план для 1 пристрою', few: 'Скласти план для ${n} пристроїв', other: 'Скласти план для ${n} пристроїв')}";

  static String m278(count) =>
      "${Intl.plural(count, one: '… ще ${count} байт', few: '… ще ${count} байти', other: '… ще ${count} байтів')}";

  static String m279(count) =>
      "${Intl.plural(count, one: 'ще ${count} рядок', few: 'ще ${count} рядки', other: 'ще ${count} рядків')}";

  static String m280(level, section) => "потрібен ${level} на ${section}";

  static String m281(user, site) => "Що досягають ролі ${user} на ${site}";

  static String m282(count) => "Вибрано: ${count}";

  static String m283(level, path) => "потрібен рівень ${level} на ${path}";

  static String m284(level, have) => "Потрібно ${level} · у вас ${have}";

  static String m285(level) => "Потрібно ${level} · у вас є";

  static String m286(action) => "Цей вузол не має дії ${action}.";

  static String m287(param) => "Драйвер не має параметра ${param}.";

  static String m288(time) => "✓ Запит надіслано о ${time}";

  static String m289(site) =>
      "Адміністратори ${site} бачать його в Доступ › Вхід › Запити. Залиште це вікно відкритим: Studio впустить вас, щойно буде надано роль, або повідомить про відмову.";

  static String m290(admin) => "Відхилив ${admin}";

  static String m291(site) =>
      "Адміністратори ${site} не надали вам ролі. Запитайте когось із них чому, потім вийдіть.";

  static String m292(groups) => "групи: ${groups}";

  static String m293(site) =>
      "${site} не відповів кілька разів поспіль. Попросіть ще раз, щоб чекати далі; ваш запит залишається в адміністраторів.";

  static String m294(site) =>
      "Можете попросити адміністраторів ${site} ще раз.";

  static String m295(time) => "Запит надіслано ${time}, відповіді немає 7 днів";

  static String m296(method) => "вхід через ${method}";

  static String m297(method, site) =>
      "${method} знає вас, але жодна з ваших груп не відповідає ролі на цьому шлюзі, і ніхто не додав її для вас. Зверніться до адміністраторів ${site}; роль обирають вони.";

  static String m298(site) =>
      "Цей обліковий запис не має ролі на цьому шлюзі. Зверніться до адміністраторів ${site}; роль обирають вони.";

  static String m299(site) => "Ви ще не маєте ролі на ${site}";

  static String m300(site) =>
      "До того часу на ${site} для вас нічого не відкрито.";

  static String m301(site) => "немає: ${site} — вершина";

  static String m302(site) => "підписано CA сайту ${site} (відомий)";

  static String m303(site) => "сертифікат CA сайту ${site}, закріплено";

  static String m304(version) => "wyrmd ${version}";

  static String m305(name) => "Відкрити історію ${name}";

  static String m306(site) => "Дерево покаже wy/${site}.";

  static String m307(node) => "Відкрити ${node} в Explorer";

  static String m308(id) => "Відкрити tasks/${id}";

  static String m309(site) => "Відкриваємо дерево сайту ${site}…";

  static String m310(level, path) => "${level} на ${path}";

  static String m311(action, name) => "Виконати «${action}» для ${name}?";

  static String m312(time) => "надіслано ${time}";

  static String m313(count) => "Напрямки · ${count}";

  static String m314(count) => "${count} чекає";

  static String m315(name) => "пакет ${name}";

  static String m316(n) =>
      "${Intl.plural(n, one: '1 випадок', few: '${n} випадки', other: '${n} випадків')}";

  static String m317(n) =>
      "${Intl.plural(n, zero: 'без параметрів', one: '${n} параметр', few: '${n} параметри', other: '${n} параметрів')}";

  static String m318(rev) => "Параметри (ревізія ${rev}, JSON)";

  static String m319(detail) => "Це не JSON: ${detail}";

  static String m320(n) =>
      "Додано ${n} ключів, найбільше для одного запиту. Спершу приберіть один.";

  static String m321(site) =>
      "Додайте вузол ${site} як @-чип: фільтруйте або введіть його ключ";

  static String m322(key) => "${key} поза тим, що агент може читати";

  static String m323(key) => "Додати ${key}";

  static String m324(site) => "${site} · вибрано в цій мережі";

  static String m325(site) =>
      "${site} · вибрано в цій мережі · резерв заповнено";

  static String m326(now, atRun) =>
      "чекає на схвалення · перевірено зараз: ${now}, під час виконання: ${atRun}";

  static String m327(n) => "потребує кроку ${n}";

  static String m328(path) =>
      "Збережено ${path}. Запустіть його через wyrm-agent run.";

  static String m329(steps) =>
      "Секретних аргументів у файлі немає: ${steps}. Додайте їх перед запуском.";

  static String m330(n, names) => "крок ${n}: ${names}";

  static String m331(s) => "${s} с";

  static String m332(n) =>
      "${Intl.plural(n, one: 'План · ${n} крок', few: 'План · ${n} кроки', many: 'План · ${n} кроків', other: 'План · ${n} кроку')}";

  static String m333(s) => "тайм-аут ${s} с";

  static String m334(n) =>
      "${Intl.plural(n, one: '${n} точка', few: '${n} точки', other: '${n} точок')}";

  static String m335(n) =>
      "${Intl.plural(n, one: '1 порт', few: '${n} порти', other: '${n} портів')}";

  static String m336(step) => "${step} · пізніше";

  static String m337(site) => "Читання дерева сайту ${site}";

  static String m338(message) => "Чернетка не запускається: ${message}";

  static String m339(reason) =>
      "Недоступно: /api/info не відповів (${reason}).";

  static String m340(version) =>
      "Недоступно: цьому gateway потрібна Studio ${version} або новіша.";

  static String m341(count) =>
      "${Intl.plural(count, one: '1 проблема', few: '${count} проблеми', many: '${count} проблем', other: '${count} проблеми')}";

  static String m342(name) => "${name} встановлено";

  static String m343(name) => "Встановлення ${name}…";

  static String m344(sites) => "досягає ${sites}";

  static String m345(status) =>
      "Не вдалося прочитати значення: ${status}. Подробиці в «Проблемах».";

  static String m346(site) => "Записані точки, які ви можете читати на ${site}";

  static String m347(n) => "Записані точки · ${n}";

  static String m348(field) =>
      "Цей брокер не може прив\'язати ${field} (його рушій флоу старший за ADR 0040)";

  static String m349(field) => "${field} не має входу: введіть значення";

  static String m350(from, to) => "${from} не підходить до ${to}";

  static String m351(cn) => "Відхилити ${cn}?";

  static String m352(n) =>
      "${Intl.plural(n, one: 'ретранслює ${n} сайт', few: 'ретранслює ${n} сайти', other: 'ретранслює ${n} сайтів')}";

  static String m353(id) => "Видалити ${id}?";

  static String m354(name) => "Видалити ${name}?";

  static String m355(id) =>
      "Цей план замінило завдання tasks/${id}, і його не можна схвалити. Схваліть план того завдання.";

  static String m356(action) => "Результат · ${action}";

  static String m357(what) => "повертає ${what}";

  static String m358(audit) =>
      "Кожен запис перевіряє лінк і фіксує в ${audit}. Значення зʼявляється лише після зворотного читання.";

  static String m359(rev) => "Ревізія ${rev}";

  static String m360(rev) => "Ревізія ${rev} · діє";

  static String m361(n) => "${n} MiB";

  static String m362(n) => "${n} мс";

  static String m363(path) => "на ${path}";

  static String m364(site, user, role, level) =>
      "Сайт ${site} · застосовується з вашими правами: ${user}, ${role} (${level})";

  static String m365(role, site) => "${role} на ${site}";

  static String m366(rev) => "Повернути ревізію ${rev}?";

  static String m367(count) => "з ${count}";

  static String m368(n) =>
      "${Intl.plural(n, one: '${n} рядок', few: '${n} рядки', other: '${n} рядків')}";

  static String m369(key) => "Ключ «${key}» уже має інше поле";

  static String m370(site, broker) => "З ${site} · wyrmd ${broker}";

  static String m371(when, n, sealed) =>
      "Створено ${when} · секцій: ${n} · секрети: ${sealed}";

  static String m372(fresh, exists) =>
      "Лінки: нових ${fresh}, наявних тут ${exists}";

  static String m373(site) => "Копія іншого сайту: ${site}";

  static String m374(files) => "Замінити ключі сайту: ${files}";

  static String m375(site) => "${site} перезапускається і застосовує копію";

  static String m376(site) => "Відновити ${site} з резервної копії";

  static String m377(done, size) => "Вивантаження: ${done} з ${size}";

  static String m378(user) =>
      "Виконується як ${user}. Нічого більше в дереві не змінюється, якщо результат не використати.";

  static String m379(s) => "усі кроки пройшли · ${s} с";

  static String m380(steps) => "виконано · пропущені кроки: ${steps}";

  static String m381(steps) =>
      "зупинено · кроки ${steps} щось змінили й лишаються виконаними";

  static String m382(n) =>
      "зупинено · крок ${n} щось змінив і лишається виконаним";

  static String m383(n, of) => "Виконання · крок ${n} з ${of}";

  static String m384(of) => "Виконання · кроків: ${of}";

  static String m385(site) => "Працює на ${site}";

  static String m386(task) => "Зберегти план завдання ${task}";

  static String m387(name) => "${name}";

  static String m388(date) => "додано ${date}";

  static String m389(site) =>
      "Встановлено ${site} (gateway.devices.step_up: config); тут це не вимкнути.";

  static String m390(site) =>
      "${site} цього не просить (gateway.devices.step_up: none); увімкнути може лише шлюз.";

  static String m391(site) => "Ваші пристрої на ${site}";

  static String m392(n) =>
      "${Intl.plural(n, zero: 'пароль потрібен сьогодні', one: 'пароль потрібен за 1 день', few: 'пароль потрібен за ${n} дні', other: 'пароль потрібен за ${n} днів')}";

  static String m393(site, max) =>
      "Приховує дерево і значення; сесію і «Переглянути і застосувати» збережено. ${site} дозволяє щонайбільше ${max} хв.";

  static String m394(n) => "${n} хв";

  static String m395(device) => "На ${device}";

  static String m396(site) => "${site} просить ваш пароль перед новим ключем.";

  static String m397(site, state, max, days, confirm) =>
      "Політика ${site}: пристрої ${state} · до ${max} · пароль кожні ${days} днів${confirm}. Адміністратор бачить і видаляє пристрої в Доступ › Користувачі.";

  static String m398(admin) => "видалив ${admin}";

  static String m399(user) =>
      "Усі сесії й усі пристрої ${user} завершуються, цей теж.";

  static String m400(store, date, device) =>
      "Ключ у ${store}, додано ${date}. Вимкнення видаляє ключ тут і ${device} з ваших пристроїв.";

  static String m401(store) =>
      "Вимкнено: Studio тут питає пароль. Увімкнення створює ключ у ${store}.";

  static String m402(s) => "${s} с";

  static String m403(level) => "Рівень журналу ${level}";

  static String m404(site) =>
      "Адміністратор ${site} вимкнув цей обліковий запис.";

  static String m405(site) =>
      "Шлюз перевіряє, хто це; ролі визначають, що можна робити. Секрети лишаються запечатаними на ${site} і більше не показуються. Кожна зміна тут — config і потрапляє в аудит.";

  static String m406(value, count) => "${value} (ще ${count} не взято)";

  static String m407(name) => "Вилучити атрибут ${name}?";

  static String m408(name, from) => "${name} ← ${from}";

  static String m409(type) => "${type} · Вилучити";

  static String m410(count, source) => "зіставлено: ${count} · з ${source}";

  static String m411(time) => "перевірено ${time}";

  static String m412(name, groups) => "імʼя: ${name} · групи: ${groups}";

  static String m413(label) => "Продовжити з ${label}";

  static String m414(site) =>
      "${site} не зміг досягти каталогу. Ваш пароль не перевірено.";

  static String m415(site, seconds) =>
      "${site} не зміг досягти каталогу за ${seconds} с. Ваш пароль не перевірено.";

  static String m416(label) => "Каталог ${label} не відповідає";

  static String m417(label) => "Каталог ${label}";

  static String m418(time, n) =>
      "discovery прочитано ${time} · ключів підпису: ${n}";

  static String m419(role) => "Прибрати ${role}";

  static String m420(groups) => "групи ${groups}";

  static String m421(role, by, date, end) =>
      "${role} · ${by}, ${date} · ${end}";

  static String m422(site) =>
      "Обліковий запис, який адміністратор ${site} створив на цьому шлюзі.";

  static String m423(site) =>
      "Локальні облікові записи мають лише адміністратори ${site} (вхід: лише локальні адміністратори). Користуйтеся ним, коли вхід компанії недоступний.";

  static String m424(site, label) => "${site} не може досягти ${label}.";

  static String m425(time) => "останній вхід ${time}";

  static String m426(directory, site) =>
      "${directory} відповідає в мережі обʼєкта. Сам вхід через браузер заблокує всіх, коли ${site} без інтернету.";

  static String m427(site) =>
      "З локальним обліковим записом тут входять лише адміністратори ${site}.";

  static String m428(group) => "Змінити роль для ${group}";

  static String m429(group, role) => "${group} → ${role}";

  static String m430(name, site) =>
      "${name} уже є локальним обліковим записом на ${site}. Зверніться до адміністратора.";

  static String m431(methods) => "вхід: ${methods}";

  static String m432(text) => "«${text}»";

  static String m433(hours, days) =>
      "кожні ${hours} год · повторний вхід кожні ${days} дн.";

  static String m434(label) => "Видалити ${label}?";

  static String m435(by) => "Відхилено, ${by} · людині повідомлено";

  static String m436(role, end, by) =>
      "✓ Надано ${role} (${end}), ${by} · людина увійшла";

  static String m437(n) => "Запити на доступ · ${n}";

  static String m438(date) => "задано ${date}";

  static String m439(name) => "Завершити всі сеанси ${name}?";

  static String m440(site) => "${site} не відповів. Спробуйте ще раз.";

  static String m441(site, label) =>
      "${site} не прийняв відповідь ${label}. Спробуйте ще раз або зверніться до адміністратора.";

  static String m442(step, ms) => "${step} · ${ms} мс";

  static String m443(label) => "Перевірка ${label}";

  static String m444(ok, all) =>
      "Перевірено ${ok} з ${all} · завершіть справжнім входом";

  static String m445(seconds, days) =>
      "${seconds} с на сервер · повторний вхід кожні ${days} дн.";

  static String m446(label) => "Вимкнути ${label}?";

  static String m447(date) => "до ${date}";

  static String m448(ways) => "Скористайтеся: ${ways}.";

  static String m449(label) => "Користувач ${label}";

  static String m450(label, site) =>
      "${label} прийняв вас · назад на шлюзі ${site}";

  static String m451(label) =>
      "Очікування ${label} (пароль, MFA — як вимагає ваша компанія)…";

  static String m452(site) =>
      "Studio ніколи не бачить ваш пароль компанії. Браузер повертається на шлюз ${site}, а шлюз передає Studio одноразовий код лише для цього входу.";

  static String m453(label) => "Відкрито ${label} у вашому браузері";

  static String m454(site) => "Studio отримує сеанс від ${site}";

  static String m455(label) => "пароль ${label} нижче";

  static String m456(name, roles) => "${name} отримає: ${roles}";

  static String m457(site) => "Сайти навколо ${site}";

  static String m458(site) =>
      "До чого під’єднаний ${site} і що під’єднано до нього: брокери вище й нижче, виводи, якими його дані залишають сайт, і пристрої, чиї лінки працюють поза брокером.";

  static String m459(count) =>
      "${Intl.plural(count, one: '${count} байт', few: '${count} байти', other: '${count} байтів')}";

  static String m460(count) =>
      "${Intl.plural(count, one: '${count} символ', few: '${count} символи', other: '${count} символів')}";

  static String m461(count) =>
      "${Intl.plural(count, one: '${count} стовпець', few: '${count} стовпці', other: '${count} стовпців')}";

  static String m462(count) =>
      "${Intl.plural(count, one: '${count} елемент', few: '${count} елементи', other: '${count} елементів')}";

  static String m463(count) =>
      "${Intl.plural(count, one: '${count} ключ', few: '${count} ключі', other: '${count} ключів')}";

  static String m464(count) =>
      "${Intl.plural(count, one: '${count} рядок', few: '${count} рядки', other: '${count} рядків')}";

  static String m465(count) =>
      "${Intl.plural(count, one: '${count} рядок', few: '${count} рядки', other: '${count} рядків')}";

  static String m466(count) =>
      "${Intl.plural(count, zero: 'Немає підготовлених змін', one: '${count} підготовлена зміна', few: '${count} підготовлені зміни', other: '${count} підготовлених змін')}";

  static String m467(was) => "підготовлено · було ${was}";

  static String m468(site, ago) =>
      "${site} не відповідає. Показано: останнє, що він відповів, ${ago}.";

  static String m469(site) =>
      "${site} не відповідає. Показано: останнє, що він відповів.";

  static String m470(site, ago) =>
      "Показано: відповіді ${site}, збережені ${ago}. Читаю їх знову…";

  static String m471(host) => "Резерв: ${host}";

  static String m472(n, total) => "Крок ${n} з ${total}";

  static String m473(host) => "З’єднання з ${host}";

  static String m474(n) => "пропущено: потрібен крок ${n}";

  static String m475(name) => "додати користувача ${name}";

  static String m476(op, field, to) => "${op} ${field} = ${to}";

  static String m477(name) => "Підтвердити через ${name}";

  static String m478(name, site, device) =>
      "${name} підписує лише цей запит: ${site} отримує доказ, прив’язаний до цих змін, і лишається підтвердженим на ${device} 5 хвилин.";

  static String m479(name) => "вимкнути користувача ${name}";

  static String m480(name) => "увімкнути користувача ${name}";

  static String m481(site) =>
      "${site} не прийняв підтвердження: ключ більше не відкривається";

  static String m482(n, site) =>
      "${Intl.plural(n, one: 'Застосувати 1 зміну на ${site}.', few: 'Застосувати ${n} зміни на ${site}.', other: 'Застосувати ${n} змін на ${site}.')} ${site} просить свіже підтвердження перед змінами рівня config.";

  static String m483(site) =>
      "Введіть пароль: ${site} лишається підтвердженим 5 хвилин.";

  static String m484(site, reason) =>
      "${site} не прийняв підтвердження: ${reason}";

  static String m485(name) => "вилучити користувача ${name}";

  static String m486(name) => "записати ${name}";

  static String m487(name) => "задати пароль ${name}";

  static String m488(name) => "задати ролі ${name}";

  static String m489(name) =>
      "${name} не підтвердив. Спробуйте ще раз або введіть пароль.";

  static String m490(name) => "Очікування ${name}…";

  static String m491(n) => "Зупинено на кроці ${n}";

  static String m492(n, code) => "Зупинено на кроці ${n} · ${code}";

  static String m493(why) =>
      "${why}\nЗроблене до нього лишається; ніщо не скасовується само.";

  static String m494(version, os) => "${version} (${os})";

  static String m495(version, language) => "Studio ${version} · ${language}";

  static String m496(n) => "Відмов ACL побільшало на ${n}";

  static String m497(from) =>
      "acl_denied дорівнював ${from}, коли цей екран показували востаннє";

  static String m498(n) => "Резерв відстає на ${n} записів";

  static String m499(n) => "Відкладено розгалужень після розколу: ${n}";

  static String m500(site) => "${site} чекає на Authorize";

  static String m501(n) => "Нижчий брокер, що ретранслює сайтів: ${n}";

  static String m502(id) =>
      "sys/links/${id}/state має стан failed; причина в його журналі";

  static String m503(id) => "${id} не працює";

  static String m504(name) =>
      "${name} чекає в карантині, ця Studio не прочитала запис";

  static String m505(cn) => "${cn} чекає в карантині";

  static String m506(cn) => "Невідомий сертифікат CN ${cn}";

  static String m507(cn, t) => "Невідомий сертифікат CN ${cn} від ${t}";

  static String m508(n) =>
      "${Intl.plural(n, one: '${n} людина просить доступ', few: '${n} людини просять доступ', other: '${n} людей просять доступ')}";

  static String m509(size) =>
      "Усе, чим володіє брокер, лежить у його `data_dir` (тут ${size}). Studio не робить резервних копій: вони містять ключі сайту, їх роблять на хості. Кроки, готові до копіювання:";

  static String m510(n) =>
      "Наборів записів, відкладених після того, як обидва брокери були активні (усунений розкол): ${n}. Запис аудиту `standby_forked` каже які.";

  static String m511(n) =>
      "Записів реєстру, яких ще немає на резерві: ${n}. Перемикання зараз їх втратить.";

  static String m512(n) => "Очистити від’єднані лінки (${n})…";

  static String m513(ids) =>
      "${ids}\n\nЇхні id вибувають і більше не можуть бути використані.";

  static String m514(n) => "Очистити від’єднані лінки: ${n}…";

  static String m515(ids) => "Вилучено: ${ids}";

  static String m516(title) => "Копіювати: ${title}";

  static String m517(url) => "Посилання на посібник скопійовано: ${url}";

  static String m518(id) => "лінк: ${id}";

  static String m519(n) => "Скопійовано рядків: ${n}";

  static String m520(detail) => "Відповідь не є журналом (${detail}).";

  static String m521(path) => "Збережено ${path}";

  static String m522(n) =>
      "Рядків із кільця брокера: ${n} · новіші зверху · `sys/~act/get_log`";

  static String m523(n, m, time) =>
      "Рядків у межах 2 хв від ${time} UTC: ${n} з ${m} · новіші зверху · `sys/~act/get_log`";

  static String m524(t) => "запущено ${t}";

  static String m525(n) => "Потребує уваги · ${n}";

  static String m526(m, time) =>
      "Серед найновіших ${m} рядків немає жодного в межах 2 хв від ${time} UTC. Запитайте більше рядків або очистьте час.";

  static String m527(standby) =>
      "2. У `wyrmd.json5` на обох хостах: `${standby}` і `peers.listen`; радимо `arbiter` оренди на третьому хості.";

  static String m528(t) => "${t} · зараз";

  static String m529(n) => "з ${n}";

  static String m530(name) =>
      "Файл ${name}. Файл .cbor надсилається як є; файл JSON спершу кодується.";

  static String m531(name) => "Профіль ${name} додано";

  static String m532(name) => "Профіль ${name} вилучено";

  static String m533(reason) =>
      "Цей брокер не віддає перелік профілів через шлюз (${reason}). Профіль усе одно можна додати; брокер віддаватиме його як pub/<name>.";

  static String m534(name) => "Вилучити профіль ${name}";

  static String m535(name) =>
      "Брокер перестає віддавати pub/${name} і записує це в журнал аудиту (profile_remove).";

  static String m536(cn) => "зовнішній · CN ${cn}";

  static String m537(size) => "історія ${size} · відкрити Історію";

  static String m538(id) => "${id} не працює · відкрити Лінки";

  static String m539(site) => "${site} · відкрити Сайти";

  static String m540(cn) => "${cn} чекає · відкрити Карантин";

  static String m541(measure, from, to) =>
      "${measure} на вхід і вихід за секунду від ${from} до ${to}";

  static String m542(shown, total) => "${shown} з ${total} рядків";

  static String m543(up) => "нижче ${up}";

  static String m544(level) => "потрібно ${level}";

  static String m545(who) => "від ${who}";

  static String m546(n) => "помилка на кроці ${n}";

  static String m547(agent) => "Кожна задача — вузол: ${agent}/tasks/<id>";

  static String m548(id) => "замінено на ${id}";

  static String m549(who, op, key) => "${who} · ${op} ${key}";

  static String m550(point, range) => "${point} · останні ${range}";

  static String m551(site) => "TLS · сертифікат CA сайту ${site}";

  static String m552(site) => "TLS · CA сайту ${site}, ще не довірено";

  static String m553(site) =>
      "TLS · CA сайту ${site}, закріплено на цьому комп’ютері";

  static String m554(seconds) => "зникне через ${seconds} с";

  static String m555(site) => "лишається, доки ${site} не повернеться";

  static String m556(used, budget) => "${used} з ${budget} токенів";

  static String m557(site) => "Дерево · ${site}";

  static String m558(step) => "середнє за ${step}";

  static String m559(rollup, from, to) => "${rollup} · ${from}–${to}";

  static String m560(at, delta, key, over) =>
      "Δ від A (${at}): ${delta} ${key} за ${over}";

  static String m561(what, range) =>
      "${what}, ${range}. Виберіть діапазон вікном нижче.";

  static String m562(h, m) => "${h} год ${m} хв";

  static String m563(key) => "Ви не можете читати ${key}";

  static String m564(t) => "A · ${t}";

  static String m565(min, max) => "мін ${min} · макс ${max}";

  static String m566(m) => "${m} хв";

  static String m567(point) => "Тренд ${point}";

  static String m568(t) => "сирі · ${t}";

  static String m569(s) => "${s} с";

  static String m570(name) => "Показати або сховати ${name}";

  static String m571(n) => "${n} д";

  static String m572(n) => "${n} год";

  static String m573(n) => "${n} хв";

  static String m574(site) => "Збігається · довіряти ${site}";

  static String m575(host) =>
      "Сертифікат gateway не підписано цим CA, або він не називає ${host}. Нічому не довірено.";

  static String m576(site) => "Вперше на ${site} · перевірте сертифікат";

  static String m577(command) =>
      "На брокері: System › Gateway › Certificate code, або ${command} на його хості.";

  static String m578(site) =>
      "Gateway сайту ${site} має власний CA, якого цей комп’ютер не знає. Порівняйте код із кодом на брокері, перш ніж довіряти: будь-хто в цій мережі може оголосити ім’я.";

  static String m579(unit) => "адреса ${unit}";

  static String m580(name) => "${name} не відкрив ключ";

  static String m581(device) =>
      "Обличчя на ${device} змінилися, тож ключ, який зберігав Studio, більше не відкривається. Людина з новим обличчям не ввійде як ви.";

  static String m582(device) =>
      "Відбитки пальців на ${device} змінилися, тож ключ, який зберігав Studio, більше не відкривається. Людина з новим відбитком не ввійде як ви.";

  static String m583(name) => "${name} вимкнено для цього облікового запису";

  static String m584(site) => "Перевірка ключа на ${site}…";

  static String m585(site) => "підтвердити зміни на ${site}";

  static String m586(site, label) =>
      "${site} просить новий вхід через ${label}";

  static String m587(label, site, name) =>
      "Як часто ${site} просить про це, задає ${label}. Увійдіть з паролем; після цього входу ${name} знову працює.";

  static String m588(label, site, name) =>
      "Як часто ${site} просить про це, задає ${label}. Після входу ${name} знову працює.";

  static String m589(days, name) =>
      "Від останнього пароля тут минуло ${days} днів. Після цього входу ${name} знову працює.";

  static String m590(site, days) => "${site} просить пароль кожні ${days} днів";

  static String m591(site, user) => "увімкнути відмикання ${site} як ${user}";

  static String m592(site, days) =>
      "${site} просить пароль раз на ${days} днів.";

  static String m593(site) =>
      "Працює з ${site}. Інші шлюзи просять свій власний.";

  static String m594(site, standby) =>
      "Працює з ${site} і його резервним ${standby}. Інші шлюзи просять свій власний.";

  static String m595(user, site, store) =>
      "Один ключ для ${user} на ${site}, створений у ${store}. Він ніколи звідти не виходить; Studio ніколи не зберігає ваш пароль.";

  static String m596(label, name) =>
      "Увійдіть через ${label}. ${name} лишається ввімкненим на наступний раз.";

  static String m597(name) =>
      "Увійдіть з паролем. ${name} лишається ввімкненим на наступний раз.";

  static String m598(store, date) => "Ключ у ${store} · додано ${date}";

  static String m599(name, when) => "${name} · ${when}";

  static String m600(name) => "${name} не збігся 3 рази";

  static String m601(site) => "до шлюзу ${site}.";

  static String m602(label) =>
      "Адміністратор вимкнув пристрої на цьому шлюзі. Studio видалив свій ключ; увійдіть через ${label}.";

  static String m603(site) =>
      "${site} більше не дозволяє біометричне відмикання";

  static String m604(name) => "Не вдалося ввімкнути ${name}";

  static String m605(site, user, role) => "Вхід у ${site} як ${user} · ${role}";

  static String m606(name, site, device) =>
      "Замість пароля ${name} відкриває ключ, який доводить ${site}, що на ${device} саме ви.";

  static String m607(name) => "Наступного разу відмикати через ${name}?";

  static String m608(user) => "Пароль для ${user}";

  static String m609(host) => "${host} + резервний";

  static String m610(site, max) =>
      "${site} це дозволяє: біометричні пристрої увімкнено, до ${max} на користувача (gateway.devices). Вимкнути можна в меню облікового запису › Безпека.";

  static String m611(site, user) => "увійти в ${site} як ${user}";

  static String m612(name) => "Знову ввімкнути ${name} після входу";

  static String m613(device, label, name) =>
      "Адміністратор видалив ${device} з ваших пристроїв. Увійдіть через ${label}; потім можна знову ввімкнути ${name}.";

  static String m614(device, name) =>
      "Адміністратор видалив ${device} з ваших пристроїв. Увійдіть з паролем; потім можна знову ввімкнути ${name}.";

  static String m615(role, site) => "· ${role} на ${site}";

  static String m616(site) => "Відімкніть, щоб відкрити дерево ${site}.";

  static String m617(device, label, name) =>
      "Шлюз більше не має запису про ${device}. Увійдіть через ${label}; потім можна знову ввімкнути ${name}.";

  static String m618(device, name) =>
      "Шлюз більше не має запису про ${device}. Увійдіть з паролем; потім можна знову ввімкнути ${name}.";

  static String m619(site) => "${site} не знає цього ключа";

  static String m620(name) => "Використати ${name}";

  static String m621(label) => "Увійти через ${label}";

  static String m622(last, method) => "${last} · через ${method}";

  static String m623(method) => "через ${method}";

  static String m624(name) => "Відімкнути через ${name}";

  static String m625(d) => "працює ${d}";

  static String m626(n) => "Оновити лінків: ${n}";

  static String m627(version) => "${version} залишається, лінк не відповів";

  static String m628(package) =>
      "Дайте zip пакета ${package} з вищою версією. Брокер перевіряє його як будь-яке встановлення і оновлює всі лінки пакета.";

  static String m629(links) => "Гарячий старт, без перезапуску: ${links}";

  static String m630(version, when) =>
      "${version} залишається встановленою до ${when}. Точка відновлення запечатана для цього брокера і залишається на ньому.";

  static String m631(n) => "лінків: ${n}";

  static String m632(n, links) => "Лінки, що перезапускаються (${n}): ${links}";

  static String m633(link) => "Відкрити ${link}";

  static String m634(link) => "${link} · перед відновленням з резервної копії";

  static String m635(link, version) =>
      "${link} · ${version} · перед оновленням";

  static String m636(version, links) =>
      "Ці лінки зупиняться і запустяться на ${version}: ${links}. Брокер повертає їхні приватні дані до точки відновлення оновлення, якщо оновлення змінило формат сховища або закінчилося погано; після вдалого оновлення вони зберігають поточні дані. Після цього жодна версія не зберігається: другого відкату немає.";

  static String m637(package, version) => "Відкотити ${package} до ${version}?";

  static String m638(version) => "Відкотити до ${version}…";

  static String m639(version) => "Відкочено до ${version}";

  static String m640(version) => "Лінки працюють на ${version}";

  static String m641(links) => "${links}: повернулися з усіма вузлами.";

  static String m642(state) => "Він змінює формат сховища (зі state ${state})";

  static String m643(state) => "Формат сховища: той самий (state ${state})";

  static String m644(back, gone) =>
      "оголошено знову: ${back} · ще немає або зникло: ${gone}";

  static String m645(n) => "Власний пакет · лінків на ньому: ${n}";

  static String m646(n) => "Пакет репозиторію · лінків на ньому: ${n}";

  static String m647(package, from, to) => "Оновити ${package} ${from} → ${to}";

  static String m648(package, from) => "Оновити ${package} ${from} з файлу";

  static String m649(package) => "${package} оновлено";

  static String m650(package) => "Оновлення ${package} відкочено";

  static String m651(result) => "Брокер завершив його як «${result}»";

  static String m652(package) => "Оновлення ${package}";

  static String m653(package) => "Версії ${package}";

  static String m654(version) => "Що нового у ${version}";

  static String m655(site, upstream) =>
      "${site} не приймає змін config від ${upstream}: увімкни allow_config для upstream ${upstream} на ${site} (sys/upstream) або встанови через gateway ${site}";

  static String m656(source) =>
      "Обліковий запис компанії: ролі приходять із його груп у ${source} при кожному вході, пароля тут немає. Ролі вручну додають і забирають у Доступ › Вхід.";

  static String m657(v) => "Версія ${v} · розгорнута";

  static String m658(site) => "через ${site}";

  static String m659(n) => "${n} кол.";

  static String m660(param) => "Пункт на кожен ${param}";

  static String m661(param) => "на кожен ${param}";

  static String m662(n) =>
      "${Intl.plural(n, zero: 'немає елементів', one: '1 елемент', few: '${n} елементи', many: '${n} елементів', other: '${n} елемента')}";

  static String m663(name, node) => "${name}: дочірній вузол ${node}";

  static String m664(n) =>
      "${Intl.plural(n, one: '1 рядок', few: '${n} рядки', many: '${n} рядків', other: '${n} рядка')}";

  static String m665(n) => "Правило ${n}: коли";

  static String m666(site) => "наживо · ${site}";

  static String m667(delimiter, header) =>
      "Так, як його читає блок: роздільник ${delimiter}, ${header}";

  static String m668(keys) => "${keys} зберігає · Esc скасовує";

  static String m669(keys) => "${keys} зберігає · Esc відкидає зміни";

  static String m670(fingerprint) =>
      "Інші комп\'ютери відкривають екрани через HTTPS. Сертифікат Studio власний, тому браузер один раз попередить: порівняй відбиток SHA-256, який він покаже, з ${fingerprint}";

  static String m671(address) =>
      "Studio показує опубліковані екрани за адресою ${address}, доки працює.";

  static String m672(roles) =>
      "тільки адміністратори (були ролі ${roles}; оберіть групи в «Деталі…»)";

  static String m673(n) => "${n} активних";

  static String m674(who, when) => "${who} · ${when}";

  static String m675(action, key) => "Виконати ${action} на ${key}?";

  static String m676(value, key) => "Записати ${value} у ${key}?";

  static String m677(n) => "v${n} · чернетку змінено";

  static String m678(id) => "Його id буде ${id}";

  static String m679(roles) =>
      "Цей екран був обмежений ролями ${roles}. Тепер екрани відкриваються за групами компанії, тому до збереження його відкривають тільки адміністратори. Назвіть групи тут; якщо зберегти без груп, його зможуть відкрити всі, хто увійшов.";

  static String m680(n) =>
      "${Intl.plural(n, zero: 'немає сторінок', one: '1 сторінка', few: '${n} сторінки', many: '${n} сторінок', other: '${n} сторінки')}";

  static String m681(n) => "v${n} опубліковано";

  static String m682(name) =>
      "${name} з чернеткою і всіма версіями буде видалено з цього комп\'ютера. Скасувати це не можна.";

  static String m683(page) => "Сторінки ${page} немає.";

  static String m684(action, key) => "Виконано ${action} на ${key}";

  static String m685(action, key, answer) =>
      "Виконано ${action} на ${key}: ${answer}";

  static String m686(value, key) => "Записано ${value} у ${key}";

  static String m687(port) =>
      "Увімкнено, але екрани не показано: порт ${port} зайнятий іншою програмою.";

  static String m688(part) => "${part} немає в каталозі";

  static String m689(n, who, when) => "v${n} · ${who} · ${when}";

  static String m690(n) => "v${n} відкликано";

  static String m691(n, who) => "${n} чекають на допуск: ${who}";

  static String m692(value) => "було ${value}";

  static String m693(n) => "Групи спостереження · ${n}";

  static String m694(mode) =>
      "З require_approval «${mode}» план вибраного варіанта виконує кроки запису без людини. Мітка — здогад асистента, а не перевірка. Прочитайте плитку, перш ніж вибрати її.";

  static String m695(role, by, end) => "${role} — надано, ${by} (${end})";

  static String m696(roles, method) => "${roles} — з ваших груп у ${method}";

  static String m697(user) => "Вітаємо, ${user}";

  static String m698(value) => "запустив би на ${value}";

  static String m699(value) => "надіслав би ${value}";

  static String m700(value) => "записав би ${value}";

  static String m701(level) => "Щоб увімкнути, потрібен рівень ${level}";

  static String m702(site) => "wyrmd на ${site}";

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
    "actionInputs": m2,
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
    "addPrefixNote": m3,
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
    "agoDays": m4,
    "agoHours": m5,
    "agoMinutes": m6,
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
    "answerFailed": m7,
    "answerFrom": MessageLookupByLibrary.simpleMessage("Звідки"),
    "answerHint": MessageLookupByLibrary.simpleMessage(
      "Дайте відповідь своїми словами (Cmd+Enter)",
    ),
    "answerHttp": m8,
    "answerLink": MessageLookupByLibrary.simpleMessage("Лінк"),
    "answerMs": m9,
    "answerName": MessageLookupByLibrary.simpleMessage("Назва"),
    "answerNoRoute": MessageLookupByLibrary.simpleMessage(
      "немає мережевого маршруту",
    ),
    "answerNotGateway": MessageLookupByLibrary.simpleMessage("не шлюз WYRM"),
    "answerRefusedAfter": m10,
    "answerRights": MessageLookupByLibrary.simpleMessage("Права"),
    "answerRuns": MessageLookupByLibrary.simpleMessage("Працює"),
    "answerSeconds": m11,
    "answerTimedOut": MessageLookupByLibrary.simpleMessage("час вийшов"),
    "answerUntrusted": MessageLookupByLibrary.simpleMessage(
      "сертифікату не довіряють",
    ),
    "answerWaitingNote": MessageLookupByLibrary.simpleMessage(
      "Асистент чекає на вашу відповідь. До неї нічого не планується. Перезапуск брокера завершує завдання, що чекає.",
    ),
    "answerWrongShape": m12,
    "apiKeyNotSet": MessageLookupByLibrary.simpleMessage("не задано"),
    "apiKeySet": MessageLookupByLibrary.simpleMessage(
      "задано · ніколи не показується",
    ),
    "apiKeyUnknown": m13,
    "appTitle": MessageLookupByLibrary.simpleMessage("WYRM Studio"),
    "apply": MessageLookupByLibrary.simpleMessage("Застосувати"),
    "applyChanges": m14,
    "applyProfile": MessageLookupByLibrary.simpleMessage("Застосувати профіль"),
    "approve": MessageLookupByLibrary.simpleMessage("Схвалити"),
    "approveBrokerNote": MessageLookupByLibrary.simpleMessage(
      "Схвалення допускає його як брокер нижче з указаними ретрансляціями. Спершу порівняйте ключ із його sys/upstream/<цей сайт>/key.",
    ),
    "approveByAgent": m15,
    "approveCount": m16,
    "approveLinkNote": MessageLookupByLibrary.simpleMessage(
      "Схвалення робить його зовнішнім лінком із власною гілкою і токеном; скопіюйте токен на пристрій. Роутер перезавантажується приблизно на секунду. Відхилення відмовляє цьому CN надалі.",
    ),
    "approveNone": MessageLookupByLibrary.simpleMessage(
      "Позначте хоча б один крок.",
    ),
    "approveOtherSite": m17,
    "approveReasonNote": MessageLookupByLibrary.simpleMessage(
      "Схвалення в Studio з\'явиться з наступним кроком. Поки що схвалюй через wyrm-agent.",
    ),
    "approveRefused": m18,
    "approveRefusedChanged": MessageLookupByLibrary.simpleMessage(
      "план або його позначки змінилися після показу. Прочитайте план ще раз і схваліть те, що в ньому зараз.",
    ),
    "approveRefusedHint": MessageLookupByLibrary.simpleMessage(
      "Зніміть позначку з названого кроку й схваліть решту. Коли план виконано, попросіть пропущені кроки окремим завданням: їх схвалюють тоді.",
    ),
    "approveRefusedUnseen": m19,
    "approveReveal": m20,
    "approveSigns": m21,
    "areaCoil": MessageLookupByLibrary.simpleMessage("Coil"),
    "areaDiscrete": MessageLookupByLibrary.simpleMessage("DI"),
    "areaHolding": MessageLookupByLibrary.simpleMessage("HR"),
    "areaInput": MessageLookupByLibrary.simpleMessage("IR"),
    "argsMasked": MessageLookupByLibrary.simpleMessage(
      "Схема цього кроку ще невідома (його вузол створює попередній крок): аргументи приховано, і жоден не потрапить у збережений план.",
    ),
    "askAdminFor": m22,
    "askAdminReason": MessageLookupByLibrary.simpleMessage(
      "Брокер ще не має виклику, щоб надіслати запит адміністратору.",
    ),
    "askButton": MessageLookupByLibrary.simpleMessage("Запитати"),
    "askHint": MessageLookupByLibrary.simpleMessage(
      "Опиши зміну або постав питання про мережу (Cmd+Enter)",
    ),
    "asksToJoin": MessageLookupByLibrary.simpleMessage("просить приєднатися"),
    "asksToJoinRelays": m23,
    "asksToRelay": m24,
    "attrNo": MessageLookupByLibrary.simpleMessage("ні"),
    "attrPhotoSize": m25,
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
    "attrsRead": m26,
    "attrsReadFrom": m27,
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
    "auditRefused": m28,
    "back": MessageLookupByLibrary.simpleMessage("Назад"),
    "backToLinks": MessageLookupByLibrary.simpleMessage("До лінків"),
    "backupPassphrase": MessageLookupByLibrary.simpleMessage(
      "Парольна фраза копії",
    ),
    "backupPassphraseNote": MessageLookupByLibrary.simpleMessage(
      "Лише для копії, запечатаної парольною фразою. Копія, запечатана для свого сайту, фрази не потребує і відкривається лише на брокері з ключами того сайту. Studio її не зберігає.",
    ),
    "backupReplaces": m29,
    "backupRightsAsk": MessageLookupByLibrary.simpleMessage(
      "брокер запитає за потреби",
    ),
    "backupRightsNote": MessageLookupByLibrary.simpleMessage(
      "Потрібно, коли лінк має права або список дозволених мереж: без цього брокер показує їх і нічого не встановлює. Токен, сертифікат і ключ запитувача будуть нові.",
    ),
    "bakAbout": m30,
    "bakAll": MessageLookupByLibrary.simpleMessage("Усе"),
    "bakBackUp": MessageLookupByLibrary.simpleMessage("Створити копію…"),
    "bakCancelDownload": MessageLookupByLibrary.simpleMessage(
      "Скасувати завантаження",
    ),
    "bakCard": MessageLookupByLibrary.simpleMessage("Резервні копії"),
    "bakCardEmpty": MessageLookupByLibrary.simpleMessage(
      "На брокері немає резервних копій.",
    ),
    "bakCardNote": m31,
    "bakCardOld": MessageLookupByLibrary.simpleMessage(
      "Цей брокер не має резервних копій зі Studio (на ньому wyrmd до ADR 0048). Скористайтеся командами нижче.",
    ),
    "bakChooseConnection": MessageLookupByLibrary.simpleMessage(
      "Виберіть лінк і з\'єднання",
    ),
    "bakChooseFolder": m32,
    "bakConsistent": MessageLookupByLibrary.simpleMessage(
      "Кожне сховище читається в один узгоджений момент, у власній транзакції читання; брокер працює і записує далі.",
    ),
    "bakDo": MessageLookupByLibrary.simpleMessage("Створити копію"),
    "bakDoLink": m33,
    "bakDoneSub": m34,
    "bakDoneTitle": MessageLookupByLibrary.simpleMessage(
      "Резервна копія готова",
    ),
    "bakDownload": MessageLookupByLibrary.simpleMessage("Завантажити…"),
    "bakDownloading": m35,
    "bakFactBy": MessageLookupByLibrary.simpleMessage("Створив"),
    "bakFactContents": MessageLookupByLibrary.simpleMessage("Вміст"),
    "bakFactLink": MessageLookupByLibrary.simpleMessage("Лінк"),
    "bakFactSealed": MessageLookupByLibrary.simpleMessage("Секрети"),
    "bakFactSent": MessageLookupByLibrary.simpleMessage("Надіслано до"),
    "bakFailed": MessageLookupByLibrary.simpleMessage(
      "Брокер не створив резервну копію",
    ),
    "bakFailedTitle": m36,
    "bakKeysNeedPassphrase": MessageLookupByLibrary.simpleMessage(
      "Введіть нижче парольну фразу щонайменше з 12 символів: нею запечатуються ключі.",
    ),
    "bakKeysNeverSent": MessageLookupByLibrary.simpleMessage(
      "Резервну копію з ключами й секретами не надсилають: завантажте її на власному шлюзі сайту.",
    ),
    "bakKeysWarning": m37,
    "bakKindFull": MessageLookupByLibrary.simpleMessage("брокер"),
    "bakKindLink": m38,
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
      "Запечатує ключі, секрети й секрети лінків (Argon2id). Без неї ключі не потрапляють у файл, а секрети лінків запечатуються для цього сайту. Studio її не зберігає.",
    ),
    "bakPassphraseShort": m39,
    "bakProgressSub": MessageLookupByLibrary.simpleMessage(
      "Можна закрити; брокер завершить і збереже її в резервних копіях.",
    ),
    "bakProgressTitle": m40,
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
    "bakRemoveTitle": m41,
    "bakRestore": MessageLookupByLibrary.simpleMessage("Відновити…"),
    "bakRowFailed": MessageLookupByLibrary.simpleMessage("помилка"),
    "bakRowNotRead": MessageLookupByLibrary.simpleMessage(
      "не прочитано: у формі, якої ця Studio не знає",
    ),
    "bakRowRunning": m42,
    "bakRowSending": m43,
    "bakSaved": m44,
    "bakSavedNote": m45,
    "bakSavedTo": m46,
    "bakSealedBroker": m47,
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
    "bakSendFailed": m48,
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
    "bakSending": m49,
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
    "bakSubLink": m50,
    "bakTagAlways": MessageLookupByLibrary.simpleMessage("завжди"),
    "bakTagPassphrase": MessageLookupByLibrary.simpleMessage("парольна фраза"),
    "bakTagSite": MessageLookupByLibrary.simpleMessage(
      "запечатано для цього сайту",
    ),
    "bakTitle": m51,
    "bakTitleLink": m52,
    "bakWhatGoesIn": MessageLookupByLibrary.simpleMessage(
      "Що потрапляє у файл",
    ),
    "bakWhere": MessageLookupByLibrary.simpleMessage("Куди"),
    "bakWhereBroker": MessageLookupByLibrary.simpleMessage(
      "Залишити на брокері",
    ),
    "bakWhereBrokerNote": m53,
    "bakWhereComputer": MessageLookupByLibrary.simpleMessage("Цей комп\'ютер"),
    "bakWhereComputerNote": m54,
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
    "bindTitle": m55,
    "bindWritable": MessageLookupByLibrary.simpleMessage("запис"),
    "block": MessageLookupByLibrary.simpleMessage("Блок"),
    "blockForm": MessageLookupByLibrary.simpleMessage("Форма"),
    "blockInputs": MessageLookupByLibrary.simpleMessage("Входи"),
    "blockOutputs": MessageLookupByLibrary.simpleMessage("Виходи"),
    "blockRefTable": m56,
    "blocksCount": m57,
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
    "brokersDevices": m58,
    "builtIn": MessageLookupByLibrary.simpleMessage("вбудований"),
    "builtInDriver": m59,
    "builtInSummary": MessageLookupByLibrary.simpleMessage(
      "Вбудований у wyrmd · нічого не завантажується",
    ),
    "bupBackOn": m60,
    "bupBackOnNote": m61,
    "bupCard": MessageLookupByLibrary.simpleMessage("Версія брокера"),
    "bupCardAvailable": m62,
    "bupCardCurrent": m63,
    "bupCardRolledBack": m64,
    "bupCardTrial": m65,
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
    "bupCheckSchemaNote": m66,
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
    "bupDoneRestart": m67,
    "bupDoneStaged": m68,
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
    "bupLinksBack": m69,
    "bupLost": m70,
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
    "bupOpenLog": m71,
    "bupPillContainer": MessageLookupByLibrary.simpleMessage("контейнер"),
    "bupPillRestarting": MessageLookupByLibrary.simpleMessage("перезапуск"),
    "bupReconnecting": MessageLookupByLibrary.simpleMessage("Під\'єднання…"),
    "bupRestarting": m72,
    "bupRollBackNote": MessageLookupByLibrary.simpleMessage(
      "Брокер перезапуститься на попередній версії й відновить копію площини керування, зроблену перед оновленням. Зміни після оновлення втрачаються.",
    ),
    "bupRollBackTitle": m73,
    "bupRollBackUntil": m74,
    "bupRolledBack": MessageLookupByLibrary.simpleMessage(
      "Оновлення відкочено",
    ),
    "bupRuns": m75,
    "bupRunsNote": m76,
    "bupSeconds": m77,
    "bupShow": MessageLookupByLibrary.simpleMessage("Показати…"),
    "bupStep1": MessageLookupByLibrary.simpleMessage(
      "Резервна копія площини керування перед оновленням, секрети запечатано (зберігається до підтвердження оновлення).",
    ),
    "bupStep2": m78,
    "bupStep3": m79,
    "bupStep4": m80,
    "bupStep5": m81,
    "bupSub": MessageLookupByLibrary.simpleMessage(
      "З каналу випусків цього брокера · брокер перезапускається один раз",
    ),
    "bupTitle": m82,
    "bupType": m83,
    "bupUpdate": MessageLookupByLibrary.simpleMessage("Оновити…"),
    "bupUpdated": m84,
    "bupUpdating": m85,
    "bupUpdatingSub": MessageLookupByLibrary.simpleMessage(
      "Цей екран під\'єднується самостійно.",
    ),
    "caSigned": m86,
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
    "catalogProcessForm": m87,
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
    "cbNote": m88,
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
    "changeFieldOf": m89,
    "changeKeys": m90,
    "changeOff": MessageLookupByLibrary.simpleMessage("вимкнено"),
    "changeOn": MessageLookupByLibrary.simpleMessage("увімкнено"),
    "changeOpAdd": MessageLookupByLibrary.simpleMessage("Додавання"),
    "changeOpEdit": MessageLookupByLibrary.simpleMessage("Зміна"),
    "changeOpRemove": MessageLookupByLibrary.simpleMessage("Видалення"),
    "changeRev": m91,
    "changeRevOf": m92,
    "changesGuess": m93,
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
    "childCount": m94,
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
    "chkComponentMissing": m95,
    "chkDownload": MessageLookupByLibrary.simpleMessage("Завантаження"),
    "chkEntries": m96,
    "chkEntryMissing": m97,
    "chkFetched": m98,
    "chkFetchedIt": MessageLookupByLibrary.simpleMessage(
      "його завантажує брокер",
    ),
    "chkKib": m99,
    "chkKibAndFiles": m100,
    "chkKind": MessageLookupByLibrary.simpleMessage("Вид"),
    "chkLink": MessageLookupByLibrary.simpleMessage("Лінк"),
    "chkLinkFrom": m101,
    "chkLinkParts": MessageLookupByLibrary.simpleMessage(
      "Визначення, права, файли пакета",
    ),
    "chkManifest": MessageLookupByLibrary.simpleMessage("Маніфест"),
    "chkMissing": m102,
    "chkMissingFields": m103,
    "chkNameVersion": MessageLookupByLibrary.simpleMessage("Назва і версія"),
    "chkNameVersionBad": m104,
    "chkNeedsEntries": MessageLookupByLibrary.simpleMessage(
      "пакет-процес потребує файлу для кожного хоста",
    ),
    "chkNoEntryFor": m105,
    "chkNoManifest": m106,
    "chkNoSecrets": MessageLookupByLibrary.simpleMessage("у файлі їх немає"),
    "chkNone": MessageLookupByLibrary.simpleMessage("(немає)"),
    "chkNotJson": m107,
    "chkNotJsonAt": m108,
    "chkNotObject": m109,
    "chkNotReadHere": m110,
    "chkNotWasm": MessageLookupByLibrary.simpleMessage("це не WebAssembly"),
    "chkNotWasmFile": m111,
    "chkNotZip": MessageLookupByLibrary.simpleMessage("це не zip"),
    "chkOtherKind": m112,
    "chkPackage": MessageLookupByLibrary.simpleMessage("Пакет"),
    "chkPackageInFile": m113,
    "chkPackageNotInFile": m114,
    "chkPathNotRelative": m115,
    "chkPaths": MessageLookupByLibrary.simpleMessage("Шляхи"),
    "chkPathsOk": MessageLookupByLibrary.simpleMessage(
      "відносні, без посилань",
    ),
    "chkProtocol": MessageLookupByLibrary.simpleMessage("Протокол"),
    "chkProtocolOk": m116,
    "chkProtocolOther": m117,
    "chkRemoteParts": MessageLookupByLibrary.simpleMessage(
      "Архів, маніфест, виконувані файли",
    ),
    "chkRightsAsked": MessageLookupByLibrary.simpleMessage("Запитані права"),
    "chkSealedForSite": m118,
    "chkSealedPassphrase": MessageLookupByLibrary.simpleMessage(
      "запечатано паролем",
    ),
    "chkSecrets": MessageLookupByLibrary.simpleMessage("Секрети"),
    "chkSections": MessageLookupByLibrary.simpleMessage("Секції"),
    "chkSize": MessageLookupByLibrary.simpleMessage("Розмір"),
    "chkSizeAndFiles": MessageLookupByLibrary.simpleMessage("Розмір і файли"),
    "chkSymbolicLink": m119,
    "chkThisHost": MessageLookupByLibrary.simpleMessage("Цей хост"),
    "chkTooDeep": m120,
    "chkTooDeepProfile": m121,
    "chkTooLarge": m122,
    "chkTooLargeZipped": m123,
    "chkTooManyFiles": m124,
    "chkUnknownField": m125,
    "chkUnknownFields": m126,
    "chkUnknownName": m127,
    "chkWasm": MessageLookupByLibrary.simpleMessage("WebAssembly"),
    "chkWorld": MessageLookupByLibrary.simpleMessage("World"),
    "chkWorldByBroker": MessageLookupByLibrary.simpleMessage(
      "брокер читає його з компонента",
    ),
    "chkWrongForm": m128,
    "chkWrongFormProfile": m129,
    "choicesConfirm": MessageLookupByLibrary.simpleMessage("Написати план"),
    "choicesFromCard": m130,
    "choicesNoAnswer": MessageLookupByLibrary.simpleMessage("без відповіді"),
    "choicesNote": MessageLookupByLibrary.simpleMessage(
      "Або дайте відповідь своїми словами нижче.",
    ),
    "choicesOwnWords": m131,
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
    "condCount": m132,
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
    "condInMax": m133,
    "condMatch": m134,
    "condMax": m135,
    "condMode": MessageLookupByLibrary.simpleMessage("Рядки, що пройшли"),
    "condOperator": MessageLookupByLibrary.simpleMessage("Оператор"),
    "condPort": m136,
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
    "connectNote": m137,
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
    "dataDir": m138,
    "dataflow": MessageLookupByLibrary.simpleMessage("Потік даних"),
    "deauthorizeBrokerNote": MessageLookupByLibrary.simpleMessage(
      "Його права тут забрано зараз, наступне з’єднання чекатиме в карантині. Його сайти лишаються під ним.",
    ),
    "deauthorizeTitle": m139,
    "decideInLinks": MessageLookupByLibrary.simpleMessage("Вирішити в Лінках"),
    "decideInLinksNote": MessageLookupByLibrary.simpleMessage(
      "Лінк у карантині схвалюють або відхиляють у Лінках › Карантин.",
    ),
    "decideInSites": MessageLookupByLibrary.simpleMessage("вирішіть у Сайтах"),
    "deploy": MessageLookupByLibrary.simpleMessage("Розгорнути"),
    "deployAskMessage": m140,
    "deployAskTitle": MessageLookupByLibrary.simpleMessage(
      "Розгорнути цей потік?",
    ),
    "deployInside": MessageLookupByLibrary.simpleMessage(
      "Щоб розгорнути, повернися до флоу",
    ),
    "deployedByWho": m141,
    "deploying": MessageLookupByLibrary.simpleMessage("Розгортання…"),
    "designGallery": MessageLookupByLibrary.simpleMessage("Галерея дизайну"),
    "designGalleryNote": MessageLookupByLibrary.simpleMessage(
      "Усі частини дизайн-системи (лише для розробки).",
    ),
    "deviceForgetText": MessageLookupByLibrary.simpleMessage(
      "Запис зникає зі шлюзу.",
    ),
    "deviceForgetTitle": m142,
    "deviceLine": m143,
    "deviceRemoveText": m144,
    "deviceRemoveTitle": m145,
    "devicesNone": MessageLookupByLibrary.simpleMessage("Пристроїв немає."),
    "disableUser": MessageLookupByLibrary.simpleMessage("Вимкнути"),
    "disableUserNote": MessageLookupByLibrary.simpleMessage(
      "Вимкнений користувач не може увійти; ролі лишаються.",
    ),
    "discard": MessageLookupByLibrary.simpleMessage("Скасувати все"),
    "discardAll": MessageLookupByLibrary.simpleMessage("Скасувати все"),
    "discoverFound": m146,
    "discoverLooking": m147,
    "discoverNoneTitle": m148,
    "discoverNothing": MessageLookupByLibrary.simpleMessage(
      "Нічого не знайдено",
    ),
    "discoverPanel": MessageLookupByLibrary.simpleMessage(
      "Gateway у цій мережі",
    ),
    "discoverProbed": m149,
    "discoverProbing": m150,
    "doneLeftOutNote": m151,
    "doneNote": MessageLookupByLibrary.simpleMessage(
      "Задачу виконано. План і журнал лишаються в її записі.",
    ),
    "doneOnTheDevice": m152,
    "doneOnTheDeviceUpgrade": MessageLookupByLibrary.simpleMessage(
      "Хто керує пристроєм, той і оновлює його; він перепідключиться з тим самим сертифікатом.",
    ),
    "downstream": MessageLookupByLibrary.simpleMessage("нижче"),
    "downstreamBroker": MessageLookupByLibrary.simpleMessage("Брокер нижче"),
    "downstreamBrokerQuic": MessageLookupByLibrary.simpleMessage(
      "брокер нижче · через quic",
    ),
    "draftCopied": MessageLookupByLibrary.simpleMessage("Скопійовано."),
    "draftNote": MessageLookupByLibrary.simpleMessage(
      "План і далі чекає на ваше схвалення: нікому нічого не надіслано. Скопіюйте текст і надішліть його самі.",
    ),
    "draftSaved": MessageLookupByLibrary.simpleMessage("Чернетку збережено"),
    "draftTileNote": MessageLookupByLibrary.simpleMessage(
      "чернетка для копіювання · нічого не надсилає",
    ),
    "draftTitle": MessageLookupByLibrary.simpleMessage(
      "Повідомлення для копіювання",
    ),
    "draftValid": MessageLookupByLibrary.simpleMessage(
      "Чернетка · правильна, не розгорнута",
    ),
    "drawerHint": MessageLookupByLibrary.simpleMessage(
      "Спитайте про те, що бачите… (Cmd+Enter)",
    ),
    "drawerSuggests": MessageLookupByLibrary.simpleMessage("Асистент пропонує"),
    "drawerTitle": MessageLookupByLibrary.simpleMessage("Асистент"),
    "dropRead": MessageLookupByLibrary.simpleMessage("Читати"),
    "dropWrite": MessageLookupByLibrary.simpleMessage("Писати"),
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
    "editParamsOf": m153,
    "enableUser": MessageLookupByLibrary.simpleMessage("Увімкнути"),
    "errAdviceBroker": m154,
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
    "errAdviceInputField": m155,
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
    "errAdviceRightsRole": m156,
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
    "errCallOn": m157,
    "errCheckNotRun": MessageLookupByLibrary.simpleMessage(
      "Файл не вдалося перевірити, тому встановлення не продовжується. Візьми інший файл.",
    ),
    "errChipStudio": m158,
    "errCopied": MessageLookupByLibrary.simpleMessage("Скопійовано"),
    "errCopyDetails": MessageLookupByLibrary.simpleMessage(
      "Копіювати подробиці",
    ),
    "errCopyLine": m159,
    "errCopyReport": MessageLookupByLibrary.simpleMessage("Копіювати звіт"),
    "errDeedEnableDevice": MessageLookupByLibrary.simpleMessage(
      "увімкнути розблокування цим пристроєм",
    ),
    "errDeedLogIn": MessageLookupByLibrary.simpleMessage("увійти"),
    "errDeedProbeRange": MessageLookupByLibrary.simpleMessage(
      "перевірити діапазон адрес",
    ),
    "errDeedReadDevices": MessageLookupByLibrary.simpleMessage(
      "прочитати пристрої",
    ),
    "errDeedReadMe": MessageLookupByLibrary.simpleMessage(
      "прочитати ваш обліковий запис",
    ),
    "errDeedSignOut": MessageLookupByLibrary.simpleMessage("вийти всюди"),
    "errDetails": MessageLookupByLibrary.simpleMessage("Подробиці"),
    "errDetailsCopied": MessageLookupByLibrary.simpleMessage(
      "Подробиці в буфері обміну.",
    ),
    "errDoDeploy": m160,
    "errDoInstall": m161,
    "errDoList": m162,
    "errDoLogIn": m163,
    "errDoOpen": m164,
    "errDoRead": m165,
    "errDoRemove": m166,
    "errDoRun": m167,
    "errDoSave": m168,
    "errDoStart": m169,
    "errDoStep": m170,
    "errDoStop": m171,
    "errDoWrite": m172,
    "errDoingDeploy": m173,
    "errDoingInstall": m174,
    "errDoingList": m175,
    "errDoingLogIn": m176,
    "errDoingOpen": m177,
    "errDoingRead": m178,
    "errDoingRemove": m179,
    "errDoingRun": m180,
    "errDoingSave": m181,
    "errDoingStart": m182,
    "errDoingStop": m183,
    "errDoingWrite": m184,
    "errEmptyPart": MessageLookupByLibrary.simpleMessage(
      "Брокер надіслав порожню частину до кінця файлу.",
    ),
    "errFaultMessage": MessageLookupByLibrary.simpleMessage(
      "Тут стався збій у Studio. Це помилка Studio, а не брокера; більше нічого не надіслано.",
    ),
    "errFileEndedEarly": m185,
    "errFileNotRead": MessageLookupByLibrary.simpleMessage(
      "Цей файл не у формі, яку читає Studio, тому нічого не надіслано. Поле з помилкою вказано в журналі.",
    ),
    "errFileNotReadBecause": m186,
    "errFlowDefInvalid": m187,
    "errKindBroker": MessageLookupByLibrary.simpleMessage("брокер"),
    "errKindBusy": MessageLookupByLibrary.simpleMessage("зайнято"),
    "errKindGone": MessageLookupByLibrary.simpleMessage("немає"),
    "errKindInput": MessageLookupByLibrary.simpleMessage("ввід"),
    "errKindReach": MessageLookupByLibrary.simpleMessage("зв’язок"),
    "errKindRights": MessageLookupByLibrary.simpleMessage("права"),
    "errKindStudio": MessageLookupByLibrary.simpleMessage("studio"),
    "errLibraryBlockInvalid": m188,
    "errNoAssistant": MessageLookupByLibrary.simpleMessage(
      "На цьому сайті немає лінка асистента.",
    ),
    "errNoDeviceKey": m189,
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
    "errNounRun": m190,
    "errNounSave": MessageLookupByLibrary.simpleMessage("збереження"),
    "errNounStart": MessageLookupByLibrary.simpleMessage("запуск"),
    "errNounStop": MessageLookupByLibrary.simpleMessage("зупинка"),
    "errNounWrite": MessageLookupByLibrary.simpleMessage("запис"),
    "errOpenLog": MessageLookupByLibrary.simpleMessage("Відкрити журнал"),
    "errPackageHasNoLink": m191,
    "errPortOutOfRange": MessageLookupByLibrary.simpleMessage(
      "Порт — від 1 до 65535.",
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
    "errSilentReach": m192,
    "errSilentStatus": m193,
    "errStatusLine": m194,
    "errStepBlocked": MessageLookupByLibrary.simpleMessage(
      "Цей крок ще не може початися, тому нічого не надіслано. Діалог показує, чого бракує.",
    ),
    "errTaskRecordInvalid": m195,
    "errThingAssistant": MessageLookupByLibrary.simpleMessage("асистента"),
    "errThingBroker": MessageLookupByLibrary.simpleMessage("брокер"),
    "errThingDevice": m196,
    "errThingProfile": MessageLookupByLibrary.simpleMessage("профіль"),
    "errThingThis": MessageLookupByLibrary.simpleMessage("це"),
    "errTimeLocal": m197,
    "errTitleBroker": m198,
    "errTitleBrokerNoSite": m199,
    "errTitleBusy": m200,
    "errTitleGone": m201,
    "errTitleHistory": m202,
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
    "errTitleReach": m203,
    "errTitleReachNoSite": MessageLookupByLibrary.simpleMessage(
      "Брокер не відповідає",
    ),
    "errTitleRead": m204,
    "errTitleRights": m205,
    "errTitleStream": m206,
    "errTitleStudio": m207,
    "errTitleUnsupported": m208,
    "errTryAgain": MessageLookupByLibrary.simpleMessage("Спробувати ще раз"),
    "errTryAgainIn": m209,
    "errUnreadableAnswer": MessageLookupByLibrary.simpleMessage(
      "Брокер відповів у формі, яку ця Studio не читає, тому тут нічого не змінено. Поле вказано в журналі.",
    ),
    "errUnreadableField": m210,
    "errUnreadableRows": MessageLookupByLibrary.simpleMessage(
      "Брокер відповів про ці записи у формі, яку ця Studio не читає, тому їх не показано. Решту показано. Поля вказано в журналі.",
    ),
    "errUserRole": m211,
    "errWhatYouCanDo": MessageLookupByLibrary.simpleMessage("Що можна зробити"),
    "errWriteNote": MessageLookupByLibrary.simpleMessage(
      "Запис, що не дочекався відповіді, міг бути застосований. Перевірте значення, перш ніж надсилати знову.",
    ),
    "eventNone": MessageLookupByLibrary.simpleMessage("ще не було"),
    "eventSends": MessageLookupByLibrary.simpleMessage(
      "Вихід подій. Він надсилає одну подію щоразу, коли це стається.",
    ),
    "everySeconds": m212,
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
    "factVersionOf": m213,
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
    "fatalMoveFailed": m214,
    "fatalNote": m215,
    "fatalQuit": MessageLookupByLibrary.simpleMessage("Вийти зі Studio"),
    "fatalTitle": MessageLookupByLibrary.simpleMessage(
      "Studio не вдалося запустити",
    ),
    "faultBody": MessageLookupByLibrary.simpleMessage(
      "Решта Studio працює; значення та дії в інших місцях не зачеплено.",
    ),
    "faultDrawAgain": MessageLookupByLibrary.simpleMessage("Намалювати ще раз"),
    "faultProblem": m216,
    "faultThisPart": MessageLookupByLibrary.simpleMessage("цю частину"),
    "faultTitle": m217,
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
    "fieldNumbered": m218,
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
    "firstSeen": m219,
    "fixFirst": MessageLookupByLibrary.simpleMessage(
      "Чернетка не проходить перевірку.",
    ),
    "fixReplaces": MessageLookupByLibrary.simpleMessage("замінює цей план"),
    "fixReplacesModeUnknown": MessageLookupByLibrary.simpleMessage(
      "замінює цей план; невідомо, хто схвалює, тому кроки запису нового плану можуть виконатися без людини",
    ),
    "fixReplacesNoPerson": m220,
    "flowBack": MessageLookupByLibrary.simpleMessage("Назад"),
    "flowDeployed": m221,
    "flowError": m222,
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
    "flowRow": m223,
    "flowRowLabelled": m224,
    "flowRunIdle": MessageLookupByLibrary.simpleMessage("Ще не запускався"),
    "flowRunNumber": m225,
    "flowStateUnread": MessageLookupByLibrary.simpleMessage(
      "стан не прочитано",
    ),
    "flowStepCancelled": MessageLookupByLibrary.simpleMessage("Скасовано"),
    "flowStepCount": m226,
    "flowStepDone": MessageLookupByLibrary.simpleMessage("Готово"),
    "flowStepFailed": MessageLookupByLibrary.simpleMessage("Помилка"),
    "flowStepFailedCount": m227,
    "flowStepPending": MessageLookupByLibrary.simpleMessage("Очікує"),
    "flowStepRunning": MessageLookupByLibrary.simpleMessage("Виконується"),
    "flowStepsCount": m228,
    "flowStopped": m229,
    "flowVersion": m230,
    "flowsFooter": MessageLookupByLibrary.simpleMessage(
      "Розгортання потребує config на dataflows; gateway додає ваші докази для кожної цілі. Глядачі можуть лише дивитися.",
    ),
    "flowsOn": m231,
    "flowsSubtitle": MessageLookupByLibrary.simpleMessage(
      "Кожен потік працює в брокері. Ви редагуєте чернетку; нічого не змінюється до розгортання.",
    ),
    "fmBlocks": m232,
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
    "fmUnpinField": m233,
    "followNeeds": MessageLookupByLibrary.simpleMessage(
      "продовжити це завдання може лише той, хто його поставив, або користувач з config на лінку агента",
    ),
    "followUpAsk": m234,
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
    "foundRefusedExpired": m235,
    "foundRefusedInvalid": m236,
    "foundRefusedLimit": m237,
    "foundRefusedOutside": m238,
    "foundRefusedUnknown": m239,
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
    "gatewayAnswered": m240,
    "gatewayHasCredentials": MessageLookupByLibrary.simpleMessage(
      "Введіть користувача й пароль у їхні поля, а не в адресу.",
    ),
    "gatewayNoAnswer": m241,
    "gatewayUrl": MessageLookupByLibrary.simpleMessage("URL gateway"),
    "gatewayUrlHint": MessageLookupByLibrary.simpleMessage(
      "http://host:8445 або кілька через кому",
    ),
    "gatewayUser": MessageLookupByLibrary.simpleMessage("Користувач gateway"),
    "gitRef": MessageLookupByLibrary.simpleMessage("Ref"),
    "gitRepository": MessageLookupByLibrary.simpleMessage(
      "Git-репозиторій (HTTPS)",
    ),
    "goTo": m242,
    "goToSource": MessageLookupByLibrary.simpleMessage("До джерела"),
    "goUp": MessageLookupByLibrary.simpleMessage("Вгору"),
    "grantFor": m243,
    "grantLevel": MessageLookupByLibrary.simpleMessage("Рівень"),
    "grantPath": MessageLookupByLibrary.simpleMessage("Ключ або шаблон"),
    "grantPathAbout": m244,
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
    "hintFailed": m245,
    "hintPlanning": MessageLookupByLibrary.simpleMessage(
      "Дайте відповідь або спитайте інше…",
    ),
    "hintRunning": MessageLookupByLibrary.simpleMessage(
      "Можна писати, поки він виконується…",
    ),
    "historianKeep": m246,
    "historianSeries": m247,
    "historianSize": m248,
    "historyFooter": MessageLookupByLibrary.simpleMessage(
      "Лінки синхронізації читають журнал змін історика, тож нічого не губиться, поки база недоступна.",
    ),
    "historyOf": m249,
    "historyRange1h": MessageLookupByLibrary.simpleMessage("1 год"),
    "historyRange24h": MessageLookupByLibrary.simpleMessage("24 год"),
    "historyRange30d": MessageLookupByLibrary.simpleMessage("30 д"),
    "historyRange7d": MessageLookupByLibrary.simpleMessage("7 д"),
    "historyUnavailable": MessageLookupByLibrary.simpleMessage(
      "історія недоступна",
    ),
    "historyUnavailableTip": m250,
    "holdUnknown": MessageLookupByLibrary.simpleMessage(
      "Тримати невідомі з’єднання тут",
    ),
    "holdUnknownNote": MessageLookupByLibrary.simpleMessage(
      "Вимкнено (і «Допускати всі» вимкнено): невідомі сертифікати ігноруються.",
    ),
    "hostsWithStandby": m251,
    "howItRunsThere": MessageLookupByLibrary.simpleMessage("Як він там працює"),
    "importPoints": MessageLookupByLibrary.simpleMessage(
      "Імпорт CSV або дерева DSA",
    ),
    "inputsCount": m252,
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
    "installReadsNothing": m253,
    "installedOn": m254,
    "instancesInFlow": m255,
    "invalidGatewayUrl": MessageLookupByLibrary.simpleMessage(
      "Це не URL gateway (http:// або https:// і хост)",
    ),
    "issue": MessageLookupByLibrary.simpleMessage("Видати"),
    "keyCopied": MessageLookupByLibrary.simpleMessage("Ключ скопійовано"),
    "keysCopied": m256,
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
    "lag": m257,
    "languageName": MessageLookupByLibrary.simpleMessage("Українська"),
    "lastRead": m258,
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
    "linksAlready": m259,
    "linksCount": m260,
    "linksLocalNote": m261,
    "linksOn": m262,
    "linksQuarantineNote": MessageLookupByLibrary.simpleMessage(
      "З’єднання із сертифікатом цього сайту, для яких немає лінка. Вони нічого не читають і не пишуть, доки ви їх не схвалите.",
    ),
    "linksRemoteNote": MessageLookupByLibrary.simpleMessage(
      "Вони працюють на своїх машинах і під’єднуються із сертифікатом цього сайту. Ви вирішуєте, що їм доступно і чи лишаються вони; сам пристрій оновлюють там, де він працює.",
    ),
    "linksSubtitle": MessageLookupByLibrary.simpleMessage(
      "Лінками на цьому брокері ви керуєте повністю. Лінки на інших пристроях ви лише допускаєте, обмежуєте або відключаєте.",
    ),
    "listAnd": m263,
    "listFailedTip": m264,
    "listOr": m265,
    "liveRefused": MessageLookupByLibrary.simpleMessage(
      "Ви не можете читати всі джерела й цілі цього потоку",
    ),
    "loading": MessageLookupByLibrary.simpleMessage("Завантаження…"),
    "lockKept": m266,
    "lockRefused": m267,
    "lockText": m268,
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
    "logOf": m269,
    "logOut": MessageLookupByLibrary.simpleMessage("Вийти"),
    "logTypeAllData": MessageLookupByLibrary.simpleMessage("Усі дані"),
    "logTypeInterval": MessageLookupByLibrary.simpleMessage("Інтервал"),
    "logTypeNone": MessageLookupByLibrary.simpleMessage("Нічого"),
    "logTypeOther": m270,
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
    "mbBackFirst": MessageLookupByLibrary.simpleMessage(
      "Спершу повернися до флоу",
    ),
    "mbDelete": MessageLookupByLibrary.simpleMessage("Видалити"),
    "mbEdit": MessageLookupByLibrary.simpleMessage("Редагувати власний блок"),
    "mbInUse": m271,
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
    "mbUpdateTo": m272,
    "mbUsed": m273,
    "mbVersion": m274,
    "menuLanguage": MessageLookupByLibrary.simpleMessage("Мова"),
    "menuOther": MessageLookupByLibrary.simpleMessage("Інше"),
    "menuSubtitle": m275,
    "menuTheme": MessageLookupByLibrary.simpleMessage("Тема"),
    "messagesPerSecond": MessageLookupByLibrary.simpleMessage(
      "Повідомлень роутера за секунду",
    ),
    "metaFailedTip": m276,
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
    "moreButton": m277,
    "moreBytes": m278,
    "moreLines": m279,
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
    "myAccessNeeds": m280,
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
    "myAccessSubtitle": m281,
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
    "nSelected": m282,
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
    "needsLevelOn": m283,
    "needsLevelYouHave": m284,
    "needsLevelYouHaveIt": m285,
    "networkError": MessageLookupByLibrary.simpleMessage(
      "Проблема зі з’єднанням",
    ),
    "newCertificate": MessageLookupByLibrary.simpleMessage("новий сертифікат"),
    "newDataflow": MessageLookupByLibrary.simpleMessage("Новий потік"),
    "newTask": MessageLookupByLibrary.simpleMessage("Нова задача"),
    "newValue": MessageLookupByLibrary.simpleMessage("Нове значення"),
    "no": MessageLookupByLibrary.simpleMessage("ні"),
    "noActionReason": m286,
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
    "noParamReason": m287,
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
    "noRoleAskedAt": m288,
    "noRoleAskedNext": m289,
    "noRoleDeclined": MessageLookupByLibrary.simpleMessage("Відхилено"),
    "noRoleDeclinedBy": m290,
    "noRoleDeclinedText": m291,
    "noRoleDeclinedTitle": MessageLookupByLibrary.simpleMessage(
      "Ваш запит відхилено",
    ),
    "noRoleGroups": m292,
    "noRoleLostText": m293,
    "noRoleLostTitle": MessageLookupByLibrary.simpleMessage(
      "Studio зараз не може прочитати відповідь",
    ),
    "noRoleOldText": m294,
    "noRoleOldTitle": m295,
    "noRoleSignedInLocal": MessageLookupByLibrary.simpleMessage(
      "локальний обліковий запис",
    ),
    "noRoleSignedInWith": m296,
    "noRoleText": m297,
    "noRoleTextLocal": m298,
    "noRoleTitle": m299,
    "noRoleWaitingText": m300,
    "noRoleWaitingTitle": MessageLookupByLibrary.simpleMessage(
      "Очікування адміністратора",
    ),
    "noRoleWhy": MessageLookupByLibrary.simpleMessage(
      "Навіщо вам доступ (це побачать адміністратори)",
    ),
    "noTasks": MessageLookupByLibrary.simpleMessage(
      "Опиши зміну. Агент читає дерево, пише план і чекає схвалення. Нічого не зміниться без твого схвалення.",
    ),
    "noUpstream": m301,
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
    "noteKnownAs": m302,
    "noteNew": MessageLookupByLibrary.simpleMessage(
      "власний CA · перевірте код, перш ніж довіряти",
    ),
    "notePinned": m303,
    "notePlain": MessageLookupByLibrary.simpleMessage(
      "простий http на цьому комп’ютері",
    ),
    "noteTreeNode": MessageLookupByLibrary.simpleMessage(
      "Точка дерева. Точка лише для читання не має входу; зв’язок у записувану точку пише ~set.",
    ),
    "noteTrusted": MessageLookupByLibrary.simpleMessage(
      "цей комп’ютер довіряє сертифікату",
    ),
    "noteWyrmd": m304,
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
    "openHistoryOf": m305,
    "openInExplorer": MessageLookupByLibrary.simpleMessage("Відкрити в дереві"),
    "openInLinks": MessageLookupByLibrary.simpleMessage("Відкрити в Лінках"),
    "openInLinksNote": MessageLookupByLibrary.simpleMessage(
      "Доступи, відкликання і видалення — у Лінках › На інших пристроях.",
    ),
    "openInside": MessageLookupByLibrary.simpleMessage("Відкрити вміст"),
    "openItsTree": MessageLookupByLibrary.simpleMessage("Відкрити його дерево"),
    "openItsTreeNote": m306,
    "openNodeInExplorer": m307,
    "openRepeatRow": MessageLookupByLibrary.simpleMessage("Відкрити рядок"),
    "openReplacement": m308,
    "openSettings": MessageLookupByLibrary.simpleMessage("Відкрити параметри"),
    "openingTree": MessageLookupByLibrary.simpleMessage("Відкриваємо дерево"),
    "openingTreeOf": m309,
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
    "outputAccessOn": m310,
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
    "outputRunConfirm": m311,
    "outputSentAt": m312,
    "outputUpstreams": MessageLookupByLibrary.simpleMessage("Напрямки"),
    "outputUpstreamsCount": m313,
    "outputWaiting": m314,
    "package": MessageLookupByLibrary.simpleMessage("пакет"),
    "packageNamed": m315,
    "packageSummary": MessageLookupByLibrary.simpleMessage(
      "Пакет із вашого репозиторію · SHA-256 звіряється з індексом під час завантаження",
    ),
    "packageUrl": MessageLookupByLibrary.simpleMessage("URL пакета (HTTPS)"),
    "pairsCount": m316,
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
    "paramCount": m317,
    "paramUndoClear": MessageLookupByLibrary.simpleMessage("Скасувати"),
    "paramsJson": m318,
    "paramsNotJson": m319,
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
    "pickKeyFull": m320,
    "pickKeyHint": m321,
    "pickKeyOutside": m322,
    "pickKeySelected": MessageLookupByLibrary.simpleMessage(
      "вибрано в Explorer",
    ),
    "pickKeyTyped": m323,
    "pickOne": MessageLookupByLibrary.simpleMessage("Оберіть лінк зі списку."),
    "pickPointHint": MessageLookupByLibrary.simpleMessage(
      "Клацніть точку, щоб побачити її тренд; ⌘/Ctrl-клацання додає до трьох.",
    ),
    "pickPointTrend": MessageLookupByLibrary.simpleMessage(
      "Виберіть точку, щоб побачити її тренд",
    ),
    "pickedFrom": m324,
    "pickedWithStandby": m325,
    "pinField": MessageLookupByLibrary.simpleMessage("Закріпити на блоці"),
    "pinLocked": MessageLookupByLibrary.simpleMessage(
      "Зв’язане поле лишається на блоці",
    ),
    "ping": MessageLookupByLibrary.simpleMessage("Пінг"),
    "pipelineOpenRow": MessageLookupByLibrary.simpleMessage(
      "Відкрити блок так, як його виконує цей рядок",
    ),
    "planCard": MessageLookupByLibrary.simpleMessage("План"),
    "planChecked": MessageLookupByLibrary.simpleMessage(
      "чекає на схвалення · перевірено",
    ),
    "planCheckedPartly": m326,
    "planNeedsStep": m327,
    "planNote": MessageLookupByLibrary.simpleMessage(
      "План записаний у задачі. Studio покаже його, коли gateway зможе читати документи (docs/studio.md §10 п. 11). Поки що читай план через wyrm-agent.",
    ),
    "planSaved": m328,
    "planSavedSecrets": m329,
    "planSavedStep": m330,
    "planSecretNote": MessageLookupByLibrary.simpleMessage(
      "Секретний аргумент не показано. Схвалення все одно стосується значення, яке тримає план.",
    ),
    "planSleep": m331,
    "planSteps": m332,
    "planTimeout": m333,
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
    "pointsCount": m334,
    "pointsNote": MessageLookupByLibrary.simpleMessage(
      "Значення оновлюються наживо. Зміни готуються в цій сесії; нічого не записується в пристрій до застосування.",
    ),
    "portBad": MessageLookupByLibrary.simpleMessage("Порт — від 1 до 65535."),
    "portsCount": m335,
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
    "preloadLater": m336,
    "preloadLinks": MessageLookupByLibrary.simpleMessage("Читання лінків"),
    "preloadSites": MessageLookupByLibrary.simpleMessage("Читання сайтів"),
    "preloadTree": m337,
    "previewGone": MessageLookupByLibrary.simpleMessage(
      "Цей проєкт тут не показати: увійди в Studio і відкрий його знову з іконки в треї.",
    ),
    "previewInvalid": m338,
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
    "problemNoAnswer": m339,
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
    "problemStudioTooOld": m340,
    "problemUnnamed": MessageLookupByLibrary.simpleMessage("назвіть потік"),
    "problems": MessageLookupByLibrary.simpleMessage("Проблеми"),
    "problemsClear": MessageLookupByLibrary.simpleMessage("Очистити все"),
    "problemsClose": MessageLookupByLibrary.simpleMessage("Закрити проблеми"),
    "problemsCount": m341,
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
    "qInstalled": m342,
    "qInstalling": m343,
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
    "reachesSites": m344,
    "readAgain": MessageLookupByLibrary.simpleMessage("Прочитати знову"),
    "readFailed": MessageLookupByLibrary.simpleMessage("не прочитано"),
    "readFailedTip": m345,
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
    "readableHistorySubtitle": m346,
    "readableHistoryTitle": MessageLookupByLibrary.simpleMessage("Історія"),
    "readsNote": MessageLookupByLibrary.simpleMessage(
      "Читання не потребує схвалення. Агент читає лише в межах ваших прав і своїх.",
    ),
    "recordInHistory": MessageLookupByLibrary.simpleMessage(
      "Записувати в історію…",
    ),
    "recorded": MessageLookupByLibrary.simpleMessage("записується"),
    "recordedPoints": m347,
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
    "refuseNeedsBroker": m348,
    "refuseNoInput": m349,
    "refuseOutput": MessageLookupByLibrary.simpleMessage(
      "Вихід не можна зв’язати",
    ),
    "refuseSelf": MessageLookupByLibrary.simpleMessage(
      "Блок не може живити сам себе",
    ),
    "refuseType": m350,
    "reject": MessageLookupByLibrary.simpleMessage("Відхилити"),
    "rejectNote": MessageLookupByLibrary.simpleMessage(
      "Цей сертифікат надалі відхилятиметься.",
    ),
    "rejectPlanHint": MessageLookupByLibrary.simpleMessage("Причина"),
    "rejectPlanNote": MessageLookupByLibrary.simpleMessage(
      "План не виконується. Причина зберігається в записі завдання.",
    ),
    "rejectPlanTitle": MessageLookupByLibrary.simpleMessage("Відхилити план?"),
    "rejectTitle": m351,
    "relayedFooter": MessageLookupByLibrary.simpleMessage(
      "Звідси нічого робити: він прийшов разом зі своїм ретранслятором. Відкличте ретранслятор, щоб відрізати його.",
    ),
    "relaysSites": m352,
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
    "removeLinkTitle": m353,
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
    "removeUserTitle": m354,
    "replacedNote": m355,
    "replacedTitle": MessageLookupByLibrary.simpleMessage("замінено"),
    "requiredField": MessageLookupByLibrary.simpleMessage("Обов’язкове поле"),
    "resultNoValue": MessageLookupByLibrary.simpleMessage("—"),
    "resultNote": MessageLookupByLibrary.simpleMessage(
      "Ключі, яких торкнувся план, з їхніми значеннями зараз.",
    ),
    "resultOf": m356,
    "resultTitle": MessageLookupByLibrary.simpleMessage("Результат"),
    "returns": m357,
    "review": MessageLookupByLibrary.simpleMessage("Перегляд"),
    "reviewAndApply": MessageLookupByLibrary.simpleMessage(
      "Переглянути й застосувати",
    ),
    "reviewNote": m358,
    "reviewingNote": MessageLookupByLibrary.simpleMessage(
      "Асистент читає, чому виконання зупинилось…",
    ),
    "revision": m359,
    "revisionNow": m360,
    "rightCall": MessageLookupByLibrary.simpleMessage("виклик"),
    "rightMemory": MessageLookupByLibrary.simpleMessage("пам’ять"),
    "rightMib": m361,
    "rightMs": m362,
    "rightNetwork": MessageLookupByLibrary.simpleMessage("мережа"),
    "rightOn": m363,
    "rightStore": MessageLookupByLibrary.simpleMessage("сховище"),
    "rightsChanged": MessageLookupByLibrary.simpleMessage(
      "Ваші права змінилися",
    ),
    "rightsChangedLine": MessageLookupByLibrary.simpleMessage(
      "Панель і екрани тепер ідуть за новими правами.",
    ),
    "rightsLine": m364,
    "rightsNone": MessageLookupByLibrary.simpleMessage("немає"),
    "rightsNote": MessageLookupByLibrary.simpleMessage(
      "Без цього брокер нічого не встановить. Доступи змінюються пізніше через «Надати доступ», інше — параметрами лінка.",
    ),
    "rightsTitle": MessageLookupByLibrary.simpleMessage(
      "Пакет просить такі права",
    ),
    "roleOnSite": m365,
    "rollBack": MessageLookupByLibrary.simpleMessage("Повернути"),
    "rollBackNote": MessageLookupByLibrary.simpleMessage(
      "Ці параметри стануть новою ревізією, і лінк перезапуститься з ними.",
    ),
    "rollBackTo": m366,
    "rowBarEditsAll": MessageLookupByLibrary.simpleMessage(
      "Зміна тут змінює блок для кожного рядка",
    ),
    "rowBarNext": MessageLookupByLibrary.simpleMessage("Наступний рядок"),
    "rowBarNumber": MessageLookupByLibrary.simpleMessage(
      "Номер рядка, від 0: натисніть Enter, щоб його показати",
    ),
    "rowBarOf": m367,
    "rowBarPrevious": MessageLookupByLibrary.simpleMessage("Попередній рядок"),
    "rowBarRunning": MessageLookupByLibrary.simpleMessage("Працює"),
    "rowBarStopped": MessageLookupByLibrary.simpleMessage(
      "У цьому рядку не працює жоден екземпляр",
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
    "rowsAnswered": m368,
    "rowsEmpty": MessageLookupByLibrary.simpleMessage("Рядків ще немає"),
    "rowsEmptyList": MessageLookupByLibrary.simpleMessage("Немає елементів"),
    "rowsEmptyMap": MessageLookupByLibrary.simpleMessage("Немає полів"),
    "rowsKey": MessageLookupByLibrary.simpleMessage("Ключ"),
    "rowsKeyMissing": MessageLookupByLibrary.simpleMessage(
      "Назвіть це поле: полю потрібен ключ",
    ),
    "rowsKeyTwice": m369,
    "rowsKindFlag": MessageLookupByLibrary.simpleMessage("так/ні"),
    "rowsKindList": MessageLookupByLibrary.simpleMessage("список"),
    "rowsKindMap": MessageLookupByLibrary.simpleMessage("мапа"),
    "rowsKindNone": MessageLookupByLibrary.simpleMessage("null"),
    "rowsKindNumber": MessageLookupByLibrary.simpleMessage("число"),
    "rowsKindText": MessageLookupByLibrary.simpleMessage("текст"),
    "rowsRemove": MessageLookupByLibrary.simpleMessage("Вилучити"),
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
    "rstFile": m370,
    "rstFileNote": m371,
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
    "rstLinks": m372,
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
    "rstOtherSite": m373,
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
    "rstReplaceKeys": m374,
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
    "rstRestarting": m375,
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
    "rstTitle": m376,
    "rstUnknown": MessageLookupByLibrary.simpleMessage("Брокер повернувся"),
    "rstUnknownNote": MessageLookupByLibrary.simpleMessage(
      "В аудиті ще немає ні restore_applied, ні restore_failed. Перегляньте Система › Журнал, перш ніж покладатися на відновлення.",
    ),
    "rstUploaded": MessageLookupByLibrary.simpleMessage("Файл на брокері"),
    "rstUploadedNote": MessageLookupByLibrary.simpleMessage(
      "Ще нічого не змінено. Перевірка читає маніфест і порівнює його з цим брокером.",
    ),
    "rstUploading": m377,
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
    "runNowNote": m378,
    "runOff": MessageLookupByLibrary.simpleMessage("Блок вимкнено"),
    "runOnStartTitle": MessageLookupByLibrary.simpleMessage(
      "Запускати на кожному старті?",
    ),
    "runPassed": MessageLookupByLibrary.simpleMessage("усі кроки пройшли"),
    "runPassedIn": m379,
    "runPassedLeftOut": m380,
    "runRunning": MessageLookupByLibrary.simpleMessage("виконується…"),
    "runStopped": m381,
    "runStoppedFirst": MessageLookupByLibrary.simpleMessage(
      "зупинено · нічого не змінено",
    ),
    "runStoppedOne": m382,
    "runStopsNote": MessageLookupByLibrary.simpleMessage(
      "зупиняється на першому кроці, що не вдався",
    ),
    "runTitle": m383,
    "runTitleEnded": m384,
    "runWaiting": MessageLookupByLibrary.simpleMessage("чекає"),
    "running": MessageLookupByLibrary.simpleMessage("Працює"),
    "runningNote": MessageLookupByLibrary.simpleMessage(
      "Агент працює над задачею. Скасування зупиняє її; зроблене лишається.",
    ),
    "runsOn": m385,
    "runsOnAnotherDevice": MessageLookupByLibrary.simpleMessage(
      "Працює на іншому пристрої",
    ),
    "sameCallCli": MessageLookupByLibrary.simpleMessage(
      "Той самий виклик з CLI",
    ),
    "saveAsPlan": MessageLookupByLibrary.simpleMessage("Зберегти як план"),
    "savePlanTitle": m386,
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
    "screenOf": m387,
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
    "securityAdded": m388,
    "securityConfirm": MessageLookupByLibrary.simpleMessage(
      "Підтверджувати перед змінами config",
    ),
    "securityConfirmForced": m389,
    "securityConfirmNone": m390,
    "securityDevicesOn": m391,
    "securityDue": m392,
    "securityForget": MessageLookupByLibrary.simpleMessage("Забути"),
    "securityLockAfter": MessageLookupByLibrary.simpleMessage(
      "Блокувати Studio через",
    ),
    "securityLockDesc": m393,
    "securityLockOff": MessageLookupByLibrary.simpleMessage("Вимкнено"),
    "securityMenu": MessageLookupByLibrary.simpleMessage("Безпека"),
    "securityMinutes": m394,
    "securityNoBio": MessageLookupByLibrary.simpleMessage(
      "На цьому комп’ютері немає біометричного відмикання: він питає пароль.",
    ),
    "securityNoDevices": MessageLookupByLibrary.simpleMessage(
      "Пристроїв ще немає.",
    ),
    "securityOn": m395,
    "securityPasswordNeeded": m396,
    "securityPolicy": m397,
    "securityPolicyConfirm": MessageLookupByLibrary.simpleMessage(
      " · підтвердження змін config",
    ),
    "securityPolicyOff": MessageLookupByLibrary.simpleMessage("вимкнено"),
    "securityPolicyOn": MessageLookupByLibrary.simpleMessage("увімкнено"),
    "securityRemove": MessageLookupByLibrary.simpleMessage("Видалити"),
    "securityRemoved": MessageLookupByLibrary.simpleMessage(
      "видалено · входить лише з паролем",
    ),
    "securityRemovedBy": m398,
    "securitySignOutAll": MessageLookupByLibrary.simpleMessage("Вийти всюди"),
    "securitySignOutAllNote": m399,
    "securitySignedOut": MessageLookupByLibrary.simpleMessage("вийшов"),
    "securityThisDevice": MessageLookupByLibrary.simpleMessage("цей пристрій"),
    "securityTitle": MessageLookupByLibrary.simpleMessage("Безпека"),
    "securityTurnOff": MessageLookupByLibrary.simpleMessage("Вимкнути"),
    "securityTurnOn": MessageLookupByLibrary.simpleMessage("Увімкнути"),
    "securityUnlockDesc": m400,
    "securityUnlockOffDesc": m401,
    "securityUsedNow": MessageLookupByLibrary.simpleMessage(
      "використано зараз",
    ),
    "seeLinks": MessageLookupByLibrary.simpleMessage("див. Лінки"),
    "seenAgo": m402,
    "seenNow": MessageLookupByLibrary.simpleMessage("зараз"),
    "selectANode": MessageLookupByLibrary.simpleMessage(
      "Оберіть вузол у дереві.",
    ),
    "sessionExpired": MessageLookupByLibrary.simpleMessage("Сесія завершилася"),
    "setLogLevel": m403,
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
    "showArgs": MessageLookupByLibrary.simpleMessage("Показати аргументи"),
    "showPassword": MessageLookupByLibrary.simpleMessage("Показати пароль"),
    "showSteps": MessageLookupByLibrary.simpleMessage("Показати кроки"),
    "signInAccountDisabled": m404,
    "signInAddHandRole": MessageLookupByLibrary.simpleMessage(
      "Додати роль вручну",
    ),
    "signInAddLdap": MessageLookupByLibrary.simpleMessage("Додати LDAP"),
    "signInAddOidc": MessageLookupByLibrary.simpleMessage(
      "Додати OpenID Connect",
    ),
    "signInAdminNote": m405,
    "signInAdminsOnly": MessageLookupByLibrary.simpleMessage(
      "Входом керують адміністратори шлюзу.",
    ),
    "signInAttrAdd": MessageLookupByLibrary.simpleMessage("Додати атрибут"),
    "signInAttrAddNote": MessageLookupByLibrary.simpleMessage(
      "Зіставте claim або атрибут каталогу з назвою, яку можуть показувати сторінки. Атрибут ніколи не дає прав.",
    ),
    "signInAttrCut": m406,
    "signInAttrRemoveNote": MessageLookupByLibrary.simpleMessage(
      "Сторінки, що його показують, нічого не покажуть на його місці. Значення одразу зникають з пам\'яті.",
    ),
    "signInAttrRemoveTitle": m407,
    "signInAttrRow": m408,
    "signInAttrRowNote": m409,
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
    "signInAttrsFrom": m410,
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
    "signInCheckedAgain": m411,
    "signInClaims": m412,
    "signInColGroups": MessageLookupByLibrary.simpleMessage("Привʼязані групи"),
    "signInColKind": MessageLookupByLibrary.simpleMessage("Тип"),
    "signInColSecret": MessageLookupByLibrary.simpleMessage("Секрет"),
    "signInContinueWith": m413,
    "signInCopyRedirect": MessageLookupByLibrary.simpleMessage(
      "Скопіювати redirect URI",
    ),
    "signInCopyRedirectNote": MessageLookupByLibrary.simpleMessage(
      "Додайте його в реєстрацію застосунку в IdP.",
    ),
    "signInDecline": MessageLookupByLibrary.simpleMessage("Відхилити"),
    "signInDirectoryDown": m414,
    "signInDirectoryDownIn": m415,
    "signInDirectoryDownTitle": m416,
    "signInDirectoryOf": m417,
    "signInDiscovery": m418,
    "signInDropHandRole": m419,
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
    "signInGroupsOf": m420,
    "signInHandRole": m421,
    "signInHintDirectory": MessageLookupByLibrary.simpleMessage(
      "Ваше ім’я для входу у Windows, з доменом або без нього.",
    ),
    "signInHintLocal": m422,
    "signInHintLocalAdmins": m423,
    "signInIdpDown": m424,
    "signInKindLdap": MessageLookupByLibrary.simpleMessage("LDAP"),
    "signInKindLocal": MessageLookupByLibrary.simpleMessage(
      "Локальний обліковий запис",
    ),
    "signInKindLocalAdmin": MessageLookupByLibrary.simpleMessage(
      "Локальний адміністратор",
    ),
    "signInKindOidc": MessageLookupByLibrary.simpleMessage("OpenID Connect"),
    "signInLastSignIn": m425,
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
    "signInLocalNobodyWarning": m426,
    "signInLocalNotAllowed": m427,
    "signInLocalTitle": MessageLookupByLibrary.simpleMessage(
      "Хто може входити з локальним записом",
    ),
    "signInLocalUser": MessageLookupByLibrary.simpleMessage(
      "Локальний користувач",
    ),
    "signInMapEdit": m428,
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
    "signInMapRow": m429,
    "signInMethodsNote": MessageLookupByLibrary.simpleMessage(
      "Виберіть спосіб, щоб побачити його рядки, перевірити й привʼязати групи.",
    ),
    "signInMethodsTitle": MessageLookupByLibrary.simpleMessage("Способи входу"),
    "signInNameClash": m430,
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
    "signInNote": m431,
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
    "signInQuoted": m432,
    "signInReachesSys": MessageLookupByLibrary.simpleMessage("досягає sys"),
    "signInRecheck": m433,
    "signInRemove": MessageLookupByLibrary.simpleMessage("Видалити спосіб"),
    "signInRemoveNote": MessageLookupByLibrary.simpleMessage(
      "Хто входив через нього, зберігає запис, але більше не зможе увійти.",
    ),
    "signInRemoveTitle": m434,
    "signInReplaceNote": MessageLookupByLibrary.simpleMessage(
      "Задається одразу й запечатується на шлюзі; більше не показується.",
    ),
    "signInReplacePassword": MessageLookupByLibrary.simpleMessage(
      "Замінити пароль",
    ),
    "signInReplaceSecret": MessageLookupByLibrary.simpleMessage(
      "Замінити секрет клієнта",
    ),
    "signInRequestDeclined": m435,
    "signInRequestExpired": MessageLookupByLibrary.simpleMessage(
      "Ніхто не відповів за 7 днів",
    ),
    "signInRequestGiven": m436,
    "signInRequestsNote": MessageLookupByLibrary.simpleMessage(
      "Роль, надана тут, додається вручну: вона лишається, коли групи людини змінюються, до обраної дати або доки ви її не приберете. Запит без відповіді завершується через 7 днів; людина може попросити знову.",
    ),
    "signInRequestsTitle": m437,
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
    "signInSecretSet": m438,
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
    "signInSignOutTitle": m439,
    "signInSourceLocal": MessageLookupByLibrary.simpleMessage(
      "локальний запис",
    ),
    "signInSsoCancelled": MessageLookupByLibrary.simpleMessage(
      "Вхід у браузері скасовано. Нічого не відкрито.",
    ),
    "signInSsoNoAnswer": m440,
    "signInSsoRefused": m441,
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
    "signInStepTime": m442,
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
    "signInTestOf": m443,
    "signInTestPartly": m444,
    "signInTestPassword": MessageLookupByLibrary.simpleMessage(
      "Пароль (необовʼязково)",
    ),
    "signInTestUser": MessageLookupByLibrary.simpleMessage(
      "Перевірити з користувачем",
    ),
    "signInTestUserNote": MessageLookupByLibrary.simpleMessage(
      "Імʼя та, за бажанням, пароль — щоб перевірити і вхід.",
    ),
    "signInTimeout": m445,
    "signInTurnOff": MessageLookupByLibrary.simpleMessage("Вимкнути спосіб"),
    "signInTurnOffConfirm": MessageLookupByLibrary.simpleMessage("Вимкнути"),
    "signInTurnOffNote": MessageLookupByLibrary.simpleMessage(
      "Його кнопка зникне зі сторінки входу, а люди, що увійшли через нього, вийдуть. Спосіб, його групи і секрет залишаться.",
    ),
    "signInTurnOffTitle": m446,
    "signInTurnOn": MessageLookupByLibrary.simpleMessage("Увімкнути спосіб"),
    "signInTurnOnNote": MessageLookupByLibrary.simpleMessage(
      "Його кнопка повернеться на сторінку входу.",
    ),
    "signInUntil": m447,
    "signInUse": m448,
    "signInUserOf": m449,
    "signInWaitAccepted": m450,
    "signInWaitIdp": m451,
    "signInWaitNote": m452,
    "signInWaitOpened": m453,
    "signInWaitSession": m454,
    "signInWaitTitle": MessageLookupByLibrary.simpleMessage(
      "Завершіть вхід у браузері",
    ),
    "signInWayLocal": MessageLookupByLibrary.simpleMessage(
      "локальний обліковий запис",
    ),
    "signInWayLocalAdmin": MessageLookupByLibrary.simpleMessage(
      "обліковий запис локального адміністратора",
    ),
    "signInWayPassword": m455,
    "signInWouldGet": m456,
    "signOut": MessageLookupByLibrary.simpleMessage("Вийти"),
    "signingIn": MessageLookupByLibrary.simpleMessage("Вхід…"),
    "siteRelayedBelow": MessageLookupByLibrary.simpleMessage(
      "Сайт, ретрансльований нижче",
    ),
    "sitesAround": m457,
    "sitesSubtitle": m458,
    "sizeBytes": m459,
    "sizeChars": m460,
    "sizeColumns": m461,
    "sizeItems": m462,
    "sizeKeys": m463,
    "sizeLines": m464,
    "sizeRows": m465,
    "stage": MessageLookupByLibrary.simpleMessage("Підготувати"),
    "stagedActionNote": MessageLookupByLibrary.simpleMessage(
      "«Підготувати» додає дію до перегляду разом з іншими змінами.",
    ),
    "stagedChanges": m466,
    "stagedNote": MessageLookupByLibrary.simpleMessage(
      "Нічого не записується, доки ви не застосуєте. Кожна зміна виконується з вашими правами.",
    ),
    "stagedWas": m467,
    "stale": MessageLookupByLibrary.simpleMessage("застаріле"),
    "staleAway": m468,
    "staleAwayNoAge": m469,
    "staleCached": m470,
    "standbyAnswersAt": MessageLookupByLibrary.simpleMessage(
      "Його резервний gateway відповідає на",
    ),
    "standbyGateway": MessageLookupByLibrary.simpleMessage("Резервний gateway"),
    "standbyIs": m471,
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
    "stepOf": m472,
    "stepReaching": m473,
    "stepReading": MessageLookupByLibrary.simpleMessage(
      "Читання вашої ролі та сайтів",
    ),
    "stepSkippedNeeds": m474,
    "stepUpAddUser": m475,
    "stepUpChange": m476,
    "stepUpConfirm": MessageLookupByLibrary.simpleMessage("Підтвердити"),
    "stepUpConfirmWith": m477,
    "stepUpDevice": m478,
    "stepUpDisableUser": m479,
    "stepUpEnableUser": m480,
    "stepUpKeyGone": m481,
    "stepUpLead": m482,
    "stepUpPasswordOnly": m483,
    "stepUpRefused": m484,
    "stepUpRemoveDevice": MessageLookupByLibrary.simpleMessage(
      "вилучити пристрій",
    ),
    "stepUpRemoveUser": m485,
    "stepUpSet": m486,
    "stepUpSetPassword": m487,
    "stepUpSetRoles": m488,
    "stepUpStopped": m489,
    "stepUpTitle": MessageLookupByLibrary.simpleMessage(
      "Підтвердіть, що це ви",
    ),
    "stepUpWaiting": m490,
    "stepWhere": MessageLookupByLibrary.simpleMessage("Де працює"),
    "stopRecording": MessageLookupByLibrary.simpleMessage("Припинити запис"),
    "stoppedAt": m491,
    "stoppedAtCode": m492,
    "stoppedNote": m493,
    "studioAbout": m494,
    "studioSignedInHere": MessageLookupByLibrary.simpleMessage(
      "Studio увійшла сюди",
    ),
    "studioVersion": m495,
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
    "sysAttnAcl": m496,
    "sysAttnAclDetail": m497,
    "sysAttnBehind": m498,
    "sysAttnBehindDetail": m499,
    "sysAttnBehindPlain": MessageLookupByLibrary.simpleMessage(
      "standby_lag більший за 0: перемикання зараз втратить записи",
    ),
    "sysAttnBroker": m500,
    "sysAttnBrokerPlain": MessageLookupByLibrary.simpleMessage("Нижчий брокер"),
    "sysAttnBrokerRelays": m501,
    "sysAttnFork": MessageLookupByLibrary.simpleMessage(
      "Резерв відклав розгалуження",
    ),
    "sysAttnLinkDetail": m502,
    "sysAttnLinkFailed": m503,
    "sysAttnNoStandby": MessageLookupByLibrary.simpleMessage(
      "За цим брокером не слідує резерв",
    ),
    "sysAttnNoStandbyDetail": MessageLookupByLibrary.simpleMessage(
      "standby_connected дорівнює 0",
    ),
    "sysAttnNotRead": m504,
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
    "sysAttnQuarantine": m505,
    "sysAttnQuarantineDetail": m506,
    "sysAttnQuarantineSince": m507,
    "sysAttnRequests": m508,
    "sysAttnRequestsDetail": MessageLookupByLibrary.simpleMessage(
      "Увійшли обліковим записом компанії й ще не мають ролі; чекають відповіді",
    ),
    "sysBackup": MessageLookupByLibrary.simpleMessage(
      "Резервна копія та відновлення",
    ),
    "sysBackupNote": m509,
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
    "sysBannerForks": m510,
    "sysBannerLag": m511,
    "sysBrokerAll": MessageLookupByLibrary.simpleMessage("брокер (усе)"),
    "sysBrokerLogLevel": MessageLookupByLibrary.simpleMessage(
      "Рівень журналу брокера",
    ),
    "sysBytes": MessageLookupByLibrary.simpleMessage("Байти"),
    "sysClear": m512,
    "sysClearAsk": MessageLookupByLibrary.simpleMessage(
      "Очистити ці від’єднані лінки?",
    ),
    "sysClearAskBody": m513,
    "sysClearBoard": m514,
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
    "sysCleared": m515,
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
    "sysCopyCommand": m516,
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
    "sysGuideCopied": m517,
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
    "sysLinkSource": m518,
    "sysLogCopied": m519,
    "sysLogInvalid": m520,
    "sysLogLevelNote": MessageLookupByLibrary.simpleMessage(
      "Потрапляє до «Переглянути й застосувати»; після застосування діє одразу, без перезапуску, і замінює `RUST_LOG`. Zenoh лишається на warn нижче trace. Значення й токени не журналюються нижче trace. Власний рівень лінка: Лінки › лінк › Журнал.",
    ),
    "sysLogNeedsConfig": MessageLookupByLibrary.simpleMessage(
      "Журнал читають із рівнем config на sys.",
    ),
    "sysLogNotSaved": MessageLookupByLibrary.simpleMessage(
      "Не вдалося зберегти журнал",
    ),
    "sysLogSaved": m521,
    "sysLogSummary": m522,
    "sysLogSummaryAround": m523,
    "sysLogSummaryNone": MessageLookupByLibrary.simpleMessage(
      "`sys/~act/get_log` · config",
    ),
    "sysMessages": MessageLookupByLibrary.simpleMessage("Повідомлення"),
    "sysMetaStarted": m524,
    "sysNeedsLook": m525,
    "sysNeedsLookNote": MessageLookupByLibrary.simpleMessage(
      "Зі значень самого брокера. Кожна картка відкриває екран, де це виправляють.",
    ),
    "sysNoLines": MessageLookupByLibrary.simpleMessage(
      "На цьому рівні рядків немає.",
    ),
    "sysNoLinesAround": m526,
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
    "sysNoStandbyStep2": m527,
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
    "sysNow": m528,
    "sysOfTotal": m529,
    "sysOpenAuditRecord": MessageLookupByLibrary.simpleMessage(
      "Відкрити запис аудиту ›",
    ),
    "sysOut": MessageLookupByLibrary.simpleMessage("вихід"),
    "sysPackages": MessageLookupByLibrary.simpleMessage("Пакети"),
    "sysProfileFile": m530,
    "sysProfileName": MessageLookupByLibrary.simpleMessage("Назва"),
    "sysProfileNameHint": MessageLookupByLibrary.simpleMessage(
      "<vendor>:<model>",
    ),
    "sysProfilePut": m531,
    "sysProfileRemoved": m532,
    "sysProfiles": MessageLookupByLibrary.simpleMessage("Профілі пристроїв"),
    "sysProfilesFooter": MessageLookupByLibrary.simpleMessage(
      "`sys/profiles` › Put Profile, Remove Profile · config",
    ),
    "sysProfilesNote": MessageLookupByLibrary.simpleMessage(
      "Моделі, які брокер віддає як `pub/<vendor>:<model>`: точки, одиниці та діапазони, що їх успадковують лінки й асистент.",
    ),
    "sysProfilesUnlisted": m533,
    "sysPulled": MessageLookupByLibrary.simpleMessage("забирає щосекунди"),
    "sysPut": MessageLookupByLibrary.simpleMessage("Додати профіль"),
    "sysPutProfile": MessageLookupByLibrary.simpleMessage("Додати профіль…"),
    "sysRecords": MessageLookupByLibrary.simpleMessage("записів"),
    "sysRemove": MessageLookupByLibrary.simpleMessage("Вилучити"),
    "sysRemoveProfile": m534,
    "sysRemoveProfileAsk": m535,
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
    "sysStaleRow": m536,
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
    "sysSubData": m537,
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
    "sysSubLinkFailed": m538,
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
    "sysSubPeer": m539,
    "sysSubSessions": MessageLookupByLibrary.simpleMessage(
      "мережеві сесії; користувачів шлюзу не враховано",
    ),
    "sysSubWaits": m540,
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
    "sysTrafficDescribe": m541,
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
    "tableFiltered": m542,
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
    "tagDownstreamOf": m543,
    "tagNeeds": m544,
    "tagNew": MessageLookupByLibrary.simpleMessage("новий"),
    "tagPlainHttp": MessageLookupByLibrary.simpleMessage("простий http"),
    "tagRunsNow": MessageLookupByLibrary.simpleMessage("виконується одразу"),
    "tagStaged": MessageLookupByLibrary.simpleMessage("готується"),
    "tagUsedBefore": MessageLookupByLibrary.simpleMessage("вже використано"),
    "taskAwaiting": MessageLookupByLibrary.simpleMessage("чекає схвалення"),
    "taskAwaitingAnswer": MessageLookupByLibrary.simpleMessage(
      "чекає на твою відповідь",
    ),
    "taskBy": m545,
    "taskDone": MessageLookupByLibrary.simpleMessage("виконано"),
    "taskFailed": MessageLookupByLibrary.simpleMessage(
      "не вдалося або зупинено",
    ),
    "taskFailedAt": m546,
    "taskListNote": m547,
    "taskNoChanges": MessageLookupByLibrary.simpleMessage("нічого не змінено"),
    "taskPlanning": MessageLookupByLibrary.simpleMessage("планує"),
    "taskReplaced": m548,
    "taskRunning": MessageLookupByLibrary.simpleMessage("виконує"),
    "thisBroker": MessageLookupByLibrary.simpleMessage("цей брокер"),
    "thisNetwork": MessageLookupByLibrary.simpleMessage("цій мережі"),
    "timelineAudit": MessageLookupByLibrary.simpleMessage("З sys/audit"),
    "timelineAuditLine": m549,
    "timelineAuditNone": MessageLookupByLibrary.simpleMessage(
      "Немає змін цієї точки в останніх 500 записах sys/audit.",
    ),
    "timelineLabel": m550,
    "tlsCertificateOf": m551,
    "tlsNotTrusted": m552,
    "tlsPinned": m553,
    "toAccept": MessageLookupByLibrary.simpleMessage("прийняти"),
    "toastDismiss": MessageLookupByLibrary.simpleMessage("Закрити"),
    "toastHidesIn": m554,
    "toastNotifications": MessageLookupByLibrary.simpleMessage("Сповіщення"),
    "toastStays": m555,
    "toastStream": MessageLookupByLibrary.simpleMessage(
      "Studio відкриє потоки знову, коли він повернеться.",
    ),
    "todayUsed": m556,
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
    "trayProjects": MessageLookupByLibrary.simpleMessage("Проєкти"),
    "trayQuit": MessageLookupByLibrary.simpleMessage("Вийти з WYRM Studio"),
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
    "treeOf": m557,
    "treePoint": MessageLookupByLibrary.simpleMessage("Точка"),
    "treePointNote": MessageLookupByLibrary.simpleMessage(
      "на блоці: додає її як поле. На полотні: новий блок цього вузла.",
    ),
    "treePointNote2": MessageLookupByLibrary.simpleMessage(
      "на полотні: блок, що її читає (записувана точка питає «Читати» чи «Писати»; Alt пише). На полі: прив\'язується до нього.",
    ),
    "trendAll": MessageLookupByLibrary.simpleMessage("усе"),
    "trendAllHidden": MessageLookupByLibrary.simpleMessage("Усі ряди сховано."),
    "trendAvg": m558,
    "trendBadRecorded": MessageLookupByLibrary.simpleMessage(
      "записано погану якість",
    ),
    "trendBucket": m559,
    "trendClearMarker": MessageLookupByLibrary.simpleMessage(
      "Клацніть A ще раз, щоб прибрати її",
    ),
    "trendDelta": m560,
    "trendDescribe": m561,
    "trendFollowNow": MessageLookupByLibrary.simpleMessage("До поточного часу"),
    "trendHint": MessageLookupByLibrary.simpleMessage(
      "Наведіть для значень · тягніть по графіку, щоб наблизити · клацніть, щоб поставити мітку A · тягніть або змінюйте вікно внизу · подвійне клацання скидає · ← → рухають вибрану ручку",
    ),
    "trendHoursMinutes": m562,
    "trendLocked": m563,
    "trendMarker": m564,
    "trendMinMax": m565,
    "trendMinutes": m566,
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
    "trendPoint": m567,
    "trendRaw": MessageLookupByLibrary.simpleMessage("сирі"),
    "trendRawAt": m568,
    "trendResetZoom": MessageLookupByLibrary.simpleMessage("Скинути масштаб"),
    "trendSeconds": m569,
    "trendSetMarker": MessageLookupByLibrary.simpleMessage(
      "Клацніть, щоб поставити мітку A",
    ),
    "trendShowHide": m570,
    "trendStepDays": m571,
    "trendStepHours": m572,
    "trendStepMinutes": m573,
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
    "trustMatches": m574,
    "trustRefusedChain": m575,
    "trustRefusedChanged": MessageLookupByLibrary.simpleMessage(
      "Gateway тепер надсилає інший CA, ніж показано. Нічому не довірено.",
    ),
    "trustRefusedMismatch": MessageLookupByLibrary.simpleMessage(
      "Код, який заявляє gateway, не є кодом його CA. Нічому не довірено.",
    ),
    "trustRefusedNoAnswer": MessageLookupByLibrary.simpleMessage(
      "Gateway не відповів удруге. Нічому не довірено.",
    ),
    "trustTitle": m576,
    "trustWhere": m577,
    "trustWhy": m578,
    "tryAgain": MessageLookupByLibrary.simpleMessage("Спробувати ще"),
    "turnOn": MessageLookupByLibrary.simpleMessage("Увімкнути"),
    "typeOrFind": MessageLookupByLibrary.simpleMessage(
      "Введіть адресу або знайдіть її в цій мережі.",
    ),
    "unbind": MessageLookupByLibrary.simpleMessage("Розв’язати"),
    "unitNumber": m579,
    "unlockAgoNow": MessageLookupByLibrary.simpleMessage("зараз"),
    "unlockAnother": MessageLookupByLibrary.simpleMessage(
      "Інший обліковий запис або шлюз",
    ),
    "unlockCancelTitle": m580,
    "unlockChangedFaces": m581,
    "unlockChangedFingers": m582,
    "unlockChangedTitle": m583,
    "unlockChecking": m584,
    "unlockConfirmPrompt": m585,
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
    "unlockDueCompanyTitle": m586,
    "unlockDueDirNext": m587,
    "unlockDueSsoNext": m588,
    "unlockDueText": m589,
    "unlockDueTitle": m590,
    "unlockEnablePrompt": m591,
    "unlockFactEndsFaces": MessageLookupByLibrary.simpleMessage(
      "Він перестає діяти, коли тут змінюються обличчя, коли змінюється ваш пароль або коли адміністратор видаляє цей пристрій.",
    ),
    "unlockFactEndsFingers": MessageLookupByLibrary.simpleMessage(
      "Він перестає діяти, коли тут змінюються відбитки пальців, коли змінюється ваш пароль або коли адміністратор видаляє цей пристрій.",
    ),
    "unlockFactPassword": m592,
    "unlockFactSite": m593,
    "unlockFactStandby": m594,
    "unlockFactStore": m595,
    "unlockFallbackSso": m596,
    "unlockFallbackText": m597,
    "unlockKeyIn": m598,
    "unlockLastPassword": MessageLookupByLibrary.simpleMessage("пароль"),
    "unlockLastUsed": m599,
    "unlockLockoutTitle": m600,
    "unlockLogInTo": m601,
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
    "unlockOffSso": m602,
    "unlockOffText": MessageLookupByLibrary.simpleMessage(
      "Адміністратор вимкнув пристрої на цьому шлюзі. Studio видалив свій ключ; увійдіть з паролем.",
    ),
    "unlockOffTitle": m603,
    "unlockOffToast": m604,
    "unlockOfferChecked": m605,
    "unlockOfferText": m606,
    "unlockOfferTitle": m607,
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
    "unlockPasswordFor": m608,
    "unlockPlusStandby": m609,
    "unlockPolicyLine": m610,
    "unlockPrompt": m611,
    "unlockReEnable": m612,
    "unlockRemovedSso": m613,
    "unlockRemovedText": m614,
    "unlockRemovedTitle": MessageLookupByLibrary.simpleMessage(
      "Видалено адміністратором",
    ),
    "unlockRoleOn": m615,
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
    "unlockToOpen": m616,
    "unlockUnknownSso": m617,
    "unlockUnknownText": m618,
    "unlockUnknownTitle": m619,
    "unlockUse": m620,
    "unlockUsePassword": MessageLookupByLibrary.simpleMessage(
      "Увійти з паролем",
    ),
    "unlockUseSso": m621,
    "unlockVia": m622,
    "unlockViaOnly": m623,
    "unlockWelcomeBack": MessageLookupByLibrary.simpleMessage("З поверненням"),
    "unlockWith": m624,
    "unpinField": MessageLookupByLibrary.simpleMessage("Відкріпити від блока"),
    "unreachableAdvice": MessageLookupByLibrary.simpleMessage(
      "Брокер, можливо, перезапускається, або цей комп’ютер в іншій мережі.",
    ),
    "unsubscribeNote": MessageLookupByLibrary.simpleMessage(
      "Точка більше не записується; рядки лишаються.",
    ),
    "upFor": m625,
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
    "updDo": m626,
    "updFailed": m627,
    "updFailedNote": MessageLookupByLibrary.simpleMessage(
      "Перевірка стану закінчилась без відповіді від кожного лінка.",
    ),
    "updFromFile": MessageLookupByLibrary.simpleMessage("Новіший архів"),
    "updFromFileNote": m628,
    "updFromFileRow": MessageLookupByLibrary.simpleMessage("Оновити з файлу…"),
    "updGoneTile": MessageLookupByLibrary.simpleMessage("зникли"),
    "updHotStart": m629,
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
    "updKeptUntil": m630,
    "updLeave": MessageLookupByLibrary.simpleMessage(
      "Можна піти з цього екрана; оновлення триває.",
    ),
    "updLinksCount": m631,
    "updLinksRestart": m632,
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
    "updOpenLink": m633,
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
    "updPointBeforeRestore": m634,
    "updPointBeforeUpdate": m635,
    "updPoints": MessageLookupByLibrary.simpleMessage("Точки відновлення"),
    "updRights": MessageLookupByLibrary.simpleMessage("Права і мережа"),
    "updRightsNote": MessageLookupByLibrary.simpleMessage(
      "Якщо нова версія просить більше, ніж мають лінки, брокер нічого не встановлює і показує перелік тут для прийняття.",
    ),
    "updRollBack": MessageLookupByLibrary.simpleMessage("Відкотити"),
    "updRollBackNote": m636,
    "updRollBackTitle": m637,
    "updRollBackTo": m638,
    "updRolledBackNote": MessageLookupByLibrary.simpleMessage(
      "Лінки знову працюють на збереженій версії.",
    ),
    "updRolledBackTo": m639,
    "updRowChecking": MessageLookupByLibrary.simpleMessage("перевіряється"),
    "updRuns": m640,
    "updRunsNote": m641,
    "updStateChanges": m642,
    "updStateChangesNote": MessageLookupByLibrary.simpleMessage(
      "Стара версія не читає нове сховище: відкат відновлює сховище з точки відновлення.",
    ),
    "updStateCustom": MessageLookupByLibrary.simpleMessage(
      "Формат сховища: каже архів",
    ),
    "updStateCustomNote": MessageLookupByLibrary.simpleMessage(
      "Якщо архів не читає встановлений формат сховища, брокер відмовляє в оновленні без точки відновлення.",
    ),
    "updStateSame": m643,
    "updStateSameNote": MessageLookupByLibrary.simpleMessage(
      "Нова версія читає сховище встановленої.",
    ),
    "updStepNodes": MessageLookupByLibrary.simpleMessage(
      "Стан: кожен лінк повернувся зі своїми вузлами",
    ),
    "updStepNodesCount": m644,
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
    "updSubCustom": m645,
    "updSubOfficial": m646,
    "updTab": MessageLookupByLibrary.simpleMessage("Оновлення"),
    "updTabNote": MessageLookupByLibrary.simpleMessage(
      "Лінки, пакет яких має новішу версію. Усі лінки пакета оновлюються разом, і брокер зберігає потрібне для повернення.",
    ),
    "updThen": MessageLookupByLibrary.simpleMessage("Потім"),
    "updTitle": m647,
    "updTitleCustom": m648,
    "updTitleDone": m649,
    "updTitleRolledBack": m650,
    "updTogether": MessageLookupByLibrary.simpleMessage("оновлюються разом"),
    "updUnknownResult": m651,
    "updUnknownResultNote": MessageLookupByLibrary.simpleMessage(
      "Studio не знає такого результату. Більше скаже журнал брокера.",
    ),
    "updUpdating": m652,
    "updUpdatingButton": MessageLookupByLibrary.simpleMessage("Оновлення…"),
    "updUpdatingSub": MessageLookupByLibrary.simpleMessage(
      "Значення його лінків зупиняються на час перезапуску.",
    ),
    "updVersionsOf": m653,
    "updWhatChanges": MessageLookupByLibrary.simpleMessage(
      "Що змінюється для брокера",
    ),
    "updWhatIsNew": m654,
    "updWorking": MessageLookupByLibrary.simpleMessage("встановлення"),
    "updating": MessageLookupByLibrary.simpleMessage("Оновлення…"),
    "upstream": MessageLookupByLibrary.simpleMessage("вище"),
    "upstreamBroker": MessageLookupByLibrary.simpleMessage("Верхній брокер"),
    "upstreamConfigOff": m655,
    "upstreamFooter": MessageLookupByLibrary.simpleMessage(
      "Верхній із wyrmd.json5 змінюють там; доданий тут видаляють через sys/upstream/<name> ▸ Remove.",
    ),
    "useStandby": MessageLookupByLibrary.simpleMessage("Резервний gateway"),
    "user": MessageLookupByLibrary.simpleMessage("Користувач"),
    "userActive": MessageLookupByLibrary.simpleMessage("Активний"),
    "userDisabled": MessageLookupByLibrary.simpleMessage("Вимкнено"),
    "userRolesByHand": MessageLookupByLibrary.simpleMessage("Ролі вручну"),
    "userRolesByHandNote": m656,
    "userSourceLocal": MessageLookupByLibrary.simpleMessage("локальний"),
    "validate": MessageLookupByLibrary.simpleMessage("Перевірити"),
    "valueCopied": MessageLookupByLibrary.simpleMessage("Значення скопійовано"),
    "valuesDeployed": MessageLookupByLibrary.simpleMessage("розгорнута версія"),
    "valuesPreview": MessageLookupByLibrary.simpleMessage(
      "перегляд чернетки; нічого не записано",
    ),
    "versionDeployed": m657,
    "viaSite": m658,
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
    "viewEdCols": m659,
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
    "viewEdLater": MessageLookupByLibrary.simpleMessage("Пізніше"),
    "viewEdLayers": MessageLookupByLibrary.simpleMessage("Шари"),
    "viewEdLayersNote": MessageLookupByLibrary.simpleMessage(
      "Порядок тут є порядком малювання.",
    ),
    "viewEdMenu": MessageLookupByLibrary.simpleMessage("Меню"),
    "viewEdMenuAddGroup": MessageLookupByLibrary.simpleMessage("+ Група"),
    "viewEdMenuAddPage": MessageLookupByLibrary.simpleMessage("+ Ця сторінка"),
    "viewEdMenuEach": m660,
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
    "viewEdMenuPerChild": m661,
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
    "viewEdPageElements": m662,
    "viewEdPageFree": MessageLookupByLibrary.simpleMessage("вільна"),
    "viewEdPageGrid": MessageLookupByLibrary.simpleMessage("сітка"),
    "viewEdPageHome": MessageLookupByLibrary.simpleMessage("перша сторінка"),
    "viewEdPageName": MessageLookupByLibrary.simpleMessage("Назва сторінки"),
    "viewEdPageParam": m663,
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
    "viewEdRows": m664,
    "viewEdRuleWhen": m665,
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
    "viewRunLive": m666,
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
    "viewerCsvRules": m667,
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
    "viewerSaveHint": m668,
    "viewerTabTable": MessageLookupByLibrary.simpleMessage("Як таблиця"),
    "viewerTabText": MessageLookupByLibrary.simpleMessage("Текст"),
    "viewerTableHint": m669,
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
      "Відкриває цей екран у браузері цього комп\'ютера з вашою сесією. Входити знову не треба; посилання діє один раз, одну хвилину.",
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
    "viewsActShare": MessageLookupByLibrary.simpleMessage(
      "Поділитися екранами",
    ),
    "viewsActShareNetwork": MessageLookupByLibrary.simpleMessage(
      "Відкрити для мережі",
    ),
    "viewsActShareNetworkNote": MessageLookupByLibrary.simpleMessage(
      "Експериментально. Зараз екрани відкриває лише браузер на цьому комп\'ютері. Відкрий їх для інших комп\'ютерів через HTTPS: вони входять через цей комп\'ютер, а їхні браузери попереджають про власний сертифікат Studio.",
    ),
    "viewsActShareNetworkOn": m670,
    "viewsActShareNetworkStop": MessageLookupByLibrary.simpleMessage(
      "Лише цей комп\'ютер",
    ),
    "viewsActShareNetworkWaits": MessageLookupByLibrary.simpleMessage(
      "Увімкнено. Інші комп\'ютери відкриють екрани через HTTPS, щойно ними поділяться.",
    ),
    "viewsActShareNote": MessageLookupByLibrary.simpleMessage(
      "Опубліковані екрани відкриваються в браузері на цьому комп\'ютері. Кожен глядач входить під своїм обліковим записом.",
    ),
    "viewsActShareOn": m671,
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
    "viewsAdminsOnly": m672,
    "viewsAlarmsActive": m673,
    "viewsAlarmsNone": MessageLookupByLibrary.simpleMessage(
      "Немає активних тривог",
    ),
    "viewsBack": MessageLookupByLibrary.simpleMessage("Назад"),
    "viewsBadQuality": MessageLookupByLibrary.simpleMessage("погана якість"),
    "viewsCancel": MessageLookupByLibrary.simpleMessage("Скасувати"),
    "viewsChangedBy": m674,
    "viewsClosed": MessageLookupByLibrary.simpleMessage("закрито"),
    "viewsColChanged": MessageLookupByLibrary.simpleMessage("Змінено"),
    "viewsColPages": MessageLookupByLibrary.simpleMessage("Сторінки"),
    "viewsColState": MessageLookupByLibrary.simpleMessage("Стан"),
    "viewsColView": MessageLookupByLibrary.simpleMessage("Екран"),
    "viewsConfirmRun": m675,
    "viewsConfirmRunTitle": MessageLookupByLibrary.simpleMessage(
      "Виконати цю дію?",
    ),
    "viewsConfirmSet": m676,
    "viewsConfirmSetTitle": MessageLookupByLibrary.simpleMessage(
      "Записати це значення?",
    ),
    "viewsCreate": MessageLookupByLibrary.simpleMessage("Створити"),
    "viewsDensity": MessageLookupByLibrary.simpleMessage("Щільність"),
    "viewsDensityAuto": MessageLookupByLibrary.simpleMessage("За шириною"),
    "viewsDensityKiosk": MessageLookupByLibrary.simpleMessage("Кіоск"),
    "viewsDensityPanel": MessageLookupByLibrary.simpleMessage("Панель"),
    "viewsDetailsTitle": MessageLookupByLibrary.simpleMessage("Деталі екрана"),
    "viewsDraftChanged": m677,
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
    "viewsNewId": m678,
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
    "viewsOpensLegacy": m679,
    "viewsOpensNote": MessageLookupByLibrary.simpleMessage(
      "Опублікований екран відкривають тільки люди цих груп компанії (і адміністратори); локальний обліковий запис відкриває його, тільки коли жодну групу не названо. Це визначає, хто бачить екрани, а не дані: кожне значення і дія все одно потребують власних прав глядача.",
    ),
    "viewsPagesCount": m680,
    "viewsPaste": MessageLookupByLibrary.simpleMessage("Вставити JSONL"),
    "viewsPasted": MessageLookupByLibrary.simpleMessage("Вставлене"),
    "viewsProject": MessageLookupByLibrary.simpleMessage("Проєкт"),
    "viewsPublished": m681,
    "viewsRefine": MessageLookupByLibrary.simpleMessage(
      "Застосувати уточнення",
    ),
    "viewsRemoveMessage": m682,
    "viewsRemoveTitle": MessageLookupByLibrary.simpleMessage(
      "Видалити цей екран?",
    ),
    "viewsResult": MessageLookupByLibrary.simpleMessage("Остання дія"),
    "viewsResultNoPage": m683,
    "viewsResultRan": m684,
    "viewsResultRanAnswer": m685,
    "viewsResultWrote": m686,
    "viewsRun": MessageLookupByLibrary.simpleMessage("Виконати"),
    "viewsRunning": MessageLookupByLibrary.simpleMessage("працює"),
    "viewsSample": MessageLookupByLibrary.simpleMessage("Зразок"),
    "viewsSave": MessageLookupByLibrary.simpleMessage("Зберегти"),
    "viewsSaveProject": MessageLookupByLibrary.simpleMessage(
      "Зберегти в Studio",
    ),
    "viewsShareBusy": m687,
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
    "viewsUnknownPart": m688,
    "viewsVersionLine": m689,
    "viewsWidthDesktop": MessageLookupByLibrary.simpleMessage("Стіл"),
    "viewsWidthPanel": MessageLookupByLibrary.simpleMessage("Панель 10\""),
    "viewsWidthPhone": MessageLookupByLibrary.simpleMessage("Телефон"),
    "viewsWithdrawn": m690,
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
    "waitingToBeLetIn": m691,
    "warnLiveTable": MessageLookupByLibrary.simpleMessage(
      "Ця змінна бере таблицю з дроту, тому рушій відмовляється її редагувати. Від\'єднайте її вхід або виберіть іншу змінну.",
    ),
    "warnNoTable": MessageLookupByLibrary.simpleMessage(
      "Жодна таблична змінна цього флоу не має такого id",
    ),
    "wasValue": m692,
    "wasWord": MessageLookupByLibrary.simpleMessage("було"),
    "watchGroup": MessageLookupByLibrary.simpleMessage("Група спостереження"),
    "watchGroups": m693,
    "waysCaution": m694,
    "waysNote": MessageLookupByLibrary.simpleMessage(
      "Вибір — це нове прохання. Його план перевіряють, і він чекає на ваше схвалення крок за кроком.",
    ),
    "waysOut": MessageLookupByLibrary.simpleMessage("Що далі"),
    "welcomeRoleByHand": m695,
    "welcomeRolesFromGroups": m696,
    "welcomeUser": m697,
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
    "wordOrderReason": MessageLookupByLibrary.simpleMessage(
      "Задається типом даних: суфіксом _wswap, _bswap або _wbswap.",
    ),
    "wouldRun": m698,
    "wouldSend": m699,
    "wouldWrite": m700,
    "writableNeeds": m701,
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
    "wyrmdOn": m702,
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
