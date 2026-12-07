# 💗 Bliss

Прокси-клиент на Rust поверх [xray-core](https://github.com/XTLS/Xray-core) для Windows, Linux и Android.

*English: a proxy client for Windows, Linux and Android, built on xray-core. The interface is Russian only.*

<p align="center">
  <img src="docs/screenshots/main.webp" width="49%" alt="Главный экран">
  <img src="docs/screenshots/routing.webp" width="49%" alt="Правила">
</p>
<p align="center">
  <img src="docs/screenshots/android-home.webp" width="19%" alt="Android: главный экран">
  <img src="docs/screenshots/android-servers.webp" width="19%" alt="Android: серверы">
  <img src="docs/screenshots/android-rules.webp" width="19%" alt="Android: правила">
  <img src="docs/screenshots/android-achievements.webp" width="19%" alt="Android: ачивки">
  <img src="docs/screenshots/android-settings.webp" width="19%" alt="Android: настройки">
</p>

## ✨ Возможности

- 🔐 **Протоколы:** VLESS (REALITY, XHTTP, Vision), VMess, Trojan, Shadowsocks, SOCKS, Hysteria 2, WireGuard. Ссылку можно вставить, считать с QR-кода или ввести вручную.
- 🔄 **Подписки** обновляются сами. Выбранный сервер не сбрасывается, даже если провайдер переписал ссылки.
- 🧭 **Правила:** по доменам, `geosite`, `geoip`, адресам, портам, программам, а на Android — по приложениям. Пресеты переключают наборы правил в один клик.
- 🌐 **Режимы:** системный прокси или TUN на всю машину, с UDP.
- 💼 **Рабочий VPN:** через официальный OpenVPN идёт только тот трафик, что вы отправили туда правилами.
- ⬆️ **Обновления:** Bliss и xray-core обновляются из самого приложения.
- 🐰 **Ачивки:** считаются на устройстве, в сеть ради них ничего не уходит.

## 📦 Установка

Файлы лежат в [Releases](../../releases).

| Система | Файл |
|---|---|
| 🪟 Windows 10/11 x64 | `…-windows-x86_64.exe`, установка не нужна |
| 🐧 Linux x64 (Ubuntu 22.04+, Debian 12+) | `…-linux-amd64.deb` или `…-linux-x86_64.tar.gz` |
| 🤖 Android 10+ arm64 | `…-android-arm64.apk` |

На ПК движок xray скачивается по кнопке при первом запуске, в APK он уже встроен. Версии до 0.5.16 подписаны другим ключом: перед установкой новой версии старую придётся удалить.

## 🛠️ Сборка

Нужен Rust 1.88+.

```sh
cargo build --release     # Windows
./build-linux.sh          # Linux: сам проверит и доставит зависимости
```

Для Android нужны ещё NDK r28+ и Go:

```sh
android/build-native.sh
cd android && gradle assembleRelease
```

Как устроен проект и почему он устроен именно так, описано в [AGENTS.md](AGENTS.md).

## 📜 Лицензия

[GPL-3.0-or-later](LICENSE) с условием по пункту 7(b): строка об авторе в «О программе» должна остаться. Сторонние лицензии перечислены в [NOTICE](NOTICE).
