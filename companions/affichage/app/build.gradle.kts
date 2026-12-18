plugins { id("com.android.application") }

// A fixed signing key, so that each new APK installs over the last one and
// keeps its settings. Given by the CI (a repository secret) or on the
// builder's machine; never in the repository. Without it: debug build only.
val keystore = System.getenv("AFFICHAGE_KEYSTORE")?.takeIf { it.isNotBlank() && file(it).isFile }

android {
    namespace = "org.moli.affichage"
    compileSdk = 34
    defaultConfig {
        applicationId = "org.moli.affichage"
        minSdk = 29
        targetSdk = 34
        versionCode = (System.getenv("AFFICHAGE_VERSION_CODE") ?: "1").toInt()
        versionName = "0.1." + (System.getenv("AFFICHAGE_VERSION_CODE") ?: "1")
    }
    signingConfigs {
        if (keystore != null) {
            create("fixed") {
                storeFile = file(keystore)
                storePassword = System.getenv("AFFICHAGE_KEYSTORE_PASSWORD")
                keyAlias = System.getenv("AFFICHAGE_KEY_ALIAS")
                keyPassword = System.getenv("AFFICHAGE_KEY_PASSWORD")
            }
        }
    }
    buildTypes {
        getByName("release") {
            isMinifyEnabled = false
            if (keystore != null) signingConfig = signingConfigs.getByName("fixed")
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    lint { abortOnError = true }
}
