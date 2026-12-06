import java.util.Properties
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

val repo = rootDir.parentFile
val desktopAssets = File(repo, "crates/app/assets")

// The phone's colours are the desktop's (docs/android-stack.md): every
// `--color-*: #rrggbb;` in theme.css becomes a constant, so the two cannot
// drift. Radii and spacing are the phone's own and live in Theme.kt.
val tokens = tasks.register("blissTokens") {
    val css = File(desktopAssets, "theme.css")
    val out = layout.buildDirectory.dir("generated/tokens/app/bliss")
    inputs.file(css)
    outputs.dir(out)
    doLast {
        val pattern = Regex("""--color-([a-z0-9-]+):\s*#([0-9a-fA-F]{6})\s*;""")
        val lines = pattern.findAll(css.readText()).map { m ->
            val name = m.groupValues[1].uppercase().replace('-', '_')
            "    val $name = Color(0xFF${m.groupValues[2].uppercase()})"
        }.distinct().joinToString("\n")
        val file = out.get().file("Tokens.kt").asFile
        file.parentFile.mkdirs()
        file.writeText(
            "// Generated from crates/app/assets/theme.css by the blissTokens task.\n" +
                "package app.bliss\n\nimport androidx.compose.ui.graphics.Color\n\n" +
                "object Tokens {\n$lines\n}\n"
        )
    }
}

// The desktop's own pictures, under names Android accepts.
val pictures = tasks.register<Copy>("blissPictures") {
    from(desktopAssets) {
        include("status-card.jpg", "rail-cat.jpg", "tray-bunny.jpg", "bliss-mark.png")
        rename("status-card.jpg", "scene.jpg")
        rename("rail-cat.jpg", "cat.jpg")
        rename("tray-bunny.jpg", "bunny.jpg")
        rename("bliss-mark.png", "mark.png")
    }
    // The achievements' pictures, as ach_<name>.webp.
    from(File(desktopAssets, "achievements")) {
        include("*.webp")
        rename { "ach_$it" }
    }
    into(layout.buildDirectory.dir("generated/pictures/drawable-nodpi"))
}

android {
    namespace = "app.bliss"
    compileSdk = 36

    defaultConfig {
        applicationId = "app.bliss"
        minSdk = 29
        targetSdk = 36
        versionCode = 42
        versionName = "0.5.26"
        ndk { abiFilters += "arm64-v8a" }
    }

    // One key for every build, so a release installs over the last and keeps
    // the app's data. It is not in the repository: android/keystore.properties
    // (storeFile, storePassword, keyAlias, keyPassword) names it, and the
    // release workflow writes that file from the repository's secrets.
    // Without it a build is signed with the SDK's own debug key: it runs, but
    // will not install over the published APKs.
    val keys = rootProject.file("keystore.properties").takeIf { it.exists() }?.let { f ->
        Properties().apply { f.inputStream().use { load(it) } }
    }
    signingConfigs {
        if (keys != null) create("bliss") {
            storeFile = rootProject.file(keys.getProperty("storeFile"))
            storePassword = keys.getProperty("storePassword")
            keyAlias = keys.getProperty("keyAlias")
            keyPassword = keys.getProperty("keyPassword")
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            signingConfig = signingConfigs.findByName("bliss") ?: signingConfigs.getByName("debug")
        }
        debug { signingConfigs.findByName("bliss")?.let { signingConfig = it } }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures { compose = true; buildConfig = true }

    sourceSets["main"].java.srcDir(layout.buildDirectory.dir("generated/tokens/app"))
    sourceSets["main"].res.srcDir(layout.buildDirectory.dir("generated/pictures"))

    // xray is an executable shipped as libxray.so: Android runs files only
    // from the folder it unpacks native libraries into, and unpacks them only
    // when they are stored the old way.
    packaging { jniLibs { useLegacyPackaging = true } }

    // The README's pictures of the phone (src/test/.../Screenshots.kt): the
    // screens drawn by Robolectric on a made-up profile, saved by Roborazzi.
    testOptions {
        unitTests {
            isIncludeAndroidResources = true
            all {
                it.systemProperty("roborazzi.test.record", "true")
                // Robolectric fetches Android itself at run time; Central
                // answers that burst with 429, as it does Gradle's.
                it.systemProperty(
                    "robolectric.dependency.repo.url",
                    "https://maven-central.storage-download.googleapis.com/maven2",
                )
            }
        }
    }
}

kotlin { compilerOptions { jvmTarget.set(JvmTarget.JVM_17) } }

tasks.named("preBuild") { dependsOn(tokens, pictures) }

dependencies {
    val bom = platform("androidx.compose:compose-bom:2025.10.00")
    implementation(bom)
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.activity:activity-compose:1.11.0")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.9.4")
    implementation("androidx.core:core-ktx:1.17.0")
    // QR import: the camera through CameraX, the code read by ZXing's core
    // (Apache 2.0, no Google Play services, works offline).
    val camera = "1.5.1"
    implementation("androidx.camera:camera-camera2:$camera")
    implementation("androidx.camera:camera-lifecycle:$camera")
    implementation("androidx.camera:camera-view:$camera")
    implementation("com.google.zxing:core:3.5.3")

    testImplementation("junit:junit:4.13.2")
    testImplementation("org.robolectric:robolectric:4.15.1")
    testImplementation("io.github.takahirom.roborazzi:roborazzi:1.46.1")
    testImplementation("io.github.takahirom.roborazzi:roborazzi-compose:1.46.1")
    testImplementation(bom)
    testImplementation("androidx.compose.ui:ui-test-junit4")
    debugImplementation("androidx.compose.ui:ui-test-manifest")
}
