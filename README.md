# <img src="crates/app/assets/bliss-mark.png" width="34" alt=""> Bliss

Прокси-клиент для Windows, Linux и Android на базе [xray-core](https://github.com/XTLS/Xray-core).
Через прокси можно направить весь трафик или только выбранные сайты и приложения.

**[Скачать Bliss](https://github.com/Maestix/Bliss/releases/latest)** · [Что нового](CHANGELOG.md) · [Сборка из исходников](docs/development.md)

| Система | Какой файл выбрать |
| --- | --- |
| Windows 10/11, x64 | `.exe` — запускается без установки |
| Linux, x64 | `.deb` для Ubuntu 22.04+ и Debian 12+ или архив `.tar.gz` |
| Android 10+, arm64 | `.apk` со встроенным xray-core |

<p align="center">
  <img src="docs/screenshots/main.webp" width="76%" alt="Bliss на ПК — подключение и график трафика">
  <img src="docs/screenshots/android-home.webp" width="21.7%" alt="Главный экран Bliss на Android">
</p>

## Первое подключение

Понадобится свой сервер или ссылка на подписку. Интерфейс Bliss на русском языке.

1. На ПК нажмите «Установить движок», чтобы скачать xray-core. На Android пропустите этот шаг.
2. Откройте «Серверы» и вставьте ссылку на сервер или подписку. Можно также добавить сервер по QR-коду или вручную.
3. Выберите сервер и нажмите на сердце на главном экране. При первом подключении на Android разрешите создание VPN.

На ПК начните с системного прокси. Если программа игнорирует настройки прокси или использует UDP, включите TUN.

## Маршрутизация

Например, чтобы через прокси открывался только один сайт, добавьте в «Маршрутизации» правило для его домена и выберите «Через прокси». Для «Всё остальное» выберите «Напрямую». Если подходят несколько правил, сработает первое сверху.

Правила можно задавать по доменам, IP-адресам, портам, программам и спискам `geosite` и `geoip`. На ПК можно подключить рабочий OpenVPN и отправлять через него только запросы к внутренним ресурсам.

<details>
<summary>Ещё скриншоты</summary>

<p>
  <img src="docs/screenshots/routing.webp" width="49%" alt="Маршрутизация на ПК">
  <img src="docs/screenshots/servers.webp" width="49%" alt="Серверы на ПК">
</p>
<p align="center">
  <img src="docs/screenshots/settings.webp" width="76%" alt="Настройки на ПК">
  <img src="docs/screenshots/android-settings.webp" width="21.7%" alt="Настройки на Android">
</p>
<p align="center">
  <img src="docs/screenshots/android-servers.webp" width="32%" alt="Серверы на Android">
  <img src="docs/screenshots/android-rules.webp" width="32%" alt="Правила на Android">
  <img src="docs/screenshots/android-achievements.webp" width="32%" alt="Достижения на Android">
</p>

</details>

## Kill Switch

Если включить Kill Switch, при обрыве связи или ручном отключении интернет будет заблокирован на всём устройстве.

- **Windows.** Включите Kill Switch в настройках Bliss. Нужны права администратора. При выходе из Bliss блокировка снимается.
- **Android.** В настройках Bliss нажмите «Kill Switch». В системных настройках VPN для Bliss включите «Постоянный VPN» и «Блокировать подключения без VPN».

## Протоколы и обновления

Bliss поддерживает VLESS (REALITY, XHTTP, Vision), VMess, Trojan, Shadowsocks, SOCKS, Hysteria 2 и WireGuard. Подписки обновляются автоматически.

На Windows и Android новую версию Bliss можно установить из приложения. На Linux откройте [страницу релизов](https://github.com/Maestix/Bliss/releases/latest) и скачайте новый пакет или архив.

## Лицензия

[GPL-3.0-or-later](LICENSE) с условием по пункту 7(b). Строка об авторе в «О программе» должна остаться. Сторонние лицензии перечислены в [NOTICE](NOTICE).
