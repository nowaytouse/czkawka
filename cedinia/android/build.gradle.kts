// Root Gradle build - declares AGP and its built-in Kotlin runtime.
// The actual app configuration is in app/build.gradle.kts.
buildscript {
    dependencies {
        // AGP's bundled KGP 2.2.10 uses APIs deprecated by Gradle 9.8.
        classpath("org.jetbrains.kotlin:kotlin-gradle-plugin:2.5.0-RC2")
    }
}

plugins {
    id("com.android.application") version "9.6.0-alpha07" apply false
}

// Keep reproducible Android outputs alongside the workspace's Cargo outputs.
allprojects {
    val module = if (path == ":") "_root" else path.removePrefix(":").replace(':', '/')
    layout.buildDirectory.set(rootProject.layout.projectDirectory.dir("../../target/android/$module"))
}
