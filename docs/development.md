# Building Bliss

Run commands from the repository root. The Rust workspace requires Rust 1.88 or later. The [release workflow](../.github/workflows/release.yml) lists the tools used for published builds.

## Windows

Install the Rust MSVC toolchain and Visual Studio Build Tools with the C++ desktop workload. The desktop UI uses WebView2.

```powershell
cargo build --release --locked -p bliss
```

The executable is `target/release/bliss.exe`. The desktop app offers to install xray-core on first use.

## Linux

```sh
./build-linux.sh --check
./build-linux.sh
```

The first command checks the system libraries. The second offers to install missing packages and builds the executable. For TUN, follow the script's `setcap` instructions after each rebuild.

## Android

Use Linux with the Android SDK, NDK r28 or newer, Go, JDK 17 and Gradle 8.14.3. Set `ANDROID_HOME` to the SDK directory and `ANDROID_NDK_HOME` to the selected NDK directory.

```sh
rustup target add aarch64-linux-android
android/build-native.sh
cd android
gradle assembleDebug
```

The native build supplies the Rust engine and xray-core for arm64. Run it again after editing Rust code. The APK is in `android/app/build/outputs/apk/debug/`. A local debug key cannot update a release signed with a different key. Use a separate emulator for development.

## Tests

```sh
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test -- --skip text_survives_the_round_trip
```

The skipped test replaces the Windows clipboard contents. On Linux, run `cargo test -p bliss-android` for the Android engine and socket tests.

## Source map

- [Desktop](../crates/app/src/) uses Dioxus. Screens and shared controls live in [ui/](../crates/app/src/ui/).
- [Android](../android/app/src/main/java/app/bliss/) uses Jetpack Compose. Its [Rust engine](../crates/android/src/) runs in the VPN service process.
- [Protocol parsing](../crates/proto/src/), [routing and relay](../crates/core/src/), [TUN](../crates/tun/src/) and [xray-core integration](../crates/xray/src/) are shared across platforms.
