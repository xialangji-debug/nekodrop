<p align="center">
  <img src="../../app/assets/nekodrop.png" width="128" alt="nekodrop">
</p>

<h1 align="center">nekodrop</h1>

<p align="center"><a href="../wiki/MCP-en.md">MCP · v3.4.1 Preview</a></p>

<p align="center">
  <b>Нативный AirDrop на Windows через встроенный Wi-Fi адаптер ноутбука без отключения интернета —<br>плюс OPPO Share, Xiaomi Share, Google Quick Share, Huawei Share, LocalSend и межэкосистемный ретранслятор по правилам.</b><br>
  Без USB-свистка, без отключения Secure Boot, без Linux-виртуалки и без Mac.
</p>

<p align="center">
  <a href="../../README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.zh-Hant.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <a href="README.fr.md">Français</a> · <a href="README.es.md">Español</a> · <b>Русский</b> · <a href="README.uk.md">Українська</a>
</p>

<p align="center">
  <a href="https://nekodrop.studiozhe.com/">Официальный сайт</a> · <a href="../../../../releases/latest">Скачать</a> · <a href="../ARCHITECTURE.md">Архитектура</a> · <a href="../COMPATIBILITY.md">Совместимость карт</a> · <a href="#адаптация-вашей-wi-fi-карты">Адаптировать карту</a> · <a href="../SPONSOR.md">Субсидии на железо</a> · <a href="../../CHANGELOG.md">История изменений</a>
</p>

<p align="center">
  <img alt="platform" src="../badges/platform.svg">
  <img alt="speed" src="../badges/speed.svg">
  <img alt="card" src="../badges/card.svg">
  <br>
  <img alt="protocols" src="../badges/protocols.svg">
  <img alt="license" src="https://img.shields.io/badge/license-GPL--2.0-0d9488?style=flat&labelColor=18181b&logo=gnu&logoColor=white">
  <br>
  <a href="#сообщество"><img alt="QQ Group 1137780084" src="https://img.shields.io/badge/QQ%20Group-1137780084-6366f1?style=flat&labelColor=18181b&logo=qq&logoColor=white"></a>
  <a href="https://olud.ai/project/zheznanohana-nekodrop.html" target="_blank" rel="noopener noreferrer"><img alt="olud.ai" src="https://olud.ai/badge.php?tool=zheznanohana-nekodrop" height="20"></a>
  <a href="#поддержать-проект"><img alt="Sponsor" src="https://img.shields.io/badge/Sponsor-Buy%20Me%20a%20Coffee%20%7C%20Afdian-6366f1?style=flat&labelColor=18181b&logo=githubsponsors&logoColor=white"></a>
  <a href="https://ironbee.ai/?utm_source=github&amp;utm_medium=badge&amp;utm_campaign=opensource&amp;utm_content=zheznanohana/nekodrop" target="_blank" rel="noopener noreferrer"><img alt="Sponsored by IronBee" src="https://console.ironbee.ai/badges/sponsored-by-ironbee.svg" height="20"></a>
</p>

<p align="center">
  <a href="https://trendshift.io/repositories/374013?utm_source=trendshift-badge&amp;utm_medium=badge&amp;utm_campaign=badge-trendshift-374013" target="_blank" rel="noopener noreferrer">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://trendshift.io/api/badge/trendshift/repositories/374013/weekly?language=C%23&amp;theme=dark"/>
      <img src="https://trendshift.io/api/badge/trendshift/repositories/374013/weekly?language=C%23" alt="zheznanohana%2Fnekodrop | Trendshift Weekly" width="250" height="55"/>
    </picture>
  </a>
  <a href="https://trendshift.io/repositories/374013?utm_source=trendshift-badge&amp;utm_medium=badge&amp;utm_campaign=badge-trendshift-374013" target="_blank" rel="noopener noreferrer">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://trendshift.io/api/badge/trendshift/repositories/374013/daily?language=C%23&amp;theme=dark"/>
      <img src="https://trendshift.io/api/badge/trendshift/repositories/374013/daily?language=C%23" alt="zheznanohana%2Fnekodrop | Trendshift" width="250" height="55"/>
    </picture>
  </a>
  <a href="https://upstar.dev/r/zheznanohana/nekodrop" target="_blank" rel="noopener noreferrer">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://upstar.dev/badge/zheznanohana/nekodrop/day/windows-dark.svg"/>
      <img alt="Upstar: #1 Riser Of The Day in Windows, November 30, 2026" src="https://upstar.dev/badge/zheznanohana/nekodrop/day/windows.svg" width="250" height="55"/>
    </picture>
  </a>
</p>

> [!CAUTION]
> **Предупреждение о вирусах / вредоносном ПО**: **ЕДИНСТВЕННЫМИ** официальными источниками загрузки NekoDrop являются [GitHub Releases](https://github.com/zheznanohana/nekodrop/releases) и официальный сайт **[nekodrop.studiozhe.com](https://nekodrop.studiozhe.com/)** — **никаких других официальных сайтов или сторонних зеркал НЕТ**. **`neko-drop.com` — поддельный вредоносный сайт, распространяющий вирусы/трояны** (его 67 МБ архив `NekoDrop.v0.1.1.zip` подменяет установщик и подталкивает отключить SmartScreen и выдать права администратора) — **НИ В КОЕМ СЛУЧАЕ ничего оттуда не скачивайте и не запускайте!**
>
> **Остерегайтесь вредоносных команд в Issues**: Злоумышленники регулярно публикуют в комментариях Issues вредоносные команды/скрипты под видом решений проблем. Хотя у нас работает GitHub Action для их автоматического удаления, будьте бдительны — **никогда не запускайте неизвестные команды и не переходите по подозрительным ссылкам из Issues!**

<p align="center">
  <img src="../demo.gif" width="760" alt="Демонстрация на реальном железе: iPhone и Windows 11 обмениваются файлами через нативный AirDrop на встроенной Intel AX201 с активным Wi-Fi">
  <br>
  <sub>Реальное железо: стоковый iPhone (без приложений) ↔ Windows 11 со встроенной Intel AX201, Wi-Fi работает непрерывно.</sub>
</p>

## Одно приложение — шесть протоколов обмена

| Экосистема / Протокол | Устройства | Без приложения на телефоне? | Примечания |
|---|---|---|---|
| **Apple AirDrop** (нативный AWDL) | iPhone · iPad · Mac | ✅ Нативно | Появляется прямо в системном меню AirDrop; до **74,6 МБ/с**; поддерживает **Только контакты** (вход по Apple ID или импорт сертификата Mac) и iOS / iPadOS 26.x |
| **OPPO Share** (эксперим.) | OPPO · OnePlus · realme | ✅ Нативно | Обнаружение по BLE-радару и быстрая двусторонняя передача в одной Wi-Fi сети, плюс обезличенный BLE-сканер диагностики (выкл. по умолчанию) |
| **Xiaomi Share** (HyperOS / MIUI, эксперим.) | Xiaomi, Redmi, HyperOS / MIUI | ✅ Встроено | Один раз войдите в аккаунт Xiaomi по QR в NekoDrop или выберите **Все (без входа)** в режиме Xiaomi Share. Затем нативный Lyra / mDNS обеспечивает передачу ПК ↔ телефон в той же LAN без QR для каждой передачи, ADB и Xiaomi PC Manager. Проверено на реальном оборудовании: ПК → телефон с Xiaomi 12S Ultra и 17 Pro Max; телефон → ПК с Xiaomi 12S Ultra и 17 Pro Max. Приём по QR сохранён как запасной вариант для старых устройств |
| **Google Quick Share** (эксперим.) | Pixel · Samsung · другие Android со встроенным Quick Share | ✅ Нативно | Двусторонняя передача в одной LAN; сверьте код на обоих устройствах перед приёмом. Установите видимость «Все»; Wi-Fi Direct и режим контактов пока не поддерживаются (выкл. по умолчанию; сообщайте о моделях в [#128](../../../../issues/128)) |
| **Huawei Share** (эксперим.) | Смартфоны и планшеты Huawei · HarmonyOS | ✅ Нативно | Двусторонняя передача в одной LAN; выберите «Все» для первой передачи. Основано на реализации Huawei Share из [anDrop](https://github.com/TakeruF/androp) (GPL-3.0); на Windows с устройством Huawei пока не проверено (выкл. по умолчанию) |
| **LocalSend** (v2, эксперим.) | Android · iOS · macOS · Windows · Linux | Нужен LocalSend | Универсальный LAN-вариант с взаимными TLS-сертификатами, использующий тот же радар и интерфейс отправки, что и AirDrop (выкл. по умолчанию) |
| **Релей по правилам** (схема потоков) | Любая пара AirDrop ⇄ OPPO Share ⇄ LocalSend | — | Превращает ПК на Windows в локальный мост без настройки: односторонние или двусторонние правила по устройствам; подходящие источники принимаются и пересылаются автоматически (Quick Share и Huawei Share пока не участвуют) |

## Полностью новый нативный фронтенд на Rust + GPUI (v3.4.0 стабильная версия)

Начиная с `v3.3.0`, nekodrop **отказался от старого клиента C# WPF и среды .NET** — десктопный интерфейс полностью переписан с нуля на **Rust + GPUI**:

- **Чистый GPU-рендеринг без .NET и WebView2:** никакого встроенного браузера и накладных расходов .NET. Интерфейс, движки протоколов и системная служба работают на чистом Rust — быстрее запуск и меньше потребление памяти.
- **Установщик стал легче на 75% (~78 МБ → 19 МБ):** основные протоколы и служба объединены в единый бинарник `nekodrop-engine.exe`. Прошивки всех Wi-Fi карт больше не упакованы внутрь — при первой установке скачивается только нужная вашей карте с проверкой SHA-256.
- **Эффекты Windows Fluent и единая боковая панель:** нативная поддержка **Mica / Mica Alt / Acrylic** (с учётом системной прозрачности и высокой контрастности), мгновенное переключение Системная / Тёмная / Светлая тема, живая настройка скругления карточек и пакеты тем. Главная и Настройки объединены в одно плавно раскрывающееся окно, доступны радар / список / сетка и вид «как в Finder».
- **Расширенные уведомления Windows:** предпросмотр фото, обложки видео, заголовки и превью ссылок Bilibili (`b23.tv`) и YouTube — принять, отклонить, открыть или скопировать можно прямо из уведомления.

> Текущая стабильная версия — **v3.4.0**. Установка поверх предыдущей версии сохраняет настройки, учётные записи, историю и плагины. Прежний клиент WPF доступен в выпуске [v3.2.0](https://github.com/zheznanohana/nekodrop/releases/tag/v3.2.0).

## Главные особенности

- **До 74,6 МБ/с напрямую:** нативный Rust-движок AirDrop v3 передал файл 846 МБ на скорости **74,6 МБ/с** (~на 30% быстрее). Подтверждённые замеры: **53 МБ/с** в обе стороны на Intel AX201 (0 потерь), **~48 МБ/с** на MediaTek MT7922 и **25,8 МБ/с** кросс-канальный одновременный приём / **~32 МБ/с** A-MPDU отправка на Intel BE200 Wi-Fi 7 ([тесты](#скорость)).
- **Wi-Fi остаётся в сети + 100% user-mode без драйверов ядра:** **одновременный режим** на Intel и MediaTek (MT7902 / MT7925 / MT7922 / MT7920) с сохранением исходного MAC-адреса. Работает через UMDF-прокси и 5 C / C++ user-mode бэкендов — **не нужно отключать Secure Boot или включать Test Signing**, возврат штатного Wi-Fi в один клик.
- **Удобство на уровне системы:** пункт первого уровня в меню Проводника Windows 11 (**Отправить через nekodrop**), плавающее окно у края экрана (перетаскивание файлов, ссылок и веб-картинок на одно или несколько устройств), вставка `Ctrl+V` (файлы / скриншоты / текст), системная панель «Поделиться» и автосортировка входящих файлов по типам.
- **Модульный магазин плагинов + песочница AppContainer:** все протоколы кроме AirDrop включаются по желанию. Поддержка [официального магазина](https://github.com/zheznanohana/nekodrop-store) (подпись индекса ECDSA P-256) и расширений `ui-bar` / `ui-menu`; сторонние модули изолированы в **Windows AppContainer**. Интерфейс на **9 языках** с мгновенным переключением.
- **Продвинутые опции и автообслуживание:** опциональные **Wi-Fi 6 (HE)** и ускорение тракта данных для Intel (156–200 Мбит/с), автообновление Stable / Preview (зеркала GitHub + SHA-256) и watchdog службы.

## Текущая архитектура

В `v3.3+` весь стек объединён в **клиент Rust + GPUI → единый Rust-движок и службу → user-mode радиомодули на C / C++**:

| Уровень | Компонент | Роль |
|---|---|---|
| **Десктоп-фронтенд** | `nekodrop.exe` (Rust + GPUI) | GPU-интерфейс, материалы Fluent, радар / список / сетка / Finder, трей и богатые уведомления |
| **Единый движок и служба** | `nekodrop-engine.exe` (Rust) | Один бинарник запускает AirDrop, OPPO / Xiaomi Share, Quick Share, LocalSend и `NekoDropService` по запросу |
| **Изолированные процессы** | `nekodrop-huaweishare.exe` · `nekodrop-plugin-host.exe` | Huawei Share собран отдельно (GPL-3.0); сторонние плагины изолированы в Windows AppContainer |
| **User-mode радиоуровень** | 5 бэкендов C / C++ + UMDF-прокси / WinUSB | Intel / MediaTek / Realtek (включая Wi-Fi 7 и USB); прошивка загружается под конкретную карту |

<sub>Примечание: прежний клиент C# WPF в `app/` сохранён только для `v3.2.x` и более ранних версий и больше не входит в новые установщики.</sub>

[![nekodrop · Текущая архитектура · Rust / C++](../architecture.svg)](../ARCHITECTURE.md)

[Архитектура](../ARCHITECTURE.md) · [Как это работает](../HOW-IT-WORKS.md)

## Скорость

**Нативный Rust-движок AirDrop v3** (`v3.0.0+`): тот же файл 846 МБ на тот же iPhone — 57,3 МБ/с на старом движке против **74,6 МБ/с** на v3 (~на 30% быстрее; другой замер: 68,8 МБ/с).

| Карта / Сценарий | Измеренная скорость | Примечания |
|---|---|---|
| **Intel AX201** (HE80 + MTU 1500) | Отправка **53,00 МБ/с** · Приём **53,28 МБ/с** | 846 МБ за ~16 с, 99,85% Block Ack, 0 потерь |
| **Intel AX211** (после фикса A-MPDU) | Отправка **20–58 МБ/с** | Замеры сообщества (ранее 0,3–4 МБ/с, [#133](../../../../pull/133)) |
| **MediaTek MT7922 / RZ616** | **~48 МБ/с** | INFRA_AP HE80 + 256-token TX_FREE + A-MSDU ([#387](../../../../pull/387)) |
| **Realtek RTL8852BE** (по запросу) | **32–40 МБ/с** в обе стороны | Проверено на одном ПК ([#350](../../../../pull/350)) |
| **Intel BE200** (Wi-Fi 7) | Отправка **~32 МБ/с** · Одновр. приём **25,8 МБ/с** | Wi-Fi не обрывается ([#439](../../../../pull/439), [#528](../../../../pull/528)) |
| **Realtek RTL8922AE** (Wi-Fi 7, по запросу) | **22–33 МБ/с** | С Block Ack ([#256](../../../../pull/256)) |
| **Intel BE211** (Wi-Fi 7, Panther Lake) | Отправка пик **24,6 МБ/с** · Приём **23,8 МБ/с** | 18+ МБ/с стабильно ([#477](../../../../pull/477)) |
| **Realtek RTL8852CE** / **MT7902** | **~24,5 МБ/с** / **~15 МБ/с** | RTL8852CE по запросу; MT7902 RX A-MPDU |
| **Одновременный Wi-Fi Intel (загрузка)** | **156–200 Мбит/с** | С ускорением тракта данных (64-слотовый RX BA + двойной TAP) |

Методика: [docs/TESTING.md](../TESTING.md).

## Поддерживаемые Wi-Fi карты

Используется встроенная PCIe / CNVi Wi-Fi карта ноутбука или ПК — внешний USB-адаптер не нужен. Карты разделены на пять уровней по реальным тестам:

| Уровень | Критерии |
|---|---|
| <img src="../badges/tier-diamond.png" alt="Diamond" height="24"> | Одновременный Wi-Fi + стабильный двусторонний AirDrop и **≥ 20 МБ/с в обе стороны** (с замерами) |
| <img src="../badges/tier-platinum.png" alt="Platinum" height="24"> | Одновременный Wi-Fi + стабильный двусторонний AirDrop и чистый возврат Wi-Fi системе Windows |
| <img src="../badges/tier-gold.png" alt="Gold" height="24"> | Стабильный двусторонний AirDrop в режиме «По запросу» и чистый возврат Wi-Fi системе Windows |
| <img src="../badges/tier-silver.png" alt="Silver" height="24"> | Двусторонний AirDrop проверен на реальном железе, но есть заметные оговорки или тест лишь на одном ПК |
| <img src="../badges/tier-bronze.png" alt="Bronze" height="24"> | Драйвер собирается или проверен запуск прошивки / DMA, но обмен с устройствами Apple ещё не тестировался |
| <img src="../badges/tier-unsupported.png" alt="Unsupported" height="24"> | Нет открытой прошивки или открытого пути реализации драйвера в user-mode |

<!-- cards:begin -->
| Вендор | Бэкенд | Карты | Режимы | Уровень |
|---|---|---|---|---|
| **Intel** | `iwxradio` | AX201 · Qu/QuZ<br><sub>8086:02F0 8086:06F0 8086:34F0 8086:3DF0 8086:4DF0 8086:43F0 8086:A0F0</sub> | Одновременно / По запросу | <img src="../badges/tier-diamond.png" alt="Diamond" height="24"> |
| **Intel** | `iwxradio` | AX200<br><sub>8086:2723</sub> | Одновременно / По запросу | <img src="../badges/tier-diamond.png" alt="Diamond" height="24"><br><sub>TX / RX: 37.82 / 38.99 MB/s [#1](https://github.com/zheznanohana/nekodrop/issues/1) [#4](https://github.com/zheznanohana/nekodrop/issues/4)</sub> |
| **Intel** | `iwxradio` | AX210<br><sub>8086:2725</sub> | Одновременно / По запросу | <img src="../badges/tier-platinum.png" alt="Platinum" height="24"><br><sub>[#14](https://github.com/zheznanohana/nekodrop/issues/14) [#18](https://github.com/zheznanohana/nekodrop/issues/18)</sub> |
| **Intel** | `iwxradio` | AX211 · So<br><sub>8086:7AF0 8086:7A70 8086:51F0 8086:51F1 8086:54F0 8086:7F70</sub> | Одновременно / По запросу | <img src="../badges/tier-diamond.png" alt="Diamond" height="24"><br><sub>[#9](https://github.com/zheznanohana/nekodrop/issues/9) [#133](https://github.com/zheznanohana/nekodrop/issues/133)</sub> |
| **Intel** | `iwxradio` | AX411 / Killer AX1690 · So<br><sub>8086:7AF0 8086:7A70 8086:51F0 8086:51F1 8086:54F0 8086:7F70</sub> | Одновременно / По запросу | <img src="../badges/tier-platinum.png" alt="Platinum" height="24"><br><sub>[#7](https://github.com/zheznanohana/nekodrop/issues/7)</sub> |
| **Intel** | `iwxradio` | AX203 / AX211 · Arrow Lake<br><sub>8086:7740</sub> | Одновременно / По запросу | <img src="../badges/tier-platinum.png" alt="Platinum" height="24"><br><sub>[#30](https://github.com/zheznanohana/nekodrop/issues/30)</sub> |
| **Intel** | `iwxradio` | AC 9560 / 9462 · Qu/QuZ<br><sub>8086:02F0 8086:06F0 8086:34F0 8086:3DF0 8086:4DF0 8086:43F0 8086:A0F0</sub> | Одновременно / По запросу | <img src="../badges/tier-platinum.png" alt="Platinum" height="24"> |
| **Intel** | `iwxradio` | AX201 · SoF/HR2<br><sub>8086:7AF0 8086:7A70 · 00748086</sub> | Одновременно / По запросу | <img src="../badges/tier-silver.png" alt="Silver" height="24"><br><sub>TX / RX: 54.86 / — MB/s</sub> |
| **Intel** | `iwxradio` | AX211 · Ma<br><sub>8086:7E40</sub> | Одновременно / По запросу | <img src="../badges/tier-silver.png" alt="Silver" height="24"><br><sub>[#246](https://github.com/zheznanohana/nekodrop/issues/246) [#549](https://github.com/zheznanohana/nekodrop/issues/549) [#551](https://github.com/zheznanohana/nekodrop/issues/551) [#552](https://github.com/zheznanohana/nekodrop/issues/552)</sub> |
| **Intel** | `iwxradio` | AX211 · Bz / GF<br><sub>8086:A840 · 00908086 00948086 00988086 009C8086</sub> | Одновременно / По запросу | <img src="../badges/tier-bronze.png" alt="Bronze" height="24"><br><sub>[#383](https://github.com/zheznanohana/nekodrop/issues/383)</sub> |
| **Intel** | `iwxradio` | AX211 · Panther Lake GF<br><sub>8086:E440 · 00948086</sub> | Одновременно / По запросу | <img src="../badges/tier-silver.png" alt="Silver" height="24"><br><sub>[#428](https://github.com/zheznanohana/nekodrop/issues/428)</sub> |
| **Intel** | `iwxradio` | BE200<br><sub>8086:272B</sub> | Одновременно / По запросу 🧪 | <img src="../badges/tier-silver.png" alt="Silver" height="24"><br><sub>[#438](https://github.com/zheznanohana/nekodrop/issues/438) [#439](https://github.com/zheznanohana/nekodrop/issues/439) [#528](https://github.com/zheznanohana/nekodrop/issues/528) [#617](https://github.com/zheznanohana/nekodrop/issues/617)</sub> |
| **Intel** | `iwxradio` | BE201 · FM<br><sub>8086:A840 8086:7740</sub> | Одновременно / По запросу 🧪 | <img src="../badges/tier-silver.png" alt="Silver" height="24"><br><sub>[#540](https://github.com/zheznanohana/nekodrop/issues/540) [#656](https://github.com/zheznanohana/nekodrop/issues/656)</sub> |
| **Intel** | `iwxradio` | BE211 · Panther Lake WH<br><sub>8086:E440</sub> | Одновременно / По запросу 🧪 | <img src="../badges/tier-silver.png" alt="Silver" height="24"><br><sub>TX / RX: 14.85 / 6.02 MB/s [#477](https://github.com/zheznanohana/nekodrop/issues/477) [#558](https://github.com/zheznanohana/nekodrop/issues/558) [#572](https://github.com/zheznanohana/nekodrop/issues/572)</sub> |
| **MediaTek** | `mtkradio` | MT7922 / AMD RZ616<br><sub>14C3:7922 14C3:0616 0B48:7922</sub> | Одновременно / По запросу (5 GHz) | <img src="../badges/tier-diamond.png" alt="Diamond" height="24"><br><sub>[#387](https://github.com/zheznanohana/nekodrop/issues/387) [#529](https://github.com/zheznanohana/nekodrop/issues/529) [#620](https://github.com/zheznanohana/nekodrop/issues/620)</sub> |
| **MediaTek** | `mtradio` | MT7925 / AMD RZ717<br><sub>14C3:7925 14C3:0717</sub> | Одновременно / По запросу (5 GHz) | <img src="../badges/tier-diamond.png" alt="Diamond" height="24"><br><sub>TX / RX: 40.25 / 14.85 MB/s [#547](https://github.com/zheznanohana/nekodrop/issues/547)</sub> |
| **MediaTek** | `mtradio` | MT7902<br><sub>14C3:7902</sub> | Одновременно / По запросу (5 GHz) | <img src="../badges/tier-platinum.png" alt="Platinum" height="24"><br><sub>[#34](https://github.com/zheznanohana/nekodrop/issues/34) [#47](https://github.com/zheznanohana/nekodrop/issues/47)</sub> |
| **MediaTek** | `mtkradio` | MT7920<br><sub>14C3:7920</sub> | Одновременно / По запросу (5 GHz) | <img src="../badges/tier-platinum.png" alt="Platinum" height="24"><br><sub>[#490](https://github.com/zheznanohana/nekodrop/issues/490) [#505](https://github.com/zheznanohana/nekodrop/issues/505)</sub> |
| **MediaTek** | `mtkradio` | MT7921 / AMD RZ608<br><sub>14C3:7961 14C3:0608</sub> | По запросу | <img src="../badges/tier-silver.png" alt="Silver" height="24"><br><sub>[#623](https://github.com/zheznanohana/nekodrop/issues/623) [#643](https://github.com/zheznanohana/nekodrop/issues/643) [#644](https://github.com/zheznanohana/nekodrop/issues/644)</sub> |
| **MediaTek** | `mtradio` | MT7927 / AMD RZ738<br><sub>14C3:7927 14C3:6639 14C3:0738</sub> | По запросу | <img src="../badges/tier-silver.png" alt="Silver" height="24"> |
| **Realtek** | `devourer` | RTL8852CE<br><sub>10EC:C852</sub> | По запросу | <img src="../badges/tier-gold.png" alt="Gold" height="24"> |
| **Realtek** | `rtw89radio` | RTL8922AE<br><sub>10EC:8922</sub> | По запросу | <img src="../badges/tier-gold.png" alt="Gold" height="24"><br><sub>[#256](https://github.com/zheznanohana/nekodrop/issues/256)</sub> |
| **Realtek** | `rtw89radio` | RTL8922AE-VS<br><sub>10EC:892B</sub> | По запросу | <img src="../badges/tier-bronze.png" alt="Bronze" height="24"><br><sub>[#533](https://github.com/zheznanohana/nekodrop/issues/533) [#534](https://github.com/zheznanohana/nekodrop/issues/534)</sub> |
| **Realtek** | `devourer` | RTL8852BE<br><sub>10EC:B852</sub> | По запросу | <img src="../badges/tier-silver.png" alt="Silver" height="24"> |
| **Realtek** | `devourer` | RTL8852BE · B85B<br><sub>10EC:B85B</sub> | По запросу | <img src="../badges/tier-bronze.png" alt="Bronze" height="24"> |
| **Realtek** | `devourer` | RTL8822CE<br><sub>10EC:C822</sub> | По запросу | <img src="../badges/tier-silver.png" alt="Silver" height="24"> |
| **Realtek** | `devourer` | RTL8821CE<br><sub>10EC:C821</sub> | По запросу | <img src="../badges/tier-silver.png" alt="Silver" height="24"><br><sub>[#565](https://github.com/zheznanohana/nekodrop/issues/565)</sub> |
| **Realtek** | `devourer` | RTL8832CU / RTL8852CU · USB<br><sub>2357:0150</sub> | По запросу · USB | <img src="../badges/tier-gold.png" alt="Gold" height="24"><br><sub>[#531](https://github.com/zheznanohana/nekodrop/issues/531)</sub> |
| **Realtek** | `devourer` | RTL8821CU · USB<br><sub>0BDA:C820 · MI_02</sub> | По запросу · USB | <img src="../badges/tier-silver.png" alt="Silver" height="24"><br><sub>[#525](https://github.com/zheznanohana/nekodrop/issues/525) [#599](https://github.com/zheznanohana/nekodrop/issues/599)</sub> |
| **Realtek** | `devourer` | RTL8811CU · USB<br><sub>0BDA:C811</sub> | По запросу · USB | <img src="../badges/tier-silver.png" alt="Silver" height="24"><br><sub>[#614](https://github.com/zheznanohana/nekodrop/issues/614)</sub> |
| **Intel** | `iwmradio` | AC 9560 · Jefferson Peak<br><sub>8086:A370</sub> | По запросу | <img src="../badges/tier-silver.png" alt="Silver" height="24"><br><sub>[#653](https://github.com/zheznanohana/nekodrop/issues/653) [#659](https://github.com/zheznanohana/nekodrop/issues/659)</sub> |

**[Поддержка и тесты ↗](https://nekodrop.studiozhe.com/cards/?lang=ru)** · Поддерживается / В работе / Не поддерживается · 2026-12-22
<!-- cards:end -->

> **Повышение и понижение:** Карта повышается в уровне (Bronze → Silver → Gold → Platinum → Diamond) после подтверждения диагностическим отчётом и замерами скорости; при серьёзных неисправленных регрессиях уровень может быть снижен.
> Неуказанные карты не поддерживают AWDL. Полный список PCI ID, прошивок и руководство по портированию: **[Совместимость карт](../COMPATIBILITY.md)** · **[Статус и портирование](../CARDS.md)**.

## Адаптация вашей Wi-Fi карты

Если вашей карты нет в списке, используйте встроенный в репозиторий [**скилл `add-wifi-card`**](../../.agents/skills/add-wifi-card/SKILL.md) или открытого [**агента `wifi-card-adapter`**](../../.claude/agents/wifi-card-adapter.md).

- **Скилл** описывает поэтапную методику: определить чип и ревизию, оценить применимость бэкенда, собрать и проверить двусторонний AirDrop и возврат Wi-Fi Windows (запуск → [ускорение Block Ack / A-MPDU](../../.agents/skills/add-wifi-card/references/throughput.md) → одновременный режим → стабильность сна/сканирования/возврата, включая [удалённое тестирование с владельцем карты](../../.agents/skills/add-wifi-card/references/field-testing.md)).
- **Агент** выполняет скилл от начала до конца: читает ID оборудования или issue, оценивает до правок, прогоняет офлайн-проверки и формирует инструкцию теста. Он никогда не ставит драйвер и не запускает радио на вашем ПК без явного подтверждения.

1. Клонируйте репозиторий и откройте его корень в вашем ИИ-ассистенте (скилл уже внутри).

   ```powershell
   git clone https://github.com/zheznanohana/nekodrop.git
   cd nekodrop
   ```

2. Скопируйте первый полный ИД оборудования в **Диспетчер устройств → Сетевые адаптеры → Свойства → Сведения → ИД оборудования** и запишите версию Windows (или соберите [отчёт диагностики](../SUPPORT.md#reporting-a-problem-the-diagnostic-report)).
3. В Claude Code напишите «use wifi-card-adapter to adapt my card» или вызовите `/add-wifi-card`; в Codex вызовите `$add-wifi-card`. Для других ассистентов укажите [`.agents/skills/add-wifi-card/SKILL.md`](../../.agents/skills/add-wifi-card/SKILL.md).
4. Не хотите делать сами? Создайте issue по шаблону [**New Wi-Fi card**](../../../../issues/new?template=new_card.yml) с ИД оборудования и отчётом диагностики.

> Use `add-wifi-card` to assess and adapt my Wi-Fi card. Its hardware ID is `<full hardware ID>` and my Windows version and build are `<version and build>`. First check whether an existing backend applies, with two-way AirDrop in On-Demand mode as the initial goal.

Фактическая поддержка зависит от тестов на реальном Windows ПК. Если вы планируете купить карту для портирования и тестирования для сообщества, ознакомьтесь с **[Программой субсидирования оборудования и открытым отчётом](../SPONSOR.md)**.

## Установка и восстановление

> [!WARNING]
> **Отказ от ответственности:** Установка и использование nekodrop связаны с заменой или перехватом драйвера Wi-Fi адаптера и сетевых компонентов системы, что несёт риск сбоев Wi-Fi, конфликтов драйверов или других системных неполадок. **Настоятельно рекомендуется создать точку восстановления Windows перед установкой или обновлением** (Пуск → «Создание точки восстановления» → включить защиту для системного диска → «Создать») и сделать резервную копию важных данных. Программа предоставляется «как есть», без каких-либо гарантий; вы используете её на свой страх и риск.

1. Требования: **Windows 10 2004+ / Windows 11 x64**, поддерживаемая Wi-Fi карта, включённый Bluetooth.
2. Скачайте `nekodrop-<version>-setup.exe` из **[Releases](../../../../releases/latest)** или с официального сайта **[nekodrop.studiozhe.com](https://nekodrop.studiozhe.com/)** и запустите. *(Установщик `v3.3+` весит всего **~19 МБ** и при первой установке скачивает только прошивку вашей Wi-Fi карты с проверкой SHA-256. Подписано через SignPath — пока тестовый сертификат, см. [политику подписи](../CODE-SIGNING.md); при предупреждении SmartScreen нажмите **Подробнее → Выполнить в любом случае**. Подробнее в [политике конфиденциальности](../PRIVACY.md).)*
3. Нажмите на фиолетового котика в трее и включите **Разрешить приём**. На iPhone выберите AirDrop **Для всех на 10 минут** (или войдите в Apple ID для режима **Только контакты**).
4. Чтобы включить **OPPO Share**, **Xiaomi Share**, **Quick Share**, **Huawei Share**, **LocalSend** или **Правила релея**, откройте **Настройки → Обмен и релей**. (Начиная с preview 2.7.4 чистая установка включает только AirDrop: сначала включите нужный модуль в **Настройки → Плагины**; при обновлении всё сохраняется.)

**Что-то пошло не так?** Пуск → **nekodrop - restore Windows Wi-Fi** мгновенно вернёт Wi-Fi адаптер штатному драйверу Windows. Подробнее: [Решение проблем](../SUPPORT.md).

## Скриншоты

<table>
  <tr>
    <td align="center"><img src="../screenshots/gpui-home-en.png" width="295" alt="Новая главная панель Rust + GPUI: радар, перетаскивание и история"><br><sub>Новый главный экран GPUI: Fluent, радар и перетаскивание</sub></td>
    <td align="center"><img src="../screenshots/gpui-settings-en.jpg" width="460" alt="Новое единое окно настроек Rust + GPUI"><br><sub>Раскрытая боковая панель: Mica, акцентные цвета и скругление карточек</sub></td>
  </tr>
</table>

Больше скриншотов и полное описание: [Руководство пользователя](../USAGE.md).

## Документация

| Документ | Содержание |
|---|---|
| [Руководство пользователя](../USAGE.md) | Все функции, установка, режимы, безопасность Wi-Fi, Только контакты, Android / LocalSend / Релей, обновления и удаление |
| [Решение проблем](../SUPPORT.md) | Частые ошибки, откат в один клик, создание обезличенного отчёта диагностики |
| [Совместимость карт](../COMPATIBILITY.md) · [Статус](../CARDS.md) | Полные PCI ID, прошивки, заметки по картам и руководство по портированию |
| [Поддерживаемые типы файлов](../FILE-TYPES.md) | Правила и ограничения отправки файлов и папок |
| [Архитектура](../ARCHITECTURE.md) · [Как это работает](../HOW-IT-WORKS.md) | Текущая архитектура на Rust, внутреннее устройство, сборка из исходников |
| [Благодарности](../CREDITS.md) | Участники, заимствованный открытый код и лицензии |
| [Программа субсидий на железо и отчёт](../SPONSOR.md) | Правила субсидирования Wi-Fi карт, подача заявок и публичный учёт поступлений/выплат |
| [Гайд по модулям](../MODULE-GUIDE.md) · [Спецификация модулей](../PLUGINS.md) | Создание модулей, разрешения и настройки, публикация в магазине плагинов |
| [Конфиденциальность](../PRIVACY.md) | Куда подключается nekodrop и какие данные передаёт |
| [История изменений](../../CHANGELOG.md) | Полная история сборок Stable и Preview |

## Сообщество

Присоединяйтесь к группе пользователей nekodrop в QQ для общения и обмена логами тестов: **1137780084**

<p>
  <img src="../community/qq-group.jpg" width="240" alt="QR-код группы QQ nekodrop, номер 1137780084">
</p>

Ссылка на сообщество: [LINUX DO](https://linux.do/).

## Участники

[@ZyphrZero](https://github.com/ZyphrZero) протестировал двусторонний AirDrop, ширину каналов и режимы Wi-Fi на [варианте AX201 SoF/HR2](../AX201-SOF.md).

Спасибо [@BaiBaiAi](https://github.com/BaiBaiAi), [@XXD051030](https://github.com/XXD051030), [@GGBond-cer](https://github.com/GGBond-cer), [@DaiJiequn](https://github.com/DaiJiequn), [@sh17632](https://github.com/sh17632), [@YiHoooong](https://github.com/YiHoooong), [@Yanlyn](https://github.com/Yanlyn), [@lincoo2019](https://github.com/lincoo2019), [@CarzyBilly](https://github.com/CarzyBilly), [@Aobing-code](https://github.com/Aobing-code), [@Futaoj](https://github.com/Futaoj), [@Benson5650](https://github.com/Benson5650), [@FaithAluten](https://github.com/FaithAluten), [@CaoLiang114](https://github.com/CaoLiang114), [@LiGonghao3](https://github.com/LiGonghao3), [@Zhanyuanium](https://github.com/Zhanyuanium), [@fysdm](https://github.com/fysdm), [@xiaohei2333](https://github.com/xiaohei2333), [@dddd-zdf](https://github.com/dddd-zdf), [@xiaoyueRX](https://github.com/xiaoyueRX), [@GUOLTAI](https://github.com/GUOLTAI), [@leod86](https://github.com/leod86), [@jebhi](https://github.com/jebhi), [@imReker](https://github.com/imReker), [@mitang-tal](https://github.com/mitang-tal), [@Kaleidoscope-C](https://github.com/Kaleidoscope-C), [@Valtarean](https://github.com/Valtarean), [@projecthorizon993](https://github.com/projecthorizon993), [@luna-kaze](https://github.com/luna-kaze), [@charleszhang309](https://github.com/charleszhang309), [@RayrenSX](https://github.com/RayrenSX), [@konik-yt](https://github.com/konik-yt), [@mihomoQ](https://github.com/mihomoQ), [@eitelkeit0708](https://github.com/eitelkeit0708), [@cute-aaa](https://github.com/cute-aaa), [@TakeruF](https://github.com/TakeruF), [@Anira-Dev](https://github.com/Anira-Dev), [@zero1025](https://github.com/zero1025), [@Windyskr](https://github.com/Windyskr), [@Shigz007](https://github.com/Shigz007), [@puppywang](https://github.com/puppywang), [@yiming564](https://github.com/yiming564), [@Ptnan7](https://github.com/Ptnan7), [@pedestrian139](https://github.com/pedestrian139), [@nyako-cake](https://github.com/nyako-cake), [@J1mmyLau](https://github.com/J1mmyLau) и всем, кто присылал логи и отзывы с реального железа. См. [Благодарности](../CREDITS.md#contributors).

Переводы интерфейса (традиционный китайский, японский, корейский, французский, испанский, русский, украинский) ведутся на [Crowdin](https://crowdin.com/project/nekodrop). Новые строки сначала переводятся ИИ со статусом «не подтверждено» — носители языка могут вычитать и улучшить их прямо в браузере.

Сообщения об ошибках с [отчётом диагностики](../SUPPORT.md#reporting-a-problem-the-diagnostic-report) приветствуются в [Issues](../../../../issues).

## Поддержать проект

Пожертвования в первую очередь направляются на субсидирование покупки Wi-Fi карт для контрибьюторов сообщества, портирующих и тестирующих новые адаптеры на реальном железе. Правила и все записи доходов/расходов публикуются в **[Программе субсидирования оборудования и открытом отчёте](../SPONSOR.md)**.

<a href="https://buymeacoffee.com/nanohana"><img alt="Buy Me a Coffee" src="https://img.shields.io/badge/Buy%20Me%20a%20Coffee-nanohana-FFDD00?style=for-the-badge&logo=buymeacoffee&logoColor=black"></a>
<a href="https://afdian.com/a/nanohana"><img alt="Afdian" src="https://img.shields.io/badge/Afdian-nanohana-946ce6?style=for-the-badge"></a>

## Лицензия

**GPL-2.0** ([LICENSE](../../LICENSE)); встроенные сторонние компоненты сохраняют собственные лицензии ([подробнее](../CREDITS.md#license)).

### Отказ от ответственности и товарные знаки

- **Независимый проект и товарные знаки**: nekodrop — независимый проект с открытым исходным кодом, не связанный и не одобренный Apple, Microsoft, Google, Huawei, Xiaomi, OPPO, vivo, Honor, Intel, MediaTek, Realtek или другими производителями. AirDrop, iPhone, iPad и Mac — товарные знаки Apple Inc.; Windows — товарный знак Microsoft Corporation; Intel — товарный знак Intel Corporation; Quick Share, Huawei Share, Xiaomi Share, LocalSend и прочие названия принадлежат их правообладателям и упоминаются исключительно для описания совместимости.
- **Совместимость и соблюдение законов**: Проект основан исключительно на публичных open-source драйверах, открытых материалах и исследованиях совместимости и не содержит закрытого кода или документации под NDA. Пользователь самостоятельно отвечает за соблюдение местных норм использования радиочастот и законодательства.
- **Опциональные аккаунты, плагины и источники загрузки**: Опциональный вход в аккаунт (например, режим «Только для контактов») включается пользователем добровольно и работает локально напрямую с официальными сервисами; проект не собирает, не хранит и не передаёт учётные данные или файлы. Сторонние плагины, темы и любые сборки вне официальных [GitHub Releases](https://github.com/zheznanohana/nekodrop/releases) и официального сайта [nekodrop.studiozhe.com](https://nekodrop.studiozhe.com/) находятся исключительно под ответственностью их авторов и не связаны с проектом.
- **Отсутствие гарантий**: Во время работы nekodrop временно берёт управление Wi-Fi адаптером через user-mode прокси. Это экспериментальное ПО, предоставляемое «как есть» (AS IS) по лицензии GPL-2.0 без каких-либо гарантий; все риски обрыва сети, сбоев системы или потери данных пользователь несёт самостоятельно.

## История звёзд

<a href="https://star-history.com/#zheznanohana/nekodrop&Date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=zheznanohana/nekodrop&type=Date&theme=dark" />
    <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=zheznanohana/nekodrop&type=Date" />
    <img alt="Star History Chart" src="https://api.star-history.com/svg?repos=zheznanohana/nekodrop&type=Date" />
  </picture>
</a>
