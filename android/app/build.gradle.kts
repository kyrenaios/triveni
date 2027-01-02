import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

android {
    namespace = "io.kyrenaios.triveni"
    compileSdk = 36
    defaultConfig {
        applicationId = "io.kyrenaios.triveni"
        minSdk = 28
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0"
        // Gradle -Pphone leaves out the emulator's
        ndk { abiFilters += if (project.hasProperty("phone")) listOf("arm64-v8a") else listOf("arm64-v8a", "x86_64") }
    }
    // The key and its password are outside the repository. Without them the release is unsigned.
    val signing = File(System.getenv("TRIVENI_SIGNING") ?: "none")
    if (signing.exists()) signingConfigs.create("release") {
        val p = Properties().apply { signing.inputStream().use { load(it) } }
        storeFile = signing.resolveSibling(p.getProperty("storeFile"))
        storePassword = p.getProperty("password")
        keyAlias = p.getProperty("keyAlias")
        keyPassword = p.getProperty("password")
    }
    buildTypes {
        debug { applicationIdSuffix = ".test" } // can sit beside the real one
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "rules.pro")
            signingConfig = signingConfigs.findByName("release")
        }
        // To try on a phone: as small and quick as a release, with the key of this computer, beside the real one
        create("trial") {
            initWith(getByName("release"))
            applicationIdSuffix = ".test"
            signingConfig = signingConfigs.getByName("debug")
            matchingFallbacks += "release"
        }
    }
    buildFeatures { compose = true }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    sourceSets["main"].java.srcDir("src/generated/kotlin")
    testOptions.unitTests {
        isIncludeAndroidResources = true
        all {
            it.maxHeapSize = "1200m"
            it.maxParallelForks = 2
            // The bridge as built for this computer, by native.sh
            it.systemProperty("jna.library.path", rootDir.resolve("bridge/target/debug").path)
            it.systemProperty("shots", rootDir.resolve("shots").path)
            it.systemProperty("robolectric.logging", "stdout")
            // Each test unpacks the dictionaries, which is too much for a /tmp in memory
            val scratch = layout.buildDirectory.dir("scratch").get().asFile
            it.doFirst { scratch.deleteRecursively(); scratch.mkdirs() }
            it.doLast { scratch.deleteRecursively() }
            it.systemProperty("java.io.tmpdir", scratch.path)
            it.testLogging { events("passed", "failed"); setExceptionFormat("full") }
        }
    }
    lint { checkReleaseBuilds = false }
}

kotlin {
    jvmToolchain(17)
    compilerOptions { optIn.add("androidx.compose.material3.ExperimentalMaterial3Api") }
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2025.09.00"))
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.activity:activity-compose:1.11.0")
    implementation("net.java.dev.jna:jna:5.18.1@aar")
    testImplementation("net.java.dev.jna:jna:5.18.1")
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.robolectric:robolectric:4.16")
    testImplementation(platform("androidx.compose:compose-bom:2025.09.00"))
    testImplementation("androidx.compose.ui:ui-test-junit4")
    testImplementation("androidx.test.espresso:espresso-core:3.7.0")
}
